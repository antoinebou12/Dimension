//! The ways to find the light of one pixel.
//!
//! J. Kajiya, *The Rendering Equation*, 1986; E. Veach and L. Guibas, *Optimally Combining Sampling
//! Techniques for Monte Carlo Rendering*, 1995; T. Whitted, *An Improved Illumination Model for
//! Shaded Display*, 1980; S. Zhukov and others, *An Ambient Light Illumination Model*, 1998.

use super::bvh::Ray;
use super::lights::Mixing;
use super::photons::PhotonMap;
use super::samples::Samples;
use super::surface::{Surface, faded};
use super::world::{World, off};
use crate::rendering::float3::{F3, circle, f3};
use crate::rendering::sky::irradiance_from;
use std::f32::consts::PI;

/// What one ray from the camera has found.
pub(super) struct Found {
    pub light: F3,
    /// 1 for a surface, 0 for a hidden background.
    pub cover: f32,
    /// Color, normal and distance of the first surface, for the denoiser.
    pub color: F3,
    pub normal: F3,
    pub distance: f32,
}

/// Rules for paths.
pub(super) struct Rules {
    pub bounces: u32,
    pub clamp: f32,
    pub mixing: Mixing,
    /// Light that glass has bent onto a rough surface. It takes many samples. Without it, lamps
    /// shine straight through glass.
    pub caustics: bool,
    pub hide_sky: bool,
    /// Distance at which corners stop being dark.
    pub reach: f32,
    /// Light of the sky for smooth ambient light, without its sun.
    pub ambient: [[f32; 3]; 9],
}

/// More see-through layers than this end a path.
pub(super) const LAYERS: u32 = 64;

impl Found {
    fn new() -> Self {
        Self {
            light: F3::ZERO,
            cover: 1.0,
            color: F3::ONE,
            normal: F3::ZERO,
            distance: 0.0,
        }
    }

    fn see(&mut self, surface: &Surface, distance: f32) {
        self.color = surface.color;
        self.normal = surface.normal;
        self.distance = distance;
    }
}

/// Start of a ray that leaves a surface.
#[inline]
pub(super) fn start(surface: &Surface, direction: F3) -> F3 {
    if direction.dot(surface.normal) > 0.0 {
        off(surface.above, surface.flat)
    } else {
        off(surface.point, -surface.flat)
    }
}

fn limited(light: F3, most: f32) -> F3 {
    let largest = light.largest();
    if most > 0.0 && largest > most {
        light * (most / largest)
    } else {
        light
    }
}

/// The path tracer. Each surface asks the lights, and the path goes on at random. A light that both
/// ways can find counts a part from each.
///
/// With photons, the path leaves out what they bring: light of lamps that mirrors or glass throw on
/// a surface which scatters it.
pub(super) fn path(
    world: &World,
    rules: &Rules,
    photons: Option<&PhotonMap>,
    mut ray: Ray,
    samples: &mut Samples<'_>,
    rays: &mut u64,
) -> Found {
    let mut found = Found::new();
    let mut weight = F3::ONE;
    let mut chance = f32::INFINITY;
    let mut asked = 0.0;
    // Where the last turn was. See-through layers do not count.
    let mut from = ray.origin;
    let mut depth = 0;
    let mut layers = 0;
    let mut sharp = true;
    // The path was scattered before, and since then it only met mirrors and glass.
    let (mut scattered, mut led) = (false, false);
    // The last surface has asked its lamps straight through glass, and not only around it.
    let mut straight = false;
    let mut fades: Option<F3> = None;
    loop {
        *rays += 1;
        let hit = world.closest(&ray, f32::INFINITY);
        let most = if depth > 1 { rules.clamp } else { 0.0 };
        if depth > 0 && !led && !world.lights.lamps.is_empty() {
            let limit = hit.map_or(f32::INFINITY, |h| h.distance);
            let chances = [chance, asked];
            let light = (world.lights).met(rules.mixing, from, ray.direction, limit, chances);
            found.light += limited(weight * light, most);
        }
        let Some(hit) = hit else {
            if depth == 0 && rules.hide_sky {
                found.cover = 0.0;
            } else if let Some(dome) = &world.lights.dome {
                found.light += if depth == 0 {
                    dome.behind(ray.direction)
                } else {
                    let (light, own) = dome.look(ray.direction, sharp);
                    limited(weight * light * rules.mixing.met(chance, own * asked), most)
                };
            }
            return found;
        };
        let surface = world.surface(&ray, &hit);
        if surface.opacity < 1.0 && samples.one() >= surface.opacity {
            layers += 1;
            if layers > LAYERS {
                return found;
            }
            ray = Ray::new(off(surface.point, -surface.flat), ray.direction, ray.time);
            continue;
        }
        let distance = (surface.point - from).length();
        if let Some(rate) = fades {
            weight = weight * faded(rate, distance);
        }
        if depth == 0 {
            found.see(&surface, distance);
        }
        if surface.emission.largest() > 0.0 && !led {
            let cos = ray.direction.dot(surface.flat);
            let own = world.lights.glow_chance(surface.emission, distance, cos);
            let part = rules.mixing.met(chance, own * asked);
            found.light += limited(weight * surface.emission * part, most);
        }
        // The last turn only looks for lights, so that both ways to find them stay complete.
        if depth > rules.bounces {
            return found;
        }

        let collects = photons.filter(|_| !surface.focuses());
        if let Some(photons) = collects {
            let light = photons.collect(&surface, rules.bounces - depth);
            let most = if depth > 0 { rules.clamp } else { 0.0 };
            found.light += limited(weight * light, most);
        }
        // Here, photons already have the light of the lamps.
        let leads = photons.is_some() && scattered && surface.focuses();
        sharp = surface.is_sharp();
        let groups = world.lights.groups();
        let before = asked;
        let glass = surface.is_glass();
        asked = 0.0;
        if rules.mixing != Mixing::Surfaces && groups > 0 && surface.asks_lamps() {
            let most = if depth > 0 { rules.clamp } else { 0.0 };
            // Later turns ask one group only, because their noise is hardly visible.
            let some = if depth == 0 {
                0..groups
            } else {
                let one = ((samples.one() * groups as f32) as usize).min(groups - 1);
                one..one + 1
            };
            asked = some.len() as f32 / groups as f32;
            let origin = surface.above;
            for group in some {
                if leads && !(group == 0 && world.lights.dome.is_some()) {
                    continue;
                }
                let choice = samples.one();
                let random = samples.pair();
                let Some(way) = world.lights.way(group, origin, sharp, choice, random) else {
                    continue;
                };
                let (color, likely) = surface.reflect(way.direction);
                let was_asked = straight && glass && way.direction.dot(surface.normal) < 0.0;
                if color.largest() <= 0.0 || was_asked {
                    continue;
                }
                *rays += 1;
                let shadow = Ray::new(start(&surface, way.direction), way.direction, ray.time);
                let free = world.free(&shadow, &way, !rules.caustics && !glass);
                if free.largest() <= 0.0 {
                    continue;
                }
                let strength = if way.chance.is_infinite() {
                    1.0 / asked
                } else {
                    let own = way.chance * asked;
                    rules.mixing.asked(own, likely) / own
                };
                let light = weight * color * way.light * free * strength;
                found.light += limited(light, most);
            }
        }

        let choice = samples.one();
        let Some(turn) = surface.turn(choice, samples.pair()) else {
            return found;
        };
        weight = weight * turn.weight;
        if turn.through {
            let enters = !surface.is_inside();
            fades = surface.fading().filter(|_| enters);
        }
        if turn.through && straight {
            asked = before;
        } else {
            chance = turn.chance;
            straight = asked > 0.0 && !rules.caustics && !glass;
        }
        if photons.is_some() {
            let keeps = surface.focuses() || turn.chance.is_infinite();
            led = keeps && scattered;
            scattered |= !keeps;
        }
        // Russian roulette: weak paths end, and the others get stronger.
        if depth > 1 {
            let stays = weight.largest().min(1.0);
            if samples.one() >= stays {
                return found;
            }
            weight = weight * (1.0 / stays);
        }
        from = start(&surface, turn.direction);
        ray = Ray::new(from, turn.direction, ray.time);
        depth += 1;
    }
}

/// Whitted's method: sharp shadows, perfect mirrors, and even light from the sky. No random turns.
pub(super) fn whitted(world: &World, rules: &Rules, ray: Ray, rays: &mut u64) -> Found {
    let mut found = Found::new();
    found.light = whitted_light(world, rules, ray, 0, Some(&mut found), rays);
    found
}

fn whitted_light(
    world: &World,
    rules: &Rules,
    mut ray: Ray,
    depth: u32,
    mut found: Option<&mut Found>,
    rays: &mut u64,
) -> F3 {
    let mut sum = F3::ZERO;
    let mut left = 1.0;
    let dome = world.lights.dome.as_ref();
    let sky = |d: F3| dome.map_or(F3::ZERO, |dome| dome.behind(d));
    let ambient = |d: F3| {
        dome.map_or(F3::ZERO, |dome| {
            let all = irradiance_from(&rules.ambient, dome.to_sky(d).into(), 3);
            F3::from(all).max(F3::ZERO) * (1.0 / PI)
        })
    };
    for _ in 0..LAYERS {
        *rays += 1;
        let Some(hit) = world.closest(&ray, f32::INFINITY) else {
            if depth == 0 && rules.hide_sky {
                if let Some(found) = found {
                    found.cover = 1.0 - left;
                }
                return sum;
            }
            return sum + sky(ray.direction) * left;
        };
        let surface = world.surface(&ray, &hit);
        if let Some(found) = found.take_if(|_| surface.opacity > 0.5) {
            found.see(&surface, (surface.point - ray.origin).length());
        }
        let mut light = surface.emission;
        light += surface.painted() * ambient(surface.normal) * surface.occlusion;
        for way in world.lights.middles(surface.above) {
            let (color, _) = surface.reflect(way.direction);
            if color.largest() > 0.0 && way.light.largest() > 0.0 {
                *rays += 1;
                let shadow = Ray::new(start(&surface, way.direction), way.direction, ray.time);
                light += color * way.light * world.free(&shadow, &way, !rules.caustics);
            }
        }
        let mut look = |direction: F3, part: F3| {
            if part.largest() < 0.004 {
                return F3::ZERO;
            }
            if depth >= rules.bounces {
                return ambient(direction) * part;
            }
            let ray = Ray::new(start(&surface, direction), direction, ray.time);
            whitted_light(world, rules, ray, depth + 1, None, rays) * part
        };
        let mirrored = surface.mirrored();
        let way = surface.mirror_way();
        // A rough surface mirrors a blurred world, and the ambient light is as blurred as it gets.
        let sharp = (1.0 - (surface.roughness - 0.15) / 0.35).clamp(0.0, 1.0);
        light += ambient(way) * mirrored * (1.0 - sharp) * surface.occlusion;
        light += look(way, mirrored * sharp);
        if let Some(ways) = surface.glass_ways() {
            for (direction, part) in ways {
                light += look(direction, part);
            }
        }
        sum += light * (left * surface.opacity);
        left *= 1.0 - surface.opacity;
        if left < 1e-3 {
            return sum;
        }
        ray = Ray::new(off(surface.point, -surface.flat), ray.direction, ray.time);
    }
    sum
}

/// Dark corners alone: the share of directions in which nothing is close.
pub(super) fn occlusion(
    world: &World,
    rules: &Rules,
    ray: Ray,
    samples: &mut Samples<'_>,
    rays: &mut u64,
) -> Found {
    let mut found = Found::new();
    *rays += 1;
    let Some(hit) = world.closest(&ray, f32::INFINITY) else {
        found.light = F3::ONE;
        found.cover = f32::from(!rules.hide_sky);
        return found;
    };
    let surface = world.surface(&ray, &hit);
    found.see(&surface, hit.distance);
    found.color = F3::ONE;
    let random = samples.pair();
    let radius = random[0].sqrt();
    let (sin, cos) = circle(random[1]);
    let (a, b) = surface.normal.frame();
    let up = (1.0 - random[0]).max(0.0).sqrt();
    let local = f3(radius * cos, radius * sin, up);
    let direction = (a * local.x + b * local.y + surface.normal * local.z).unit();
    *rays += 1;
    let way = Ray::new(start(&surface, direction), direction, ray.time);
    if !world.is_near(&way, rules.reach) {
        found.light = F3::ONE;
    }
    found
}
