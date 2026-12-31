//! Multiple importance sampling: two ways to look for the same light, and the best of both.
//!
//! A ray to a random point of a lamp finds a small lamp well, but on polished metal almost every
//! such ray brings no light. A ray that follows the reflection is right for polished metal, but
//! hardly ever meets a small lamp. If both count in full, the light is there twice, and if both
//! count half, the noise of the worse one stays. So each ray gets a weight that depends on how
//! likely each way was to pick it. The two weights of a direction add up to 1, so the average stays
//! right, and a ray that was a lucky find counts little.
//!
//! Metal is a single layer of tiny mirrors here, as in [`microfacet`](crate::rendering::microfacet),
//! because the weights need the chance of a direction as a number. Light that gets lost inside of
//! things like milk is left out.
//!
//! E. Veach and L. Guibas, *Optimally Combining Sampling Techniques for Monte Carlo Rendering*,
//! 1995.

use super::materials::Lobe;
use super::{Ray, Scene, survives};
use crate::rendering::microfacet::{sample_slope, width_of};
use crate::rendering::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::{FRAC_PI_2, PI};

/// How to turn two chances into a weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heuristic {
    /// In proportion to the chance.
    Balance,
    /// In proportion to the square of the chance. That is better if one of the two ways is almost
    /// perfect.
    Power,
}

impl Heuristic {
    /// The weight of a ray that was picked with the chance `own`, if the other way would have
    /// picked it with the chance `other`.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::path_tracing::mis::Heuristic::{Balance, Power};
    ///
    /// let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
    /// assert!(near(Balance.weight(3.0, 1.0), 0.75));
    /// assert!(near(Power.weight(3.0, 1.0), 0.9));
    /// // Both ways together count exactly once.
    /// assert!(near(Power.weight(3.0, 1.0) + Power.weight(1.0, 3.0), 1.0));
    /// ```
    #[inline]
    #[must_use]
    pub fn weight(self, own: f64, other: f64) -> f64 {
        // The other chance in units of the own one, so that squares cannot get too large.
        let ratio = other / own;
        match self {
            Self::Balance => 1.0 / (1.0 + ratio),
            Self::Power => 1.0 / (1.0 + ratio * ratio),
        }
    }
}

/// How a path looks for light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// Follow the reflection, and count a lamp when the path meets it.
    Surface,
    /// Send a ray to a random point of a random lamp. Only behind mirrors and glass, a lamp still
    /// counts when the path meets it, because nobody can aim through them.
    Lamp,
    /// Do both, and give each ray a weight.
    Both(Heuristic),
}

/// The light that a path has found, by the way that found it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Found {
    /// Light that the eye sees at once, or through mirrors and glass alone.
    pub seen: Vec3,
    /// Light at the end of a ray that followed the reflection.
    pub by_surface: Vec3,
    /// Light from a ray to a lamp.
    pub by_lamp: Vec3,
    /// Light from a photon map, see [`photon_mapping`](crate::rendering::photon_mapping).
    pub by_photons: Vec3,
}

impl Found {
    /// All light together.
    #[must_use]
    pub fn total(&self) -> Vec3 {
        self.seen + self.by_surface + self.by_lamp + self.by_photons
    }
}

/// Follows one random path, like [`trace`](super::trace), and looks for light in the given way.
///
/// `bounces` is the length of the longest path, as in [`Settings`](super::Settings).
#[must_use]
pub fn trace(scene: &Scene, ray: Ray, search: Search, bounces: u32, random: &mut Pcg32) -> Found {
    follow(scene, ray, search, bounces, random, |_, _| None)
}

/// Like [`trace`], but a path can end early: at a matte surface, `gather` may tell how much light
/// arrives there after at least one bounce.
pub(crate) fn follow(
    scene: &Scene,
    mut ray: Ray,
    search: Search,
    bounces: u32,
    random: &mut Pcg32,
    gather: impl Fn(Vec3, Vec3) -> Option<Vec3>,
) -> Found {
    let mut found = Found::default();
    let mut weight = Vec3::ONE;
    // The chance of the last direction per solid angle. After a mirror, there was no choice.
    let mut chance = f64::INFINITY;
    let mut sharp = true;
    let mut bounce = 0;
    let lamps = scene.lamps.len() as f64;
    loop {
        let hit = scene.hit(&ray);
        let light = hit.map_or(scene.background, |(_, object)| object.emission);
        if light != Vec3::ZERO {
            let share = match (search, &hit) {
                (Search::Lamp, Some(_)) if chance.is_finite() => 0.0,
                (Search::Both(heuristic), Some((distance, lamp))) if chance.is_finite() => {
                    let point = ray.origin + ray.direction * *distance;
                    heuristic.weight(chance, lamp.shape.chance_to_aim(ray.origin, point) / lamps)
                }
                _ => 1.0,
            };
            let place = if sharp {
                &mut found.seen
            } else {
                &mut found.by_surface
            };
            *place += weight * light * share;
        }
        let Some((distance, object)) = hit else {
            return found;
        };
        if bounce == bounces {
            return found;
        }
        bounce += 1;

        let point = ray.origin + ray.direction * distance;
        let outward = object.shape.normal(point);
        let direction = if let Some(lobe) = object.material.lobe_at(point) {
            let normal = if ray.direction.dot(outward) < 0.0 {
                outward
            } else {
                -outward
            };
            let (a, b) = normal.frame();
            let local = |v: Vec3| vec3(v.dot(a), v.dot(b), v.dot(normal));
            let view = local(-ray.direction);
            let gathered = match lobe {
                Lobe::Matte(Vec3::ZERO) => return found,
                Lobe::Matte(color) => gather(point, normal).map(|light| color * light),
                Lobe::Metal { .. } => None,
            };
            if search != Search::Surface && !scene.lamps.is_empty() {
                let lamp = &scene.lamps[random.below(scene.lamps.len() as u32) as usize];
                let (target, likely) = lamp.shape.aim(point, random);
                let likely = likely / lamps;
                let light = local((target - point).unit());
                let (part, own) = lobe.reflect(view, light);
                if part.largest() > 0.0 && scene.sees(point, target) {
                    let share = match search {
                        // Without another ray, this one has to find everything.
                        Search::Both(heuristic) if gathered.is_none() => {
                            heuristic.weight(likely, own)
                        }
                        _ => 1.0,
                    };
                    found.by_lamp += weight * part * lamp.emission * (share / likely);
                }
            }
            if let Some(light) = gathered {
                found.by_photons += weight * light;
                return found;
            }
            let Some((way, left, likely)) = lobe.turn(view, random) else {
                return found;
            };
            weight *= left;
            chance = likely;
            sharp = false;
            a * way.x + b * way.y + normal * way.z
        } else {
            let (way, left) = object.material.bounce(ray.direction, outward, random);
            weight *= left;
            chance = f64::INFINITY;
            way
        };
        // The first bounce matters most, so it always goes on.
        if bounce > 1 && !survives(&mut weight, random) {
            return found;
        }
        ray = Ray {
            origin: point,
            direction,
        };
    }
}

/// One point of rough metal in a flat world, with one round lamp above it. This is small enough to
/// compute the noise of each [`Search`] without any random numbers.
///
/// The metal lies along x and its normal is y. An angle starts at the normal and grows towards +x.
/// The lamp sends out the same light in total, however large it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatPoint {
    /// The angle at which the eye is.
    pub view: f64,
    /// From 0 to 1.
    pub roughness: f64,
    /// The middle of the lamp, seen from the point.
    pub lamp: [f64; 2],
    /// The radius of the lamp.
    pub radius: f64,
}

/// A ray of [`FlatPoint::rays`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatRay {
    /// Its angle.
    pub angle: f64,
    /// True if it was sent to the lamp, and false if it follows the reflection.
    pub to_lamp: bool,
    /// Its weight.
    pub weight: f64,
    /// The light that it finds, with its weight. The average of these numbers is the result.
    pub light: f64,
}

/// Pieces for the integrals over the angle.
const PIECES: u32 = 600;

impl FlatPoint {
    /// The smallest and the largest angle at which the lamp is. A lamp that covers the point is
    /// everywhere.
    #[must_use]
    pub fn lamp_angles(&self) -> [f64; 2] {
        let [x, y] = self.lamp;
        let half = (self.radius / x.hypot(y)).min(1.0).asin();
        let middle = x.atan2(y);
        [middle - half, middle + half].map(|angle| angle.clamp(-FRAC_PI_2, FRAC_PI_2))
    }

    /// The chance per angle that a ray that follows the reflection goes there.
    ///
    /// It is also the part of the light from there that the eye gets, because metal reflects
    /// everything in this world.
    #[must_use]
    pub fn chance_by_surface(&self, angle: f64) -> f64 {
        // The slope of the tiny mirror that reflects one direction into the other.
        let slope = (0.5 * (angle + self.view)).tan();
        let width = width_of(self.roughness);
        let square = width * width + slope * slope;
        0.25 * width * width * (1.0 + slope * slope) / (square * square.sqrt())
    }

    /// The chance per angle that a ray to a random point of the lamp goes there.
    #[must_use]
    pub fn chance_by_lamp(&self, angle: f64) -> f64 {
        let [low, high] = self.lamp_angles();
        if low < high && (low..=high).contains(&angle) {
            1.0 / (high - low)
        } else {
            0.0
        }
    }

    /// The light that comes from an angle.
    fn light_from(&self, angle: f64) -> f64 {
        if self.chance_by_lamp(angle) > 0.0 {
            1.0 / (2.0 * PI * self.radius)
        } else {
            0.0
        }
    }

    /// The weight of a ray at an angle, by the way that has picked it.
    fn weight(&self, search: Search, to_lamp: bool, angle: f64) -> f64 {
        let (surface, lamp) = (self.chance_by_surface(angle), self.chance_by_lamp(angle));
        match search {
            Search::Surface => f64::from(!to_lamp),
            Search::Lamp => f64::from(to_lamp),
            Search::Both(heuristic) if to_lamp => heuristic.weight(lamp, surface),
            Search::Both(heuristic) => heuristic.weight(surface, lamp),
        }
    }

    /// `pairs` pairs of random rays. With both ways, one of each pair goes to the lamp.
    #[must_use]
    pub fn rays(&self, search: Search, pairs: u32, random: &mut Pcg32) -> Vec<FlatRay> {
        let [low, high] = self.lamp_angles();
        let mut one = |to_lamp: bool| {
            let u = random.unit();
            let angle = if to_lamp {
                low + (high - low) * u
            } else {
                let slope = sample_slope(width_of(self.roughness), u);
                2.0 * slope.atan() - self.view
            };
            let (own, shares) = match (to_lamp, search) {
                (true, Search::Both(_)) => (self.chance_by_lamp(angle), 2.0),
                (false, Search::Both(_)) => (self.chance_by_surface(angle), 2.0),
                (true, _) => (self.chance_by_lamp(angle), 1.0),
                (false, _) => (self.chance_by_surface(angle), 1.0),
            };
            let weight = self.weight(search, to_lamp, angle);
            let arriving = self.chance_by_surface(angle) * self.light_from(angle);
            let light = if arriving > 0.0 {
                shares * weight * arriving / own
            } else {
                0.0
            };
            FlatRay {
                angle,
                to_lamp,
                weight,
                light,
            }
        };
        (0..pairs)
            .flat_map(|_| match search {
                Search::Surface => [one(false), one(false)],
                Search::Lamp => [one(true), one(true)],
                Search::Both(_) => [one(false), one(true)],
            })
            .collect()
    }

    /// The exact light, and the spread of the average of one pair of rays around it (its standard
    /// deviation).
    #[must_use]
    pub fn light_and_noise(&self, search: Search) -> [f64; 2] {
        let [low, high] = self.lamp_angles();
        if low >= high {
            return [0.0; 2];
        }
        let step = (high - low) / f64::from(PIECES);
        // For each of the two ways: the sum of its light and the sum of the squares.
        let mut sums = [[0.0; 2]; 2];
        for piece in 0..PIECES {
            let angle = low + (f64::from(piece) + 0.5) * step;
            let arriving = self.chance_by_surface(angle) * self.light_from(angle);
            let chances = [self.chance_by_surface(angle), self.chance_by_lamp(angle)];
            for (way, chance) in chances.into_iter().enumerate() {
                let light = self.weight(search, way == 1, angle) * arriving;
                sums[way][0] += light * step;
                sums[way][1] += light * light / chance * step;
            }
        }
        let all = sums[0][0] + sums[1][0];
        // With one way alone, both rays of the pair use it, and the average has half the variance.
        let rays = if matches!(search, Search::Both(_)) {
            1.0
        } else {
            2.0
        };
        let variance: f64 = (sums.iter())
            .map(|[light, square]| (square - light * light) / rays)
            .sum();
        [all, variance.max(0.0).sqrt()]
    }
}
