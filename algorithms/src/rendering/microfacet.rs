//! Physically based reflection: a rough surface is made of tiny mirrors.
//!
//! Each mirror reflects perfectly, but they point in different directions. Three factors give the
//! light that a surface reflects: how many mirrors point the right way (the distribution), how many
//! of them are hidden behind others (masking and shadowing), and how well one mirror reflects at
//! this angle (Fresnel). All directions here are in the frame of the surface: they have length 1,
//! start at the surface, and z is the normal.
//!
//! Walter and others, *Microfacet Models for Refraction through Rough Surfaces*, 2007. Heitz,
//! *Understanding the Masking-Shadowing Function in Microfacet-Based BRDFs*, 2014.

use super::vector::{Vec3, vec3};
use crate::more_statistic::Pcg32;
use std::f64::consts::{PI, TAU};

/// The width of the distribution for a roughness from 0 to 1.
///
/// The square makes equal steps of a slider look like equal steps. The smallest result is a little
/// more than 0, because a perfect mirror would need a division by zero.
#[must_use]
pub fn width_of(roughness: f64) -> f64 {
    (roughness * roughness).clamp(1e-4, 1.0)
}

/// How many mirrors point along `half`: the distribution of Trowbridge and Reitz, or GGX.
///
/// The result is an area of mirrors for each direction, on a surface of area 1. Seen from above,
/// all mirrors together cover the surface exactly once.
#[inline]
#[must_use]
pub fn distribution(half: Vec3, width: f64) -> f64 {
    if half.z <= 0.0 {
        return 0.0;
    }
    let square = width * width;
    // The same as 1 + (width² − 1) cos², but exact for directions close to the normal.
    let spread = half.x * half.x + half.y * half.y + square * half.z * half.z;
    square / (PI * spread * spread)
}

/// Smith's Λ: the area of hidden mirrors, compared to the area of visible ones.
#[inline]
fn hidden(direction: Vec3, width: f64) -> f64 {
    let tan_square =
        (direction.x * direction.x + direction.y * direction.y) / (direction.z * direction.z);
    0.5 * ((1.0 + width * width * tan_square).sqrt() - 1.0)
}

/// The part of the mirrors that is visible from one direction (masking).
#[inline]
#[must_use]
pub fn visible_from(direction: Vec3, width: f64) -> f64 {
    1.0 / (1.0 + hidden(direction, width))
}

/// The part of the mirrors that both the eye and the light can see (masking and shadowing).
#[inline]
#[must_use]
pub fn visible_from_both(view: Vec3, light: Vec3, width: f64) -> f64 {
    1.0 / (1.0 + hidden(view, width) + hidden(light, width))
}

/// How well a surface reflects at an angle, from its color when seen straight on.
///
/// Everything becomes a mirror when you look along the surface. Schlick, *An Inexpensive BRDF
/// Model for Physically-based Rendering*, 1994.
#[inline]
#[must_use]
pub fn schlick(straight_on: Vec3, cos: f64) -> Vec3 {
    straight_on + (Vec3::ONE - straight_on) * (1.0 - cos).clamp(0.0, 1.0).powi(5)
}

/// Picks a mirror that is visible from `view`, by two random numbers from 0 to 1.
///
/// The chance follows the area that the eye sees. Stretching the rough surface by `1 / width` turns
/// it into a half ball, and a ball that reflects a view sends it into all directions equally often.
/// So a random direction plus the view gives the normal, and squeezing it back gives the mirror.
///
/// Dupuy and Benyoub, *Sampling Visible GGX Normals with Spherical Caps*, 2023.
#[must_use]
pub fn sample_mirror(view: Vec3, width: f64, random: [f64; 2]) -> Vec3 {
    let stretched = vec3(view.x * width, view.y * width, view.z).unit();
    // A point on the part of the ball above the height −z. Only from there, the sum points up.
    let height = (1.0 - random[0]) * (1.0 + stretched.z) - stretched.z;
    let radius = (1.0 - height * height).max(0.0).sqrt();
    let (sin, cos) = (TAU * random[1]).sin_cos();
    let normal = vec3(radius * cos, radius * sin, height) + stretched;
    vec3(normal.x * width, normal.y * width, normal.z.max(1e-12)).unit()
}

/// The chance, per solid angle, that [`sample_mirror`] sends the view into the direction `light`.
#[must_use]
pub fn chance_of(view: Vec3, light: Vec3, width: f64) -> f64 {
    if view.z <= 0.0 || light.z <= 0.0 {
        return 0.0;
    }
    let half = (view + light).unit();
    visible_from(view, width) * distribution(half, width) / (4.0 * view.z)
}

/// A material by three numbers that an artist can understand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// The color: of the reflection for a metal, and of the light from inside for other materials.
    pub color: Vec3,
    /// From 0 for a mirror to 1 for chalk.
    pub roughness: f64,
    /// 0 for plastic, wood or stone, and 1 for metal.
    pub metalness: f64,
}

impl Surface {
    /// The part of the light that is reflected straight on. It is 4% for most things that are not
    /// metal.
    #[must_use]
    pub fn straight_on(&self) -> Vec3 {
        vec3(0.04, 0.04, 0.04) * (1.0 - self.metalness) + self.color * self.metalness
    }

    /// The light that goes into the surface, loses some colors and comes back everywhere.
    ///
    /// It has to pass the surface twice, and each time, a part is reflected.
    fn inner_light(&self, view: Vec3, light: Vec3) -> Vec3 {
        let straight_on = self.straight_on();
        let passes = |cos| Vec3::ONE - schlick(straight_on, cos);
        self.color * passes(view.z) * passes(light.z) * ((1.0 - self.metalness) / PI)
    }

    /// The part of the light from `light` that goes to `view`, per solid angle (the BRDF).
    ///
    /// Multiply it with the light and with `light.z`, which is the cosine that spreads the light
    /// over the surface. Both directions can change places without a change of the result.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::microfacet::Surface;
    /// use algorithms::rendering::vector::{Vec3, vec3};
    ///
    /// let view = vec3(0.6, 0.0, 0.8);
    /// let mirrored = vec3(-0.6, 0.0, 0.8);
    /// let smooth = Surface { color: Vec3::ONE, roughness: 0.2, metalness: 1.0 };
    /// let rough = Surface { roughness: 0.8, ..smooth };
    /// // A smooth surface sends more light into the mirrored direction, and less anywhere else.
    /// assert!(smooth.reflect(view, mirrored).x > 100.0 * rough.reflect(view, mirrored).x);
    /// assert!(smooth.reflect(view, view).x < 0.1 * rough.reflect(view, view).x);
    /// ```
    #[must_use]
    pub fn reflect(&self, view: Vec3, light: Vec3) -> Vec3 {
        if view.z <= 0.0 || light.z <= 0.0 {
            return Vec3::ZERO;
        }
        let width = width_of(self.roughness);
        let half = (view + light).unit();
        let mirrors = distribution(half, width) * visible_from_both(view, light, width)
            / (4.0 * view.z * light.z);
        schlick(self.straight_on(), view.dot(half)) * mirrors + self.inner_light(view, light)
    }

    /// The light that goes to `view` if `sky` gives the light from each direction.
    ///
    /// One random direction for the mirrors and one for the light from inside. Average many calls.
    pub fn sample_sky(
        &self,
        view: Vec3,
        random: &mut Pcg32,
        sky: impl FnMut(Vec3) -> Vec3,
    ) -> Vec3 {
        let mirror = [random.unit(), random.unit()];
        let inside = [random.unit(), random.unit()];
        self.light_from(view, mirror, inside, sky)
    }

    /// Light from two directions of the sky, picked by two random numbers each.
    ///
    /// The chances follow the reflection, so almost everything in the formula cancels out.
    fn light_from(
        &self,
        view: Vec3,
        for_mirror: [f64; 2],
        for_inside: [f64; 2],
        mut sky: impl FnMut(Vec3) -> Vec3,
    ) -> Vec3 {
        let width = width_of(self.roughness);
        let mut total = Vec3::ZERO;
        let mirror = sample_mirror(view, width, for_mirror);
        let light = (-view).reflect(mirror);
        // Below the surface, the light would hit another mirror. This model gives up on it.
        if light.z > 0.0 {
            let visible = visible_from_both(view, light, width) / visible_from(view, width);
            total += schlick(self.straight_on(), view.dot(mirror)) * sky(light) * visible;
        }
        if self.metalness < 1.0 {
            let radius = for_inside[0].sqrt();
            let (sin, cos) = (TAU * for_inside[1]).sin_cos();
            let light = vec3(radius * cos, radius * sin, (1.0 - for_inside[0]).sqrt());
            total += self.inner_light(view, light) * sky(light) * PI;
        }
        total
    }

    /// The part of the light that comes back in total, if the same light comes from everywhere.
    ///
    /// This is the white furnace test. A surface that adds no light gives at most 1. It is less for
    /// a rough white metal, because light that hits a second mirror is lost in this model.
    /// `steps`² evenly spread directions take the place of random ones.
    #[must_use]
    pub fn total_reflected(&self, view: Vec3, steps: u32) -> Vec3 {
        let place = |i: u32| (f64::from(i) + 0.5) / f64::from(steps);
        let mut total = Vec3::ZERO;
        for i in 0..steps {
            for k in 0..steps {
                let numbers = [place(i), place(k)];
                total += self.light_from(view, numbers, numbers, |_| Vec3::ONE);
            }
        }
        total * (1.0 / f64::from(steps * steps))
    }
}

/// The slope of the rough surface along a line, by a random number between 0 and 1.
///
/// This is the same distribution, seen in a cut through the surface.
#[must_use]
pub fn sample_slope(width: f64, random: f64) -> f64 {
    let t = 2.0 * random - 1.0;
    width * t / (1.0 - t * t).sqrt()
}

/// A cut through a rough surface: a chain of tiny mirrors, all with the same width.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Two neighbors are the ends of one mirror.
    corners: Vec<[f64; 2]>,
}

impl Profile {
    /// A chain of `count` mirrors with random slopes from the distribution.
    ///
    /// # Panics
    ///
    /// If `count` is 0.
    #[must_use]
    pub fn new(width: f64, count: u32, length: f64, random: &mut Pcg32) -> Self {
        assert!(count > 0, "a surface needs at least one mirror");
        // One slope from each part of the distribution, in random order. So also a short chain has
        // the right mix, and it ends at the height where it starts.
        let mut slopes: Vec<_> = (0..count)
            .map(|i| sample_slope(width, (f64::from(i) + 0.5) / f64::from(count)))
            .collect();
        random.shuffle(&mut slopes);
        let step = length / f64::from(count);
        let mut corners = vec![[-0.5 * length, 0.0]];
        for slope in slopes {
            let [x, y] = corners[corners.len() - 1];
            corners.push([x + step, y + slope * step]);
        }
        let middle = corners.iter().map(|c| c[1]).sum::<f64>() / corners.len() as f64;
        for corner in &mut corners {
            corner[1] -= middle;
        }
        Self { corners }
    }

    /// The corners from left to right. The middle of the surface is at x = 0 and at height 0.
    #[must_use]
    pub fn corners(&self) -> &[[f64; 2]] {
        &self.corners
    }

    /// Follows a ray from mirror to mirror. The result starts with `origin`, then come the points
    /// of the mirrors, and the last direction is the one in which the light leaves.
    ///
    /// The light stops after `limit` mirrors.
    #[must_use]
    pub fn follow(
        &self,
        origin: [f64; 2],
        direction: [f64; 2],
        limit: usize,
    ) -> (Vec<[f64; 2]>, [f64; 2]) {
        let corners = &self.corners;
        let mut points = vec![origin];
        let [mut dx, mut dy] = direction;
        let mut last = usize::MAX;
        while points.len() <= limit {
            let [x, y] = points[points.len() - 1];
            let mut nearest: Option<(f64, usize)> = None;
            for (i, pair) in corners.windows(2).enumerate() {
                let (ex, ey) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
                let (px, py) = (pair[0][0] - x, pair[0][1] - y);
                let cross = dx * ey - dy * ex;
                let (t, along) = ((px * ey - py * ex) / cross, (px * dy - py * dx) / cross);
                let closer = nearest.is_none_or(|(best, _)| t < best);
                if i != last && t > 0.0 && (0.0..=1.0).contains(&along) && closer {
                    nearest = Some((t, i));
                }
            }
            let Some((t, i)) = nearest else { break };
            points.push([x + dx * t, y + dy * t]);
            let (ex, ey) = (
                corners[i + 1][0] - corners[i][0],
                corners[i + 1][1] - corners[i][1],
            );
            let twice = 2.0 * (dx * ex + dy * ey) / (ex * ex + ey * ey);
            (dx, dy) = (twice * ex - dx, twice * ey - dy);
            last = i;
        }
        (points, [dx, dy])
    }
}
