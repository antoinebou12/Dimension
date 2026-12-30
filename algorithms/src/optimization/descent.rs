//! Gradient descent, plain and with momentum: walking downhill with nothing but the slope.
//!
//! The slope tells the steepest way up, so each step goes the other way, as far as the slope times
//! a rate. In a narrow valley this is slow: the rate has to be small for the steep walls, and then
//! the flat floor takes forever. Momentum keeps a part of the last step, so that steps along the
//! valley add up and steps across it cancel. [`adam`](super::adam) gives each unknown its own step
//! length.
//!
//! All functions change the unknowns in place, and one step costs O(n) for `n` unknowns. That is
//! why neural networks with billions of unknowns learn this way.
//!
//! Sources:
//! - G. Goh, "Why Momentum Really Works", Distill, 2017, for the limits and the best rates on a
//!   bowl.
//! - B. Polyak, "Some Methods of Speeding up the Convergence of Iteration Methods", 1964, for
//!   momentum.

/// One step of gradient descent: `x ← x − rate · slope`.
///
/// On a bowl whose steepest curvature is `L`, the walk settles for every rate below `2 / L` and
/// flies away for every rate above it.
///
/// # Panics
/// If the slope does not have a number for each unknown, as in the methods below.
///
/// # Examples
/// ```
/// use algorithms::optimization::descent::descend;
///
/// // The lowest point of (x − 3)² has the slope 2 (x − 3) = 0.
/// let mut x = [0.0];
/// for _ in 0..50 {
///     let slope = [2.0 * (x[0] - 3.0)];
///     descend(&mut x, &slope, 0.3);
/// }
/// assert!((x[0] - 3.0).abs() < 1e-12);
/// ```
pub fn descend(place: &mut [f64], slope: &[f64], rate: f64) {
    assert_eq!(place.len(), slope.len(), "one slope for each unknown");
    for (x, s) in place.iter_mut().zip(slope) {
        *x -= rate * s;
    }
}

/// The best rate for a bowl whose curvature lies between `least` and `most`, and the factor by
/// which the distance to the lowest point shrinks in each step.
#[must_use]
pub fn best_rate(least: f64, most: f64) -> (f64, f64) {
    (2.0 / (least + most), (most - least) / (most + least))
}

/// The best rate and the best `keep` for [`Momentum`] on the same bowl, and the factor by which the
/// distance shrinks in each step after some time.
#[must_use]
pub fn best_momentum(least: f64, most: f64) -> (f64, f64, f64) {
    let (a, b) = (least.sqrt(), most.sqrt());
    let factor = (b - a) / (b + a);
    ((2.0 / (a + b)).powi(2), factor * factor, factor)
}

/// Gradient descent that keeps a part of its last step, like a heavy ball.
#[derive(Debug, Clone, PartialEq)]
pub struct Momentum {
    /// The part that stays, from 0 to just below 1. Zero is plain gradient descent.
    pub keep: f64,
    speed: Vec<f64>,
}

impl Momentum {
    /// Starts at rest, with one speed for each of `size` unknowns.
    #[must_use]
    pub fn new(size: usize, keep: f64) -> Self {
        Self {
            keep,
            speed: vec![0.0; size],
        }
    }

    /// One step: `speed ← keep · speed + slope`, then `x ← x − rate · speed`.
    pub fn step(&mut self, place: &mut [f64], slope: &[f64], rate: f64) {
        assert_eq!(slope.len(), self.speed.len(), "one slope for each unknown");
        for (speed, s) in self.speed.iter_mut().zip(slope) {
            *speed = self.keep * *speed + s;
        }
        descend(place, &self.speed, rate);
    }
}
