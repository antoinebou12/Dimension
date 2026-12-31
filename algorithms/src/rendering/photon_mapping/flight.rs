//! Photons for the scenes of the path tracer: from the lamps to the map, and from the map to the eye.
//!
//! Light that comes straight from a lamp is not stored, because asking the lamp gives sharper
//! shadows for less work. Scattering inside of things and light from an empty background are left
//! out.

use super::{Photon, PhotonMap};
use crate::rendering::path_tracing::mis::{Found, Heuristic, Search, follow};
use crate::rendering::path_tracing::{Lobe, Material, Object, Ray, Scene, Spot, cosine_direction};
use crate::rendering::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::PI;

/// More bounces than this end the flight of a photon.
const LONGEST: u32 = 100;
/// The part of the photons that fly towards glass and mirrors.
const AIMED: f64 = 0.6;

/// One straight piece of the way of a photon, for those who want to watch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// Which photon it is. They count from 0.
    pub photon: u32,
    /// The start.
    pub from: Vec3,
    /// The end.
    pub to: Vec3,
    /// What it has hit, or nothing if it left the scene.
    pub material: Option<Material>,
    /// True if the photon was stored at the end.
    pub stored: bool,
    /// The light that it carries on this piece.
    pub light: Vec3,
}

/// A photon that leaves a lamp.
struct Start {
    ray: Ray,
    light: Vec3,
}

/// The lamps and what the photons should aim at.
struct Source<'a> {
    lamps: &'a [Object],
    /// How much light each lamp sends out, compared to all of them.
    shares: Vec<f64>,
    /// Balls around things from glass or with mirrors.
    aims: Vec<(Vec3, f64)>,
}

impl<'a> Source<'a> {
    fn new(scene: &'a Scene) -> Self {
        let lamps = scene.lamps();
        let power = |lamp: &Object| lamp.emission.brightness() * lamp.shape.area();
        let all: f64 = lamps.iter().map(power).sum();
        let bends = |object: &&Object| object.material.lobe_at(Vec3::ZERO).is_none();
        Self {
            lamps,
            shares: lamps.iter().map(|lamp| power(lamp) / all).collect(),
            aims: (scene.objects().iter().filter(bends))
                .map(|object| object.shape.surrounding_ball())
                .collect(),
        }
    }

    /// A random photon. Lamps send most light straight ahead, but the photons that will be bent are
    /// the interesting ones, so more of them start in that direction and each carries less.
    fn start(&self, random: &mut Pcg32) -> Option<Start> {
        let mut pick = random.unit();
        let mut chosen = self.lamps.len() - 1;
        for (i, share) in self.shares.iter().enumerate() {
            if pick < *share {
                chosen = i;
                break;
            }
            pick -= share;
        }
        let shape = &self.lamps[chosen].shape;
        let origin = shape.random_point(random);
        let outward = shape.normal(origin);
        // A flat lamp shines to both sides.
        let sides = if shape.is_solid() { 1.0 } else { 2.0 };

        let aim = random.unit() < AIMED && !self.aims.is_empty();
        let spot = |(center, radius): (Vec3, f64)| Spot::of(center - origin, radius);
        let direction = if aim {
            let one = self.aims[random.below(self.aims.len() as u32) as usize];
            spot(one)?.pick(random)
        } else {
            let turned = sides > 1.0 && random.below(2) == 0;
            cosine_direction(if turned { -outward } else { outward }, random)
        };
        let mut cos = direction.dot(outward);
        if sides > 1.0 {
            cos = cos.abs();
        }
        if cos <= 0.0 {
            return None;
        }
        // Both ways could have picked this direction.
        let mut chance = cos / (PI * sides);
        if !self.aims.is_empty() {
            let aimed: f64 = (self.aims.iter())
                .filter_map(|&ball| spot(ball))
                .filter(|spot| spot.contains(direction))
                .map(|spot| spot.chance())
                .sum();
            chance = (1.0 - AIMED) * chance + AIMED * aimed / self.aims.len() as f64;
        }
        let light =
            self.lamps[chosen].emission * (cos * shape.area() / (chance * self.shares[chosen]));
        Some(Start {
            ray: Ray { origin, direction },
            light,
        })
    }
}

/// Lets `count` photons fly from the lamps, and returns those that landed on a matte surface after
/// at least one bounce. `visit` hears about each piece of their way.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::path_tracing::caustics;
/// use algorithms::rendering::photon_mapping::{PhotonMap, shoot};
/// use algorithms::rendering::vector::vec3;
/// use algorithms::statistic::Pcg32;
///
/// let (scene, _) = caustics(0.8);
/// let photons = shoot(&scene, 20_000, &mut Pcg32::new(1), |_| ());
/// let map = PhotonMap::new(photons, 0.05);
/// // The glass ball collects light on the far side of the lamp.
/// let up = vec3(0.0, 1.0, 0.0);
/// let behind_glass = map.light_at(vec3(0.44, 0.0, -0.39), up).brightness();
/// let elsewhere = map.light_at(vec3(-2.0, 0.0, 2.0), up).brightness();
/// assert!(behind_glass > 10.0 * elsewhere);
/// ```
pub fn shoot(
    scene: &Scene,
    count: u32,
    random: &mut Pcg32,
    mut visit: impl FnMut(Flight),
) -> Vec<Photon> {
    let mut photons = Vec::new();
    if scene.lamps().is_empty() {
        return photons;
    }
    let source = Source::new(scene);
    for photon in 0..count {
        let Some(Start { mut ray, light }) = source.start(random) else {
            continue;
        };
        let mut light = light * (1.0 / f64::from(count));
        for bounce in 0..LONGEST {
            let from = ray.origin;
            let Some((distance, object)) = scene.hit(&ray) else {
                visit(Flight {
                    photon,
                    from,
                    to: from + ray.direction,
                    material: None,
                    stored: false,
                    light,
                });
                break;
            };
            let point = from + ray.direction * distance;
            let lobe = object.material.lobe_at(point);
            // Black things show no light, so their photons could only leak to what is close to them.
            let stored =
                bounce > 0 && matches!(lobe, Some(Lobe::Matte(color)) if color != Vec3::ZERO);
            visit(Flight {
                photon,
                from,
                to: point,
                material: Some(object.material),
                stored,
                light,
            });
            if stored {
                photons.push(Photon {
                    place: point,
                    direction: ray.direction,
                    light,
                });
            }
            let outward = object.shape.normal(point);
            let turn = if let Some(lobe) = lobe {
                let normal = if ray.direction.dot(outward) < 0.0 {
                    outward
                } else {
                    -outward
                };
                let (a, b) = normal.frame();
                let back = -ray.direction;
                let view = vec3(back.dot(a), back.dot(b), back.dot(normal));
                lobe.turn(view, random)
                    .map(|(way, left, _)| (a * way.x + b * way.y + normal * way.z, left))
            } else {
                Some(object.material.bounce(ray.direction, outward, random))
            };
            let Some((direction, left)) = turn else { break };
            // Chance decides whether the photon is swallowed. So the others keep their light, and
            // all photons stay about equally strong.
            let chance = ((light * left).largest() / light.largest()).min(1.0);
            if random.unit() >= chance {
                break;
            }
            light = light * left * (1.0 / chance);
            ray = Ray {
                origin: point,
                direction,
            };
        }
    }
    photons
}

/// Follows a path from the eye through mirrors and glass to a matte surface, asks the lamp there,
/// and takes all other light from the photons.
#[must_use]
pub fn trace(map: &PhotonMap, scene: &Scene, ray: Ray, random: &mut Pcg32) -> Found {
    let search = Search::Both(Heuristic::Power);
    follow(scene, ray, search, LONGEST, random, |place, normal| {
        Some(map.light_at(place, normal))
    })
}
