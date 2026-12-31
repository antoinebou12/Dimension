//! What surfaces do with light, and what happens inside of things.

use super::rough::{over_glass, over_metal, turned};
use super::{cosine_direction, polarized};
use crate::rendering::microfacet::{
    distribution, sample_mirror, schlick, visible_from, visible_from_both, width_of,
};
use crate::rendering::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::{PI, TAU};

/// What a surface does with light.
///
/// A roughness goes from 0 for a perfectly smooth surface to 1 for chalk or frosted glass. An index
/// of refraction tells how many times slower light is inside: 1.33 for water, 1.5 for window glass
/// and 2.4 for diamond.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Material {
    /// Sends light into all directions, like paper. The color says how much of it comes back.
    Diffuse(Vec3),
    /// Like `Diffuse`, with squares of two colors on the floor. They count along x and z.
    Checks {
        /// The colors.
        colors: [Vec3; 2],
        /// The side of a square.
        size: f64,
    },
    /// Sends light into one direction, like polished metal.
    Mirror(Vec3),
    /// Lets light through and bends it, by this index of refraction.
    Glass(f64),
    /// Metal with a rough surface: tiny mirrors with many directions.
    RoughMetal {
        /// The part of the light that is reflected when you look straight at it.
        color: Vec3,
        /// From 0 to 1.
        roughness: f64,
    },
    /// Everything that is not metal and lets light in: frosted glass, wine, milk, marble, skin.
    Dielectric {
        /// The index of refraction.
        index: f64,
        /// From 0 to 1.
        roughness: f64,
        /// What light meets inside.
        inside: Medium,
    },
    /// A clear coat on top of something else, like plastic, glazed pottery or a car.
    Coated {
        /// What is below the coat.
        base: Base,
        /// The index of refraction of the coat.
        index: f64,
        /// The roughness of the coat, from 0 to 1.
        roughness: f64,
    },
    /// A thin pane of glass or plastic. Light goes straight through, because it bends back on the
    /// other side.
    ThinGlass(f64),
    /// A film so thin that waves of light add up or cancel out, like the skin of a soap bubble.
    Film {
        /// The index of refraction.
        index: f64,
        /// How thick the film is on the lower and on the upper side of an object, in nanometers.
        /// In between, it follows the direction of the surface.
        thickness: [f64; 2],
    },
}

/// What is below a clear coat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    /// Paint of one color, which sends light into all directions.
    Paint(Vec3),
    /// Rough metal, see [`Material::RoughMetal`].
    Metal {
        /// The part of the light that is reflected when you look straight at it.
        color: Vec3,
        /// From 0 to 1.
        roughness: f64,
    },
}

/// Stuff that light can fly through.
///
/// Both numbers count how often something happens to light on a way of length 1, for red, green and
/// blue. So 1 divided by a number is the average way until it happens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Medium {
    /// How often the light changes its direction. Each new direction is equally likely.
    pub scattering: Vec3,
    /// How often the light is swallowed.
    pub absorption: Vec3,
}

/// A real material: numbers that somebody has measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measured {
    /// What it is.
    pub name: &'static str,
    /// Scattering and absorption for a way of one millimeter.
    pub medium: Medium,
    /// The index of refraction.
    pub index: f64,
    /// The part of the light that comes back out of a thick piece.
    pub returned: Vec3,
}

const fn measured(
    name: &'static str,
    scattering: Vec3,
    absorption: Vec3,
    returned: Vec3,
    index: f64,
) -> Measured {
    Measured {
        name,
        medium: Medium {
            scattering,
            absorption,
        },
        index,
        returned,
    }
}

/// Scattering and absorption of real things, in 1/mm.
///
/// The scattering is the reduced one: real particles send light mostly forward, and many such small
/// turns have the same effect as fewer ones into all directions.
///
/// Jensen, Marschner, Levoy and Hanrahan, *A Practical Model for Subsurface Light Transport*, 2001,
/// figure 5.
pub const MEASURED: [Measured; 8] = [
    measured(
        "Skin",
        vec3(0.74, 0.88, 1.01),
        vec3(0.032, 0.17, 0.48),
        vec3(0.44, 0.22, 0.13),
        1.3,
    ),
    measured(
        "Whole milk",
        vec3(2.55, 3.21, 3.77),
        vec3(0.0011, 0.0024, 0.014),
        vec3(0.91, 0.88, 0.76),
        1.3,
    ),
    measured(
        "Skimmed milk",
        vec3(0.70, 1.22, 1.90),
        vec3(0.0014, 0.0025, 0.0142),
        vec3(0.81, 0.81, 0.69),
        1.3,
    ),
    measured(
        "Marble",
        vec3(2.19, 2.62, 3.00),
        vec3(0.0021, 0.0041, 0.0071),
        vec3(0.83, 0.79, 0.75),
        1.5,
    ),
    measured(
        "Cream",
        vec3(7.38, 5.47, 3.15),
        vec3(0.0002, 0.0028, 0.0163),
        vec3(0.98, 0.90, 0.73),
        1.3,
    ),
    measured(
        "Potato",
        vec3(0.68, 0.70, 0.55),
        vec3(0.0024, 0.0090, 0.12),
        vec3(0.77, 0.62, 0.21),
        1.3,
    ),
    measured(
        "Apple",
        vec3(2.29, 2.39, 1.97),
        vec3(0.0030, 0.0034, 0.046),
        vec3(0.85, 0.84, 0.53),
        1.3,
    ),
    measured(
        "Ketchup",
        vec3(0.18, 0.07, 0.03),
        vec3(0.061, 0.97, 1.45),
        vec3(0.16, 0.01, 0.00),
        1.3,
    ),
];

impl Medium {
    /// Nothing happens to the light, like in clean glass.
    pub const CLEAR: Self = Self::tinted(Vec3::ZERO);

    /// Only swallows light, like colored glass or wine.
    #[must_use]
    pub const fn tinted(absorption: Vec3) -> Self {
        Self {
            scattering: Vec3::ZERO,
            absorption,
        }
    }

    /// The same stuff in another unit of length, which is `length` times as long.
    #[must_use]
    pub fn scaled(self, length: f64) -> Self {
        Self {
            scattering: self.scattering * length,
            absorption: self.absorption * length,
        }
    }

    /// The average way until something happens to the light, for each color.
    #[must_use]
    pub fn mean_free_path(&self) -> Vec3 {
        let events = self.scattering + self.absorption;
        vec3(1.0 / events.x, 1.0 / events.y, 1.0 / events.z)
    }

    /// The part of the light that is left after a straight way, by the law of Beer and Lambert.
    #[must_use]
    pub fn left_after(&self, way: f64) -> Vec3 {
        let left = |events: f64| (-events * way).exp();
        let events = self.scattering + self.absorption;
        vec3(left(events.x), left(events.y), left(events.z))
    }

    /// Flies until the light scatters, but not farther than `limit`.
    ///
    /// The result is the way to that point, or nothing if it gets through, and the factor for the
    /// light. The three colors scatter at different places, but the path can only be at one. So one
    /// color decides, and the factor makes up for the difference to the others. A color with more
    /// `light` decides more often, and then the sum of the three colors does not jump.
    pub(super) fn fly(&self, limit: f64, light: Vec3, random: &mut Pcg32) -> (Option<f64>, Vec3) {
        if self.scattering == Vec3::ZERO {
            return (None, self.left_after(limit));
        }
        let events = self.scattering + self.absorption;
        let chances = light * (1.0 / (light.x + light.y + light.z));
        let pick = random.unit();
        let decides = if pick < chances.x {
            events.x
        } else if pick < chances.x + chances.y {
            events.y
        } else {
            events.z
        };
        let way = -(1.0 - random.unit()).ln() / decides;
        if way < limit {
            let left = self.left_after(way);
            let chance = chances.dot(events * left);
            (Some(way), self.scattering * left * (1.0 / chance))
        } else {
            let left = self.left_after(limit);
            (None, left * (1.0 / chances.dot(left)))
        }
    }
}

/// The part of the light that a thin film reflects, with air on both sides.
///
/// Both sides of the film reflect a wave. The second one has a longer way, and depending on the
/// wavelength, the two add up or cancel out. This is Airy's formula, which also counts the waves
/// that go back and forth several times. `thickness` and `wavelength` have the same unit.
#[must_use]
pub fn film_reflection(cos: f64, index: f64, thickness: f64, wavelength: f64) -> f64 {
    let cos = cos.clamp(1e-6, 1.0);
    let cos_inside = (1.0 - (1.0 - cos * cos) / (index * index)).sqrt();
    let wave = (TAU * index * thickness * cos_inside / wavelength)
        .sin()
        .powi(2);
    let [a, b] = polarized(cos, 1.0 / index).map(|one_side| {
        let both = 4.0 * one_side * wave;
        both / ((1.0 - one_side).powi(2) + both)
    });
    0.5 * (a + b)
}

/// The part of the light that a pane reflects, if it is much thicker than a wave of light.
///
/// The light goes back and forth between both sides, and each time, a part of it gets out.
#[must_use]
pub fn pane_reflection(cos: f64, index: f64) -> f64 {
    let [a, b] = polarized(cos, 1.0 / index).map(|one_side| 2.0 * one_side / (1.0 + one_side));
    0.5 * (a + b)
}

/// The wavelengths that stand for red, green and blue, in nanometers. A real eye takes the average
/// over many of them.
const WAVELENGTHS: [f64; 3] = [610.0, 550.0, 465.0];

/// The smallest part of the light that is worth following under a coat.
const FAINT: f64 = 1e-4;

impl Base {
    /// The direction in which light leaves the base, and the factor for its color.
    fn bounce(&self, ray: Vec3, random: &mut Pcg32) -> (Vec3, Vec3) {
        match *self {
            Self::Paint(color) => (cosine_direction(vec3(0.0, 0.0, 1.0), random), color),
            Self::Metal { color, roughness } => {
                over_metal(ray, width_of(roughness), random, |cos| schlick(color, cos))
            }
        }
    }

    fn whitened(self) -> Self {
        match self {
            Self::Paint(_) => Self::Paint(Vec3::ONE),
            Self::Metal { roughness, .. } => Self::Metal {
                color: Vec3::ONE,
                roughness,
            },
        }
    }
}

/// The width of the mirrors for a roughness, or 0 for a smooth surface.
fn width_or_smooth(roughness: f64) -> f64 {
    if roughness > 0.0 {
        width_of(roughness)
    } else {
        0.0
    }
}

/// Light on a coated surface. It may go back and forth between base and coat many times.
fn through_coat(ray: Vec3, base: Base, index: f64, width: f64, random: &mut Pcg32) -> (Vec3, Vec3) {
    let mut ray = over_glass(ray, 1.0 / index, width, random);
    let mut light = Vec3::ONE;
    while ray.z < 0.0 {
        let (up, color) = base.bounce(ray, random);
        light *= color;
        if light.largest() < FAINT {
            return (up, Vec3::ZERO);
        }
        // From below, the coat is upside down. What it reflects comes down to the base again.
        ray = turned(over_glass(turned(up), index, width, random));
    }
    (ray, light)
}

/// A reflection that is known for each pair of directions, and not only by picking one at random.
///
/// All directions are in the frame of the surface: they start there, and z is the normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Lobe {
    /// A color that goes into all directions.
    Matte(Vec3),
    /// A layer of tiny mirrors.
    Metal {
        /// The part of the light that is reflected when you look straight at it.
        color: Vec3,
        /// The width of their distribution.
        width: f64,
    },
}

impl Lobe {
    /// The part of the light from `light` that goes to `view`, already with the cosine, and the
    /// chance per solid angle that [`Lobe::turn`] picks `light`.
    #[inline]
    pub(crate) fn reflect(&self, view: Vec3, light: Vec3) -> (Vec3, f64) {
        if view.z <= 0.0 || light.z <= 0.0 {
            return (Vec3::ZERO, 0.0);
        }
        match *self {
            Self::Matte(color) => (color * (light.z / PI), light.z / PI),
            Self::Metal { color, width } => {
                let half = (view + light).unit();
                let mirrors = distribution(half, width) / (4.0 * view.z);
                (
                    schlick(color, view.dot(half))
                        * (mirrors * visible_from_both(view, light, width)),
                    mirrors * visible_from(view, width),
                )
            }
        }
    }

    /// A random direction for the light, the factor for its color, and the chance per solid angle.
    /// Nothing if the light would go into the surface.
    #[inline]
    pub(crate) fn turn(&self, view: Vec3, random: &mut Pcg32) -> Option<(Vec3, Vec3, f64)> {
        match *self {
            Self::Matte(color) => {
                let light = cosine_direction(vec3(0.0, 0.0, 1.0), random);
                (light.z > 0.0).then_some((light, color, light.z / PI))
            }
            Self::Metal { width, .. } => {
                let mirror = sample_mirror(view, width, [random.unit(), random.unit()]);
                let light = (-view).reflect(mirror).unit();
                let (part, chance) = self.reflect(view, light);
                (chance > 0.0).then(|| (light, part * (1.0 / chance), chance))
            }
        }
    }
}

impl Material {
    /// The reflection as a [`Lobe`], or nothing for materials that only know random directions.
    ///
    /// Rough metal gives up on light that hits a second mirror here, so it is a little darker than
    /// with [`Material::bounce`].
    #[inline]
    pub(crate) fn lobe_at(&self, point: Vec3) -> Option<Lobe> {
        if let Self::RoughMetal { color, roughness } = *self {
            let width = width_of(roughness);
            return Some(Lobe::Metal { color, width });
        }
        self.paint_at(point).map(Lobe::Matte)
    }

    /// The color of a surface that sends light into all directions, or nothing for others.
    #[inline]
    pub(super) fn paint_at(&self, point: Vec3) -> Option<Vec3> {
        match *self {
            Self::Diffuse(color) => Some(color),
            Self::Checks { colors, size } => {
                let field = (point.x / size).floor() + (point.z / size).floor();
                Some(colors[usize::from(field.rem_euclid(2.0) >= 1.0)])
            }
            _ => None,
        }
    }

    /// What light meets inside of an object from this material, or nothing if it cannot get in.
    #[must_use]
    pub fn inside(&self) -> Option<Medium> {
        match *self {
            Self::Glass(_) => Some(Medium::CLEAR),
            Self::Dielectric { inside, .. } => Some(inside),
            _ => None,
        }
    }

    /// The same material without any loss of light: colors get white and nothing is swallowed.
    ///
    /// In even light, such an object must disappear. This is the white furnace test.
    #[must_use]
    pub fn whitened(self) -> Self {
        match self {
            Self::Diffuse(_) | Self::Checks { .. } => Self::Diffuse(Vec3::ONE),
            Self::Mirror(_) => Self::Mirror(Vec3::ONE),
            Self::RoughMetal { roughness, .. } => Self::RoughMetal {
                color: Vec3::ONE,
                roughness,
            },
            Self::Dielectric {
                index,
                roughness,
                inside,
            } => Self::Dielectric {
                index,
                roughness,
                inside: Medium {
                    absorption: Vec3::ZERO,
                    ..inside
                },
            },
            Self::Coated {
                base,
                index,
                roughness,
            } => Self::Coated {
                base: base.whitened(),
                index,
                roughness,
            },
            Self::Glass(_) | Self::ThinGlass(_) | Self::Film { .. } => self,
        }
    }

    /// Where light goes on after it has met the surface, and the part of each color that is left.
    ///
    /// `direction` is where the light comes from, and `outward` is the normal away from the object.
    /// Chance picks one of the possible ways, as often as light takes it. So the average over many
    /// calls is right.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::path_tracing::Material;
    /// use algorithms::rendering::vector::vec3;
    /// use algorithms::statistic::Pcg32;
    ///
    /// let (up, down) = (vec3(0.0, 1.0, 0.0), vec3(0.0, -1.0, 0.0));
    /// let mut random = Pcg32::new(1);
    /// let reflected = (0..10_000)
    ///     .filter(|_| Material::Glass(1.5).bounce(down, up, &mut random).0.y > 0.0)
    ///     .count();
    /// // Fresnel: ((1.5 − 1) / (1.5 + 1))² = 4% of the light.
    /// assert!((350..450).contains(&reflected));
    /// ```
    #[must_use]
    pub fn bounce(&self, direction: Vec3, outward: Vec3, random: &mut Pcg32) -> (Vec3, Vec3) {
        let entering = direction.dot(outward) < 0.0;
        let normal = if entering { outward } else { -outward };
        let (a, b) = normal.frame();
        let ray = vec3(direction.dot(a), direction.dot(b), direction.dot(normal));
        let ratio = |index: f64| if entering { 1.0 / index } else { index };
        let (ray, light) = match *self {
            Self::Diffuse(color) => (cosine_direction(vec3(0.0, 0.0, 1.0), random), color),
            Self::Checks { colors, .. } => {
                (cosine_direction(vec3(0.0, 0.0, 1.0), random), colors[0])
            }
            Self::Mirror(color) => (turned(ray), color),
            Self::Glass(index) => (over_glass(ray, ratio(index), 0.0, random), Vec3::ONE),
            Self::RoughMetal { color, roughness } => {
                over_metal(ray, width_of(roughness), random, |cos| schlick(color, cos))
            }
            Self::Dielectric {
                index, roughness, ..
            } => {
                let width = width_or_smooth(roughness);
                (over_glass(ray, ratio(index), width, random), Vec3::ONE)
            }
            Self::Coated {
                base,
                index,
                roughness,
            } => through_coat(ray, base, index, width_or_smooth(roughness), random),
            Self::ThinGlass(index) => {
                let reflected = random.unit() < pane_reflection(-ray.z, index);
                (if reflected { turned(ray) } else { ray }, Vec3::ONE)
            }
            Self::Film {
                index,
                thickness: [low, high],
            } => {
                let thickness = low + (high - low) * 0.5 * (1.0 + outward.y);
                let [x, y, z] = WAVELENGTHS.map(|w| film_reflection(-ray.z, index, thickness, w));
                let color = vec3(x, y, z);
                // Chance follows the average color, and the light makes up for the difference.
                let chance = (x + y + z) / 3.0;
                if random.unit() < chance {
                    (turned(ray), color * (1.0 / chance))
                } else {
                    (ray, (Vec3::ONE - color) * (1.0 / (1.0 - chance)))
                }
            }
        };
        (a * ray.x + b * ray.y + normal * ray.z, light)
    }
}
