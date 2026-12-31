//! Clouds between two heights, by walking along each ray through noise.
//!
//! Sources: A. Schneider and N. Vos, *The Real-time Volumetric Cloudscapes of Horizon Zero Dawn*,
//! 2015; M. Wrenninge and others, *Oz: The Great and Volumetric*, 2013, for light that was scattered
//! many times.

use super::air::{Air, Dome};
use crate::images::cloud_noise::CloudNoise;
use crate::rendering::float3::{F3, f3};
use std::f32::consts::PI;

const GROUND: f32 = 6360.0;

pub(super) fn noise() -> &'static CloudNoise {
    CloudNoise::shared()
}

/// A layer of clouds. Lengths are in kilometers.
pub(super) struct Clouds {
    /// Lowest and highest place.
    pub low: f32,
    pub high: f32,
    /// Share of the sky with clouds, from 0 to 1.
    pub cover: f32,
    /// Light that is lost per kilometer in the middle of a cloud.
    pub thick: f32,
    /// Width of the pattern.
    pub scale: f32,
    /// Stretches the pattern along and across the wind.
    pub stretch: [f32; 2],
    /// How much of the border is torn off.
    pub torn: f32,
    pub offset: F3,
    /// Share of the sunlight that they get. The sun of a scene is weaker than the real one, as if a
    /// photographer had brightened the shadows.
    pub sun: F3,
    /// Most of the light that goes straight on through a drop. Without a limit, a thick cloud near the sun
    /// is one white spot, because a screen cannot show how much brighter its border is.
    pub glare: f32,
}

/// What a ray gets from the clouds: their light, and the share of the light behind them.
pub(super) struct Seen {
    pub light: F3,
    pub left: f32,
}

impl Clouds {
    fn place(&self, p: F3, height: f32) -> F3 {
        let q = f3(p.x * self.stretch[0], height, p.z * self.stretch[1]);
        q * (1.0 / self.scale) + self.offset
    }

    /// Share of the sky with clouds around a place. It changes slowly.
    fn cover_at(&self, p: F3) -> f32 {
        let q = self.place(p, 0.0);
        self.cover * (0.55 + 0.9 * noise().at([0.19 * q.x, 0.5, 0.19 * q.z]))
    }

    /// How the noise turns into a cloud with a flat base and a round top. With `far` near 1, clouds
    /// are wide and closed, as they look from the side. Small ones would only be grains there.
    fn shape(&self, p: F3, height: f32, cover: f32, far: f32) -> f32 {
        let part = (height - self.low) / (self.high - self.low);
        if part <= 0.0 || part >= 1.0 {
            return 0.0;
        }
        let bottom = (part * 14.0).min(1.0);
        let top = 1.0 - ((part - 0.12) / 0.88).max(0.0).powf(1.6);
        let q = self.place(p, height);
        let mut value = noise().at(q.into());
        if far > 0.0 {
            let share = 0.75 * far;
            let wide = noise().at([0.3 * q.x + 0.37, q.y, 0.3 * q.z + 0.61]);
            // The mean of two noises is flatter than each of them.
            let spread = (share * share + (1.0 - share) * (1.0 - share)).sqrt();
            value = 0.5 + (value + (wide - value) * share - 0.5) / spread;
        }
        let value = value.clamp(0.0, 1.0) * top.sqrt() - (1.0 - cover);
        (value * bottom * 3.2).clamp(0.0, 1.0)
    }

    fn density(&self, p: F3, height: f32, shape: f32, torn: f32) -> f32 {
        if shape <= 0.0 {
            return 0.0;
        }
        let q = f3(p.x, height, p.z) * (4.7 / self.scale);
        // Turned, so that the small lumps do not line up with the large ones.
        let turned = [0.8 * q.x + 0.6 * q.z, q.y, 0.8 * q.z - 0.6 * q.x];
        let mut small = noise().at(turned);
        if shape < 0.6 {
            // Only thin parts show such small lumps.
            small += 0.5 * (noise().at(turned.map(|v| 3.9 * v)) - 0.5) * (1.0 - shape / 0.6);
        }
        // Drops form at one height, so the base stays flat.
        let part = (height - self.low) / (self.high - self.low);
        let torn = torn * (0.25 + 0.75 * smooth(0.0, 0.3, part));
        (shape - torn * (1.0 - small) * (1.0 - 0.7 * shape)).max(0.0)
    }

    /// Walks from the ground toward `d`, which points above the horizon.
    pub fn look(&self, d: F3, sun: F3, air: &Air, dome: &Dome) -> Seen {
        let clear = Seen {
            light: F3::ZERO,
            left: 1.0,
        };
        let reach = |height: f32| {
            let r = GROUND + height;
            (GROUND * GROUND * (d.y * d.y - 1.0) + r * r).sqrt() - GROUND * d.y
        };
        let (from, to) = (reach(self.low), reach(self.high));
        const FAR: f32 = 70.0;
        if from > FAR {
            return clear;
        }
        let to = to.min(from + 14.0);
        let step = ((to - from) / 40.0).max(0.02 * self.scale);
        let height_at = |p: F3| p.y + (p.x * p.x + p.z * p.z) / (2.0 * GROUND);
        const PARTS: usize = 5;
        let between = (to - from) / PARTS as f32;
        // Far clouds hide the gaps between them, so there are fewer.
        let covers: [f32; PARTS + 1] = std::array::from_fn(|k| {
            let t = from + between * k as f32;
            self.cover_at(d * t) * (1.0 - 0.55 * smooth(3.0 * self.low, 23.0 * self.low, t))
        });

        let middle = 0.5 * (self.low + self.high);
        let direct = air.sunlight(middle, sun.y) * self.sun;
        let above = dome.look(f3(0.0, 1.0, 0.0)) * (0.8 * PI);
        let below = dome.look(f3(d.x, 0.0, d.z).unit_or(d)) * 0.9;
        let cos = d.dot(sun);
        let lobe =
            |g: f32| (1.0 - g * g) / (4.0 * PI * (1.0 + g * g - 2.0 * g * cos).max(1e-4).powf(1.5));
        let soft = |light: f32, most: f32| most * (1.0 - (-light / most).exp());
        // Each further scattering bends the light less and goes deeper.
        let lobes = [
            soft(0.75 * lobe(0.8) + 0.25 * lobe(-0.25), self.glare),
            soft(0.75 * lobe(0.4) + 0.25 * lobe(-0.12), 0.5 * self.glare),
            soft(0.75 * lobe(0.2) + 0.25 * lobe(-0.06), 0.4 * self.glare),
        ];

        let (mut light, mut left) = (F3::ZERO, 1.0_f32);
        let mut first = None;
        let mut t = from + 0.5 * step;
        let mut inside = false;
        // Short steps at the border, where the light changes most.
        const SHORTEST: f32 = 0.02;
        let (mut last, mut short) = (step, SHORTEST);
        while t < to && left > 0.04 {
            let along = (t - from) / between;
            let part = (along as usize).min(PARTS - 1);
            let cover = covers[part] + (covers[part + 1] - covers[part]) * (along - part as f32);
            let far = smooth(4.0 * self.low, 16.0 * self.low, t);
            let shape_at = |p: F3| self.shape(p, height_at(p), cover, far);
            let torn = self.torn * (1.0 - 0.8 * far);
            let density_of = |p: F3, shape: f32| self.density(p, height_at(p), shape, torn);
            let density_at = |p: F3| density_of(p, shape_at(p));
            let shape = shape_at(d * t);
            let mut density = density_of(d * t, shape);
            if density <= 0.0 {
                inside = false;
                last = if shape > 0.0 {
                    step.min(0.05 + 0.003 * t)
                } else {
                    step
                };
                t += last;
                continue;
            }
            if !inside {
                // Without the exact border, the steps would show as noise or as rings.
                inside = true;
                short = SHORTEST;
                let (mut out, mut hit) = (t - last, t);
                for _ in 0..4 {
                    let middle = 0.5 * (out + hit);
                    if density_at(d * middle) > 0.0 {
                        hit = middle;
                    } else {
                        out = middle;
                    }
                }
                t = hit + 0.5 * short;
                density = density_at(d * t);
            }
            let p = d * t;
            let height = height_at(p);
            let density = density * self.thick;
            if density > 0.0 {
                first.get_or_insert(t);
                let mut toward = 0.0;
                let mut before = 0.0;
                for k in 1..=5 {
                    let s = 0.012 * self.scale * 2.0_f32.powi(k);
                    let q = p + sun * (0.5 * (s + before));
                    let part = if k < 4 { density_at(q) } else { shape_at(q) };
                    toward += part * (s - before);
                    before = s;
                }
                let toward = toward * self.thick * 0.8;
                let scattered = lobes[0] * (-toward).exp()
                    + 0.6 * lobes[1] * (-0.35 * toward).exp()
                    + 0.4 * lobes[2] * (-0.1 * toward).exp();
                let part = (height - self.low) / (self.high - self.low);
                let ambient = above * (0.10 + 0.22 * part) + below * (0.20 * (1.0 - part));
                let here =
                    direct * (2.4 * scattered) + ambient * (0.35 + 0.65 * (-density / 3.0).exp());
                let step = (-density * short).exp();
                light += here * (left * (1.0 - step));
                left *= step;
            }
            last = short;
            t += short;
            short = (1.35 * short).min(step);
        }
        let Some(first) = first else { return clear };
        let left = ((left - 0.04) / 0.96).max(0.0);
        // The air in front of the clouds.
        let through = air.left(0.55 * first);
        let gone = smooth(FAR, 0.35 * FAR, first);
        let front = dome.look(d) * (1.0 - left);
        let light = light * through + front * (F3::ONE - through);
        Seen {
            light: light * gone,
            left: 1.0 - gone * (1.0 - left),
        }
    }
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
