//! A path tracer: pictures from the laws of light and a lot of random numbers.
//!
//! Every surface sends light to every other surface. No formula gives the result, but the average
//! over random paths does. So each path starts at the eye, bounces through the scene at random, and
//! adds up the light that it finds. The average is right from the first sample on, and only the
//! noise gets smaller: four times as many paths halve it.
//!
//! Kajiya, *The Rendering Equation*, 1986.

use super::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::{PI, TAU};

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

/// What a surface does with light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Material {
    /// Sends light into all directions, like paper. The color says how much of it comes back.
    Diffuse(Vec3),
    /// Sends light into one direction, like polished metal.
    Mirror(Vec3),
    /// Lets light through and bends it, by this index of refraction. Window glass has 1.5.
    Glass(f64),
    /// Microfacet rough conductor using GGX normal distribution and Schlick Fresnel tint.
    RoughMetal {
        /// Conductor base reflectance color.
        color: Vec3,
        /// Perceptual roughness in `[0, 1]`.
        roughness: f64,
    },
    /// Frosted or tinted transmissive dielectric with Fresnel reflection, TIR, and Beer-Lambert absorption.
    Dielectric {
        /// Index of refraction (glass ~1.5, diamond ~2.4, water ~1.33).
        ior: f64,
        /// Perceptual microfacet roughness in `[0, 1]`.
        roughness: f64,
        /// RGB volumetric absorption coefficient per unit distance (`0` = clear).
        absorption: Vec3,
    },
    /// Translucent subsurface scattering material (wax, jade, marble) using random-walk transport.
    Subsurface {
        /// Surface tint for diffuse/coat highlights.
        albedo: Vec3,
        /// Single-scatter survival albedo inside the medium.
        scatter: Vec3,
        /// Mean free path between internal scattering events (world units).
        mean_free_path: f64,
        /// Glossy dielectric coat roughness in `[0, 1]`.
        roughness: f64,
    },
}

/// A ball or a flat piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// All points at one distance from the center.
    Sphere {
        /// The center.
        center: Vec3,
        /// The distance from the center.
        radius: f64,
    },
    /// A parallelogram. Make it with [`Shape::quad`].
    Quad(Quad),
}

/// A parallelogram, prepared for fast tests against rays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    corner: Vec3,
    sides: [Vec3; 2],
    normal: Vec3,
    area: f64,
    /// The dot products with these two vectors give the place along each side, from 0 to 1.
    measures: [Vec3; 2],
}

impl Shape {
    /// The parallelogram with the corners `corner`, `corner + u`, `corner + u + v` and
    /// `corner + v`. Its front is the side from which these four run counterclockwise.
    #[must_use]
    pub fn quad(corner: Vec3, u: Vec3, v: Vec3) -> Self {
        let cross = u.cross(v);
        let square = cross.dot(cross);
        Self::Quad(Quad {
            corner,
            sides: [u, v],
            normal: cross.unit(),
            area: square.sqrt(),
            measures: [
                v.cross(cross) * (1.0 / square),
                cross.cross(u) * (1.0 / square),
            ],
        })
    }

    /// The four corners of a parallelogram, or nothing for a sphere.
    #[must_use]
    pub fn corners(&self) -> Option<[Vec3; 4]> {
        let Self::Quad(q) = self else { return None };
        let [u, v] = q.sides;
        Some([q.corner, q.corner + u, q.corner + u + v, q.corner + v])
    }

    /// How far the ray flies until it hits the shape, if that is less than `limit`.
    #[inline]
    #[must_use]
    pub fn hit(&self, ray: &Ray, limit: f64) -> Option<f64> {
        let inside = |t: f64| t > NEAR && t < limit;
        match self {
            Self::Sphere { center, radius } => {
                let to_center = *center - ray.origin;
                let middle = to_center.dot(ray.direction);
                let square = middle * middle - to_center.dot(to_center) + radius * radius;
                if square < 0.0 {
                    return None;
                }
                let half = square.sqrt();
                Some(middle - half)
                    .filter(|&t| inside(t))
                    .or(Some(middle + half).filter(|&t| inside(t)))
            }
            Self::Quad(q) => {
                let t = (q.corner - ray.origin).dot(q.normal) / ray.direction.dot(q.normal);
                if !inside(t) {
                    return None;
                }
                let place = ray.origin + ray.direction * t - q.corner;
                let on_it = |m: Vec3| (0.0..=1.0).contains(&place.dot(m));
                (on_it(q.measures[0]) && on_it(q.measures[1])).then_some(t)
            }
        }
    }

    /// The direction away from the front or the outside at a point of the shape.
    #[inline]
    #[must_use]
    pub fn normal(&self, point: Vec3) -> Vec3 {
        match self {
            Self::Sphere { center, radius } => (point - *center) * (1.0 / radius),
            Self::Quad(q) => q.normal,
        }
    }

    /// The area of the surface.
    #[must_use]
    pub fn area(&self) -> f64 {
        match self {
            Self::Sphere { radius, .. } => 4.0 * PI * radius * radius,
            Self::Quad(q) => q.area,
        }
    }

    /// A random point, where every piece of the surface is equally likely.
    fn random_point(&self, random: &mut Pcg32) -> Vec3 {
        let (a, b) = (random.unit(), random.unit());
        match self {
            Self::Sphere { center, radius } => {
                let height = 1.0 - 2.0 * a;
                let around = (1.0 - height * height).max(0.0).sqrt();
                let (sin, cos) = (TAU * b).sin_cos();
                *center + vec3(around * cos, around * sin, height) * *radius
            }
            Self::Quad(q) => q.corner + q.sides[0] * a + q.sides[1] * b,
        }
    }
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
}

/// All objects, and the light of the empty space around them.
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
    pub bounces: u32,
    /// At each rough surface, also send a ray straight to a random point of a lamp.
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
        if leaving <= 0.0
            || self
                .objects
                .iter()
                .any(|o| o.shape.hit(&ray, limit).is_some())
        {
            return Some((point, Vec3::ZERO));
        }
        let share = leaving * arriving * lamp.shape.area() / (PI * distance * distance);
        Some((point, lamp.emission * (share * self.lamps.len() as f64)))
    }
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
    for bounce in 0.. {
        let Some((distance, object)) = scene.hit(&ray) else {
            let light = weight * scene.background;
            visit(Step::Miss { ray, light });
            return total + light;
        };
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
        if bounce == settings.bounces {
            break;
        }

        let outward = object.shape.normal(point);
        let entering = ray.direction.dot(outward) < 0.0;
        let normal = if entering { outward } else { -outward };
        lamps_count = true;
        let direction = match object.material {
            Material::Diffuse(color) => {
                weight *= color;
                // A black surface, such as a lamp, reflects nothing, so the path ends here.
                if weight == Vec3::ZERO {
                    break;
                }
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
            }
            Material::Mirror(color) => {
                weight *= color;
                ray.direction.reflect(normal)
            }
            Material::Glass(index) => {
                let ratio = if entering { 1.0 / index } else { index };
                let cos = -ray.direction.dot(normal);
                // Follow only one of the two rays, each as often as it carries light.
                if random.unit() < fresnel(cos, ratio) {
                    ray.direction.reflect(normal)
                } else {
                    refract(ray.direction, normal, ratio)
                }
            }
            Material::RoughMetal { color, roughness } => {
                let alpha = (roughness * roughness).clamp(0.002, 1.0);
                let m = sample_ggx_normal(normal, alpha, random);
                let mut dir = ray.direction.reflect(m);
                if dir.dot(normal) <= 0.0 {
                    dir = ray.direction.reflect(normal);
                }
                let cos = (-ray.direction.dot(m)).clamp(0.0, 1.0);
                let schlick = (1.0 - cos).powi(5);
                let f = color + (Vec3::ONE - color) * schlick;
                weight *= f;
                dir.unit()
            }
            Material::Dielectric {
                ior,
                roughness,
                absorption,
            } => {
                if !entering {
                    weight *= vec3(
                        (-absorption.x * distance).exp(),
                        (-absorption.y * distance).exp(),
                        (-absorption.z * distance).exp(),
                    );
                }
                let n_use = if roughness < 0.005 {
                    normal
                } else {
                    sample_ggx_normal(normal, (roughness * roughness).clamp(0.002, 1.0), random)
                };
                let ratio = if entering {
                    1.0 / ior.max(1.01)
                } else {
                    ior.max(1.01)
                };
                let cos = (-ray.direction.dot(n_use)).clamp(0.0, 1.0);
                if random.unit() < fresnel(cos, ratio) {
                    let r = ray.direction.reflect(n_use);
                    if r.dot(normal) * ray.direction.dot(normal) < 0.0 {
                        r.unit()
                    } else {
                        ray.direction.reflect(normal)
                    }
                } else {
                    refract(ray.direction, n_use, ratio).unit()
                }
            }
            Material::Subsurface {
                albedo,
                scatter,
                mean_free_path,
                roughness,
            } => {
                let coat_ior = 1.38;
                let ratio = if entering { 1.0 / coat_ior } else { coat_ior };
                let n_use = if roughness < 0.005 {
                    normal
                } else {
                    sample_ggx_normal(normal, (roughness * roughness).clamp(0.002, 1.0), random)
                };
                let cos = (-ray.direction.dot(n_use)).clamp(0.0, 1.0);
                if random.unit() < fresnel(cos, ratio) {
                    let r = ray.direction.reflect(n_use);
                    if r.dot(normal) > 0.0 {
                        r.unit()
                    } else {
                        ray.direction.reflect(normal)
                    }
                } else {
                    // Enter the volume and perform an internal random walk before exiting.
                    let mfp = mean_free_path.clamp(0.015, 2.5);
                    let mut p_in = point - normal * (NEAR * 4.0);
                    let mut d_in = refract(ray.direction, normal, ratio).unit();
                    let mut walked = false;
                    let mut exited = false;
                    let mut exit_point = point;
                    let mut exit_dir = d_in;
                    weight *= albedo;
                    for _ in 0..16 {
                        let inner_ray = Ray {
                            origin: p_in,
                            direction: d_in,
                        };
                        let Some(dist_exit) = object.shape.hit(&inner_ray, 100.0) else {
                            break;
                        };
                        let step_dist = -mfp * (1.0 - random.unit()).max(1e-6).ln();
                        if step_dist >= dist_exit {
                            exit_point = p_in + d_in * dist_exit;
                            let out_n = -object.shape.normal(exit_point);
                            let out_cos = (-d_in.dot(out_n)).clamp(0.0, 1.0);
                            if random.unit() < fresnel(out_cos, coat_ior) {
                                // Internal reflection keeps walking.
                                d_in = d_in.reflect(out_n).unit();
                                p_in = exit_point + out_n * (NEAR * 4.0);
                            } else {
                                exit_dir = refract(d_in, out_n, coat_ior).unit();
                                exit_point += -out_n * (NEAR * 4.0);
                                exited = true;
                                break;
                            }
                        } else {
                            walked = true;
                            p_in += d_in * step_dist;
                            weight *= scatter;
                            d_in = uniform_sphere_direction(random);
                            if weight.largest() < 0.01 {
                                break;
                            }
                        }
                    }
                    if exited {
                        ray = Ray {
                            origin: exit_point,
                            direction: exit_dir,
                        };
                        // Skip the generic ray assignment below by advancing Russian roulette here.
                        let survival = weight.largest().min(1.0);
                        if random.unit() >= survival {
                            break;
                        }
                        weight *= 1.0 / survival;
                        continue;
                    }
                    let _ = walked;
                    cosine_direction(normal, random)
                }
            }
        };
        ray = Ray {
            origin: point,
            direction,
        };

        // Russian roulette: end paths that carry little light, and let the survivors carry the
        // light of the others. The average stays the same.
        let survival = weight.largest().min(1.0);
        if random.unit() >= survival {
            break;
        }
        weight *= 1.0 / survival;
    }
    total
}

/// A random direction above a surface, where the chance follows the cosine to the normal.
///
/// That is exactly how a diffuse surface weights light, so the cosine cancels out.
#[inline]
fn cosine_direction(normal: Vec3, random: &mut Pcg32) -> Vec3 {
    let square = random.unit();
    let (sin, cos) = (TAU * random.unit()).sin_cos();
    let radius = square.sqrt();
    let (a, b) = normal.frame();
    a * (radius * cos) + b * (radius * sin) + normal * (1.0 - square).sqrt()
}

/// Samples a uniform random unit direction over the full sphere (for isotropic SSS random walks).
#[inline]
fn uniform_sphere_direction(random: &mut Pcg32) -> Vec3 {
    let z = 1.0 - 2.0 * random.unit();
    let r = (1.0 - z * z).max(0.0).sqrt();
    let (sin, cos) = (TAU * random.unit()).sin_cos();
    vec3(r * cos, r * sin, z)
}

/// Samples a GGX microfacet half-vector around `normal` for roughness parameter `alpha`.
#[inline]
fn sample_ggx_normal(normal: Vec3, alpha: f64, random: &mut Pcg32) -> Vec3 {
    let u1 = random.unit().clamp(1e-6, 0.999_999);
    let u2 = random.unit();
    let a2 = alpha * alpha;
    let cos_theta = ((1.0 - u1) / (1.0 + (a2 - 1.0) * u1)).max(0.0).sqrt();
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    let (sin_phi, cos_phi) = (TAU * u2).sin_cos();
    let (a, b) = normal.frame();
    (a * (sin_theta * cos_phi) + b * (sin_theta * sin_phi) + normal * cos_theta).unit()
}

/// The part of the light that a smooth, clear surface reflects (Fresnel's equations).
///
/// `cos` belongs to the angle between ray and normal, and `ratio` is the index of refraction on the
/// side of the ray divided by the index on the other side. The result is the average of both
/// polarizations. It is 1 if the ray cannot leave a dense material at all.
#[inline]
#[must_use]
pub fn fresnel(cos: f64, ratio: f64) -> f64 {
    let sin_square = ratio * ratio * (1.0 - cos * cos);
    if sin_square >= 1.0 {
        return 1.0;
    }
    let cos_behind = (1.0 - sin_square).sqrt();
    let across = (ratio * cos - cos_behind) / (ratio * cos + cos_behind);
    let along = (cos - ratio * cos_behind) / (cos + ratio * cos_behind);
    0.5 * (across * across + along * along)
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
}

/// The light that a pixel has collected so far.
#[derive(Debug, Clone)]
struct Pixel {
    random: Pcg32,
    sum: Vec3,
    /// Sum of the squares of the brightness, which tells how much the samples differ.
    squares: f64,
    count: u32,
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
            sum: Vec3::ZERO,
            squares: 0.0,
            count: 0,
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
        pixel.sum += light;
        pixel.squares += light.brightness().powi(2);
        pixel.count += 1;
        light
    }

    /// The average light of a pixel, or black before the first sample.
    #[must_use]
    pub fn color(&self, index: usize) -> Vec3 {
        let pixel = &self.pixels[index];
        pixel.sum * (1.0 / f64::from(pixel.count.max(1)))
    }

    /// How far a pixel probably is from its final brightness.
    ///
    /// The final value is unknown. But samples that differ a lot have an uncertain average, and this
    /// standard error is their spread divided by the square root of their number. It needs at least
    /// two samples.
    #[must_use]
    pub fn error(&self, index: usize) -> f64 {
        let pixel = &self.pixels[index];
        if pixel.count < 2 {
            return f64::INFINITY;
        }
        let n = f64::from(pixel.count);
        let mean = pixel.sum.brightness() / n;
        ((pixel.squares / n - mean * mean).max(0.0) / (n - 1.0)).sqrt()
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

/// A room with one lamp, two colored walls, a block, a mirror ball and a glass ball, and a camera in
/// front of it.
///
/// Rooms like this are the usual test for programs that compute light, since one was built and
/// measured at Cornell University in 1984. Here, you can see soft shadows, walls that color their
/// neighbors, and the bright spot under the glass.
#[must_use]
pub fn cornell_box() -> (Scene, Camera) {
    let paint = |shape, r, g, b| Object::new(shape, Material::Diffuse(vec3(r, g, b)));
    let (right, up, deep) = (
        vec3(2.0, 0.0, 0.0),
        vec3(0.0, 2.0, 0.0),
        vec3(0.0, 0.0, 2.0),
    );
    let low = vec3(-1.0, 0.0, -1.0);
    let mut objects = vec![
        paint(Shape::quad(low, deep, right), 0.74, 0.73, 0.7),
        paint(Shape::quad(low + up, right, deep), 0.74, 0.73, 0.7),
        paint(Shape::quad(low, right, up), 0.74, 0.73, 0.7),
        paint(Shape::quad(low, up, deep), 0.72, 0.24, 0.09),
        paint(Shape::quad(low + right, deep, up), 0.1, 0.32, 0.68),
        Object::lamp(
            Shape::quad(
                vec3(-0.3, 1.999, -0.3),
                vec3(0.6, 0.0, 0.0),
                vec3(0.0, 0.0, 0.6),
            ),
            vec3(17.0, 15.0, 12.0),
        ),
        Object::new(
            Shape::Sphere {
                center: vec3(0.42, 0.421, -0.35),
                radius: 0.42,
            },
            Material::Mirror(vec3(0.95, 0.95, 0.95)),
        ),
        // The balls float a little. If the floor were inside of the glass, light could not get out.
        Object::new(
            Shape::Sphere {
                center: vec3(-0.05, 0.271, 0.5),
                radius: 0.27,
            },
            Material::Glass(1.5),
        ),
    ];
    // The block has no bottom, because nobody can see it.
    let (a, b) = (vec3(0.55, 0.0, 0.17), vec3(0.17, 0.0, -0.55));
    let (base, tall) = (vec3(-0.83, 0.0, -0.17), vec3(0.0, 1.15, 0.0));
    for (corner, u, v) in [
        (base, a, tall),
        (base + a, b, tall),
        (base + a + b, -a, tall),
        (base + b, -b, tall),
        (base + tall, a, b),
    ] {
        objects.push(paint(Shape::quad(corner, u, v), 0.74, 0.73, 0.7));
    }
    let camera = Camera::new(vec3(0.0, 1.0, 4.4), vec3(0.0, 1.0, 0.0), 0.575);
    (Scene::new(objects, Vec3::ZERO), camera)
}

fn studio_room() -> Vec<Object> {
    let mut objects = Vec::new();
    // Checkerboard floor so refraction and reflections read unmistakably.
    let tiles = 6;
    let size = 0.8;
    let start_x = -0.5 * f64::from(tiles) * size;
    let start_z = -2.4;
    for rz in 0..tiles {
        for rx in 0..tiles {
            let light = (rx + rz) % 2 == 0;
            let color = if light {
                vec3(0.84, 0.84, 0.86)
            } else {
                vec3(0.22, 0.26, 0.34)
            };
            objects.push(Object::new(
                Shape::quad(
                    vec3(
                        start_x + f64::from(rx) * size,
                        0.0,
                        start_z + f64::from(rz) * size,
                    ),
                    vec3(0.0, 0.0, size),
                    vec3(size, 0.0, 0.0),
                ),
                Material::Diffuse(color),
            ));
        }
    }
    // Warm back wall strip + overhead softbox so translucency, glass and metals shine cleanly.
    objects.push(Object::lamp(
        Shape::quad(
            vec3(-1.3, 2.25, -0.5),
            vec3(2.6, 0.0, 0.0),
            vec3(0.0, 0.0, 1.5),
        ),
        vec3(4.2, 4.1, 3.9),
    ));
    objects.push(Object::lamp(
        Shape::quad(
            vec3(-1.6, 0.25, -1.75),
            vec3(3.2, 0.0, 0.0),
            vec3(0.0, 1.35, 0.0),
        ),
        vec3(3.4, 2.7, 2.0),
    ));
    // Cool left and warm right fill walls.
    objects.push(Object::new(
        Shape::quad(
            vec3(-2.4, 0.0, -2.4),
            vec3(0.0, 2.5, 0.0),
            vec3(0.0, 0.0, 4.8),
        ),
        Material::Diffuse(vec3(0.24, 0.42, 0.72)),
    ));
    objects.push(Object::new(
        Shape::quad(
            vec3(2.4, 0.0, -2.4),
            vec3(0.0, 0.0, 4.8),
            vec3(0.0, 2.5, 0.0),
        ),
        Material::Diffuse(vec3(0.76, 0.34, 0.20)),
    ));
    objects
}

/// A four-material showcase studio featuring polished mirror, brushed gold, frosted emerald
/// dielectric, and random-walk subsurface scattering wax.
#[must_use]
pub fn materials_showcase_scene() -> (Scene, Camera) {
    let mut objects = studio_room();
    objects.push(Object::new(
        Shape::Sphere {
            center: vec3(-1.02, 0.40, -0.25),
            radius: 0.40,
        },
        Material::Mirror(vec3(0.95, 0.96, 0.98)),
    ));
    objects.push(Object::new(
        Shape::Sphere {
            center: vec3(-0.34, 0.36, 0.42),
            radius: 0.36,
        },
        Material::RoughMetal {
            color: vec3(0.96, 0.73, 0.30),
            roughness: 0.22,
        },
    ));
    objects.push(Object::new(
        Shape::Sphere {
            center: vec3(0.36, 0.38, 0.38),
            radius: 0.38,
        },
        Material::Dielectric {
            ior: 1.52,
            roughness: 0.08,
            absorption: vec3(1.9, 0.22, 1.3),
        },
    ));
    objects.push(Object::new(
        Shape::Sphere {
            center: vec3(1.04, 0.40, -0.18),
            radius: 0.40,
        },
        Material::Subsurface {
            albedo: vec3(0.96, 0.62, 0.44),
            scatter: vec3(0.95, 0.45, 0.28),
            mean_free_path: 0.24,
            roughness: 0.14,
        },
    ));
    let camera = Camera::new(vec3(0.0, 1.32, 3.85), vec3(0.0, 0.42, 0.08), 0.78);
    (Scene::new(objects, vec3(0.18, 0.24, 0.36)), camera)
}

/// Centered hero sphere studio for inspecting individual advanced material parameters.
#[must_use]
pub fn single_material_scene(
    preset: &str,
    roughness: f64,
    ior: f64,
    mean_free_path: f64,
) -> (Scene, Camera) {
    if preset == "showcase" {
        return materials_showcase_scene();
    }
    let r = roughness.clamp(0.0, 1.0);
    let n = ior.clamp(1.05, 2.6);
    let mfp = mean_free_path.clamp(0.02, 1.2);
    let mat = match preset {
        "mirror" => Material::Mirror(vec3(0.96, 0.96, 0.98)),
        "rough-metal" => Material::RoughMetal {
            color: vec3(0.95, 0.71, 0.28),
            roughness: r,
        },
        "glass" => Material::Dielectric {
            ior: n,
            roughness: r.min(0.04),
            absorption: Vec3::ZERO,
        },
        "frosted-dielectric" => Material::Dielectric {
            ior: n,
            roughness: r,
            absorption: vec3(1.8, 0.22, 1.15),
        },
        "subsurface-jade" => Material::Subsurface {
            albedo: vec3(0.45, 0.90, 0.62),
            scatter: vec3(0.28, 0.88, 0.56),
            mean_free_path: mfp,
            roughness: r,
        },
        "marble" => Material::Subsurface {
            albedo: vec3(0.94, 0.92, 0.88),
            scatter: vec3(0.86, 0.78, 0.68),
            mean_free_path: mfp,
            roughness: r.min(0.18),
        },
        _ => Material::Subsurface {
            albedo: vec3(0.97, 0.60, 0.42),
            scatter: vec3(0.96, 0.42, 0.25),
            mean_free_path: mfp,
            roughness: r,
        },
    };
    let mut objects = studio_room();
    objects.push(Object::new(
        Shape::Sphere {
            center: vec3(0.0, 0.54, 0.22),
            radius: 0.54,
        },
        mat,
    ));
    let camera = Camera::new(vec3(0.0, 0.95, 2.25), vec3(0.0, 0.52, 0.15), 0.72);
    (Scene::new(objects, vec3(0.18, 0.24, 0.36)), camera)
}
