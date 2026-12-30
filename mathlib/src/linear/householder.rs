//! QR decomposition with Householder mirrors, with every step kept, for pages that explain it.
//!
//! A mirror through the origin can put any vector onto an axis without a change of its length. One
//! mirror per column makes the matrix triangular: R = Hₙ … H₁ A. The same mirrors one after the other
//! are Q = H₁ … Hₙ.
//!
//! [`Qr`](super::qr::Qr) gets the same Q and R, up to signs, with the Gram–Schmidt method.
//! [`least_squares_errors`] compares how exact these ways are.
//!
//! ```
//! use mathlib::linear::householder::householder_steps;
//! use mathlib::{Matrix, Storage, Vector};
//!
//! let a = Matrix::from_vec(&[3.0, 4.0], 2, 1, Storage::Column);
//! let trace = householder_steps(&a, &Vector::from_slice(&[5.0, 5.0])).unwrap();
//! let r = &trace.last().r;
//! assert_eq!((r.get(0, 0), r.get(1, 0)), (-5.0, 0.0));
//! assert!((trace.solve().unwrap()[0] - 1.4).abs() < 1e-12);
//! ```

use super::chol::Cholesky;
use super::qr::{Qr, QrError};
use crate::matrix::Matrix;
use crate::types::Storage;
use crate::vector::Vector;

/// One mirror of the decomposition.
#[derive(Clone, Debug, PartialEq)]
pub struct Mirror {
    /// Unit vector at a right angle to the mirror. All zeros if the column already lies on its axis.
    pub normal: Vec<f64>,
    /// Where the mirror puts the column: this entry on the diagonal, and zeros below.
    pub target: f64,
}

/// The numbers after some of the mirrors.
#[derive(Clone, Debug)]
pub struct Stage {
    /// Hₖ … H₁ A, which becomes R.
    pub r: Matrix<f64>,
    /// H₁ … Hₖ, which becomes Q (m × m).
    pub q: Matrix<f64>,
    /// Hₖ … H₁ b, the right side seen in the same mirrors.
    pub c: Vec<f64>,
}

/// All steps of one decomposition.
#[derive(Clone, Debug)]
pub struct HouseholderSteps {
    /// One mirror per column that has entries below the diagonal.
    pub mirrors: Vec<Mirror>,
    /// The numbers before the first mirror and after each of them.
    pub stages: Vec<Stage>,
}

/// Runs a QR decomposition of `a` and applies the same mirrors to `b`.
///
/// # Errors
///
/// [`QrError::Empty`] if `a` has no columns, and [`QrError::RankDeficient`] if it has more columns
/// than rows.
///
/// # Panics
///
/// Panics if `b` does not have one entry per row of `a`.
pub fn householder_steps(a: &Matrix<f64>, b: &Vector<f64>) -> Result<HouseholderSteps, QrError> {
    let (m, n) = (a.rows(), a.cols());
    if n == 0 {
        return Err(QrError::Empty);
    }
    if m < n {
        return Err(QrError::RankDeficient);
    }
    assert_eq!(b.rows(), m, "b needs one entry per row of A");
    let mut q = Matrix::with_storage(m, m, Storage::Column);
    q.set_identity();
    let mut r = Matrix::with_storage(m, n, Storage::Column);
    r.copy_from(a);
    let c = b.data().to_vec();
    let mut stages = vec![Stage { r, q, c }];
    let mut mirrors = Vec::new();
    for k in 0..n.min(m - 1) {
        let mirror = mirror_for(&stages[k].r, k);
        stages.push(stages[k].reflect(&mirror, k));
        mirrors.push(mirror);
    }
    Ok(HouseholderSteps { mirrors, stages })
}

/// The mirror that puts the part of column `k` from the diagonal down onto the diagonal.
fn mirror_for(r: &Matrix<f64>, k: usize) -> Mirror {
    let first = r.get(k, k);
    let mut normal: Vec<f64> = (0..r.rows()).map(|i| r.get(i, k)).collect();
    normal[..=k].fill(0.0);
    let below = dot(&normal, &normal);
    if below == 0.0 {
        let target = first;
        return Mirror { normal, target };
    }
    // Of the two ends of the axis, the farther one: then nothing cancels in `first - target`.
    let target = -(first * first + below).sqrt().copysign(first);
    normal[k] = first - target;
    let length = dot(&normal, &normal).sqrt();
    for v in &mut normal {
        *v /= length;
    }
    Mirror { normal, target }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Mirrors the vector `x`.
fn reflect(x: &mut [f64], normal: &[f64]) {
    let twice = 2.0 * dot(x, normal);
    for (x, v) in x.iter_mut().zip(normal) {
        *x -= twice * v;
    }
}

impl Stage {
    /// The numbers after the mirror for column `k`: H R, Q H and H c.
    fn reflect(&self, mirror: &Mirror, k: usize) -> Stage {
        let normal = &mirror.normal;
        let mut next = self.clone();
        let m = self.r.rows();
        // The matrices are stored column by column.
        for column in next.r.data_mut().chunks_mut(m) {
            reflect(column, normal);
        }
        // The mirror puts zeros here. Rounding would leave tiny numbers.
        next.r.set(k, k, mirror.target);
        for i in k + 1..m {
            next.r.set(i, k, 0.0);
        }
        for i in 0..m {
            let mut row: Vec<f64> = (0..m).map(|j| self.q.get(i, j)).collect();
            reflect(&mut row, normal);
            for (j, &value) in row.iter().enumerate() {
                next.q.set(i, j, value);
            }
        }
        reflect(&mut next.c, normal);
        next
    }
}

impl HouseholderSteps {
    /// The numbers after the last mirror.
    ///
    /// # Panics
    ///
    /// Never: there is always the stage before the first mirror.
    pub fn last(&self) -> &Stage {
        self.stages.last().expect("the first stage always exists")
    }

    /// The x with the smallest ‖Ax − b‖, from R x = Qᵀb, solved from the bottom to the top.
    ///
    /// # Errors
    ///
    /// [`QrError::RankDeficient`] if a column is a combination of the others, up to rounding.
    pub fn solve(&self) -> Result<Vec<f64>, QrError> {
        let Stage { r, c, .. } = self.last();
        let n = r.cols();
        let largest = r.data().iter().fold(0.0_f64, |s, v| s.max(v.abs()));
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            if r.get(i, i).abs() <= 1e-15 * largest {
                return Err(QrError::RankDeficient);
            }
            let known: f64 = (i + 1..n).map(|j| r.get(i, j) * x[j]).sum();
            x[i] = (c[i] - known) / r.get(i, i);
        }
        Ok(x)
    }

    /// ‖Ax − b‖ of the best x: the part of Qᵀb that no x can reach.
    pub fn distance(&self) -> f64 {
        let Stage { r, c, .. } = self.last();
        dot(&c[r.cols()..], &c[r.cols()..]).sqrt()
    }
}

/// How far x is from the right answer, relative to its size, for three ways to solve the same least
/// squares problem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeastSquaresErrors {
    /// Condition number of A: how much an error in b can grow.
    pub condition: f64,
    /// Cholesky decomposition of AᵀA. `None` if rounding makes AᵀA singular.
    pub normal_equations: Option<f64>,
    /// Householder mirrors, as in [`householder_steps`].
    pub householder: Option<f64>,
    /// [`Qr`], the Gram–Schmidt method, with [`Qr::solve`].
    pub gram_schmidt: Option<f64>,
}

/// Solves min ‖Ax − b‖ for two columns that are almost parallel, (1, ε, 0) and (1, 0, ε). The b
/// belongs to x = (1, 2), so the error is known. This matrix is an example of P. Läuchli.
///
/// Rounding is sometimes lucky, so each error is the largest one for 16 values from ε to 2ε.
pub fn least_squares_errors(epsilon: f64) -> LeastSquaresErrors {
    let worst = |a: Option<f64>, b: Option<f64>| Some(a?.max(b?));
    (1..16)
        .map(|k| errors_at(epsilon * (1.0 + f64::from(k) / 16.0)))
        .fold(errors_at(epsilon), |all, one| LeastSquaresErrors {
            condition: all.condition,
            normal_equations: worst(all.normal_equations, one.normal_equations),
            householder: worst(all.householder, one.householder),
            gram_schmidt: worst(all.gram_schmidt, one.gram_schmidt),
        })
}

fn errors_at(epsilon: f64) -> LeastSquaresErrors {
    let a = Matrix::from_vec(
        &[1.0, epsilon, 0.0, 1.0, 0.0, epsilon],
        3,
        2,
        Storage::Column,
    );
    let b = Vector::from_slice(&[3.0, epsilon, 2.0 * epsilon]);
    let error = |x: &[f64]| (x[0] - 1.0).hypot(x[1] - 2.0) / 5.0_f64.sqrt();
    let (gram, right) = normal_equations(&a, &b);
    LeastSquaresErrors {
        condition: (2.0 + epsilon * epsilon).sqrt() / epsilon,
        normal_equations: Cholesky::new(&gram)
            .ok()
            .map(|chol| error(chol.solve(&right).data())),
        householder: householder_steps(&a, &b)
            .and_then(|steps| steps.solve())
            .ok()
            .map(|x| error(&x)),
        gram_schmidt: Qr::new(&a).ok().map(|qr| error(qr.solve(&b).data())),
    }
}

/// AᵀA and Aᵀb.
fn normal_equations(a: &Matrix<f64>, b: &Vector<f64>) -> (Matrix<f64>, Vector<f64>) {
    let mut gram = Matrix::with_storage(a.cols(), a.cols(), Storage::Column);
    a.transpose().mul_into(a, &mut gram);
    let right: Vec<f64> = (0..a.cols())
        .map(|j| (0..a.rows()).map(|i| a.get(i, j) * b.get(i)).sum())
        .collect();
    (gram, Vector::from_slice(&right))
}
