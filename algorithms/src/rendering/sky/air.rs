//! Air that scatters sunlight, once and many times.
//!
//! Source: S. Hillaire, *A Scalable and Production Ready Sky and Atmosphere Rendering Technique*,
//! 2020. Lengths are in kilometers, and the sun has the strength 1 outside of the air.

use crate::rendering::float3::{F3, f3};
use std::f32::consts::PI;

const GROUND: f32 = 6360.0;
const TOP: f32 = 6460.0;
/// Scattering of the air at the ground, per kilometer.
const AIR: F3 = f3(5.802e-3, 13.558e-3, 33.1e-3);
const OZONE: F3 = f3(0.65e-3, 1.881e-3, 0.085e-3);
/// The haze loses a little more light than it scatters.
const LOST: f32 = 1.11;
/// How much more light the haze sends forward than back.
const FORWARD: f32 = 0.8;

/// Kilometers until a ray from the height `r` leaves the ball with this radius.
fn way(r: f32, cos: f32, ball: f32) -> f32 {
    (r * r * (cos * cos - 1.0) + ball * ball).max(0.0).sqrt() - r * cos
}

/// The share of light that is left after losing this much.
fn after(lost: F3) -> F3 {
    f3((-lost.x).exp(), (-lost.y).exp(), (-lost.z).exp())
}

fn divide(a: F3, b: F3) -> F3 {
    f3(a.x / b.x, a.y / b.y, a.z / b.z)
}

/// The place `x`, `y` from 0 to 1 in a table, mixed from four neighbors.
fn mixed(table: &[F3], columns: usize, x: f32, y: f32) -> F3 {
    let rows = table.len() / columns;
    let x = x.clamp(0.0, 1.0) * (columns - 1) as f32;
    let y = y.clamp(0.0, 1.0) * (rows - 1) as f32;
    let (i, j) = ((x as usize).min(columns - 2), (y as usize).min(rows - 2));
    let (a, b) = (x - i as f32, y - j as f32);
    let row = |j: usize| table[j * columns + i].mix(table[j * columns + i + 1], a);
    row(j).mix(row(j + 1), b)
}

/// What the air does with light at one height, per kilometer.
struct Here {
    air: F3,
    haze: f32,
    lost: F3,
}

impl Here {
    fn scattered(&self) -> F3 {
        self.air + F3::ONE * self.haze
    }
}

/// Tables for air with a certain amount of haze.
pub(super) struct Air {
    haze: f32,
    /// Share of the sunlight that reaches a height, for each angle of the sun.
    passed: Vec<F3>,
    /// Light that was scattered twice or more often.
    again: Vec<F3>,
}

impl Air {
    const TILTS: usize = 96;
    const HEIGHTS: usize = 24;
    const SUNS: usize = 32;
    const LEVELS: usize = 12;
    /// The highest height in the table of light that was scattered more often.
    const HIGH: f32 = 60.0;

    /// Air with this much haze. A clear day has 0.004.
    pub fn new(haze: f32) -> Self {
        let mut air = Self {
            haze,
            passed: Vec::with_capacity(Self::TILTS * Self::HEIGHTS),
            again: Vec::new(),
        };
        let edge = (TOP * TOP - GROUND * GROUND).sqrt();
        for j in 0..Self::HEIGHTS {
            let far = edge * j as f32 / (Self::HEIGHTS - 1) as f32;
            let r = (far * far + GROUND * GROUND).sqrt();
            for i in 0..Self::TILTS {
                let part = i as f32 / (Self::TILTS - 1) as f32;
                let (least, most) = (TOP - r, far + edge);
                let length = least + part * (most - least);
                let cos = (TOP * TOP - r * r - length * length) / (2.0 * r * length).max(1e-3);
                let left = air.left_after(r, cos.clamp(-1.0, 1.0), length);
                air.passed.push(left);
            }
        }
        for j in 0..Self::LEVELS {
            let level = j as f32 / (Self::LEVELS - 1) as f32;
            for i in 0..Self::SUNS {
                let up = 2.0 * i as f32 / (Self::SUNS - 1) as f32 - 1.0;
                let r = GROUND + 0.02 + level * level * Self::HIGH;
                let again = air.scatter_again(r, up);
                air.again.push(again);
            }
        }
        air
    }

    fn here(&self, r: f32) -> Here {
        let height = (r - GROUND).max(0.0);
        let air = AIR * (-height / 8.0).exp();
        let haze = self.haze * (-height / 1.2).exp();
        let ozone = OZONE * (1.0 - (height - 25.0).abs() / 15.0).max(0.0);
        Here {
            air,
            haze,
            lost: air + F3::ONE * (LOST * haze) + ozone,
        }
    }

    fn left_after(&self, r: f32, cos: f32, length: f32) -> F3 {
        const STEPS: usize = 32;
        let step = length / STEPS as f32;
        let mut sum = F3::ZERO;
        for i in 0..STEPS {
            let s = (i as f32 + 0.5) * step;
            sum += self.here((r * r + s * s + 2.0 * r * s * cos).sqrt()).lost * step;
        }
        after(sum)
    }

    /// Share of the sunlight that reaches a height above the ground. `up` is the sine of the sun's
    /// height. The border where the ground hides the sun is as soft as the sun is wide.
    pub fn sunlight(&self, height: f32, up: f32) -> F3 {
        const WIDTH: f32 = 0.0093;
        let r = GROUND + height.max(0.0);
        let far = (r * r - GROUND * GROUND).sqrt();
        let edge = (TOP * TOP - GROUND * GROUND).sqrt();
        let horizon = -far / r;
        let seen = ((up - horizon) / WIDTH + 0.5).clamp(0.0, 1.0);
        if seen <= 0.0 {
            return F3::ZERO;
        }
        let (least, most) = (TOP - r, far + edge);
        let x = (way(r, up.max(horizon), TOP) - least) / (most - least);
        mixed(&self.passed, Self::TILTS, x, far / edge) * seen
    }

    /// Light from all directions that was scattered at least twice before it arrives at a height.
    fn around(&self, height: f32, up: f32) -> F3 {
        let level = (height.max(0.0) / Self::HIGH).sqrt();
        mixed(&self.again, Self::SUNS, 0.5 + 0.5 * up, level)
    }

    /// Follows light through two scatterings, and through all further ones as a geometric series.
    fn scatter_again(&self, r: f32, up: f32) -> F3 {
        const WAYS: usize = 32;
        const STEPS: usize = 12;
        const EARTH: f32 = 0.3;
        let sun = f3((1.0 - up * up).max(0.0).sqrt(), up, 0.0);
        let (mut second, mut share) = (F3::ZERO, F3::ZERO);
        for i in 0..WAYS {
            // Directions that are spread evenly on a ball, along a spiral.
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / WAYS as f32;
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            let d = f3(flat * cos, y, flat * sin);
            let under = r * r * (y * y - 1.0) + GROUND * GROUND;
            let hits = y < 0.0 && under >= 0.0;
            let length = if hits {
                -r * y - under.sqrt()
            } else {
                way(r, y, TOP)
            };
            let mut left = F3::ONE;
            for k in 0..STEPS {
                let part = |k: usize| length * (k as f32 / STEPS as f32).powi(2);
                let (from, to) = (part(k), part(k + 1));
                let s = 0.5 * (from + to);
                let there = (r * r + s * s + 2.0 * r * s * y).sqrt();
                let here = self.here(there);
                let step = after(here.lost * (to - from));
                let filled = divide(F3::ONE - step, here.lost) * left * here.scattered();
                let light = self.sunlight(there - GROUND, (r * up + s * d.dot(sun)) / there);
                second += light * filled * (1.0 / (4.0 * PI));
                share += filled;
                left = left * step;
            }
            if hits {
                let up = ((r * up + length * d.dot(sun)) / GROUND).max(0.0);
                second += left * self.sunlight(0.0, up) * (EARTH / PI * up);
            }
        }
        let each = 1.0 / WAYS as f32;
        divide(second * each, F3::ONE - share * each)
    }

    /// The whole sky for a sun in this direction, seen from the ground.
    pub fn dome(&self, sun: F3) -> Dome {
        let mut parts = Vec::with_capacity(Dome::UP * Dome::AROUND);
        for i in 0..Dome::UP {
            let y = (i as f32 / (Dome::UP - 1) as f32).powi(2);
            let flat = ((1.0 - y * y) * (1.0 - sun.y * sun.y)).max(0.0).sqrt();
            for k in 0..Dome::AROUND {
                let turn = PI * k as f32 / (Dome::AROUND - 1) as f32;
                parts.push(self.along(y, sun.y, y * sun.y + flat * turn.cos()));
            }
        }
        Dome { sun, parts }
    }

    /// Light that arrives along a ray from the ground: from the air and from the haze without the
    /// share of their directions, and what was scattered more often.
    fn along(&self, y: f32, up: f32, to_sun: f32) -> [F3; 3] {
        const STEPS: usize = 32;
        let eye = GROUND + 0.05;
        let length = way(eye, y, TOP);
        let mut sums = [F3::ZERO; 3];
        let mut left = F3::ONE;
        for i in 0..STEPS {
            // Short steps near the eye, where the air is thick.
            let part = |i: usize| length * (i as f32 / STEPS as f32).powi(2);
            let (from, to) = (part(i), part(i + 1));
            let s = 0.5 * (from + to);
            let r = (eye * eye + s * s + 2.0 * eye * s * y).sqrt();
            let here = self.here(r);
            let step = after(here.lost * (to - from));
            let filled = divide(F3::ONE - step, here.lost) * left;
            let up = (eye * up + s * to_sun) / r;
            let light = self.sunlight(r - GROUND, up) * filled;
            sums[0] += here.air * light;
            sums[1] += light * here.haze;
            sums[2] += here.scattered() * self.around(r - GROUND, up) * filled;
            left = left * step;
        }
        sums
    }

    /// Light that is lost per kilometer close to the ground.
    pub fn lost(&self) -> F3 {
        AIR + F3::ONE * (LOST * self.haze)
    }

    /// Share of the light that is left after this many kilometers close to the ground.
    pub fn left(&self, distance: f32) -> F3 {
        after(self.lost() * distance)
    }
}

/// The light of the air from each direction above the horizon.
pub(super) struct Dome {
    sun: F3,
    parts: Vec<[F3; 3]>,
}

impl Dome {
    const UP: usize = 64;
    const AROUND: usize = 33;

    /// Light from a direction. Below the horizon, it is the light of the horizon.
    pub fn look(&self, d: F3) -> F3 {
        let flat = |v: F3| f3(v.x, 0.0, v.z).unit_or(f3(0.0, 0.0, -1.0));
        let turn = flat(d).dot(flat(self.sun)).clamp(-1.0, 1.0).acos();
        let x = turn / PI * (Self::AROUND - 1) as f32;
        let y = d.y.max(0.0).sqrt() * (Self::UP - 1) as f32;
        let i = (y as usize).min(Self::UP - 2);
        let k = (x as usize).min(Self::AROUND - 2);
        let (a, b) = (y - i as f32, x - k as f32);
        let part = |n: usize| {
            let row = |i: usize| {
                let at = i * Self::AROUND + k;
                self.parts[at][n].mix(self.parts[at + 1][n], b)
            };
            row(i).mix(row(i + 1), a)
        };
        let cos = d.dot(self.sun);
        let square = 1.0 + cos * cos;
        let bend = 1.0 + FORWARD * FORWARD - 2.0 * FORWARD * cos;
        let air = 3.0 / (16.0 * PI) * square;
        let haze = 3.0 / (8.0 * PI) * (1.0 - FORWARD * FORWARD) * square
            / ((2.0 + FORWARD * FORWARD) * bend * bend.sqrt());
        part(0) * air + part(1) * haze + part(2)
    }
}
