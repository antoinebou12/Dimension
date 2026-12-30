//! Motion in small steps of time: from forces to a path.
//!
//! A force says how the velocity changes now, and an integrator turns that into a path. All of them
//! cut time into steps and pretend that something stays constant during a step. They differ in what
//! that is. Runge-Kutta methods follow the path closely, and symplectic methods keep the energy in
//! bounds, even after millions of steps. For stiff equations, see [`bdf2`](super::bdf2).
//!
//! The state is one flat slice. For the symplectic methods, its first half holds the positions and
//! its second half their velocities.

use std::fmt;

/// A way to do one step of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Explicit Euler: goes straight on in the direction of the start. Error ∝ step, and the energy
    /// grows.
    Euler,
    /// Semi-implicit Euler: new velocity first, and then moves with that one. Error ∝ step, but the
    /// energy stays in bounds.
    SymplecticEuler,
    /// Leapfrog, also called Störmer-Verlet: half a move, a whole kick, half a move. Error ∝ step²,
    /// and the energy stays in bounds.
    Leapfrog,
    /// The classic Runge-Kutta method: looks at four slopes and takes their mean. Error ∝ step⁴,
    /// and the energy slowly drifts away.
    RungeKutta4,
}

impl Method {
    /// How often one step asks for the forces, which is most of the work.
    #[must_use]
    pub fn evaluations(self) -> usize {
        match self {
            Self::RungeKutta4 => 4,
            _ => 1,
        }
    }

    /// Moves `state` from the time `t` to `t + step`.
    ///
    /// `slope(t, state, out)` writes how fast each number of the state changes. `scratch` can be
    /// empty at first. Pass the same one each time, and no step allocates memory.
    ///
    /// # Panics
    ///
    /// If a symplectic method gets a state with an odd length.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::integrators::Method;
    ///
    /// // A weight on a spring: the acceleration is minus the position.
    /// let spring = |_t: f64, state: &[f64], out: &mut [f64]| {
    ///     out[0] = state[1];
    ///     out[1] = -state[0];
    /// };
    /// let (mut state, mut scratch) = ([1.0, 0.0], Vec::new());
    /// for i in 0..100 {
    ///     Method::RungeKutta4.step(spring, 0.01 * i as f64, 0.01, &mut state, &mut scratch);
    /// }
    /// assert!((state[0] - 1.0_f64.cos()).abs() < 1e-9);
    /// ```
    pub fn step(
        self,
        mut slope: impl FnMut(f64, &[f64], &mut [f64]),
        t: f64,
        step: f64,
        state: &mut [f64],
        scratch: &mut Vec<f64>,
    ) {
        let n = state.len();
        scratch.resize(3 * n, 0.0);
        let (now, rest) = scratch.split_at_mut(n);
        match self {
            Self::Euler => {
                slope(t, state, now);
                add(state, step, now);
            }
            Self::SymplecticEuler => {
                slope(t, state, now);
                let (positions, velocities) = halves(state);
                add(velocities, step, &now[n / 2..]);
                add(positions, step, velocities);
            }
            Self::Leapfrog => {
                let (positions, velocities) = halves(state);
                add(positions, 0.5 * step, velocities);
                slope(t + 0.5 * step, state, now);
                let (positions, velocities) = halves(state);
                add(velocities, step, &now[n / 2..]);
                add(positions, 0.5 * step, velocities);
            }
            Self::RungeKutta4 => {
                let (trial, sum) = rest.split_at_mut(n);
                sum.fill(0.0);
                // Each slope is taken at a place that the slope before it leads to.
                for (reach, weight) in [(0.0, 1.0), (0.5, 2.0), (0.5, 2.0), (1.0, 1.0)] {
                    trial.copy_from_slice(state);
                    add(trial, reach * step, now);
                    slope(t + reach * step, trial, now);
                    add(sum, weight / 6.0, now);
                }
                add(state, step, sum);
            }
        }
    }
}

/// `a += factor · b`
fn add(a: &mut [f64], factor: f64, b: &[f64]) {
    for (x, y) in a.iter_mut().zip(b) {
        *x += factor * y;
    }
}

fn halves(state: &mut [f64]) -> (&mut [f64], &mut [f64]) {
    assert!(
        state.len().is_multiple_of(2),
        "a velocity for each position"
    );
    state.split_at_mut(state.len() / 2)
}

/// The solver has to take steps that are too small to change the time. The solution probably goes
/// to infinity there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stuck {
    /// The time that the solver reached.
    pub time: f64,
}

impl fmt::Display for Stuck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the steps became too small at time {}", self.time)
    }
}

impl std::error::Error for Stuck {}

/// Where in the step each of the seven slopes is taken.
const NODES: [f64; 7] = [0.0, 0.2, 0.3, 0.8, 8.0 / 9.0, 1.0, 1.0];

/// How each slope follows from the ones before it. The last row is the result of fifth order.
const STAGES: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [
        19_372.0 / 6561.0,
        -25_360.0 / 2187.0,
        64_448.0 / 6561.0,
        -212.0 / 729.0,
        0.0,
        0.0,
    ],
    [
        9017.0 / 3168.0,
        -355.0 / 33.0,
        46_732.0 / 5247.0,
        49.0 / 176.0,
        -5103.0 / 18_656.0,
        0.0,
    ],
    [
        35.0 / 384.0,
        0.0,
        500.0 / 1113.0,
        125.0 / 192.0,
        -2187.0 / 6784.0,
        11.0 / 84.0,
    ],
];

/// The result of fifth order minus the one of fourth order, from the same slopes.
const DIFFERENCE: [f64; 7] = [
    71.0 / 57_600.0,
    0.0,
    -71.0 / 16_695.0,
    71.0 / 1920.0,
    -17_253.0 / 339_200.0,
    22.0 / 525.0,
    -1.0 / 40.0,
];

/// Runge-Kutta method that chooses its own steps: Dormand-Prince 5(4).
///
/// Seven slopes give two results, one of fifth and one of fourth order. Their difference tells how
/// wrong the step is. If it is too large, the step is done again with a shorter one. If it is
/// small, the next step is longer. The last slope is also the first one of the next step, so a step
/// costs six evaluations.
///
/// Dormand and Prince, *A family of embedded Runge-Kutta formulae*, 1980.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::integrators::DormandPrince;
///
/// // y' = y grows like the exponential function.
/// let mut solver = DormandPrince::new(0.0, &[1.0], 0.1, 1e-9);
/// while solver.time() < 2.0 {
///     solver.step(|_t, y, out| out[0] = y[0], 2.0)?;
/// }
/// assert!((solver.state()[0] - 2.0_f64.exp()).abs() < 1e-7);
/// # Ok::<(), algorithms::mechanics::integrators::Stuck>(())
/// ```
#[derive(Debug, Clone)]
pub struct DormandPrince {
    time: f64,
    state: Vec<f64>,
    /// Length of the step to try next.
    next: f64,
    tolerance: f64,
    rejected: usize,
    /// Seven slopes, one after the other. The first is valid after the first step.
    slopes: Vec<f64>,
    trial: Vec<f64>,
    started: bool,
}

impl DormandPrince {
    /// Starts at a time and a state, and tries a step of the length `first`.
    ///
    /// The error of one step is at most `tolerance` · (1 + size of the number), as a mean over the
    /// state.
    #[must_use]
    pub fn new(time: f64, state: &[f64], first: f64, tolerance: f64) -> Self {
        Self {
            time,
            state: state.to_vec(),
            next: first,
            tolerance,
            rejected: 0,
            slopes: vec![0.0; 7 * state.len()],
            trial: state.to_vec(),
            started: false,
        }
    }

    /// The time that the solver has reached.
    #[must_use]
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The state at that time.
    #[must_use]
    pub fn state(&self) -> &[f64] {
        &self.state
    }

    /// How many steps were too long and had to be done again.
    #[must_use]
    pub fn rejected(&self) -> usize {
        self.rejected
    }

    /// Does one step that is good enough, but never goes beyond `end`. Returns its length.
    ///
    /// # Errors
    ///
    /// [`Stuck`] if even the smallest step is not good enough.
    pub fn step(
        &mut self,
        mut slope: impl FnMut(f64, &[f64], &mut [f64]),
        end: f64,
    ) -> Result<f64, Stuck> {
        let n = self.state.len();
        if !self.started {
            slope(self.time, &self.state, &mut self.slopes[..n]);
            self.started = true;
        }
        loop {
            let room = end - self.time;
            if room <= 0.0 {
                return Ok(0.0);
            }
            let last = self.next >= room;
            let step = if last { room } else { self.next };
            if self.time + step == self.time || step.is_nan() {
                return Err(Stuck { time: self.time });
            }
            for stage in 1..7 {
                self.trial.copy_from_slice(&self.state);
                let (known, new) = self.slopes.split_at_mut(stage * n);
                for (weight, known) in STAGES[stage].iter().zip(known.chunks_exact(n)) {
                    add(&mut self.trial, step * weight, known);
                }
                slope(self.time + NODES[stage] * step, &self.trial, &mut new[..n]);
            }
            let error = self.error(step);
            // The error grows with the fifth power of the step. A bit less is safer than a bit more,
            // and an error that is not a number means that the step was much too long.
            let change = if error.is_finite() {
                (0.9 * error.powf(-0.2)).clamp(0.2, 5.0)
            } else {
                0.2
            };
            if error <= 1.0 {
                self.time = if last { end } else { self.time + step };
                self.state.copy_from_slice(&self.trial);
                self.slopes.copy_within(6 * n.., 0);
                // A last step that was cut short says little about the next one.
                self.next = if last {
                    self.next.max(step * change)
                } else {
                    step * change
                };
                return Ok(step);
            }
            self.rejected += 1;
            self.next = step * change;
        }
    }

    /// Size of the error of a step. More than 1 is too much.
    fn error(&self, step: f64) -> f64 {
        let n = self.state.len();
        let part = |i: usize| {
            let slopes = (0..7).map(|stage| DIFFERENCE[stage] * self.slopes[stage * n + i]);
            let size = self.state[i].abs().max(self.trial[i].abs());
            step * slopes.sum::<f64>() / (self.tolerance * (1.0 + size))
        };
        ((0..n).map(|i| part(i).powi(2)).sum::<f64>() / n.max(1) as f64).sqrt()
    }
}
