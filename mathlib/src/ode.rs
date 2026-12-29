//! Differential equations: following y' = f(t, y) step by step from a known start.
//!
//! | Method | Values of f per step | Error with step h | Stiff problems |
//! |---|---|---|---|
//! | [`euler`] | 1 | h | tiny steps only |
//! | [`heun`] | 2 | h² | tiny steps only |
//! | [`rk4`] | 4 | h⁴ | tiny steps only |
//! | [`dormand_prince`] | 6 | chosen by a tolerance | tiny steps only |
//! | [`implicit_euler`] | several, solves an equation | h | any step is stable |
//! | [`bdf2`] | several, solves an equation | h² | any step is stable |
//!
//! A problem is **stiff** if something in it settles much faster than the thing one wants to see.
//! The explicit methods in the first four rows then have to follow the fast part, or they explode.
//!
//! The `_step` functions advance a state in place. The others return the whole path.
//!
//! References: E. Hairer, S. P. Nørsett and G. Wanner, "Solving Ordinary Differential Equations I",
//! 2nd edition, Springer 1993, <https://doi.org/10.1007/978-3-540-78862-1>; E. Hairer and G. Wanner,
//! "Solving Ordinary Differential Equations II", 2nd edition, Springer 1996,
//! <https://doi.org/10.1007/978-3-642-05221-7>.

use crate::linear::solve::{SolveError, solve};
use crate::matrix::Matrix;
use crate::types::Storage;
use crate::vector::Vector;
use std::convert::Infallible;
use std::fmt;

/// Result of an ODE integration: time points and state at each step.
#[derive(Clone, Debug)]
pub struct OdeResult {
    /// Time points t[0], t[1], ...
    pub t: Vec<f64>,
    /// State at each time: y[i] is the state vector at t[i].
    pub y: Vec<Vec<f64>>,
}

/// Why an integration stopped.
#[derive(Clone, Debug, PartialEq)]
pub enum OdeError {
    /// The equation of an implicit step was not solved by Newton's method. A smaller step may help.
    NoConvergence {
        /// Time at the start of the step.
        t: f64,
    },
    /// The linear system of Newton's method has no unique solution.
    Singular(SolveError),
    /// The allowed number of steps was used up before the end.
    TooManySteps {
        /// Time that was reached.
        t: f64,
    },
}

impl fmt::Display for OdeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoConvergence { t } => write!(f, "Newton's method did not settle at t = {t}"),
            Self::Singular(error) => write!(f, "Newton's method: {error}"),
            Self::TooManySteps { t } => write!(f, "too many steps, reached t = {t}"),
        }
    }
}

impl std::error::Error for OdeError {}

/// y + h · slope, with a new vector.
fn moved(y: &[f64], h: f64, slope: &[f64]) -> Vec<f64> {
    y.iter().zip(slope).map(|(y, k)| y + h * k).collect()
}

/// Forward Euler: y_{n+1} = y_n + dt * f(t_n, y_n).
///
/// Updates `y` in place. `f` is (t, y) -> dy/dt; `y` must have length matching the ODE dimension.
pub fn euler_step<F>(f: F, t: f64, y: &mut [f64], dt: f64)
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let dydt = f(t, y);
    assert_eq!(dydt.len(), y.len());
    for (yi, &dy) in y.iter_mut().zip(dydt.iter()) {
        *yi += dt * dy;
    }
}

/// Trapezoidal (Heun) step: y_{n+1} = y_n + (dt/2) * (f(t_n, y_n) + f(t_n+dt, y_euler)).
///
/// Uses one Euler step for the predictor, then trapezoidal corrector.
pub fn trapezoidal_step<F>(f: F, t: f64, y: &mut [f64], dt: f64)
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let dydt0 = f(t, y);
    assert_eq!(dydt0.len(), y.len());
    let dydt1 = f(t + dt, &moved(y, dt, &dydt0));
    for (yi, (&k0, &k1)) in y.iter_mut().zip(dydt0.iter().zip(dydt1.iter())) {
        *yi += dt * 0.5 * (k0 + k1);
    }
}

/// RK4 (classic Runge-Kutta) step: y_{n+1} = y_n + (dt/6)(k1 + 2k2 + 2k3 + k4).
pub fn rk4_step<F>(f: F, t: f64, y: &mut [f64], dt: f64)
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let k1 = f(t, y);
    assert_eq!(k1.len(), y.len());
    let k2 = f(t + dt * 0.5, &moved(y, dt * 0.5, &k1));
    let k3 = f(t + dt * 0.5, &moved(y, dt * 0.5, &k2));
    let k4 = f(t + dt, &moved(y, dt, &k3));
    for (i, yi) in y.iter_mut().enumerate() {
        *yi += dt * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]) / 6.0;
    }
}

/// `n` steps of the same length. `step` advances a state in place.
fn fixed_steps<E>(
    mut step: impl FnMut(f64, &mut [f64]) -> Result<(), E>,
    y0: &[f64],
    t0: f64,
    dt: f64,
    n: usize,
) -> Result<OdeResult, E> {
    let mut path = OdeResult {
        t: vec![t0],
        y: vec![y0.to_vec()],
    };
    let mut y = y0.to_vec();
    for i in 0..n {
        step(path.t[i], &mut y)?;
        path.t.push(t0 + (i + 1) as f64 * dt);
        path.y.push(y.clone());
    }
    Ok(path)
}

/// [`fixed_steps`] for a step that always works.
fn explicit(step: impl Fn(f64, &mut [f64]), y0: &[f64], t0: f64, dt: f64, n: usize) -> OdeResult {
    let always = |t: f64, y: &mut [f64]| {
        step(t, y);
        Ok::<_, Infallible>(())
    };
    let Ok(path) = fixed_steps(always, y0, t0, dt, n);
    path
}

/// Forward Euler integration: compute y(t) for t = t0, t0+dt, ..., t0+n*dt.
#[must_use]
pub fn euler<F>(f: F, y0: &[f64], t0: f64, dt: f64, n: usize) -> OdeResult
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    explicit(|t, y| euler_step(&f, t, y, dt), y0, t0, dt, n)
}

/// Heun integration (trapezoidal rule with an Euler step as a first guess): compute y(t) for
/// t = t0, t0+dt, ..., t0+n*dt.
#[must_use]
pub fn heun<F>(f: F, y0: &[f64], t0: f64, dt: f64, n: usize) -> OdeResult
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    explicit(|t, y| trapezoidal_step(&f, t, y, dt), y0, t0, dt, n)
}

/// RK4 integration: compute y(t) for t = t0, t0+dt, ..., t0+n*dt.
#[must_use]
pub fn rk4<F>(f: F, y0: &[f64], t0: f64, dt: f64, n: usize) -> OdeResult
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    explicit(|t, y| rk4_step(&f, t, y, dt), y0, t0, dt, n)
}

/// Backward (implicit) Euler: y_{n+1} = y_n + dt * f(t_{n+1}, y_{n+1}).
///
/// The new state is on both sides, so each step solves an equation with Newton's method. In return
/// the step is stable at any length.
///
/// # Errors
///
/// Fails if Newton's method does not settle or meets a singular matrix.
///
/// # Examples
///
/// ```
/// use mathlib::ode::{euler, implicit_euler};
///
/// // y' = -100 y falls to 0 within a moment. A step of 0.1 is far too long for forward Euler.
/// let f = |_t: f64, y: &[f64]| vec![-100.0 * y[0]];
/// assert!(euler(f, &[1.0], 0.0, 0.1, 5).y[5][0].abs() > 1e4);
/// assert!(implicit_euler(f, &[1.0], 0.0, 0.1, 5)?.y[5][0].abs() < 1e-5);
/// # Ok::<(), mathlib::ode::OdeError>(())
/// ```
pub fn implicit_euler<F>(
    f: F,
    y0: &[f64],
    t0: f64,
    dt: f64,
    n: usize,
) -> Result<OdeResult, OdeError>
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let step = |t: f64, y: &mut [f64]| {
        let known = y.to_vec();
        solve_implicit(&f, t + dt, &known, dt, y)
    };
    fixed_steps(step, y0, t0, dt, n)
}

/// BDF2: y_{n+2} = (4 y_{n+1} - y_n + 2 dt * f(t_{n+2}, y_{n+2})) / 3.
///
/// Uses the last two states, which makes it more exact than [`implicit_euler`] for the same work.
/// The first step has no state before it and is an implicit Euler step.
///
/// # Errors
///
/// Fails if Newton's method does not settle or meets a singular matrix.
pub fn bdf2<F>(f: F, y0: &[f64], t0: f64, dt: f64, n: usize) -> Result<OdeResult, OdeError>
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let mut before: Option<Vec<f64>> = None;
    let step = |t: f64, y: &mut [f64]| {
        let now = y.to_vec();
        match before.replace(now.clone()) {
            None => solve_implicit(&f, t + dt, &now, dt, y),
            Some(before) => {
                let known: Vec<f64> = now
                    .iter()
                    .zip(&before)
                    .map(|(now, before)| (4.0 * now - before) / 3.0)
                    .collect();
                solve_implicit(&f, t + dt, &known, 2.0 * dt / 3.0, y)
            }
        }
    };
    fixed_steps(step, y0, t0, dt, n)
}

/// Solves y = known + h · f(t, y) for `y`, with Newton's method. `y` holds the first guess.
fn solve_implicit<F>(f: F, t: f64, known: &[f64], h: f64, y: &mut [f64]) -> Result<(), OdeError>
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let size = y.len();
    for _ in 0..50 {
        let slope = f(t, y);
        let rest: Vec<f64> = (0..size).map(|i| known[i] + h * slope[i] - y[i]).collect();
        let matrix = newton_matrix(&f, t, y, &slope, h);
        let change = solve(&matrix, &Vector::from_slice(&rest)).map_err(OdeError::Singular)?;
        let mut largest = 0.0_f64;
        for (y, change) in y.iter_mut().zip(change.data()) {
            *y += change;
            largest = largest.max(change.abs() / (1.0 + y.abs()));
        }
        if !largest.is_finite() {
            break;
        }
        if largest < 1e-12 {
            return Ok(());
        }
    }
    Err(OdeError::NoConvergence { t: t - h })
}

/// I - h · ∂f/∂y. The slopes come from forward differences, which is enough for Newton's method.
fn newton_matrix<F>(f: F, t: f64, y: &[f64], slope: &[f64], h: f64) -> Matrix<f64>
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let size = y.len();
    let mut matrix = Matrix::with_storage(size, size, Storage::Column);
    let mut shifted = y.to_vec();
    for j in 0..size {
        let nudge = f64::EPSILON.sqrt() * y[j].abs().max(1e-3);
        shifted[j] = y[j] + nudge;
        let moved = f(t, &shifted);
        shifted[j] = y[j];
        for i in 0..size {
            let identity = if i == j { 1.0 } else { 0.0 };
            matrix.set(i, j, identity - h * (moved[i] - slope[i]) / nudge);
        }
    }
    matrix
}

/// Path of [`dormand_prince`].
#[derive(Clone, Debug)]
pub struct AdaptivePath {
    /// Time and state after each accepted step.
    pub path: OdeResult,
    /// How often f was computed.
    pub evaluations: usize,
    /// How many steps were too long and had to be repeated.
    pub rejected: usize,
}

/// Runge-Kutta method that picks its own step length (Dormand-Prince 5(4)).
///
/// Seven values of f give two results, of order five and of order four. Their difference estimates
/// the error. Is it larger than `tol` (in the unit of `y`, plus the same share of `|y|`), the step
/// is repeated with a shorter one. The last value of f is the first one of the next step, so a
/// step costs six.
///
/// Reference: J. R. Dormand and P. J. Prince, "A Family of Embedded Runge-Kutta Formulae", Journal
/// of Computational and Applied Mathematics 6(1), 1980, <https://doi.org/10.1016/0771-050X(80)90013-3>.
///
/// # Errors
///
/// Fails if `end` is not reached within `max_steps` steps, which happens for stiff problems and
/// for states that grow beyond all numbers.
pub fn dormand_prince<F>(
    f: F,
    y0: &[f64],
    t0: f64,
    end: f64,
    tol: f64,
    max_steps: usize,
) -> Result<AdaptivePath, OdeError>
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let mut out = AdaptivePath {
        path: OdeResult {
            t: vec![t0],
            y: vec![y0.to_vec()],
        },
        evaluations: 1,
        rejected: 0,
    };
    let (mut t, mut y) = (t0, y0.to_vec());
    let mut slope = f(t, &y);
    let mut dt = (end - t0) / 100.0;
    for _ in 0..max_steps {
        if t >= end {
            return Ok(out);
        }
        let last = t + dt >= end;
        if last {
            dt = end - t;
        }
        let (next, next_slope, error) = embedded_step(&f, t, &y, &slope, dt, tol);
        out.evaluations += 6;
        if error <= 1.0 {
            t = if last { end } else { t + dt };
            (y, slope) = (next, next_slope);
            out.path.t.push(t);
            out.path.y.push(y.clone());
        } else {
            out.rejected += 1;
        }
        // The error grows with the fifth power of the step. Aim a little below the tolerance. An
        // error that is no number compares as false and gives the shortest step.
        let factor = if error >= 0.0 {
            (0.9 * error.powf(-0.2)).clamp(0.2, 5.0)
        } else {
            0.2
        };
        dt *= factor;
    }
    if t >= end {
        return Ok(out);
    }
    Err(OdeError::TooManySteps { t })
}

/// Times of the seven values of f, as shares of the step.
const TIMES: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
/// Weights of the earlier values for each new one. The last row is the result of order five.
const WEIGHTS: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [
        19372.0 / 6561.0,
        -25360.0 / 2187.0,
        64448.0 / 6561.0,
        -212.0 / 729.0,
        0.0,
        0.0,
    ],
    [
        9017.0 / 3168.0,
        -355.0 / 33.0,
        46732.0 / 5247.0,
        49.0 / 176.0,
        -5103.0 / 18656.0,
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
/// Result of order five minus result of order four.
const ERROR: [f64; 7] = [
    71.0 / 57600.0,
    0.0,
    -71.0 / 16695.0,
    71.0 / 1920.0,
    -17253.0 / 339_200.0,
    22.0 / 525.0,
    -1.0 / 40.0,
];

/// One step of Dormand-Prince: the new state, f there, and the error as a share of the tolerance.
fn embedded_step<F>(
    f: F,
    t: f64,
    y: &[f64],
    slope: &[f64],
    dt: f64,
    tol: f64,
) -> (Vec<f64>, Vec<f64>, f64)
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    let mut slopes = vec![slope.to_vec()];
    let mut state = y.to_vec();
    for stage in 1..7 {
        for (i, state) in state.iter_mut().enumerate() {
            let sum: f64 = slopes
                .iter()
                .zip(&WEIGHTS[stage])
                .map(|(slope, weight)| weight * slope[i])
                .sum();
            *state = y[i] + dt * sum;
        }
        slopes.push(f(t + TIMES[stage] * dt, &state));
    }
    let mut squares = 0.0;
    for i in 0..y.len() {
        let error: f64 = slopes.iter().zip(&ERROR).map(|(k, e)| e * k[i]).sum();
        let allowed = tol * (1.0 + y[i].abs().max(state[i].abs()));
        squares += (dt * error / allowed).powi(2);
    }
    let last = slopes.pop().unwrap_or_default();
    (state, last, (squares / y.len() as f64).sqrt())
}
