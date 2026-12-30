//! The steps of a Cholesky decomposition, column by column, for pages that explain it.
//!
//! [`Cholesky`](super::chol::Cholesky) computes the same numbers row by row. Here, every finished
//! column is taken away from the matrix at once, so that the rest shows what is still missing.
//! As a function, xᵀAx is a bowl, and every column of L takes one square out of it:
//! xᵀAx = (l₁ᵀx)² + (l₂ᵀx)² + … If the rest needs the root of a negative number, there is no such
//! sum: A is a saddle and not a bowl.
//!
//! ```
//! use mathlib::linear::chol_steps::{CholeskyAction, cholesky_steps};
//! use mathlib::{Matrix, Storage};
//!
//! let saddle = Matrix::from_vec(&[1.0, 2.0, 2.0, 1.0], 2, 2, Storage::Column);
//! let trace = cholesky_steps(&saddle).unwrap();
//! assert_eq!(trace.last().action, CholeskyAction::Stop(1));
//! assert_eq!(trace.downhill, Some(vec![-2.0, 1.0])); // xᵀAx = −3 there
//! ```

use super::chol::CholError;
use crate::decomposition::svd::svd_econ;
use crate::matrix::Matrix;
use crate::types::Storage;

/// What a step does. The number is the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CholeskyAction {
    /// Nothing is done yet: L is zero and the rest is A.
    Start,
    /// The entry on the diagonal is the root of the entry of the rest.
    Root(usize),
    /// The entries below it are those of the rest, divided by that root.
    Divide(usize),
    /// The finished column l takes l lᵀ away from the rest.
    Subtract(usize),
    /// The number under the root is zero or negative: A is not positive definite.
    Stop(usize),
}

/// L and the rest after a step.
#[derive(Clone, Debug)]
pub struct CholeskyStep {
    /// What happened.
    pub action: CholeskyAction,
    /// The lower triangle L as far as it is known.
    pub l: Matrix<f64>,
    /// A − L Lᵀ of the columns that were taken away.
    pub rest: Matrix<f64>,
}

/// All steps of one decomposition.
#[derive(Clone, Debug)]
pub struct CholeskySteps {
    /// From the start to the last column, or to the step that fails.
    pub steps: Vec<CholeskyStep>,
    /// If it failed: a direction x in which xᵀAx is not positive.
    pub downhill: Option<Vec<f64>>,
}

/// Runs a Cholesky decomposition column by column and keeps every step.
///
/// # Errors
///
/// [`CholError::NotSquare`] if `a` is not square, and [`CholError::NotSPD`] if it is not symmetric.
/// A symmetric matrix that is not positive definite is no error: the last step then is
/// [`CholeskyAction::Stop`].
pub fn cholesky_steps(a: &Matrix<f64>) -> Result<CholeskySteps, CholError> {
    let n = a.rows();
    if a.cols() != n {
        return Err(CholError::NotSquare);
    }
    if (0..n).any(|i| (0..i).any(|j| (a.get(i, j) - a.get(j, i)).abs() > 0.0)) {
        return Err(CholError::NotSPD);
    }
    let mut now = CholeskyStep {
        action: CholeskyAction::Start,
        l: zeros(n),
        rest: a.clone(),
    };
    let mut steps = vec![now.clone()];
    let mut keep = |now: &mut CholeskyStep, action| {
        now.action = action;
        steps.push(now.clone());
    };
    for j in 0..n {
        let pivot = now.rest.get(j, j);
        if pivot.is_nan() || pivot <= 0.0 {
            keep(&mut now, CholeskyAction::Stop(j));
            let downhill = Some(downhill(&now.l, j));
            return Ok(CholeskySteps { steps, downhill });
        }
        now.l.set(j, j, pivot.sqrt());
        keep(&mut now, CholeskyAction::Root(j));
        if j + 1 < n {
            for i in j + 1..n {
                now.l.set(i, j, now.rest.get(i, j) / now.l.get(j, j));
            }
            keep(&mut now, CholeskyAction::Divide(j));
        }
        subtract_column(&mut now, j);
        keep(&mut now, CholeskyAction::Subtract(j));
    }
    let downhill = None;
    Ok(CholeskySteps { steps, downhill })
}

fn zeros(n: usize) -> Matrix<f64> {
    let mut out = Matrix::with_storage(n, n, Storage::Column);
    out.set_zero();
    out
}

/// Takes l lᵀ of column `j` away from the rest.
fn subtract_column(now: &mut CholeskyStep, j: usize) {
    for i in j..now.l.rows() {
        for k in j..now.l.rows() {
            let left = now.rest.get(i, k) - now.l.get(i, j) * now.l.get(k, j);
            // The row and the column of the pivot are used up. Rounding would leave tiny numbers.
            now.rest
                .set(i, k, if i == j || k == j { 0.0 } else { left });
        }
    }
}

/// The direction that the pivot `j` stands for: xⱼ = 1, and the entries before it are such that the
/// squares of the finished columns are zero. There, xᵀAx is exactly the pivot.
fn downhill(l: &Matrix<f64>, j: usize) -> Vec<f64> {
    let mut x = vec![0.0; l.rows()];
    x[j] = 1.0;
    for i in (0..j).rev() {
        let sum: f64 = (i + 1..=j).map(|k| l.get(k, i) * x[k]).sum();
        x[i] = -sum / l.get(i, i);
    }
    x
}

impl CholeskySteps {
    /// The last step.
    ///
    /// # Panics
    ///
    /// Never: there is always the step before the first column.
    pub fn last(&self) -> &CholeskyStep {
        self.steps.last().expect("the first step always exists")
    }

    /// Solves A x = b in two halves: L y = b from the top to the bottom, and Lᵀ x = y from the
    /// bottom to the top. Returns y and x, or `None` if A is not positive definite.
    ///
    /// # Panics
    ///
    /// Panics if `b` does not have one entry per row of A.
    pub fn solve(&self, b: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
        let l = &self.last().l;
        let n = l.rows();
        assert_eq!(b.len(), n, "b needs one entry per row of A");
        if self.downhill.is_some() {
            return None;
        }
        let mut y = vec![0.0; n];
        for i in 0..n {
            let known: f64 = (0..i).map(|j| l.get(i, j) * y[j]).sum();
            y[i] = (b[i] - known) / l.get(i, i);
        }
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let known: f64 = (i + 1..n).map(|j| l.get(j, i) * x[j]).sum();
            x[i] = (y[i] - known) / l.get(i, i);
        }
        Some((y, x))
    }
}

/// Curvatures of xᵀAx along its axes, the smallest first, and the axes as columns of a matrix.
///
/// Adding a large enough multiple of the identity makes all eigenvalues positive without a change of
/// the axes. Then the singular values are the eigenvalues.
///
/// # Errors
///
/// [`CholError::NotSquare`] if `a` is not square.
pub fn bowl_axes(a: &Matrix<f64>) -> Result<(Vec<f64>, Matrix<f64>), CholError> {
    let n = a.rows();
    if a.cols() != n {
        return Err(CholError::NotSquare);
    }
    let shift = a.data().iter().map(|v| v * v).sum::<f64>().sqrt();
    let mut lifted = a.clone();
    for i in 0..n {
        lifted.set(i, i, a.get(i, i) + shift);
    }
    let svd = svd_econ(&lifted);
    let mut axes = zeros(n);
    for j in 0..n {
        for i in 0..n {
            axes.set(i, j, svd.v().get(i, n - 1 - j));
        }
    }
    let curvatures = (0..n).rev().map(|j| svd.sigma().get(j) - shift).collect();
    Ok((curvatures, axes))
}

/// Multiplications and divisions of a Cholesky decomposition of size `n`. The roots are extra.
pub fn cholesky_work(n: usize) -> usize {
    (0..n).map(|below| below + below * (below + 1) / 2).sum()
}

/// Multiplications and divisions of an LU decomposition of size `n`.
pub fn lu_work(n: usize) -> usize {
    (0..n).map(|below| below + below * below).sum()
}

/// `count` random points of the standard normal distribution as columns. A `seed` always gives the
/// same points.
///
/// L times such a point is a random point whose covariance is A = L Lᵀ.
pub fn normal_points(dimension: usize, count: usize, seed: u32) -> Matrix<f64> {
    let mut state = u64::from(seed) + 0x9e37_79b9_7f4a_7c15;
    // xorshift64: a random number in (0, 1].
    let mut uniform = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 11) as f64 + 1.0) / (1_u64 << 53) as f64
    };
    let mut points = Matrix::with_storage(dimension, count, Storage::Column);
    // Box and Muller: a random length and a random angle.
    for value in points.data_mut() {
        let (length, turn) = ((-2.0 * uniform().ln()).sqrt(), uniform());
        *value = length * (std::f64::consts::TAU * turn).cos();
    }
    points
}
