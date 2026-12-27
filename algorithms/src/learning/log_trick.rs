//! The slope of an average, from samples alone.
//!
//! Someone throws darts at a line and gets a reward for each place, but does not know the rule. The
//! places are random, with a bell curve around the aim. Which way should the aim move, so that the
//! mean reward grows? Every single throw can answer: if the aim moves toward the place where the
//! dart landed, this place gets more likely. So let each throw pull the aim, as strongly as its
//! reward. On average, the pulls are exactly the slope of the mean reward.
//!
//! This works because the slope of a chance is the chance times the slope of its logarithm. So an
//! average over the slopes of all chances becomes an average over throws, and an average over throws
//! can be measured. All policy gradients rest on this.
//!
//! R. Williams, "Simple statistical gradient-following algorithms for connectionist reinforcement
//! learning", Machine Learning 8, 1992, section 6 for the bell curve.

use crate::more_statistic::{Pcg32, distributions::normal};

/// One throw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Throw {
    /// Where it landed.
    pub place: f64,
    /// What it earned.
    pub reward: f64,
    /// How strongly it pulls the aim, to the right if positive.
    pub pull: f64,
}

/// How the logarithm of the bell curve at `place` changes if the middle moves.
///
/// It points from the middle to the place, and it grows with the distance.
#[must_use]
pub fn log_slope(place: f64, aim: f64, spread: f64) -> f64 {
    (place - aim) / (spread * spread)
}

/// Throws some darts. The mean of their pulls is a guess for the slope of the mean reward.
///
/// The `baseline` is taken off every reward before it pulls. It does not change the mean pull,
/// because without rewards the pulls to both sides cancel. But a good one makes all pulls smaller.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::learning::log_trick::throws;
///
/// // The reward is the place itself, so the mean reward grows as fast as the aim: slope 1.
/// let darts = throws(|place| place, 2.0, 0.5, 2.0, 10_000, &mut Pcg32::new(1));
/// let mean = darts.iter().map(|dart| dart.pull).sum::<f64>() / 10_000.0;
/// assert!((mean - 1.0).abs() < 0.03);
/// ```
pub fn throws(
    reward: impl Fn(f64) -> f64,
    aim: f64,
    spread: f64,
    baseline: f64,
    count: usize,
    random: &mut Pcg32,
) -> Vec<Throw> {
    (0..count)
        .map(|_| {
            let place = normal(random, aim, spread);
            let reward = reward(place);
            let pull = (reward - baseline) * log_slope(place, aim, spread);
            Throw {
                place,
                reward,
                pull,
            }
        })
        .collect()
}

/// The mean reward and its slope, by adding up all places. This needs the rule of the rewards.
#[must_use]
pub fn exact(reward: impl Fn(f64) -> f64, aim: f64, spread: f64) -> (f64, f64) {
    const PARTS: i32 = 2000;
    let (mut total, mut mean, mut slope) = (0.0, 0.0, 0.0);
    for i in 0..=PARTS {
        // Beyond eight times the spread, nothing ever lands.
        let place = aim + spread * 8.0 * f64::from(2 * i - PARTS) / f64::from(PARTS);
        let far = (place - aim) / spread;
        let chance = (-0.5 * far * far).exp();
        total += chance;
        mean += chance * reward(place);
        slope += chance * reward(place) * log_slope(place, aim, spread);
    }
    (mean / total, slope / total)
}
