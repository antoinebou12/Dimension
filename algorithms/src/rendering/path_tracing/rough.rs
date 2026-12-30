//! Light on a rough surface: a random walk from one tiny mirror to the next.
//!
//! [`microfacet`](crate::rendering::microfacet) describes a rough surface by tiny mirrors, and
//! gives up on light that hits a second one. That is fast, but rough metal gets too dark. Here, the
//! light goes on until it leaves the surface, so nothing is lost. The same walk works for glass,
//! where each mirror also lets a part of the light through.
//!
//! All directions are in the frame of the surface: z is the normal on the side of the light.
//!
//! Heitz and others, *Multiple-Scattering Microfacet BSDFs with the Smith Model*, 2016.

use super::{fresnel, refract};
use crate::rendering::microfacet::sample_mirror;
use crate::rendering::vector::{Vec3, vec3};
use crate::statistic::Pcg32;

/// The same direction, seen from the other side of the surface.
pub(super) fn turned(ray: Vec3) -> Vec3 {
    vec3(ray.x, ray.y, -ray.z)
}

/// The height at which a ray meets the next mirror. At 1 or more, it leaves the surface.
///
/// A height is the part of the surface that lies below it, so it goes from 0 to 1. Smith's model
/// says how likely a ray gets from one height to another without a hit, and `random` picks one.
fn next_height(height: f64, ray: Vec3, width: f64, random: f64) -> f64 {
    let tan_square = (ray.x * ray.x + ray.y * ray.y) / (ray.z * ray.z);
    let root = (1.0 + width * width * tan_square).sqrt();
    // Smith's Λ, which is negative for a ray that goes down.
    let hidden = 0.5 * (root.copysign(ray.z) - 1.0);
    (height / random.powf(1.0 / hidden)).max(f64::MIN_POSITIVE)
}

/// Follows `ray` over a surface of metal until it leaves.
///
/// `reflect` tells how much light a mirror sends on, from the cosine between the ray and the
/// mirror. The result is the last direction, which always goes up, and the light that is left.
pub(super) fn over_metal(
    mut ray: Vec3,
    width: f64,
    random: &mut Pcg32,
    reflect: impl Fn(f64) -> Vec3,
) -> (Vec3, Vec3) {
    let (mut height, mut light) = (1.0, Vec3::ONE);
    loop {
        height = next_height(height, ray, width, random.unit());
        if ray.z > 0.0 && height >= 1.0 {
            return (ray, light);
        }
        let mirror = sample_mirror(-ray, width, [random.unit(), random.unit()]);
        light *= reflect(-ray.dot(mirror));
        ray = ray.reflect(mirror).unit();
    }
}

/// Follows `ray` over the surface of something clear, until it leaves on one of the two sides.
///
/// `ratio` is the index of refraction on the side of the ray, divided by the other one. At each
/// mirror, chance decides between reflection and refraction, as often as they carry light. So no
/// light is lost, and all of it goes one way. The result goes up if the light was reflected, and
/// down if it went through. A `width` of 0 is a smooth surface.
pub(super) fn over_glass(mut ray: Vec3, mut ratio: f64, width: f64, random: &mut Pcg32) -> Vec3 {
    if width == 0.0 {
        let normal = vec3(0.0, 0.0, 1.0);
        return if random.unit() < fresnel(-ray.z, ratio) {
            ray.reflect(normal)
        } else {
            refract(ray, normal, ratio)
        };
    }
    let (mut height, mut other_side) = (1.0, false);
    loop {
        height = next_height(height, ray, width, random.unit());
        if ray.z > 0.0 && height >= 1.0 {
            return if other_side { turned(ray) } else { ray };
        }
        let mirror = sample_mirror(-ray, width, [random.unit(), random.unit()]);
        if random.unit() < fresnel(-ray.dot(mirror), ratio) {
            ray = ray.reflect(mirror).unit();
        } else {
            // Behind the mirror, the surface is upside down, and what was low is high.
            ray = turned(refract(ray, mirror, ratio)).unit();
            height = 1.0 - height;
            ratio = 1.0 / ratio;
            other_side = !other_side;
        }
    }
}
