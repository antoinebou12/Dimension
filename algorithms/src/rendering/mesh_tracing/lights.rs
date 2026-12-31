//! Rays to the lights, and the chance that such a ray would have found a light that a path met.

use super::scene::{Surroundings, TraceLight, TraceLightKind};
use crate::rendering::float3::{F3, circle, f3};
use crate::rendering::sky::{Sky, SkySampler, place_of};
use std::f32::consts::{PI, TAU};

/// A random way to a light.
pub(super) struct Way {
    pub direction: F3,
    pub distance: f32,
    pub light: F3,
    /// Chance per solid angle. It is infinite for lights without a size.
    pub chance: f32,
    pub casts_shadow: bool,
}

/// How the two ways to find a light share it. A path can ask the lights with a ray, and it can meet
/// them by chance on its next turn.
///
/// E. Veach and L. Guibas, *Optimally Combining Sampling Techniques for Monte Carlo Rendering*, 1995.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mixing {
    /// Both, with the power heuristic: each counts by the square of its chance.
    #[default]
    Power,
    /// Both, with the balance heuristic: each counts by its chance.
    Balance,
    /// Only rays to the lights. Noisy for mirrors and for large lights that are near.
    Lights,
    /// Only turns by the material. Noisy for small lights, and blind for lights without a size.
    Surfaces,
}

impl Mixing {
    /// Share of a way with the chance `mine` if the other way finds the same light with `other`.
    #[inline]
    fn share(self, mine: f32, other: f32) -> f32 {
        if mine.is_infinite() {
            return 1.0;
        }
        if other.is_infinite() {
            return 0.0;
        }
        let ratio = other / mine;
        if self == Self::Balance {
            1.0 / (1.0 + ratio)
        } else {
            1.0 / (1.0 + ratio * ratio)
        }
    }

    /// Share of a light that a path has met by chance.
    #[inline]
    pub(super) fn met(self, chance: f32, asked: f32) -> f32 {
        match self {
            // Nobody asks from a perfect mirror.
            Self::Lights if asked > 0.0 && chance.is_finite() => 0.0,
            Self::Lights | Self::Surfaces => 1.0,
            _ => self.share(chance, asked),
        }
    }

    /// Share of a light that was asked with a ray.
    #[inline]
    pub(super) fn asked(self, asked: f32, chance: f32) -> f32 {
        match self {
            Self::Lights => 1.0,
            _ => self.share(asked, chance),
        }
    }
}

pub(super) struct Lamp {
    light: TraceLight,
    color: F3,
    position: F3,
    direction: F3,
    cone: [f32; 2],
    /// Sine of half the angle of a sun, and one minus its cosine.
    disk: [f32; 2],
}

/// A direction within a cone around `axis`, from `1 − cos` of its half angle.
#[inline]
fn in_cone(axis: F3, opening: f32, random: [f32; 2]) -> F3 {
    let missing = random[0] * opening;
    let radius = (missing * (2.0 - missing)).max(0.0).sqrt();
    let (sin, cos) = circle(random[1]);
    let (a, b) = axis.frame();
    (a * (radius * cos) + b * (radius * sin) + axis * (1.0 - missing)).unit()
}

impl Lamp {
    pub fn new(light: &TraceLight) -> Self {
        let cone = match light.kind {
            TraceLightKind::Spot { inner, outer } => [inner.cos(), outer.cos()],
            _ => [0.0; 2],
        };
        Self {
            light: *light,
            color: F3::from(light.color) * light.intensity,
            position: light.position.into(),
            direction: F3::from(light.direction).unit_or(f3(0.0, -1.0, 0.0)),
            cone,
            disk: [light.size.sin(), 2.0 * (0.5 * light.size).sin().powi(2)],
        }
    }

    /// Light on a surface at `from` that faces the lamp, without shadows.
    #[inline]
    fn arriving(&self, from: F3) -> F3 {
        if self.light.kind == TraceLightKind::Sun {
            return self.color;
        }
        let way = from - self.position;
        let square = way.dot(way).max(1e-8);
        let mut strength = 1.0 / square;
        if self.light.range > 0.0 {
            let far = square / (self.light.range * self.light.range);
            strength *= (1.0 - far * far).max(0.0).powi(2);
        }
        if let TraceLightKind::Spot { .. } = self.light.kind {
            let cos = way.dot(self.direction) / square.sqrt();
            let [inner, outer] = self.cone;
            let t = ((cos - outer) / (inner - outer).max(1e-6)).clamp(0.0, 1.0);
            strength *= t * t;
        }
        self.color * strength
    }

    /// Direction to the middle, distance, `1 − cos` of the angle that the lamp fills, and its light.
    #[inline]
    fn seen(&self, from: F3) -> Option<(F3, f32, f32, F3)> {
        if self.light.kind == TraceLightKind::Sun {
            let [sin, opening] = self.disk;
            let light = if opening > 0.0 {
                self.color * (1.0 / (PI * sin * sin))
            } else {
                self.color
            };
            return Some((-self.direction, f32::INFINITY, opening, light));
        }
        let way = self.position - from;
        let distance = way.length();
        let sin = self.light.size / distance;
        if sin >= 1.0 || distance < 1e-6 {
            return None;
        }
        let sin_square = sin * sin;
        let opening = sin_square / (1.0 + (1.0 - sin_square).sqrt());
        let light = self.arriving(from);
        let light = if opening > 0.0 {
            light * (1.0 / (PI * sin_square))
        } else {
            light
        };
        Some((way * (1.0 / distance), distance, opening, light))
    }

    fn sample(&self, from: F3, random: [f32; 2]) -> Option<Way> {
        let (middle, distance, opening, light) = self.seen(from)?;
        if light.largest() <= 0.0 {
            return None;
        }
        let casts_shadow = self.light.casts_shadow;
        if opening <= 0.0 {
            return Some(Way {
                direction: middle,
                distance,
                light,
                chance: f32::INFINITY,
                casts_shadow,
            });
        }
        Some(Way {
            direction: in_cone(middle, opening, random),
            distance: distance - self.light.size,
            light,
            chance: 1.0 / (TAU * opening),
            casts_shadow,
        })
    }

    /// Light and chance if a ray meets the ball or the disk of this lamp before `limit`.
    #[inline]
    fn met(&self, from: F3, direction: F3, limit: f32) -> Option<(F3, f32)> {
        if self.light.size <= 0.0 {
            return None;
        }
        let (middle, distance, opening, light) = self.seen(from)?;
        // The chord stays exact where the cosine is too close to 1.
        let chord = direction - middle;
        let inside = chord.dot(chord) <= 2.0 * opening;
        (inside && distance - self.light.size < limit).then_some((light, 1.0 / (TAU * opening)))
    }
}

/// The sky, ready for rays.
pub(super) struct Dome {
    /// What the camera sees.
    whole: Sky,
    /// The light without the sun, if the sun is a lamp of its own.
    rest: Option<Sky>,
    /// The same in a small picture. It fits into the cache, and rough surfaces see no difference.
    soft: Option<Sky>,
    sampler: Option<SkySampler>,
    strength: f32,
    turn: [f32; 2],
}

impl Dome {
    /// The sky, and its sun as a lamp. A surface can then ask both, and none of its rays has to
    /// choose between them. Without `by_brightness`, the sky stays in one piece.
    pub fn new(from: Surroundings, by_brightness: bool) -> (Self, Option<Lamp>) {
        let mut dome = Self {
            whole: from.sky,
            rest: None,
            soft: None,
            sampler: None,
            strength: from.strength,
            turn: from.turn.sin_cos().into(),
        };
        if !by_brightness {
            return (dome, None);
        }
        let sun = dome.whole.sun();
        dome.rest = sun.as_ref().map(|sun| dome.whole.without(sun));
        let times = dome.whole.width.div_ceil(256);
        dome.soft = (times > 1).then(|| dome.light(true).smaller(times));
        dome.sampler = Some(SkySampler::new(dome.light(false)));
        let lamp = sun.map(|sun| {
            Lamp::new(&TraceLight {
                kind: TraceLightKind::Sun,
                direction: (-dome.to_world(sun.direction)).into(),
                color: sun.irradiance.into(),
                intensity: dome.strength,
                size: sun.size,
                ..TraceLight::default()
            })
        });
        (dome, lamp)
    }

    #[inline]
    fn light(&self, sharp: bool) -> &Sky {
        let soft = self.soft.as_ref().filter(|_| !sharp);
        soft.or(self.rest.as_ref()).unwrap_or(&self.whole)
    }

    /// [`Sky::harmonics`] of the sky without its sun.
    pub fn harmonics(&self) -> [[f32; 3]; 9] {
        let strength = self.strength;
        self.light(false)
            .harmonics()
            .map(|c| c.map(|v| v * strength))
    }

    /// The sky as the camera sees it.
    pub fn behind(&self, direction: F3) -> F3 {
        let place = place_of(self.to_sky(direction).into());
        self.whole.light_at(place) * self.strength
    }

    #[inline]
    pub fn to_sky(&self, d: F3) -> F3 {
        let [sin, cos] = self.turn;
        f3(d.x * cos - d.z * sin, d.y, d.x * sin + d.z * cos)
    }

    #[inline]
    pub fn to_world(&self, d: F3) -> F3 {
        let [sin, cos] = self.turn;
        f3(d.x * cos + d.z * sin, d.y, d.z * cos - d.x * sin)
    }

    /// Light from a direction, and the chance that [`sample`](Self::sample) picks it.
    #[inline]
    pub fn look(&self, direction: F3, sharp: bool) -> (F3, f32) {
        let place = place_of(self.to_sky(direction).into());
        let chance = match &self.sampler {
            Some(sampler) => sampler.chance_at(place),
            None => 0.25 / PI,
        };
        (self.light(sharp).light_at(place) * self.strength, chance)
    }

    fn sample(&self, sharp: bool, random: [f32; 2]) -> Way {
        let (direction, chance) = match &self.sampler {
            Some(sampler) => {
                let (direction, chance) = sampler.sample(random);
                (F3::from(direction), chance)
            }
            None => {
                let height = 1.0 - 2.0 * random[0];
                let radius = (1.0 - height * height).max(0.0).sqrt();
                let (sin, cos) = circle(random[1]);
                (f3(radius * cos, height, radius * sin), 0.25 / PI)
            }
        };
        Way {
            direction: self.to_world(direction),
            distance: f32::INFINITY,
            light: self.light(sharp).light_at(place_of(direction.into())) * self.strength,
            chance,
            casts_shadow: true,
        }
    }
}

/// A triangle that glows.
struct Glow {
    corner: F3,
    sides: [F3; 2],
    light: F3,
}

/// All lights of a scene, in three groups: the sky, the lamps, and triangles that glow.
pub(super) struct Lights {
    pub dome: Option<Dome>,
    pub lamps: Vec<Lamp>,
    glowing: Vec<Glow>,
    /// Running sums of area times brightness.
    sums: Vec<f32>,
}

impl Lights {
    pub fn new(dome: Option<Dome>, lamps: Vec<Lamp>) -> Self {
        Self {
            dome,
            lamps,
            glowing: Vec::new(),
            sums: Vec::new(),
        }
    }

    pub fn add_glow(&mut self, [a, b, c]: [F3; 3], light: F3) {
        let sides = [b - a, c - a];
        let power = 0.5 * sides[0].cross(sides[1]).length() * light.brightness();
        if power > 0.0 {
            let before = self.sums.last().copied().unwrap_or(0.0);
            self.sums.push(before + power);
            self.glowing.push(Glow {
                corner: a,
                sides,
                light,
            });
        }
    }

    /// Chance that [`way`](Self::way) finds a point of a glowing triangle, per solid angle.
    #[inline]
    pub fn glow_chance(&self, light: F3, distance: f32, cos: f32) -> f32 {
        match self.sums.last() {
            Some(total) => light.brightness() / total * distance * distance / cos.abs().max(1e-6),
            None => 0.0,
        }
    }

    /// Strong and close lamps are picked more often.
    #[inline]
    fn weight(&self, lamp: &Lamp, from: F3) -> f32 {
        lamp.arriving(from).brightness()
    }

    pub fn glows(&self) -> bool {
        !self.glowing.is_empty()
    }

    /// The number of groups that have a light.
    #[inline]
    pub fn groups(&self) -> usize {
        usize::from(self.dome.is_some())
            + usize::from(!self.lamps.is_empty())
            + usize::from(!self.glowing.is_empty())
    }

    /// A random way to a light of a group. `sharp` surfaces get the sky with all its details.
    pub fn way(
        &self,
        mut group: usize,
        from: F3,
        sharp: bool,
        choice: f32,
        random: [f32; 2],
    ) -> Option<Way> {
        if let Some(dome) = &self.dome {
            if group == 0 {
                return Some(dome.sample(sharp, random));
            }
            group -= 1;
        }
        if !self.lamps.is_empty() {
            if group == 0 {
                return self.lamp_way(from, choice, random);
            }
            group -= 1;
        }
        if group > 0 {
            return None;
        }
        let total = *self.sums.last()?;
        let index = self.sums.partition_point(|s| *s <= choice * total);
        let glow = &self.glowing[index.min(self.glowing.len() - 1)];
        let root = random[0].sqrt();
        let (u, v) = (root * (1.0 - random[1]), root * random[1]);
        let way = glow.corner + glow.sides[0] * u + glow.sides[1] * v - from;
        let distance = way.length();
        let direction = way * (1.0 / distance.max(1e-12));
        let cos = glow.sides[0].cross(glow.sides[1]).unit().dot(direction);
        if cos.abs() < 1e-6 {
            return None;
        }
        Some(Way {
            direction,
            distance: distance * 0.9999,
            light: glow.light,
            chance: self.glow_chance(glow.light, distance, cos),
            casts_shadow: true,
        })
    }

    fn lamp_way(&self, from: F3, choice: f32, random: [f32; 2]) -> Option<Way> {
        let total: f32 = self.lamps.iter().map(|l| self.weight(l, from)).sum();
        if total <= 0.0 {
            return None;
        }
        let mut left = choice * total;
        let mut picked = None;
        for lamp in &self.lamps {
            let weight = self.weight(lamp, from);
            if weight > 0.0 {
                picked = Some((lamp, weight / total));
                if left < weight {
                    break;
                }
            }
            left -= weight;
        }
        let (lamp, chance) = picked?;
        let mut way = lamp.sample(from, random)?;
        if way.chance.is_infinite() {
            // Without a size, only this way finds the lamp, and the choice goes into the light.
            way.light = way.light * (1.0 / chance);
        } else {
            way.chance *= chance;
        }
        Some(way)
    }

    /// Light of the lamps that a path meets by chance on its way from `from`.
    pub fn met(
        &self,
        mixing: Mixing,
        from: F3,
        direction: F3,
        limit: f32,
        [chance, asked]: [f32; 2],
    ) -> F3 {
        let mut sum = F3::ZERO;
        for lamp in &self.lamps {
            if let Some((light, own)) = lamp.met(from, direction, limit) {
                let total: f32 = self.lamps.iter().map(|l| self.weight(l, from)).sum();
                let own = own * self.weight(lamp, from) / total.max(f32::MIN_POSITIVE);
                sum += light * mixing.met(chance, own * asked);
            }
        }
        sum
    }

    /// Ways to the middle of each lamp, for sharp shadows.
    pub fn middles(&self, from: F3) -> impl Iterator<Item = Way> {
        self.lamps.iter().filter_map(move |lamp| {
            let (direction, distance, _, _) = lamp.seen(from)?;
            Some(Way {
                direction,
                distance: distance - lamp.light.size,
                light: lamp.arriving(from),
                chance: f32::INFINITY,
                casts_shadow: lamp.light.casts_shadow,
            })
        })
    }
}
