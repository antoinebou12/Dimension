//! Bright patterns behind glass and in front of mirrors, from particles of light.
//!
//! A path from the camera finds a small lamp behind glass only by luck. A photon goes the other way:
//! it leaves the lamp, passes the glass, and stays where it lands. Each round shoots new photons and
//! collects them in a smaller circle, so that the blur goes away as the picture gets better.
//!
//! H. W. Jensen, *Global Illumination using Photon Maps*, 1996; T. Hachisuka, S. Ogaki and H. W.
//! Jensen, *Progressive Photon Mapping*, 2008; C. Knaus and M. Zwicker, *Progressive Photon Mapping:
//! A Probabilistic Approach*, 2011, for circles that all pixels share.

use super::bvh::{Hit, Ray};
use super::lights::Way;
use super::paths::{LAYERS, Rules, start};
use super::samples::{Samples, Source};
use super::surface::{Surface, faded};
use super::threads::in_order;
use super::world::{World, off};
use crate::rendering::float3::{F3, f3};
use std::f32::consts::PI;

/// How fast the circles shrink: 1 for never, 0 for too fast to get rid of the noise.
const SLOW: f32 = 2.0 / 3.0;
/// Photons in the first circle, if they all stay close to what bends them.
const FIRST: f32 = 12.0;
/// Photons that a thread shoots at once.
const PART: usize = 4096;

/// Light that lies on a surface.
#[derive(Clone, Copy)]
struct Photon {
    place: F3,
    /// Where it came from.
    toward: F3,
    light: F3,
    /// Mirrors and glass that it met.
    turns: u32,
}

/// The surfaces that can bend light, for the start of the photons.
pub(super) struct Caster {
    triangles: Vec<u32>,
    /// Running sums of their areas.
    sums: Vec<f32>,
}

/// The photons of one round, sorted into cells of a grid.
pub(super) struct PhotonMap {
    photons: Vec<Photon>,
    /// First photon of each bucket. Several cells can share one.
    starts: Vec<u32>,
    corners: [F3; 2],
    radius: f32,
    /// Time in the exposure that this round shows.
    pub time: f32,
    pub rays: u64,
}

impl Caster {
    /// Nothing if no lamp or no surface could make a pattern.
    pub fn new(world: &World) -> Option<Self> {
        if world.lights.lamps.is_empty() && !world.lights.glows() {
            return None;
        }
        let (mut triangles, mut sums, mut sum) = (Vec::new(), Vec::new(), 0.0);
        for (triangle, area) in world.focusing() {
            sum += area;
            triangles.push(triangle);
            sums.push(sum);
        }
        (sum > 0.0).then_some(Self { triangles, sums })
    }

    fn area(&self) -> f32 {
        self.sums.last().copied().unwrap_or(0.0)
    }

    /// Radius of the circles in a round. Squares shrink like `(j + α) / (j + 1)`.
    fn radius(&self, first: f32, count: usize, round: u32) -> f32 {
        let first = if first > 0.0 {
            first
        } else {
            (FIRST * self.area() / (count as f32 * PI)).sqrt()
        };
        let shrink = (1..=round).map(|j| ((j as f32 + SLOW) / (j as f32 + 1.0)).ln());
        first * (0.5 * shrink.sum::<f32>()).exp()
    }

    /// Shoots the photons of a round.
    pub fn round(
        &self,
        world: &World,
        rules: &Rules,
        source: &Source,
        (count, first, round): (usize, f32, u32),
        threads: usize,
    ) -> PhotonMap {
        let time = source.time(round);
        let shot = in_order(threads, count, PART, |part| {
            let (mut found, mut rays) = (Vec::new(), 0);
            for i in part {
                let mut samples = source.photon(round, count, i);
                self.shoot(world, rules, &mut samples, time, &mut found, &mut rays);
            }
            vec![(found, rays)]
        });
        let rays = shot.iter().map(|(_, rays)| rays).sum();
        let mut photons: Vec<Photon> = shot.into_iter().flat_map(|(found, _)| found).collect();
        let radius = self.radius(first, count, round);
        // The brightness of an even circle, with this share of the light for each photon.
        let part = 1.0 / (PI * radius * radius * count as f32);
        for photon in &mut photons {
            photon.light = photon.light * part;
        }
        PhotonMap {
            time,
            rays,
            ..PhotonMap::new(photons, radius)
        }
    }

    /// One photon from a lamp over mirrors and glass to the first other surface, and from there on
    /// only if that is a perfect mirror in part.
    ///
    /// It starts at a random place of a surface that bends light and looks for the lamp from there,
    /// just like a path does. So no photon is lost on the way to a small ball in a large room.
    fn shoot(
        &self,
        world: &World,
        rules: &Rules,
        samples: &mut Samples<'_>,
        time: f32,
        found: &mut Vec<Photon>,
        rays: &mut u64,
    ) {
        let goal = samples.one() * self.area();
        let place = self.sums.partition_point(|s| *s <= goal);
        let place = place.min(self.triangles.len() - 1);
        let below = if place > 0 { self.sums[place - 1] } else { 0.0 };
        let own = self.sums[place] - below;
        let [a, b] = samples.pair();
        let root = a.sqrt();
        let mut hit = Hit {
            distance: 0.0,
            u: root * (1.0 - b),
            v: root * b,
            triangle: self.triangles[place],
        };
        let (point, area) = world.spot(&hit, time);
        let Some((way, groups)) = light_way(world, point, samples) else {
            return;
        };
        let mut ray = Ray::new(point, -way.direction, time);
        let mut surface = world.surface(&ray, &hit);
        *rays += 1;
        let open = Ray::new(start(&surface, way.direction), way.direction, time);
        let free = world.free(
            &open,
            &Way {
                casts_shadow: true,
                ..way
            },
            false,
        );
        // Light per area that faces the lamp, times the area that this place stands for.
        let strength = groups * surface.opacity * area * self.area() / own;
        let strength = if way.chance.is_infinite() {
            strength
        } else {
            strength / way.chance
        };
        let mut light = way.light * free * strength;
        let brightest = light.largest();
        let mut turns = 1;
        let mut fades = None;
        while light.largest() > 0.0 && turns <= rules.bounces {
            let Some((direction, part)) = bounce(world, &ray, &hit, &surface, samples) else {
                return;
            };
            light = light * part;
            // Photons that got weak end at random, and the others get stronger.
            let stays = (4.0 * light.largest() / brightest).min(1.0);
            if samples.one() >= stays {
                return;
            }
            light = light * (1.0 / stays);
            fades = surface.next_fading(direction, fades);
            let begin = start(&surface, direction);
            let mut from = begin;
            let mut layers = 0;
            loop {
                ray = Ray::new(from, direction, time);
                *rays += 1;
                let Some(next) = world.closest(&ray, f32::INFINITY) else {
                    return;
                };
                hit = next;
                surface = world.surface(&ray, &hit);
                if surface.opacity >= 1.0 || samples.one() < surface.opacity {
                    break;
                }
                layers += 1;
                if layers > LAYERS {
                    return;
                }
                from = off(surface.point, -surface.flat);
            }
            if let Some(rate) = fades {
                light = light * faded(rate, (surface.point - begin).length());
            }
            if !surface.focuses() {
                found.push(Photon {
                    place: surface.point,
                    toward: -direction,
                    light,
                    turns,
                });
            }
            light = light * (1.0 / surface.flat.dot(direction).abs().max(1e-6));
            turns += 1;
        }
    }
}

/// A way to a lamp or to a glowing triangle, and the number of these two that exist. The sky stays
/// with the paths, because it is too large to be missed.
fn light_way(world: &World, from: F3, samples: &mut Samples<'_>) -> Option<(Way, f32)> {
    let lights = &world.lights;
    let first = usize::from(lights.dome.is_some());
    let count = lights.groups() - first;
    let group = ((samples.one() * count as f32) as usize).min(count - 1);
    let choice = samples.one();
    let way = lights.way(first + group, from, true, choice, samples.pair())?;
    Some((way, count as f32))
}

/// The next direction of a photon that came against the ray, and the share of its light that goes
/// there. Nothing if the surface scatters the light: then it is not part of a pattern any more.
///
/// The material has to say what a viewer at the other end would see, so roles are swapped after the
/// turn: E. Veach, *Robust Monte Carlo Methods for Light Transport Simulation*, 1997, section 5.3.
fn bounce(
    world: &World,
    ray: &Ray,
    hit: &Hit,
    surface: &Surface,
    samples: &mut Samples<'_>,
) -> Option<(F3, F3)> {
    let choice = samples.one();
    let turn = surface.turn(choice, samples.pair())?;
    let cos = surface.flat.dot(turn.direction).abs();
    if turn.chance.is_infinite() {
        let part = surface.squeeze(turn.direction) * cos;
        return Some((turn.direction, turn.weight * part));
    }
    if !surface.focuses() {
        return None;
    }
    let from = Hit {
        distance: 0.0,
        ..*hit
    };
    let viewer = world.surface(&Ray::new(surface.point, -turn.direction, ray.time), &from);
    let (color, _) = viewer.reflect(-ray.direction);
    Some((turn.direction, color * (cos / turn.chance)))
}

fn bucket_of(cell: [i32; 3], buckets: usize) -> usize {
    let [x, y, z] = cell.map(|v| v as u32);
    let hash =
        x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77) ^ z.wrapping_mul(0xc2b2_ae3d);
    (hash ^ hash >> 15) as usize & (buckets - 1)
}

impl PhotonMap {
    fn new(photons: Vec<Photon>, radius: f32) -> Self {
        let mut map = Self {
            photons: Vec::new(),
            starts: Vec::new(),
            corners: [F3::ZERO; 2],
            radius,
            time: 0.0,
            rays: 0,
        };
        let Some(first) = photons.first() else {
            return map;
        };
        let start = [first.place; 2];
        let [low, high] = photons.iter().fold(start, |[low, high], p| {
            [low.min(p.place), high.max(p.place)]
        });
        let edge = f3(radius, radius, radius);
        map.corners = [low - edge, high + edge];
        let buckets = photons.len().next_power_of_two();
        let place = |p: &Photon| bucket_of(map.cell(p.place).map(|v| v as i32), buckets);
        // Counting sort: sizes, then ends, then each photon in front of the end of its bucket.
        let mut starts = vec![0_u32; buckets + 1];
        for p in &photons {
            starts[place(p)] += 1;
        }
        let mut sum = 0;
        for start in &mut starts {
            sum += *start;
            *start = sum;
        }
        let mut sorted = photons.clone();
        for p in photons.iter().rev() {
            let end = &mut starts[place(p)];
            *end -= 1;
            sorted[*end as usize] = *p;
        }
        map.photons = sorted;
        map.starts = starts;
        map
    }

    /// Place in units of cells, which are as wide as a circle.
    fn cell(&self, p: F3) -> [f32; 3] {
        let q = (p - self.corners[0]) * (0.5 / self.radius);
        [q.x, q.y, q.z]
    }

    /// Light that the photons around a place send to the viewer. `left` is the number of turns that
    /// the path may still take.
    pub fn collect(&self, surface: &Surface, left: u32) -> F3 {
        let mut sum = F3::ZERO;
        let p = surface.point;
        let [low, high] = self.corners;
        let outside = p.min(low) != low || p.max(high) != high;
        if self.photons.is_empty() || outside {
            return sum;
        }
        // The circle reaches into the nearer neighbor along each axis.
        let at = self.cell(p).map(|v| (v - 0.5).floor() as i32);
        let mut seen = [usize::MAX; 8];
        for i in 0..8 {
            let cell = [0, 1, 2].map(|k| at[k] + (i >> k & 1));
            let bucket = bucket_of(cell, self.starts.len() - 1);
            if seen[..i as usize].contains(&bucket) {
                continue;
            }
            seen[i as usize] = bucket;
            let all = self.starts[bucket] as usize..self.starts[bucket + 1] as usize;
            for photon in &self.photons[all] {
                let way = photon.place - p;
                if photon.turns > left
                    || way.dot(way) > self.radius * self.radius
                    // What lies on another wall next to this one.
                    || way.dot(surface.flat).abs() > 0.1 * self.radius
                {
                    continue;
                }
                let (color, _) = surface.reflect(photon.toward);
                let cos = surface.flat.dot(photon.toward).abs().max(1e-3);
                sum += color * photon.light * (1.0 / cos);
            }
        }
        sum
    }
}
