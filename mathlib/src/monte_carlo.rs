//! Monte Carlo utilities: π estimation and integration over an interval or a box.
//!
//! Uses a deterministic RNG (`XorShift64`) so results are reproducible for a given
//! seed and no optional dependency is required.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

/// A small generator of random numbers (xorshift64), with the same numbers for the same seed.
///
/// It is good for simulations. An attacker can predict it, so never use it for passwords or keys.
///
/// # Examples
///
/// ```
/// use mathlib::monte_carlo::XorShift64;
///
/// let mut random = XorShift64::new(42);
/// assert!((0.0..1.0).contains(&random.uniform01()));
/// ```
#[derive(Clone, Debug)]
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    /// Starts at a seed. A seed of 0 counts as 1.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    /// Starts at another place every time.
    #[must_use]
    pub fn unseeded() -> Self {
        // The standard library gives each new hash map other random keys.
        Self::new(RandomState::new().hash_one(0))
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let x = self.state;
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        x
    }

    /// Uniform [0, 1) from 53-bit fraction.
    #[allow(clippy::cast_precision_loss)]
    pub fn uniform01(&mut self) -> f64 {
        const INV_2_53: f64 = 1.0 / 9_007_199_254_740_992.0; // 2^53
        (self.next_u64() >> 11) as f64 * INV_2_53
    }

    /// Uniform in [low, high).
    pub fn uniform_in_range(&mut self, low: f64, high: f64) -> f64 {
        low + self.uniform01() * (high - low)
    }
}

/// Estimates π by Monte Carlo: unit circle in [-1, 1]².
///
/// Samples `n_samples` points uniformly in the square [-1, 1]² and counts
/// how many fall inside the unit circle (x² + y² ≤ 1). The ratio of area
/// circle/square is π/4, so π ≈ 4 × (hits / `n_samples`).
///
/// With the `simd` feature, the inside-circle check is vectorized (4 samples per step).
///
/// # Examples
///
/// ```
/// let pi_est = mathlib::estimate_pi(42, 100_000);
/// assert!((pi_est - std::f64::consts::PI).abs() < 0.05);
/// ```
///
/// # Panics
///
/// Panics if `n_samples` is 0.
#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn estimate_pi(seed: u64, n_samples: u64) -> f64 {
    assert!(n_samples > 0, "n_samples must be positive");
    let n = n_samples as f64;

    #[cfg(feature = "simd")]
    {
        use crate::cpu::x4::f64x4;
        let mut rng = XorShift64::new(seed);
        let mut sum = 0.0_f64;
        let chunks = (n_samples as usize) / 4;
        for _ in 0..chunks {
            let x = f64x4::new([
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
            ]);
            let y = f64x4::new([
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
                rng.uniform_in_range(-1.0, 1.0),
            ]);
            let d = x * x + y * y;
            let d_arr = d.to_array();
            for v in d_arr {
                if v <= 1.0 {
                    sum += 1.0;
                }
            }
        }
        for _ in (chunks * 4)..(n_samples as usize) {
            let x = rng.uniform_in_range(-1.0, 1.0);
            let y = rng.uniform_in_range(-1.0, 1.0);
            if x * x + y * y <= 1.0 {
                sum += 1.0;
            }
        }
        return 4.0 * sum / n;
    }

    #[cfg(not(feature = "simd"))]
    {
        let mut rng = XorShift64::new(seed);
        let mut inside = 0u64;
        for _ in 0..n_samples {
            let x = rng.uniform_in_range(-1.0, 1.0);
            let y = rng.uniform_in_range(-1.0, 1.0);
            if x * x + y * y <= 1.0 {
                inside += 1;
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let in_f = inside as f64;
        4.0 * in_f / n
    }
}

/// Whether a point is in the ball with the radius 1 around the origin. In 2D, that is a disk.
///
/// # Examples
///
/// ```
/// use mathlib::monte_carlo::in_ball;
///
/// assert!(in_ball(&[0.6, 0.8]) && !in_ball(&[0.6, 0.8, 0.1]));
/// ```
#[must_use]
pub fn in_ball(point: &[f64]) -> bool {
    point.iter().map(|x| x * x).sum::<f64>() <= 1.0
}

/// One random point of a [`MonteCarlo`] run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample<const D: usize> {
    /// Where it is.
    pub point: [f64; D],
    /// The value of the function there.
    pub value: f64,
}

/// The integral of a function over a box with `D` sides, one random point after the other.
///
/// It is an endless iterator over the points. The estimate gets better the longer it runs, and the same
/// seed always gives the same points.
///
/// # Examples
///
/// ```
/// use mathlib::monte_carlo::{MonteCarlo, in_ball};
///
/// // The volume of a ball is 4π/3.
/// let inside = |p: &[f64; 3]| f64::from(u8::from(in_ball(p)));
/// let mut run = MonteCarlo::new(inside, [-1.0; 3], [1.0; 3], 7);
/// run.by_ref().take(100_000).for_each(drop);
/// let volume = 4.0 * std::f64::consts::PI / 3.0;
/// assert!((run.estimate() - volume).abs() < 4.0 * run.error());
/// ```
#[derive(Clone, Debug)]
pub struct MonteCarlo<const D: usize, F> {
    f: F,
    low: [f64; D],
    high: [f64; D],
    random: XorShift64,
    count: u64,
    sum: f64,
    squares: f64,
}

impl<const D: usize, F: Fn(&[f64; D]) -> f64> MonteCarlo<D, F> {
    /// Starts without any point. The box goes from `low` to `high`.
    #[must_use]
    pub fn new(f: F, low: [f64; D], high: [f64; D], seed: u64) -> Self {
        Self {
            f,
            low,
            high,
            random: XorShift64::new(seed),
            count: 0,
            sum: 0.0,
            squares: 0.0,
        }
    }

    /// Points so far.
    #[must_use]
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The average value of the function so far.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn average(&self) -> f64 {
        self.sum / self.count as f64
    }

    fn volume(&self) -> f64 {
        self.low
            .iter()
            .zip(&self.high)
            .map(|(a, b)| b - a)
            .product()
    }

    /// The integral: the size of the box times the average value. It is `NaN` before the first point.
    #[must_use]
    pub fn estimate(&self) -> f64 {
        self.volume() * self.average()
    }

    /// The standard error of the estimate. With many points, the truth is closer than this in about 68% of
    /// all runs, and closer than twice this in about 95%. It is `NaN` before the second point.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn error(&self) -> f64 {
        let n = self.count as f64;
        let variance = (self.squares - self.sum * self.sum / n).max(0.0) / (n - 1.0);
        self.volume() * (variance / n).sqrt()
    }
}

impl<const D: usize, F: Fn(&[f64; D]) -> f64> Iterator for MonteCarlo<D, F> {
    type Item = Sample<D>;

    fn next(&mut self) -> Option<Self::Item> {
        let (low, high) = (self.low, self.high);
        let point = std::array::from_fn(|i| self.random.uniform_in_range(low[i], high[i]));
        let value = (self.f)(&point);
        self.count += 1;
        self.sum += value;
        self.squares += value * value;
        Some(Sample { point, value })
    }
}

/// The integral over a box from a regular grid instead of random points: the function is asked in the
/// middle of `per_side`<sup>D</sup> equal cells.
///
/// The work grows very fast with the number of sides `D`. This is here to compare it with
/// [`MonteCarlo`].
///
/// # Panics
///
/// If `per_side` is 0.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn integrate_grid<const D: usize>(
    f: impl Fn(&[f64; D]) -> f64,
    low: [f64; D],
    high: [f64; D],
    per_side: usize,
) -> f64 {
    assert!(per_side > 0, "a grid needs at least one cell");
    let side: [f64; D] = std::array::from_fn(|i| (high[i] - low[i]) / per_side as f64);
    let mut cell = [0; D];
    let mut sum = 0.0;
    loop {
        sum += f(&std::array::from_fn(|i| {
            low[i] + (cell[i] as f64 + 0.5) * side[i]
        }));
        // Count on like a mileage counter.
        let Some(turn) = cell.iter().position(|&c| c + 1 < per_side) else {
            break;
        };
        cell[..turn].fill(0);
        cell[turn] += 1;
    }
    sum * side.iter().product::<f64>()
}

/// Estimates ∫ₐᵇ f(x) dx by Monte Carlo with uniform sampling in [a, b].
///
/// Returns (b - a) × (1/n) × Σ f(xᵢ) where xᵢ are uniform in [a, b].
/// Same seed and n yield the same result.
///
/// # Examples
///
/// ```
/// // ∫₀¹ x² dx = 1/3
/// let integral = mathlib::integrate_1d(|x| x * x, 0.0, 1.0, 100_000, 123);
/// assert!((integral - 1.0 / 3.0).abs() < 0.02);
/// ```
///
/// # Panics
///
/// Panics if `n_samples` is 0.
#[must_use]
pub fn integrate_1d(f: impl Fn(f64) -> f64, a: f64, b: f64, n_samples: u64, seed: u64) -> f64 {
    assert!(n_samples > 0, "n_samples must be positive");
    let mut run = MonteCarlo::new(|x: &[f64; 1]| f(x[0]), [a], [b], seed);
    for _ in 0..n_samples {
        run.next();
    }
    run.estimate()
}
