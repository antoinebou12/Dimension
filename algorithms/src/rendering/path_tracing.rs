//! A path tracer: pictures from the laws of light and a lot of random numbers.
//!
//! Every surface sends light to every other surface. No formula gives the result, but the average
//! over random paths does. So each path starts at the eye, bounces through the scene at random, and
//! adds up the light that it finds. The average is right from the first sample on, and only the
//! noise gets smaller: four times as many paths halve it.
//!
//! [`Material`] says what happens at a surface, and [`Medium`] what happens inside of milk, marble
//! or skin, where light changes its direction many times before it comes out again.
//!
//! What is left out: light has no polarization between two surfaces, all colors bend by the same
//! angle, and red, green and blue stand for all wavelengths.
//!
//! Kajiya, *The Rendering Equation*, 1986.

use super::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::{PI, TAU};

mod light_scenes;
mod materials;
pub mod mis;
mod rough;
mod scenes;
mod shapes;

pub use light_scenes::{caustics, hidden_lamp, plates};
pub(crate) use materials::Lobe;
pub use materials::{Base, MEASURED, Material, Measured, Medium, film_reflection, pane_reflection};
pub use scenes::{Exhibit, cornell_box, furnace, gallery, sample_scene};
pub(crate) use shapes::Spot;
pub use shapes::{Quad, Shape};

/// Hits that are closer than this belong to the surface where the ray starts.
const NEAR: f64 = 1e-7;

/// A straight line of light. `direction` has length 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where the ray starts.
    pub origin: Vec3,
    /// Where it goes, with length 1.
    pub direction: Vec3,
}

/// One thing in the scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Object {
    /// Its shape.
    pub shape: Shape,
    /// What it does with light from elsewhere.
    pub material: Material,
    /// The light that it sends out by itself, the same into all directions. Black for most things.
    pub emission: Vec3,
}

impl Object {
    /// An object that does not glow.
    #[must_use]
    pub fn new(shape: Shape, material: Material) -> Self {
        Self {
            shape,
            material,
            emission: Vec3::ZERO,
        }
    }

    /// A lamp: it only sends out light and swallows all light from elsewhere.
    #[must_use]
    pub fn lamp(shape: Shape, emission: Vec3) -> Self {
        Self {
            shape,
            material: Material::Diffuse(Vec3::ZERO),
            emission,
        }
    }

    /// What fills the object, or nothing if light cannot get in.
    fn inside(&self) -> Option<Medium> {
        self.material.inside().filter(|_| self.shape.is_solid())
    }
}

/// All objects, and the light of the empty space around them.
///
/// Objects must not touch or be inside of each other, if light can get into them.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    objects: Vec<Object>,
    lamps: Vec<Object>,
    background: Vec3,
}

/// How to look for light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The longest path. With 0, only lamps are visible, and with 1, also what they shine on.
    ///
    /// Most paths end by chance after a few bounces, so a limit like 1000 changes nothing that you
    /// can see. It is there for light that is caught between perfect mirrors or inside of glass.
    /// Only surfaces count, and not the particles inside of things like milk.
    pub bounces: u32,
    /// At each surface that sends light into all directions, also send a ray straight to a random
    /// point of a lamp.
    pub ask_lamps: bool,
}

/// One step of a path, for those who want to watch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// The path flew from one surface to the next one.
    Hit {
        /// The start.
        from: Vec3,
        /// The end.
        to: Vec3,
        /// What the path has hit.
        material: Material,
        /// What the pixel gets from this step.
        light: Vec3,
    },
    /// The path has hit a particle inside of an object and changes its direction.
    Scattered {
        /// The start.
        from: Vec3,
        /// The end.
        to: Vec3,
    },
    /// The path left the scene.
    Miss {
        /// The start and the direction.
        ray: Ray,
        /// What the pixel gets from the background.
        light: Vec3,
    },
    /// A ray went to a random point of a lamp.
    Asked {
        /// The start.
        from: Vec3,
        /// The point of the lamp.
        lamp: Vec3,
        /// What the pixel gets, or black if something is in the way.
        light: Vec3,
    },
}

impl Scene {
    /// Collects the objects. `background` is the light that comes from outside of the scene.
    #[must_use]
    pub fn new(objects: Vec<Object>, background: Vec3) -> Self {
        let glows = |object: &&Object| object.emission.largest() > 0.0;
        Self {
            lamps: objects.iter().filter(glows).copied().collect(),
            objects,
            background,
        }
    }

    /// The objects of the scene.
    #[must_use]
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// The first object that the ray hits, and the distance to it.
    #[inline]
    #[must_use]
    pub fn hit(&self, ray: &Ray) -> Option<(f64, &Object)> {
        let mut nearest = None;
        let mut limit = f64::INFINITY;
        for object in &self.objects {
            if let Some(t) = object.shape.hit(ray, limit) {
                limit = t;
                nearest = Some((t, object));
            }
        }
        nearest
    }

    /// The objects that glow.
    #[must_use]
    pub fn lamps(&self) -> &[Object] {
        &self.lamps
    }

    /// True if nothing is between two points.
    #[inline]
    #[must_use]
    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let distance = way.length();
        let ray = Ray {
            origin: from,
            direction: way * (1.0 / distance),
        };
        let limit = distance * (1.0 - 1e-6);
        !(self.objects.iter()).any(|object| object.shape.hit(&ray, limit).is_some())
    }

    /// Light from a random point of a random lamp that a white surface sends on, and the point.
    ///
    /// This replaces "all directions" by "all points of the lamp". A small piece of the lamp fills
    /// `cos / distance²` of the view, and that is why the distance shows up here.
    fn ask_a_lamp(&self, from: Vec3, normal: Vec3, random: &mut Pcg32) -> Option<(Vec3, Vec3)> {
        if self.lamps.is_empty() {
            return None;
        }
        let lamp = &self.lamps[random.below(self.lamps.len() as u32) as usize];
        let point = lamp.shape.random_point(random);
        let way = point - from;
        let distance = way.length();
        let ray = Ray {
            origin: from,
            direction: way * (1.0 / distance),
        };
        let leaving = normal.dot(ray.direction);
        let arriving = lamp.shape.normal(point).dot(ray.direction).abs();
        let limit = distance * (1.0 - 1e-6);
        let blocked = |object: &Object| object.shape.hit(&ray, limit).is_some();
        if leaving <= 0.0 || self.objects.iter().any(blocked) {
            return Some((point, Vec3::ZERO));
        }
        let share = leaving * arriving * lamp.shape.area() / (PI * distance * distance);
        Some((point, lamp.emission * (share * self.lamps.len() as f64)))
    }
}

/// Russian roulette: ends paths that carry little light, and lets the survivors carry the light of
/// the others. The average stays the same.
pub(crate) fn survives(weight: &mut Vec3, random: &mut Pcg32) -> bool {
    let chance = weight.largest().min(1.0);
    if random.unit() >= chance {
        return false;
    }
    *weight *= 1.0 / chance;
    true
}

/// Follows one random path and returns the light that it brings to the eye.
///
/// `visit` hears about every step. The steps add up to the result.
///
/// # Examples
///
/// ```
/// use algorithms::statistic::Pcg32;
/// use algorithms::rendering::path_tracing::*;
/// use algorithms::rendering::vector::{Vec3, vec3};
///
/// // A white ball in a white fog: it sends on all light, so you cannot see it.
/// let ball = Shape::Sphere { center: vec3(0.0, 0.0, -3.0), radius: 1.0 };
/// let scene = Scene::new(vec![Object::new(ball, Material::Diffuse(Vec3::ONE))], Vec3::ONE);
/// let ray = Ray { origin: Vec3::ZERO, direction: vec3(0.0, 0.0, -1.0) };
/// let settings = Settings { bounces: 1000, ask_lamps: true };
/// let light = trace(&scene, ray, settings, &mut Pcg32::new(1), |_| ());
/// assert_eq!(light, Vec3::ONE);
/// ```
pub fn trace(
    scene: &Scene,
    mut ray: Ray,
    settings: Settings,
    random: &mut Pcg32,
    mut visit: impl FnMut(Step),
) -> Vec3 {
    let mut total = Vec3::ZERO;
    // The part of the light at the end of the path that arrives at the eye.
    let mut weight = Vec3::ONE;
    // A lamp that was already asked must not count again when the path hits it by chance.
    let mut lamps_count = true;
    // The object that the path is in, and what fills it. There, it can only hit this object.
    let mut inside: Option<(&Object, Medium)> = None;
    let mut bounces = 0;
    loop {
        let hit = match inside {
            Some((object, _)) => object.shape.hit(&ray, f64::INFINITY).map(|t| (t, object)),
            None => scene.hit(&ray),
        };
        let Some((distance, object)) = hit else {
            // A point that is closer to the surface than a rounding error is already outside.
            if inside.take().is_some() {
                continue;
            }
            let light = weight * scene.background;
            visit(Step::Miss { ray, light });
            return total + light;
        };
        if let Some((_, medium)) = inside {
            let (way, left) = medium.fly(distance, weight, random);
            weight *= left;
            if let Some(way) = way {
                let to = ray.origin + ray.direction * way;
                let from = ray.origin;
                visit(Step::Scattered { from, to });
                if !survives(&mut weight, random) {
                    break;
                }
                ray = Ray {
                    origin: to,
                    direction: any_direction(random),
                };
                continue;
            }
        }

        let point = ray.origin + ray.direction * distance;
        let light = if lamps_count {
            weight * object.emission
        } else {
            Vec3::ZERO
        };
        total += light;
        visit(Step::Hit {
            from: ray.origin,
            to: point,
            material: object.material,
            light,
        });
        if bounces == settings.bounces {
            break;
        }
        bounces += 1;

        let outward = object.shape.normal(point);
        lamps_count = true;
        let direction = if let Some(color) = object.material.paint_at(point) {
            weight *= color;
            // A black surface, such as a lamp, reflects nothing, so the path ends here.
            if weight == Vec3::ZERO {
                break;
            }
            let normal = if ray.direction.dot(outward) < 0.0 {
                outward
            } else {
                -outward
            };
            if settings.ask_lamps
                && let Some((lamp, light)) = scene.ask_a_lamp(point, normal, random)
            {
                let light = weight * light;
                total += light;
                visit(Step::Asked {
                    from: point,
                    lamp,
                    light,
                });
                lamps_count = false;
            }
            cosine_direction(normal, random)
        } else {
            let (direction, left) = object.material.bounce(ray.direction, outward, random);
            weight *= left;
            direction
        };
        ray = Ray {
            origin: point,
            direction,
        };
        inside = object
            .inside()
            .filter(|_| direction.dot(outward) < 0.0)
            .map(|medium| (object, medium));
        if !survives(&mut weight, random) {
            break;
        }
    }
    total
}

/// A random direction above a surface, where the chance follows the cosine to the normal.
///
/// That is exactly how a diffuse surface weights light, so the cosine cancels out.
#[inline]
pub(crate) fn cosine_direction(normal: Vec3, random: &mut Pcg32) -> Vec3 {
    let square = random.unit();
    let (sin, cos) = (TAU * random.unit()).sin_cos();
    let radius = square.sqrt();
    let (a, b) = normal.frame();
    a * (radius * cos) + b * (radius * sin) + normal * (1.0 - square).sqrt()
}

/// A random direction, all equally likely.
#[inline]
fn any_direction(random: &mut Pcg32) -> Vec3 {
    let z = 1.0 - 2.0 * random.unit();
    let radius = (1.0 - z * z).max(0.0).sqrt();
    let (sin, cos) = (TAU * random.unit()).sin_cos();
    vec3(radius * cos, radius * sin, z)
}

/// The part of the light that a smooth, clear surface reflects (Fresnel's equations).
///
/// `cos` belongs to the angle between ray and normal, and `ratio` is the index of refraction on the
/// side of the ray divided by the index on the other side. The result is the average of both
/// polarizations. It is 1 if the ray cannot leave a dense material at all.
#[inline]
#[must_use]
pub fn fresnel(cos: f64, ratio: f64) -> f64 {
    let [across, along] = polarized(cos, ratio);
    0.5 * (across + along)
}

/// The same as [`fresnel`] for each of the two polarizations.
#[inline]
fn polarized(cos: f64, ratio: f64) -> [f64; 2] {
    let sin_square = ratio * ratio * (1.0 - cos * cos);
    if sin_square >= 1.0 {
        return [1.0; 2];
    }
    let cos_behind = (1.0 - sin_square).sqrt();
    let across = (ratio * cos - cos_behind) / (ratio * cos + cos_behind);
    let along = (cos - ratio * cos_behind) / (cos + ratio * cos_behind);
    [across * across, along * along]
}

/// The direction behind the surface, by Snell's law. The ray must be able to leave.
#[inline]
#[must_use]
pub fn refract(direction: Vec3, normal: Vec3, ratio: f64) -> Vec3 {
    let cos = -direction.dot(normal);
    let sin_square = ratio * ratio * (1.0 - cos * cos);
    direction * ratio + normal * (ratio * cos - (1.0 - sin_square).max(0.0).sqrt())
}

/// An eye at a point that looks at another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
}

impl Camera {
    /// `angle` is how much of the scene fits between the lower and the upper edge, in radians.
    /// The view must not go straight up or down.
    #[must_use]
    pub fn new(eye: Vec3, target: Vec3, angle: f64) -> Self {
        let forward = (target - eye).unit();
        let right = forward.cross(vec3(0.0, 1.0, 0.0)).unit();
        let half = (0.5 * angle).tan();
        Self {
            eye,
            forward,
            right: right * half,
            up: right.cross(forward) * half,
        }
    }

    /// The ray through a place of the picture. `y` goes from −1 at the lower edge to 1 at the upper
    /// edge, and `x` to the right with the same scale.
    #[inline]
    #[must_use]
    pub fn ray(&self, x: f64, y: f64) -> Ray {
        Ray {
            origin: self.eye,
            direction: (self.forward + self.right * x + self.up * y).unit(),
        }
    }

    /// Where a point in front of the eye is in the picture. This is the opposite of [`Camera::ray`].
    #[must_use]
    pub fn place_of(&self, point: Vec3) -> [f64; 2] {
        let way = point - self.eye;
        let depth = way.dot(self.forward);
        [self.right, self.up].map(|side| way.dot(side) / (side.dot(side) * depth))
    }
}

/// The light that a pixel has collected so far.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Collected {
    /// The sum of the light of all paths.
    pub light: Vec3,
    /// The sum of the squares of the brightness, which tells how much the paths differ.
    pub squares: f64,
    /// The number of paths.
    pub paths: u32,
}

#[derive(Debug, Clone)]
struct Pixel {
    random: Pcg32,
    collected: Collected,
}

/// A picture that gets better with every sample.
///
/// Each pixel has its own stream of random numbers. So the result does not depend on the order of
/// the pixels, and several threads could share the work.
#[derive(Debug, Clone)]
pub struct Film {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
}

impl Film {
    /// An empty picture. Pixels count row by row from the top.
    #[must_use]
    pub fn new(width: usize, height: usize, seed: u64) -> Self {
        let pixel = |index| Pixel {
            random: Pcg32::with_stream(seed, index as u64),
            collected: Collected::default(),
        };
        Self {
            width,
            height,
            pixels: (0..width * height).map(pixel).collect(),
        }
    }

    /// Sends one more path through a random point of a pixel.
    ///
    /// # Panics
    ///
    /// If the picture has no such pixel.
    pub fn sample(
        &mut self,
        index: usize,
        scene: &Scene,
        camera: &Camera,
        settings: Settings,
        visit: impl FnMut(Step),
    ) -> Vec3 {
        let pixel = &mut self.pixels[index];
        let (column, row) = (index % self.width, index / self.width);
        let scale = 2.0 / self.height as f64;
        let x = (column as f64 + pixel.random.unit() - 0.5 * self.width as f64) * scale;
        let y = (0.5 * self.height as f64 - row as f64 - pixel.random.unit()) * scale;
        let light = trace(scene, camera.ray(x, y), settings, &mut pixel.random, visit);
        self.add(
            index,
            Collected {
                light,
                squares: light.brightness().powi(2),
                paths: 1,
            },
        );
        light
    }

    /// What a pixel has collected so far.
    ///
    /// # Panics
    ///
    /// If the picture has no such pixel.
    #[must_use]
    pub fn collected(&self, index: usize) -> Collected {
        self.pixels[index].collected
    }

    /// Adds light to a pixel that another film has collected, for example in another thread. The
    /// two films need different seeds, because the same paths twice give no new information.
    ///
    /// # Panics
    ///
    /// If the picture has no such pixel.
    pub fn add(&mut self, index: usize, more: Collected) {
        let sum = &mut self.pixels[index].collected;
        sum.light += more.light;
        sum.squares += more.squares;
        sum.paths += more.paths;
    }

    /// The average light of a pixel, or black before the first sample.
    #[must_use]
    pub fn color(&self, index: usize) -> Vec3 {
        let sum = self.collected(index);
        sum.light * (1.0 / f64::from(sum.paths.max(1)))
    }

    /// How far a pixel probably is from its final brightness.
    ///
    /// The final value is unknown. But samples that differ a lot have an uncertain average, and this
    /// standard error is their spread divided by the square root of their number. It needs at least
    /// two samples.
    #[must_use]
    pub fn error(&self, index: usize) -> f64 {
        let sum = self.collected(index);
        if sum.paths < 2 {
            return f64::INFINITY;
        }
        let n = f64::from(sum.paths);
        let mean = sum.light.brightness() / n;
        ((sum.squares / n - mean * mean).max(0.0) / (n - 1.0)).sqrt()
    }

    /// The noise of several pixels: the root of the average square of [`Film::error`], as a part of
    /// their average brightness.
    #[must_use]
    pub fn noise(&self, pixels: impl IntoIterator<Item = usize>) -> f64 {
        let (mut squares, mut brightness, mut count) = (0.0, 0.0, 0.0);
        for index in pixels {
            squares += self.error(index).powi(2);
            brightness += self.color(index).brightness();
            count += 1.0;
        }
        (squares / count).sqrt() / (brightness / count)
    }
}
