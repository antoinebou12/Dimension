//! Implicit steps of time: the new state is found from the slope at the end of the step.
//!
//! An explicit method goes in the direction of the slope that it knows. If something reacts much
//! faster than the step is long (a *stiff* equation), it shoots over the goal, comes back even
//! farther on the other side, and explodes. An implicit method asks instead: from which new state
//! would the slope lead back to the old ones? That is an equation, and Newton's method solves it.
//!
//! *BDF2* draws a parabola through the last two states and the new one, and its slope at the end has
//! to fit. So it remembers one more state than implicit Euler (BDF1), and its error falls with the
//! square of the step instead of the step. The first step has no past and is done with BDF1.
//!
//! C. F. Curtiss and J. O. Hirschfelder, *Integration of stiff equations*, 1952. E. Hairer and
//! G. Wanner, *Solving Ordinary Differential Equations II*, 1996.

use super::integrators::Stuck;
use crate::linear::solve_in_place;

/// Newton stops when a correction is smaller than this part of the state.
const CLOSE: f64 = 1e-12;
/// It gives up after this many corrections.
const MOST: usize = 25;

/// How fast the numbers of a state change.
pub trait Law<const N: usize> {
    /// The slope at a time and a state.
    fn slope(&self, time: f64, state: &[f64; N]) -> [f64; N];

    /// How each slope (row) changes with each number of the state (column). Tries it out if a law
    /// does not have a formula.
    fn jacobian(&self, time: f64, state: &[f64; N]) -> [[f64; N]; N] {
        let mut out = [[0.0; N]; N];
        for column in 0..N {
            let reach = 1e-6 * (1.0 + state[column].abs());
            let at = |way: f64| {
                let mut state = *state;
                state[column] += way;
                self.slope(time, &state)
            };
            let [low, high] = [at(-reach), at(reach)];
            for row in 0..N {
                out[row][column] = (high[row] - low[row]) / (2.0 * reach);
            }
        }
        out
    }
}

/// An implicit rule for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Implicit Euler: one old state. Error ∝ step.
    Bdf1,
    /// The mean of the slope at the start and at the end. Error ∝ step², but it does not damp fast
    /// changes: they flip their sign in each step.
    Trapezoid,
    /// Two old states. Error ∝ step², and fast changes die out.
    Bdf2,
}

/// What a step did.
#[derive(Debug, Clone, PartialEq)]
pub struct Step<const N: usize> {
    /// The share of the last state and of the one before in [`known`](Self::known).
    pub shares: [f64; 2],
    /// The part of the new state that follows from the past.
    pub known: [f64; N],
    /// The new state is `known + reach · slope at the end`, with the reach in seconds.
    pub reach: f64,
    /// The first guess, and then the one after each correction. The last one is the new state.
    pub guesses: Vec<[f64; N]>,
}

impl<const N: usize> Step<N> {
    /// What is left of the equation for a guess: zero for the right state.
    pub fn rest(&self, law: &impl Law<N>, time: f64, guess: &[f64; N]) -> [f64; N] {
        let slope = law.slope(time, guess);
        std::array::from_fn(|i| guess[i] - self.known[i] - self.reach * slope[i])
    }
}

/// Goes through time with one of the rules.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::bdf2::{Law, Rule, Solver};
///
/// // Something that follows the cosine a thousand times faster than the steps.
/// struct Fast;
/// impl Law<1> for Fast {
///     fn slope(&self, time: f64, [y]: &[f64; 1]) -> [f64; 1] {
///         [-1e5 * (y - time.cos())]
///     }
/// }
/// let mut solver = Solver::new(Rule::Bdf2, 0.0, [1.0]);
/// for _ in 0..100 {
///     solver.step(&Fast, 0.01)?;
/// }
/// assert!((solver.state[0] - 1.0_f64.cos()).abs() < 1e-4);
/// # Ok::<(), algorithms::mechanics::integrators::Stuck>(())
/// ```
#[derive(Debug, Clone)]
pub struct Solver<const N: usize> {
    /// The rule for the next step.
    pub rule: Rule,
    /// The time in seconds.
    pub time: f64,
    /// The state at this time.
    pub state: [f64; N],
    /// The state before, and how many seconds ago it was.
    pub before: Option<([f64; N], f64)>,
}

impl<const N: usize> Solver<N> {
    /// Starts at a time and a state, without a past.
    #[must_use]
    pub fn new(rule: Rule, time: f64, state: [f64; N]) -> Self {
        Self {
            rule,
            time,
            state,
            before: None,
        }
    }

    /// The shares of the old states, the reach, and the first guess.
    fn plan(&self, law: &impl Law<N>, step: f64) -> Step<N> {
        let now = self.state;
        let (shares, reach, known) = match (self.rule, self.before) {
            (Rule::Trapezoid, _) => {
                let slope = law.slope(self.time, &now);
                let half = std::array::from_fn(|i| now[i] + 0.5 * step * slope[i]);
                ([1.0, 0.0], 0.5 * step, half)
            }
            (Rule::Bdf2, Some((before, gone))) => {
                // From the slope of the parabola. With equal steps, it is 4/3, -1/3 and 2/3.
                let ratio = step / gone;
                let whole = 1.0 + 2.0 * ratio;
                let shares = [(1.0 + ratio).powi(2) / whole, -ratio * ratio / whole];
                let known = std::array::from_fn(|i| shares[0] * now[i] + shares[1] * before[i]);
                (shares, step * (1.0 + ratio) / whole, known)
            }
            _ => ([1.0, 0.0], step, now),
        };
        // Goes straight on through the last two states.
        let guess = self.before.map_or(now, |(before, gone)| {
            std::array::from_fn(|i| now[i] + step / gone * (now[i] - before[i]))
        });
        Step {
            shares,
            known,
            reach,
            guesses: vec![guess],
        }
    }

    /// Does one step. Its length in seconds may change from step to step, but for BDF2 at most by a
    /// factor of 2.4.
    ///
    /// # Errors
    ///
    /// [`Stuck`] if Newton's method does not find the new state. Try a shorter step then.
    pub fn step(&mut self, law: &impl Law<N>, step: f64) -> Result<Step<N>, Stuck> {
        let stuck = Stuck { time: self.time };
        let end = self.time + step;
        let mut plan = self.plan(law, step);
        let mut guess = plan.guesses[0];
        loop {
            let mut change = plan.rest(law, end, &guess).map(|x| -x);
            let slopes = law.jacobian(end, &guess);
            let mut matrix: Vec<f64> = slopes.iter().flatten().map(|x| -plan.reach * x).collect();
            matrix.iter_mut().step_by(N + 1).for_each(|x| *x += 1.0);
            solve_in_place(&mut matrix, &mut change).map_err(|_| stuck)?;
            for (x, change) in guess.iter_mut().zip(change) {
                *x += change;
            }
            plan.guesses.push(guess);
            let done = |(x, change): (&f64, &f64)| change.abs() <= CLOSE * (1.0 + x.abs());
            if guess.iter().zip(&change).all(done) {
                break;
            }
            if plan.guesses.len() > MOST {
                return Err(stuck);
            }
        }
        self.before = Some((self.state, step));
        (self.time, self.state) = (end, guess);
        Ok(plan)
    }
}

/// The exponent with which errors fall when the steps get shorter: the slope of the best line
/// through both logarithms.
///
/// ```
/// use algorithms::mechanics::bdf2::order;
///
/// assert!((order(&[0.1, 0.2, 0.4], &[0.03, 0.12, 0.48]) - 2.0).abs() < 1e-12);
/// ```
#[must_use]
pub fn order(steps: &[f64], errors: &[f64]) -> f64 {
    let points: Vec<_> = steps
        .iter()
        .zip(errors)
        .map(|(h, e)| [h.ln(), e.ln()])
        .collect();
    let mean = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / points.len() as f64);
    let (mut both, mut own) = (0.0, 0.0);
    for [x, y] in points {
        both += (x - mean[0]) * (y - mean[1]);
        own += (x - mean[0]).powi(2);
    }
    both / own
}

/// A thin steel foil in the light of a lamp that gets brighter and darker. The state is its
/// temperature in units of 1000 K.
///
/// A thin foil stores little heat, so it follows the lamp at once. That makes it stiff.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foil {
    /// How fast it cools down at 1000 K, in units of 1000 K per second.
    pub rate: f64,
}

/// Seconds in which the lamp gets bright and dark once.
pub const PERIOD: f64 = 4.0;

impl Foil {
    /// A foil with a thickness in meters.
    ///
    /// Both sides send out ε·σ·T⁴, with ε = 0.8. Steel has 7800 kg/m³ and stores 500 J/(kg·K).
    #[must_use]
    pub fn new(thickness: f64) -> Self {
        let out = 2.0 * 0.8 * 5.670_374e-8 * 1e12;
        Self {
            rate: out / (7800.0 * 500.0 * thickness) / 1000.0,
        }
    }

    /// The light of the lamp, as the fourth power of the temperature that the foil gets in the end.
    #[must_use]
    pub fn lamp(time: f64) -> f64 {
        0.55 + 0.45 * (std::f64::consts::TAU * time / PERIOD).sin()
    }
}

impl Law<1> for Foil {
    fn slope(&self, time: f64, [t]: &[f64; 1]) -> [f64; 1] {
        [self.rate * (Self::lamp(time) - t.powi(4))]
    }

    fn jacobian(&self, _time: f64, [t]: &[f64; 1]) -> [[f64; 1]; 1] {
        [[-4.0 * self.rate * t.powi(3)]]
    }
}

/// A ball that hangs on a stiff spring and swings in space. The state is its place and its velocity,
/// with the spring tied to the origin and gravity along −y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    /// Force of the spring for each meter and each kilogram of the ball, in 1/s².
    pub stiffness: f64,
    /// Length of the spring at rest in meters.
    pub length: f64,
}

const GRAVITY: f64 = 9.81;

impl Swing {
    /// Energy of the ball for each kilogram in J/kg, compared to hanging at rest.
    #[must_use]
    pub fn energy(&self, [x, y, z, u, v, w]: &[f64; 6]) -> f64 {
        let own =
            |y: f64, far: f64| GRAVITY * y + 0.5 * self.stiffness * (far - self.length).powi(2);
        let rest = self.length + GRAVITY / self.stiffness;
        let far = (x * x + y * y + z * z).sqrt();
        0.5 * (u * u + v * v + w * w) + own(*y, far) - own(-rest, rest)
    }
}

impl Law<6> for Swing {
    fn slope(&self, _time: f64, [x, y, z, u, v, w]: &[f64; 6]) -> [f64; 6] {
        let far = (x * x + y * y + z * z).sqrt();
        let pull = self.stiffness * (self.length / far - 1.0);
        [*u, *v, *w, pull * x, pull * y - GRAVITY, pull * z]
    }
}
