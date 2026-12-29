//! Conjugate gradient: finds the bottom of a round or stretched bowl in very few steps.
//!
//! The bowl is `½ x · A x − b · x`, and its bottom solves the equations `A x = b`. Always walking
//! straight downhill zigzags, because each step spoils a part of the last one. Conjugate gradient
//! bends each new direction so that it keeps everything that the steps before have won. After as
//! many steps as there are unknowns it is done, and usually far earlier.
//!
//! The method never looks into `A`. It only asks what `A` does to a vector, one time per step, so
//! `A` can have millions of rows. It has to be symmetric, and curve upwards in each direction.
//!
//! Sources:
//! - Hestenes and Stiefel, "Methods of conjugate gradients for solving linear systems", 1952.
//! - Shewchuk, "An introduction to the conjugate gradient method without the agonizing pain", 1994.

use std::fmt;

/// The surface is flat or curves downwards in one direction, so it has no lowest point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoBottom;

impl fmt::Display for NoBottom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the surface has no lowest point")
    }
}

impl std::error::Error for NoBottom {}

/// The two numbers that a step of conjugate gradient computes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// How far the step went along its direction.
    pub length: f64,
    /// How much of its direction the next step keeps.
    pub keep: f64,
}

/// A search for the `x` with `A x = b`.
///
/// # Examples
///
/// ```
/// use algorithms::optimization::conjugate_gradient::ConjugateGradient;
///
/// // 4x + y = 1 and x + 3y = 2
/// let map = |x: &[f64], out: &mut [f64]| {
///     out[0] = 4.0 * x[0] + x[1];
///     out[1] = x[0] + 3.0 * x[1];
/// };
/// let mut search = ConjugateGradient::new(map, &[1.0, 2.0], vec![2.0, 1.0]);
/// search.step(map)?;
/// search.step(map)?;
/// let [x, y] = search.place() else { unreachable!() };
/// assert!((x - 1.0 / 11.0).abs() < 1e-12 && (y - 7.0 / 11.0).abs() < 1e-12);
/// # Ok::<(), algorithms::optimization::conjugate_gradient::NoBottom>(())
/// ```
#[derive(Debug, Clone)]
pub struct ConjugateGradient {
    place: Vec<f64>,
    /// `b − A x`, which also points straight downhill.
    rest: Vec<f64>,
    direction: Vec<f64>,
    /// What `A` does to the direction.
    image: Vec<f64>,
    /// One over the scale of each unknown.
    scales: Vec<f64>,
    /// The scaled square of `rest`.
    size: f64,
}

impl ConjugateGradient {
    /// Starts at `place`. `map` writes `A x` for the `x` it gets.
    ///
    /// # Panics
    ///
    /// If `goal`, which is `b`, and `place` do not have the same length.
    #[must_use]
    pub fn new(map: impl FnOnce(&[f64], &mut [f64]), goal: &[f64], place: Vec<f64>) -> Self {
        let ones = vec![1.0; place.len()];
        Self::scaled(map, goal, place, &ones)
    }

    /// Like [`new`](Self::new), but first divides each unknown by the root of its number in
    /// `diagonal`. With the diagonal of `A`, a bowl that is only stretched along its axes becomes
    /// round. This is the simplest preconditioner, the one of Jacobi.
    ///
    /// # Panics
    ///
    /// If the lengths differ.
    #[must_use]
    pub fn scaled(
        map: impl FnOnce(&[f64], &mut [f64]),
        goal: &[f64],
        place: Vec<f64>,
        diagonal: &[f64],
    ) -> Self {
        let n = place.len();
        assert!(goal.len() == n && diagonal.len() == n, "lengths differ");
        let scales: Vec<f64> = diagonal.iter().map(|d| 1.0 / d).collect();
        let mut image = vec![0.0; n];
        map(&place, &mut image);
        let rest: Vec<f64> = goal.iter().zip(&image).map(|(b, a)| b - a).collect();
        let direction: Vec<f64> = rest.iter().zip(&scales).map(|(r, s)| r * s).collect();
        Self {
            size: dot(&rest, &direction),
            place,
            rest,
            direction,
            image,
            scales,
        }
    }

    /// Where the search is.
    #[must_use]
    pub fn place(&self) -> &[f64] {
        &self.place
    }

    /// The direction of the next step.
    #[must_use]
    pub fn direction(&self) -> &[f64] {
        &self.direction
    }

    /// The length of `b − A x`. At the bottom it is 0.
    #[must_use]
    pub fn error(&self) -> f64 {
        dot(&self.rest, &self.rest).sqrt()
    }

    /// Goes to the lowest point along the direction, and finds the next direction. At the bottom,
    /// both numbers of the step are 0.
    ///
    /// # Errors
    ///
    /// [`NoBottom`] if the surface does not curve upwards along the direction.
    pub fn step(&mut self, map: impl FnOnce(&[f64], &mut [f64])) -> Result<Step, NoBottom> {
        if self.size == 0.0 {
            let (length, keep) = (0.0, 0.0);
            return Ok(Step { length, keep });
        }
        map(&self.direction, &mut self.image);
        let curve = dot(&self.direction, &self.image);
        if curve.is_nan() || curve <= 0.0 {
            return Err(NoBottom);
        }
        let length = self.size / curve;
        for (x, d) in self.place.iter_mut().zip(&self.direction) {
            *x += length * d;
        }
        for (r, i) in self.rest.iter_mut().zip(&self.image) {
            *r -= length * i;
        }
        let parts = self.rest.iter().zip(&self.scales);
        let size: f64 = parts.map(|(r, s)| r * r * s).sum();
        let keep = size / self.size;
        for ((d, r), s) in self.direction.iter_mut().zip(&self.rest).zip(&self.scales) {
            *d = r * s + keep * *d;
        }
        self.size = size;
        Ok(Step { length, keep })
    }
}

/// Solves `A x = b` until the error is below `tolerance`, or for `most` steps. Returns `x` and the
/// number of steps.
///
/// # Errors
///
/// [`NoBottom`] if `A` does not curve upwards in each direction.
pub fn solve(
    map: impl Fn(&[f64], &mut [f64]),
    goal: &[f64],
    tolerance: f64,
    most: usize,
) -> Result<(Vec<f64>, usize), NoBottom> {
    let mut search = ConjugateGradient::new(&map, goal, vec![0.0; goal.len()]);
    for steps in 0..most {
        if search.error() <= tolerance {
            return Ok((search.place, steps));
        }
        search.step(&map)?;
    }
    Ok((search.place, most))
}

/// For comparison: one step straight downhill, to the lowest point on this line. Returns the length
/// of the step.
///
/// # Errors
///
/// [`NoBottom`] if the surface does not curve upwards along the line.
pub fn steepest_step(
    map: impl Fn(&[f64], &mut [f64]),
    goal: &[f64],
    place: &mut [f64],
) -> Result<f64, NoBottom> {
    let mut image = vec![0.0; place.len()];
    map(place, &mut image);
    let down: Vec<f64> = goal.iter().zip(&image).map(|(b, a)| b - a).collect();
    let size = dot(&down, &down);
    if size == 0.0 {
        return Ok(0.0);
    }
    map(&down, &mut image);
    let curve = dot(&down, &image);
    if curve.is_nan() || curve <= 0.0 {
        return Err(NoBottom);
    }
    let length = size / curve;
    for (x, d) in place.iter_mut().zip(&down) {
        *x += length * d;
    }
    Ok(length)
}

/// The part of the first error that is left after these steps, along a direction with this
/// curvature (an eigenvector of `A` and its eigenvalue).
///
/// As a function of the curvature, this is a polynomial with one more turn per step. Conjugate
/// gradient picks the one that is smallest at the curvatures that `A` has. So the number of steps
/// depends on how many groups the curvatures form, and not on the number of unknowns.
#[must_use]
pub fn leftover(steps: &[Step], curvature: f64) -> f64 {
    let (mut rest, mut direction) = (1.0, 1.0);
    for step in steps {
        rest -= step.length * curvature * direction;
        direction = rest + step.keep * direction;
    }
    rest
}

/// The error after some steps is at most this part of the first one, measured as height above the
/// bottom. `stretch` is the largest curvature divided by the smallest.
#[must_use]
pub fn promise(stretch: f64, steps: i32) -> f64 {
    let root = stretch.sqrt();
    let part = ((root - 1.0) / (root + 1.0)).powi(steps);
    (2.0 * part / (1.0 + part * part)).powi(2)
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Conjugate Residual (CR) solver for symmetric systems including **indefinite** saddle-point KKT
/// matrices where Conjugate Gradient fails.
///
/// Minimizes `||b - A x||_2` monotonically at every step (Saad, Alg. 6.20).
#[derive(Debug, Clone)]
pub struct ConjugateResidual {
    place: Vec<f64>,
    rest: Vec<f64>,
    direction: Vec<f64>,
    ar: Vec<f64>,
    ap: Vec<f64>,
    r_ar: f64,
    next_ar: Vec<f64>,
}

impl ConjugateResidual {
    /// Creates a new Conjugate Residual solver starting at `place`.
    #[must_use]
    pub fn new(map: impl FnOnce(&[f64], &mut [f64]), goal: &[f64], place: Vec<f64>) -> Self {
        let n = place.len();
        let mut ax = vec![0.0; n];
        map(&place, &mut ax);
        let rest: Vec<f64> = goal.iter().zip(&ax).map(|(b, a)| b - a).collect();
        let direction = rest.clone();
        Self {
            place,
            rest,
            direction,
            ar: vec![0.0; n],
            ap: vec![0.0; n],
            r_ar: f64::NAN,
            next_ar: vec![0.0; n],
        }
    }

    /// Current iterate `x`.
    #[must_use]
    pub fn place(&self) -> &[f64] {
        &self.place
    }

    /// Current residual norm `||b - A x||_2`.
    #[must_use]
    pub fn residual_norm(&self) -> f64 {
        dot(&self.rest, &self.rest).sqrt()
    }

    /// Advances one Conjugate Residual step and returns the new residual norm.
    ///
    /// # Errors
    ///
    /// Returns [`NoBottom`] if `A p` becomes zero while the residual is still nonzero.
    pub fn step(&mut self, mut map: impl FnMut(&[f64], &mut [f64])) -> Result<f64, NoBottom> {
        if self.residual_norm() < 1e-15 {
            return Ok(0.0);
        }
        if self.r_ar.is_nan() {
            map(&self.rest, &mut self.ar);
            self.ap.copy_from_slice(&self.ar);
            self.r_ar = dot(&self.rest, &self.ar);
        }
        let denom = dot(&self.ap, &self.ap);
        if !denom.is_finite() || denom <= 1e-30 {
            return Err(NoBottom);
        }
        let alpha = self.r_ar / denom;
        let n = self.place.len();
        for i in 0..n {
            self.place[i] += alpha * self.direction[i];
            self.rest[i] -= alpha * self.ap[i];
        }
        map(&self.rest, &mut self.next_ar);
        let next_r_ar = dot(&self.rest, &self.next_ar);
        let beta = if self.r_ar.abs() > 1e-30 {
            next_r_ar / self.r_ar
        } else {
            0.0
        };
        for i in 0..n {
            self.direction[i] = self.rest[i] + beta * self.direction[i];
            self.ap[i] = self.next_ar[i] + beta * self.ap[i];
        }
        self.ar.copy_from_slice(&self.next_ar);
        self.r_ar = next_r_ar;
        Ok(self.residual_norm())
    }
}

/// One solver's relative residual history from [`compare_linear_solvers`].
#[derive(Debug, Clone)]
pub struct SolverTrace {
    /// Solver name.
    pub name: &'static str,
    /// Relative residual `||r_k|| / ||r_0||` after each iteration (`k = 0..`).
    pub residuals: Vec<f64>,
    /// True if the solver aborted (`NoBottom`) or exceeded `1e6` relative residual.
    pub diverged: bool,
    /// Iterations completed before converging (`< 1e-8`) or stopping.
    pub iters: usize,
}

/// Side-by-side comparison of Steepest Descent, CG, Jacobi PCG, and Conjugate Residual.
#[derive(Debug, Clone)]
pub struct SolverBenchReport {
    /// Selected matrix class name.
    pub kind: String,
    /// Problem size `n`.
    pub size: usize,
    /// Traces for SD, CG, PCG, and CR.
    pub traces: Vec<SolverTrace>,
}

/// Compares Steepest Descent, CG, Jacobi PCG, and Conjugate Residual on `"spd-stretched"`,
/// `"saddle-indefinite"`, or `"poisson-1d"`.
#[must_use]
pub fn compare_linear_solvers(kind: &str, size: usize, max_iters: usize) -> SolverBenchReport {
    let n = size.clamp(4, 64);
    let iters = max_iters.clamp(4, 80);
    let mut diag = vec![1.0; n];
    let mut goal = vec![1.0; n];
    let mut saddle = false;

    match kind {
        "saddle-indefinite" => {
            saddle = true;
            for i in 0..n {
                diag[i] = if i < n / 2 {
                    2.0 + (i as f64) * 0.4
                } else {
                    -0.3 - ((i - n / 2) as f64) * 0.1
                };
                goal[i] = if i.is_multiple_of(2) { 1.0 } else { -0.6 };
            }
        }
        "poisson-1d" => {
            for (i, d) in diag.iter_mut().enumerate() {
                *d = 2.0;
                goal[i] = if i == n / 2 { 1.0 } else { 0.1 };
            }
        }
        _ => {
            for (i, d) in diag.iter_mut().enumerate() {
                let t = i as f64 / (n - 1).max(1) as f64;
                *d = 1.0 + 149.0 * t * t;
                goal[i] = ((i as f64 * 0.7).sin() + 1.2) * 0.8;
            }
        }
    }

    let apply = |x: &[f64], out: &mut [f64]| {
        if saddle {
            let half = n / 2;
            for i in 0..n {
                let mut s = diag[i] * x[i];
                if i < half && i + half < n {
                    s += 0.65 * x[i + half];
                } else if i >= half && i - half < half {
                    s += 0.65 * x[i - half];
                }
                out[i] = s;
            }
        } else if kind == "poisson-1d" {
            for i in 0..n {
                let mut s = 2.0 * x[i];
                if i > 0 {
                    s -= x[i - 1];
                }
                if i + 1 < n {
                    s -= x[i + 1];
                }
                out[i] = s;
            }
        } else {
            for i in 0..n {
                out[i] = diag[i] * x[i];
            }
        }
    };

    let r0 = dot(&goal, &goal).sqrt().max(1e-12);
    let tol = 1e-8;

    // 1. Steepest descent
    let mut sd_x = vec![0.0; n];
    let mut sd_res = vec![1.0];
    let mut sd_div = false;
    let mut sd_it = 0usize;
    for k in 1..=iters {
        if steepest_step(apply, &goal, &mut sd_x).is_err() {
            sd_div = true;
            break;
        }
        let mut ax = vec![0.0; n];
        apply(&sd_x, &mut ax);
        let rel = goal
            .iter()
            .zip(&ax)
            .map(|(b, a)| (b - a).powi(2))
            .sum::<f64>()
            .sqrt()
            / r0;
        sd_res.push(rel.min(1e6));
        sd_it = k;
        if rel < tol {
            break;
        }
    }

    // 2. Conjugate Gradient
    let mut cg = ConjugateGradient::new(apply, &goal, vec![0.0; n]);
    let mut cg_res = vec![1.0];
    let mut cg_div = false;
    let mut cg_it = 0usize;
    for k in 1..=iters {
        if cg.step(apply).is_err() {
            cg_div = true;
            break;
        }
        let rel = cg.error() / r0;
        if !rel.is_finite() || rel > 1e6 {
            cg_div = true;
            cg_res.push(1e6);
            break;
        }
        cg_res.push(rel);
        cg_it = k;
        if rel < tol {
            break;
        }
    }

    // 3. Jacobi Preconditioned CG
    let pcg_diag: Vec<f64> = diag.iter().map(|d| d.abs().max(1e-6)).collect();
    let mut pcg = ConjugateGradient::scaled(apply, &goal, vec![0.0; n], &pcg_diag);
    let mut pcg_res = vec![1.0];
    let mut pcg_div = false;
    let mut pcg_it = 0usize;
    for k in 1..=iters {
        if pcg.step(apply).is_err() {
            pcg_div = true;
            break;
        }
        let rel = pcg.error() / r0;
        if !rel.is_finite() || rel > 1e6 {
            pcg_div = true;
            pcg_res.push(1e6);
            break;
        }
        pcg_res.push(rel);
        pcg_it = k;
        if rel < tol {
            break;
        }
    }

    // 4. Conjugate Residual (handles indefinite saddle-point systems!).
    let mut cr = ConjugateResidual::new(apply, &goal, vec![0.0; n]);
    let mut cr_res = vec![1.0];
    let mut cr_div = false;
    let mut cr_it = 0usize;
    for k in 1..=iters {
        match cr.step(apply) {
            Ok(norm) => {
                let rel = norm / r0;
                cr_res.push(rel.min(1e6));
                cr_it = k;
                if rel < tol {
                    break;
                }
            }
            Err(_) => {
                cr_div = true;
                break;
            }
        }
    }

    SolverBenchReport {
        kind: kind.to_owned(),
        size: n,
        traces: vec![
            SolverTrace {
                name: "Steepest Descent",
                residuals: sd_res,
                diverged: sd_div,
                iters: sd_it,
            },
            SolverTrace {
                name: "Conjugate Gradient",
                residuals: cg_res,
                diverged: cg_div,
                iters: cg_it,
            },
            SolverTrace {
                name: "Jacobi PCG",
                residuals: pcg_res,
                diverged: pcg_div,
                iters: pcg_it,
            },
            SolverTrace {
                name: "Conjugate Residual",
                residuals: cr_res,
                diverged: cr_div,
                iters: cr_it,
            },
        ],
    }
}
