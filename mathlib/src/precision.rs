//! What `f32` and `f64` can hold, and three places where the difference shows.
//!
//! Both store a number as sign, exponent and fraction, like 1.0110₂ · 2⁵. The fraction has 23 bits in
//! `f32` and 52 in `f64`, so neighboring numbers are a **gap** apart that grows with the number.
//!
//! - [`rim`]: a wheel far away from the origin of the world.
//! - [`FrameClock`]: a clock that adds the length of a frame again and again.
//! - [`EarthDrop`]: the difference of two numbers that are almost equal.
//!
//! Reference: D. Goldberg, "What Every Computer Scientist Should Know About Floating-Point
//! Arithmetic", ACM Computing Surveys 23(1), 1991, <https://doi.org/10.1145/103162.103163>.

use crate::summation::KahanSum;
use std::f64::consts::TAU;

/// Distance from `x` to the next greater `f32`.
#[must_use]
pub fn gap_f32(x: f32) -> f32 {
    x.next_up() - x
}

/// Distance from `x` to the next greater `f64`.
#[must_use]
pub fn gap_f64(x: f64) -> f64 {
    x.next_up() - x
}

/// Points on the rim of a wheel whose center is `distance` east and north of the origin, as seen
/// from the center: `[x, y]` for each point.
///
/// The positions in the world are stored as `f32` if `single` is true. Turning and the way back to
/// the center are computed with `f64`, so all of the error comes from storing the position.
#[must_use]
pub fn rim(distance: f64, radius: f64, turn: f64, points: usize, single: bool) -> Vec<[f64; 2]> {
    let store = |x: f64| if single { f64::from(x as f32) } else { x };
    (0..points)
        .map(|i| {
            let angle = turn + TAU * i as f64 / points as f64;
            [angle.cos(), angle.sin()].map(|share| store(distance + radius * share) - distance)
        })
        .collect()
}

/// Clocks of a program that draws `rate` frames per second and adds the length of a frame each time.
#[derive(Clone, Copy, Debug)]
pub struct FrameClock {
    rate: u32,
    frames: u64,
    single: f32,
    corrected: KahanSum<f32>,
}

impl FrameClock {
    /// Clocks at zero.
    ///
    /// # Panics
    ///
    /// Panics if `rate` is 0.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        assert!(rate > 0, "a clock needs frames");
        Self {
            rate,
            frames: 0,
            single: 0.0,
            corrected: KahanSum::new(0.0),
        }
    }

    /// Draws some frames.
    pub fn advance(&mut self, frames: u32) {
        let length = 1.0 / self.rate as f32;
        for _ in 0..frames {
            self.single += length;
            self.corrected.add(length);
        }
        self.frames += u64::from(frames);
    }

    /// The right time in seconds: the number of frames divided by the rate.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate)
    }

    /// What the clock shows that adds up in `f32`, in seconds.
    #[must_use]
    pub fn single(&self) -> f32 {
        self.single
    }

    /// What the clock shows that adds up in `f32` with Kahan summation, in seconds.
    #[must_use]
    pub fn corrected(&self) -> f32 {
        self.corrected.value()
    }
}

/// How far the ground of a round Earth falls below a flat line of the length `way`, in meters:
/// R·(1 - cos(way/R)).
///
/// For a short way the cosine is almost 1, and the difference keeps only the digits that rounding
/// left over (**cancellation**). The same value is 2R·sin²(way/2R), without a difference.
#[derive(Clone, Copy, Debug)]
pub struct EarthDrop {
    /// Computed as a difference in `f32`.
    pub single: f32,
    /// Computed as a difference in `f64`.
    pub double: f64,
    /// Computed without a difference, in `f32`.
    pub rewritten: f32,
}

impl EarthDrop {
    /// Mean radius of the Earth, in meters.
    pub const RADIUS: f64 = 6.371e6;

    /// The three results for a way in meters.
    #[must_use]
    pub fn new(way: f64) -> Self {
        let radius = Self::RADIUS as f32;
        let angle = way as f32 / radius;
        Self {
            single: radius * (1.0 - angle.cos()),
            double: Self::RADIUS * (1.0 - (way / Self::RADIUS).cos()),
            rewritten: 2.0 * radius * (angle / 2.0).sin().powi(2),
        }
    }
}
