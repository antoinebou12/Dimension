//! The training of an SVM step by step, for pictures.

use super::{SvmError, SvmOptions, linear, rbf, smo};
use crate::matrix::Matrix;

/// What shape the border between the two groups can have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SvmKernel {
    /// Straight, as with [`super::svm`].
    Linear,
    /// Curved, as with [`super::svm_rbf`] and its γ.
    Rbf(f64),
}

/// The state before a step of the training. The last one is the solution.
#[derive(Clone, Debug, PartialEq)]
pub struct SvmStep {
    /// The weight of each sample, from 0 to C.
    pub alpha: Vec<f64>,
    /// Bias term.
    pub bias: f64,
    /// How much two samples disagree about the bias at most. The training stops at
    /// [`SvmOptions::tol`].
    pub gap: f64,
    /// The two samples whose weights change next.
    pub pair: Option<[usize; 2]>,
}

/// Trains an SVM as [`super::svm`] or [`super::svm_rbf`], and keeps every state on the way.
///
/// # Errors
///
/// The same as [`super::svm`].
pub fn svm_steps(
    x: &Matrix<f64>,
    y: &[f64],
    kernel: SvmKernel,
    options: Option<SvmOptions>,
) -> Result<Vec<SvmStep>, SvmError> {
    let y = linear::checked_labels(x, y)?;
    let matrix = match kernel {
        SvmKernel::Linear => linear::kernel_matrix(x),
        SvmKernel::Rbf(gamma) => rbf::kernel_matrix(x, gamma),
    };
    let options = options.unwrap_or_default();
    let mut steps = Vec::new();
    smo::solve(&matrix, &y, &options, |alpha, bias, gap, pair| {
        steps.push(SvmStep {
            alpha: alpha.to_vec(),
            bias,
            gap,
            pair,
        });
    });
    Ok(steps)
}
