//! A plain with rows of hills behind it, and the light on them.

use super::clouds::noise;
use super::presets::{layers, smooth};
use crate::images::noise::ridges;
use crate::rendering::float3::{F3, f3};
use std::f32::consts::{PI, TAU};

/// Places around the horizon at which the hills are known.
pub(super) const COLUMNS: usize = 4096;
/// Places around the horizon at which the light of the haze is known.
const HAZE: usize = 256;
/// The eye is this many kilometers above the plain.
const EYE: f32 = 0.05;
/// Share of the light that mist hides at the foot of the closest hills, and how high it reaches there.
const MIST: f32 = 0.3;
const DEEP: f32 = 0.011;

/// A row of hills around the horizon.
pub(super) struct Hills {
    /// Hills around the horizon, more or less.
    pub count: f32,
    /// Lowest and highest place, as the tangent of the angle above the horizon.
    pub low: f32,
    pub high: f32,
    /// Sharp ridges, or round tops.
    pub sharp: bool,
    pub seed: u32,
    /// Distance in kilometers.
    pub far: f32,
    pub color: F3,
}

impl Hills {
    fn top(&self, turn: f32) -> f32 {
        let ((sin, cos), r) = (turn.sin_cos(), self.count / TAU);
        let (x, z) = (r * sin + 31.7, 12.3 - r * cos);
        let shape = if self.sharp {
            let shape = ridges(f64::from(x), f64::from(z), self.seed, 8, 0.5) as f32;
            smooth(0.25, 0.95, shape)
        } else {
            0.5 + 0.8 * layers(x, z, self.seed, 8)
        };
        self.low + (self.high - self.low) * shape
    }
}

/// What the land is made of, and the light on it.
pub(super) struct Surroundings {
    /// From near to far.
    pub hills: Vec<Hills>,
    /// Color of the plain.
    pub plain: F3,
    pub sun: F3,
    /// Light on a surface that faces the sun, and light from the sky on the ground.
    pub direct: F3,
    pub sky: F3,
    /// Light that the air loses per kilometer.
    pub lost: F3,
    /// Changes all colors, like the settings of a camera.
    pub tint: F3,
}

/// Hills with all that does not depend on the height of a ray.
struct Row {
    tops: Vec<f32>,
    high: f32,
    far: f32,
    /// Their light from the sun, if they face it, and from the sky.
    sun: F3,
    sky: F3,
}

/// The land in front of a sky.
pub(super) struct Land {
    rows: Vec<Row>,
    /// Light of the plain close to the eye and where it ends.
    plain: F3,
    edge: F3,
    end: f32,
    lost: F3,
    haze: Vec<F3>,
    sun: F3,
    mist: f32,
}

/// The two entries next to a part of the way around the horizon, and the share of the second one.
pub(super) fn neighbors(part: f32, count: usize) -> (usize, usize, f32) {
    let x = part.rem_euclid(1.0) * count as f32 + count as f32 - 0.5;
    let left = x.floor();
    let first = left as usize % count;
    (first, (first + 1) % count, x - left)
}

impl Land {
    /// `haze` is the light of the air just above the horizon.
    pub fn new(of: Surroundings, haze: impl Fn(F3) -> F3) -> Self {
        let turn = |x: usize, count: usize| TAU * ((x as f32 + 0.5) / count as f32 - 0.5);
        let around = |x| {
            let (sin, cos) = turn(x, HAZE).sin_cos();
            haze(f3(sin, 0.0, -cos)) * of.tint
        };
        let first = of.hills.first();
        let rows = of.hills.iter().map(|hills| {
            let tops: Vec<f32> = (0..COLUMNS).map(|x| hills.top(turn(x, COLUMNS))).collect();
            Row {
                high: tops.iter().copied().fold(0.0, f32::max),
                tops,
                far: hills.far,
                sun: hills.color * of.direct * of.tint * (1.0 / PI),
                sky: hills.color * of.sky * of.tint * (0.8 / PI),
            }
        });
        let light = (of.direct * of.sun.y.max(0.0) + of.sky) * of.tint * (1.0 / PI);
        let edge = first.map_or(of.plain, |hills| hills.color);
        Self {
            plain: of.plain * light,
            edge: of.plain.mix(edge, 0.6) * light,
            end: first.map_or(200.0, |hills| hills.far),
            lost: of.lost,
            haze: (0..HAZE).map(around).collect(),
            sun: of.sun,
            // Without the sun, it is dark at the foot of the hills, and mist does not glow.
            mist: MIST * smooth(-0.1, 0.05, of.sun.y),
            rows: rows.collect(),
        }
    }

    fn left(&self, far: f32) -> F3 {
        let part = |lost: f32| (-lost * far).exp();
        f3(part(self.lost.x), part(self.lost.y), part(self.lost.z))
    }

    fn haze(&self, part: f32) -> F3 {
        let (a, b, share) = neighbors(part, HAZE);
        self.haze[a].mix(self.haze[b], share)
    }

    /// How much higher the hills get per radian to the right.
    fn slope(tops: &[f32], column: usize) -> f32 {
        const STEP: usize = 3;
        let at = |x: usize| tops[x % COLUMNS];
        (at(column + STEP) - at(column + COLUMNS - STEP))
            * (COLUMNS as f32 / (2 * STEP) as f32 / TAU)
    }

    /// The light from a direction below the tops of the hills, or nothing above them.
    pub fn look(&self, d: F3) -> Option<F3> {
        let flat = (1.0 - d.y * d.y).max(1e-6).sqrt();
        let up = d.y / flat;
        if self.rows.iter().all(|row| up >= row.high) && up >= 0.0 {
            return None;
        }
        let turn = d.x.atan2(-d.z);
        let part = 0.5 + turn / TAU;
        let seen = |light: F3, far: f32, mist: f32| {
            let left = self.left(far) * (1.0 - mist);
            Some(light * left + self.haze(part) * (F3::ONE - left))
        };
        let foot = -EYE / self.end;
        if up < foot || self.rows.is_empty() {
            let far = (EYE / (-up).max(1e-5)).min(self.end);
            let share = smooth(0.4 * self.end, self.end, far);
            let mist = self.mist * smooth(0.2 * self.end, self.end, far);
            return seen(self.plain.mix(self.edge, share), far, mist);
        }
        let (a, b, share) = neighbors(part, COLUMNS);
        let top = |row: &&Row| up < row.tops[a] + (row.tops[b] - row.tops[a]) * share;
        let row = self.rows.iter().find(top)?;
        let rough = noise().at([3.0 * turn, 9.0 * up, 0.2]) - 0.5;
        let fine = noise().at([11.0 * turn, 40.0 * up, 0.7]) - 0.5;
        let right = f3(-d.z, 0.0, d.x) * (1.0 / flat);
        // The slope of the top says less and less about places further down.
        let top = row.tops[a] + (row.tops[b] - row.tops[a]) * share;
        let slope = Self::slope(&row.tops, a) * (-30.0 * (top - up)).exp();
        let normal = right * (-slope - 1.2 * rough) + f3(0.0, 1.0, 0.0);
        let facing = (normal - d * 0.7).unit().dot(self.sun).max(0.0);
        let light = (row.sun * facing + row.sky) * (1.0 + 0.5 * rough + 0.35 * fine);
        let is_near = row.far <= self.end;
        let mist = if is_near {
            self.mist * ((foot - up) / DEEP).exp()
        } else {
            0.0
        };
        seen(light, row.far, mist)
    }

    pub fn ground(&self, scale: f32) -> Ground {
        let mut ridges: Vec<[f32; 4]> = Vec::with_capacity(COLUMNS * (2 * self.rows.len() + 1));
        let texel = |light: F3, last: f32| {
            let [r, g, b] = (light * scale).into();
            [r, g, b, last]
        };
        let haze = |x: usize| self.haze((x as f32 + 0.5) / COLUMNS as f32);
        for row in &self.rows {
            let left = self.left(row.far);
            ridges.extend((0..COLUMNS).map(|x| {
                let light = row.sky * left + haze(x) * (F3::ONE - left);
                texel(light, row.tops[x])
            }));
            ridges.extend((0..COLUMNS).map(|x| texel(row.sun * left, Self::slope(&row.tops, x))));
        }
        ridges.extend((0..COLUMNS).map(|x| texel(haze(x), 0.0)));
        Ground {
            columns: COLUMNS,
            hills: self.rows.len(),
            ridges,
            plain: (self.plain * scale).into(),
            edge: (self.edge * scale).into(),
            end: self.end,
            lost: self.lost.into(),
            eye: EYE,
            mist: [self.mist, DEEP],
        }
    }
}

/// The land of a sky for renderers that draw it for each pixel of the screen, so that its borders
/// stay sharp.
///
/// The place in a row of `ridges` is `u` of [`place_of`](super::place_of), and heights are tangents
/// of the angle above the horizon.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    /// Places around the horizon in each row of `ridges`.
    pub columns: usize,
    /// Rows of hills.
    pub hills: usize,
    /// Two rows for each row of hills, from near to far, and one row for the light of the haze at the
    /// horizon. The first of two has the light without the sun and the height of the top, the second
    /// one the light of the sun on a surface that faces it and the slope of the top.
    pub ridges: Vec<[f32; 4]>,
    /// Light of the plain close to the eye.
    pub plain: [f32; 3],
    /// Light of the plain where it ends.
    pub edge: [f32; 3],
    /// Kilometers to the end of the plain.
    pub end: f32,
    /// Light that the air loses per kilometer.
    pub lost: [f32; 3],
    /// Kilometers from the eye down to the plain. The closest hills begin where it ends.
    pub eye: f32,
    /// Share of the light that mist hides where they begin, and how high it reaches, as a tangent.
    pub mist: [f32; 2],
}
