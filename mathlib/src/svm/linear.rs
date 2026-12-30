//! Linear SVM (binary classification) via dual formulation and SMO.
//!
//! Data: `X` rows = samples, cols = features. Labels `y`: ±1.

use super::smo::{self, Solution};
use crate::events::debug;
use crate::matrix::Matrix;
use crate::vector::Vector;
use std::fmt;

/// Options for training a linear SVM.
#[derive(Clone, Debug)]
pub struct SvmOptions {
    /// Regularization parameter C (upper bound on `α_i`), above 0. Larger = less margin, fewer support vectors.
    pub c: f64,
    /// Maximum rounds of SMO. A round has as many steps as there are samples.
    pub max_iters: u32,
    /// Tolerance for KKT conditions (stop when no two samples disagree more about the bias).
    pub tol: f64,
}

impl Default for SvmOptions {
    fn default() -> Self {
        Self {
            c: 1.0,
            max_iters: 10_000,
            tol: 1e-3,
        }
    }
}

/// Trained linear SVM: weight vector and bias for prediction `sign(w·x + b)`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SvmResult {
    /// Weight vector (`n_features`).
    pub(crate) w: Vector<f64>,
    /// Bias term.
    pub(crate) b: f64,
}

impl SvmResult {
    /// The line for the weights `alpha` of the samples: w = Σ `α_i` `y_i` `x_i`.
    pub(crate) fn from_alpha(x: &Matrix<f64>, y: &[f64], alpha: &[f64], b: f64) -> Self {
        let mut w = Vector::with_capacity(x.cols());
        w.resize(x.cols());
        w.set_zero();
        for (i, (&alpha, &y)) in alpha.iter().zip(y).enumerate() {
            if alpha > 1e-12 {
                for j in 0..x.cols() {
                    w.set(j, w.get(j) + alpha * y * x.get(i, j));
                }
            }
        }
        Self { w, b }
    }

    /// Weight vector (same dimension as feature rows of training data).
    #[inline]
    pub fn weights(&self) -> &Vector<f64> {
        &self.w
    }

    /// Bias term.
    #[inline]
    pub fn bias(&self) -> f64 {
        self.b
    }

    /// The decision value w·x + b of one sample. Its sign is the label, and the margin is where it is
    /// between -1 and 1. `x` is a row of features (length `n_features`).
    #[must_use]
    pub fn decision_row(&self, x: &[f64]) -> f64 {
        x.iter()
            .enumerate()
            .fold(self.b, |sum, (i, &v)| sum + self.w.get(i) * v)
    }

    /// Predict label for one sample: +1 or -1. `x` is a row of features (length `n_features`).
    #[must_use]
    pub fn predict_row(&self, x: &[f64]) -> f64 {
        if self.decision_row(x) >= 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    /// Predict label for one sample given as matrix row index. `x` must have same number of cols as training data.
    #[must_use]
    pub fn predict_sample(&self, x: &Matrix<f64>, row: usize) -> f64 {
        let n = x.cols();
        let mut sum = self.b;
        for j in 0..n {
            sum += self.w.get(j) * x.get(row, j);
        }
        if sum >= 0.0 { 1.0 } else { -1.0 }
    }

    /// Predict labels for all rows of `x`. Returns a vector of ±1.
    #[must_use]
    pub fn predict(&self, x: &Matrix<f64>) -> Vec<f64> {
        (0..x.rows()).map(|i| self.predict_sample(x, i)).collect()
    }
}

/// Error from SVM training.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SvmError {
    /// Number of labels does not match number of samples.
    LabelLength,
    /// No samples or no features.
    EmptyData,
    /// Only one class present in labels (need both +1 and -1).
    SingleClass,
}

impl std::error::Error for SvmError {}

impl fmt::Display for SvmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SvmError::LabelLength => write!(f, "labels length does not match number of samples"),
            SvmError::EmptyData => write!(f, "empty data or zero features"),
            SvmError::SingleClass => write!(f, "only one class in labels (need both +1 and -1)"),
        }
    }
}

/// Labels as ±1, after a check that there is something to learn.
pub(super) fn checked_labels(x: &Matrix<f64>, y: &[f64]) -> Result<Vec<f64>, SvmError> {
    if y.len() != x.rows() {
        return Err(SvmError::LabelLength);
    }
    if x.rows() == 0 || x.cols() == 0 {
        return Err(SvmError::EmptyData);
    }
    let side = |&v: &f64| if v > 0.0 { 1.0 } else { -1.0 };
    let y: Vec<f64> = y.iter().map(side).collect();
    if y.iter().all(|v| *v > 0.0) || y.iter().all(|v| *v < 0.0) {
        return Err(SvmError::SingleClass);
    }
    Ok(y)
}

/// The matrix `x_i` · `x_j`, row by row.
pub(super) fn kernel_matrix(x: &Matrix<f64>) -> Vec<f64> {
    let n = x.rows();
    (0..n * n).map(|k| row_dot(x, k / n, k % n)).collect()
}

/// Dot product between row `i` and row `j` of matrix `x`.
fn row_dot(x: &Matrix<f64>, i: usize, j: usize) -> f64 {
    let n = x.cols();
    let mut sum = 0.0;
    for c in 0..n {
        sum += x.get(i, c) * x.get(j, c);
    }
    sum
}

/// Run linear SVM (binary classification). Labels in `y` are converted to ±1 (positive → 1, else -1).
/// Returns weight vector and bias for prediction `sign(w·x + b)`.
///
/// # Errors
///
/// Returns [`SvmError::LabelLength`] if `y.len() != x.rows()`.
/// Returns [`SvmError::EmptyData`] if no samples or no features.
/// Returns [`SvmError::SingleClass`] if all labels become the same after mapping to ±1.
pub fn svm(x: &Matrix<f64>, y: &[f64], options: Option<SvmOptions>) -> Result<SvmResult, SvmError> {
    let opts = options.unwrap_or_default();
    let y = checked_labels(x, y)?;
    debug!(n = x.rows(), n_features = x.cols(), c = opts.c, "svm fit");
    let Solution { alpha, bias } = smo::solve(&kernel_matrix(x), &y, &opts, |_, _, _, _| {});
    Ok(SvmResult::from_alpha(x, &y, &alpha, bias))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::Storage;

    #[test]
    fn row_dot_symmetric_and_diagonal() {
        let mut x = Matrix::with_storage(2, 3, Storage::Column);
        x.set(0, 0, 1.0);
        x.set(0, 1, 2.0);
        x.set(0, 2, 3.0);
        x.set(1, 0, 4.0);
        x.set(1, 1, 5.0);
        x.set(1, 2, 6.0);
        let d01 = row_dot(&x, 0, 1);
        let d10 = row_dot(&x, 1, 0);
        assert!((d01 - d10).abs() < 1e-12, "row_dot symmetric");
        assert!((d01 - (1.0 * 4.0 + 2.0 * 5.0 + 3.0 * 6.0)).abs() < 1e-12);
        let d00 = row_dot(&x, 0, 0);
        assert!(d00 >= 0.0 && (d00 - (1.0 + 4.0 + 9.0)).abs() < 1e-12);
    }
}
