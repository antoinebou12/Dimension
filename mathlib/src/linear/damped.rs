//! The steps of damped least squares, for pages that explain it.
//!
//! [`damped_least_squares`](super::solve::damped_least_squares) finds the x with the smallest
//! ‖Ax − b‖² + λ²‖x‖². [`damped_steps`] keeps the matrices on the way: S = AAᵀ + λ²I, y from S y = b,
//! and x = Aᵀy. [`directions`] shows the same through the singular values: along each singular
//! direction, the answer is the share of b times σ / (σ² + λ²), where 1 / σ would be exact.
//!
//! ```
//! use mathlib::linear::damped::{damped_steps, directions};
//! use mathlib::{Matrix, Storage};
//!
//! let a = Matrix::from_vec(&[1.0, 0.0, 0.0, 0.01], 2, 2, Storage::Column);
//! let d = directions(&a, &[1.0, 1.0]);
//! assert!((d[1].exact_gain - 100.0).abs() < 1e-9); // without damping, x₂ = 100
//! let x = damped_steps(&a, &[1.0, 1.0], 0.1).unwrap().x;
//! assert!((x[1] - 0.01 / 0.0101).abs() < 1e-9); // with λ = 0.1, about 1
//! ```

use super::chol::Cholesky;
use super::solve::SolveError;
use crate::decomposition::svd::svd_econ;
use crate::matrix::Matrix;
use crate::types::Storage;
use crate::vector::Vector;

/// The numbers of one damped solution.
#[derive(Clone, Debug)]
pub struct DampedSteps {
    /// AAᵀ.
    pub square: Matrix<f64>,
    /// S = AAᵀ + λ²I.
    pub damped: Matrix<f64>,
    /// The solution of S y = b.
    pub y: Vec<f64>,
    /// x = Aᵀy.
    pub x: Vec<f64>,
    /// ‖Ax − b‖.
    pub error: f64,
    /// ‖x‖.
    pub size: f64,
}

/// Solves min ‖Ax − b‖² + λ²‖x‖² and keeps the numbers on the way.
///
/// # Errors
///
/// [`SolveError::Singular`] if S has no Cholesky decomposition. This happens only for λ = 0, or for a
/// λ that is lost in rounding.
///
/// # Panics
///
/// Panics if `b` does not have one entry per row of `a`.
pub fn damped_steps(a: &Matrix<f64>, b: &[f64], lambda: f64) -> Result<DampedSteps, SolveError> {
    let (m, n) = (a.rows(), a.cols());
    assert_eq!(b.len(), m, "b needs one entry per row of A");
    let mut square = Matrix::with_storage(m, m, Storage::Column);
    a.mul_into(&a.transpose(), &mut square);
    let mut damped = square.clone();
    for i in 0..m {
        damped.set(i, i, square.get(i, i) + lambda * lambda);
    }
    let y = Cholesky::new(&damped)?
        .solve(&Vector::from_slice(b))
        .data()
        .to_vec();
    let x: Vec<f64> = (0..n)
        .map(|j| (0..m).map(|i| a.get(i, j) * y[i]).sum())
        .collect();
    Ok(DampedSteps {
        error: distance(a, &x, b),
        size: length(&x),
        square,
        damped,
        y,
        x,
    })
}

fn length(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// ‖Ax − b‖
fn distance(a: &Matrix<f64>, x: &[f64], b: &[f64]) -> f64 {
    let miss: Vec<f64> = (0..a.rows())
        .map(|i| (0..a.cols()).map(|j| a.get(i, j) * x[j]).sum::<f64>() - b[i])
        .collect();
    length(&miss)
}

/// One singular direction of A and the part of b along it.
#[derive(Clone, Debug)]
pub struct Direction {
    /// The singular value σ.
    pub sigma: f64,
    /// The direction in the space of b (a column of U).
    pub output: Vec<f64>,
    /// The direction in the space of x (a column of V).
    pub input: Vec<f64>,
    /// How much of b points along `output`.
    pub share: f64,
    /// 1 / σ, the factor from the share to the part of the exact x. Infinite for σ = 0.
    pub exact_gain: f64,
}

/// Splits `b` along the singular directions of `a`, the strongest one first.
///
/// # Panics
///
/// Panics if `b` does not have one entry per row of `a`.
pub fn directions(a: &Matrix<f64>, b: &[f64]) -> Vec<Direction> {
    assert_eq!(b.len(), a.rows(), "b needs one entry per row of A");
    let svd = svd_econ(a);
    let column = |m: &Matrix<f64>, j: usize| (0..m.rows()).map(|i| m.get(i, j)).collect();
    (0..svd.sigma().rows())
        .map(|j| {
            let output: Vec<f64> = column(svd.u(), j);
            let sigma = svd.sigma().get(j);
            Direction {
                sigma,
                share: output.iter().zip(b).map(|(u, b)| u * b).sum(),
                output,
                input: column(svd.v(), j),
                exact_gain: 1.0 / sigma,
            }
        })
        .collect()
}

/// σ / (σ² + λ²), the factor of a direction with damping. It is never above 1 / (2λ).
pub fn damped_gain(sigma: f64, lambda: f64) -> f64 {
    let sum = sigma * sigma + lambda * lambda;
    if sum == 0.0 { 0.0 } else { sigma / sum }
}

/// Error ‖Ax − b‖ and size ‖x‖ of the damped answer for each λ.
///
/// # Panics
///
/// Panics if `b` does not have one entry per row of `a`.
pub fn trade_off(a: &Matrix<f64>, b: &[f64], lambdas: &[f64]) -> Vec<[f64; 2]> {
    let directions = directions(a, b);
    lambdas
        .iter()
        .map(|&lambda| {
            let mut x = vec![0.0; a.cols()];
            for d in &directions {
                let part = d.share * damped_gain(d.sigma, lambda);
                for (x, v) in x.iter_mut().zip(&d.input) {
                    *x += part * v;
                }
            }
            [distance(a, &x, b), length(&x)]
        })
        .collect()
}

/// A flat robot arm with two links, the usual example of a matrix that becomes singular.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoLinkArm {
    /// Lengths of the links.
    pub links: [f64; 2],
    /// Angle of the first link against the x axis, and of the second link against the first.
    pub angles: [f64; 2],
}

impl TwoLinkArm {
    /// The elbow and the hand. The shoulder is at the origin.
    pub fn joints(&self) -> [[f64; 2]; 2] {
        let [first, second] = [self.angles[0], self.angles[0] + self.angles[1]];
        let elbow = [self.links[0] * first.cos(), self.links[0] * first.sin()];
        let hand = [
            elbow[0] + self.links[1] * second.cos(),
            elbow[1] + self.links[1] * second.sin(),
        ];
        [elbow, hand]
    }

    /// The Jacobian: column j is the velocity of the hand when only joint j turns, by 1 radian per
    /// second. It is at a right angle to the line from the joint to the hand.
    pub fn jacobian(&self) -> Matrix<f64> {
        let [elbow, hand] = self.joints();
        let entries = [-hand[1], hand[0], elbow[1] - hand[1], hand[0] - elbow[0]];
        Matrix::from_vec(&entries, 2, 2, Storage::Column)
    }
}
