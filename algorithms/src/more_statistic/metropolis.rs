//! Metropolis sampling: random points from any shape that you can evaluate.
//!
//! The walk proposes a random step. Uphill it always goes, and downhill only sometimes. This is a
//! Markov chain that is built backwards: its stationary distribution is known, and the rule for
//! the jumps follows from it. The density may have any scale, because only ratios count.
//!
//! Metropolis, Rosenbluth, Rosenbluth, Teller and Teller, *Equation of State Calculations by Fast
//! Computing Machines*, 1953.

use super::Pcg32;
use super::distributions::normal;

/// One step of the walk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Proposal<const N: usize> {
    /// Where the walk wanted to go.
    pub to: [f64; N],
    /// The density there, divided by the density at the old place.
    pub ratio: f64,
    /// Whether it went there. Otherwise it stays, and the old place counts once more.
    pub accepted: bool,
}

/// Proposes a normal step with the standard deviation `reach`, and moves `at` if it is accepted.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::{metropolis::metropolis_step, Pcg32};
///
/// // A bell curve without the factor in front.
/// let density = |x: &[f64; 1]| (-0.5 * x[0] * x[0]).exp();
/// let mut random = Pcg32::new(1);
/// let mut at = [0.0];
/// let mut near = 0;
/// for _ in 0..10_000 {
///     metropolis_step(density, &mut at, 2.0, &mut random);
///     near += u32::from(at[0].abs() < 1.0);
/// }
/// assert!((6500..7100).contains(&near)); // about 68%
/// ```
pub fn metropolis_step<const N: usize>(
    density: impl Fn(&[f64; N]) -> f64,
    at: &mut [f64; N],
    reach: f64,
    random: &mut Pcg32,
) -> Proposal<N> {
    let to = at.map(|x| normal(random, x, reach));
    let ratio = density(&to) / density(at);
    let accepted = random.unit() < ratio;
    if accepted {
        *at = to;
    }
    Proposal {
        to,
        ratio,
        accepted,
    }
}
