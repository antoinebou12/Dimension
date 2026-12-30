//! What a dot product and a matrix times a vector do, step by step, for pages that explain them.
//!
//! To just compute them, use [`Vector::dot`](crate::Vector::dot) and the `*` of a matrix.

use crate::distance::cosine_similarity;
use crate::matrix::Matrix;
use crate::vector::Vector;

/// One term of a dot product.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotStep {
    /// aᵢ bᵢ
    pub product: f64,
    /// The sum of the products up to this one.
    pub sum: f64,
}

/// The products and sums of a · b, in order.
///
/// # Panics
///
/// If the vectors have different lengths.
#[must_use]
pub fn dot_steps(a: &Vector<f64>, b: &Vector<f64>) -> Vec<DotStep> {
    assert_eq!(a.rows(), b.rows(), "vectors must have the same length");
    let mut sum = 0.0;
    let step = |(a, b): (&f64, &f64)| {
        sum += a * b;
        DotStep {
            product: a * b,
            sum,
        }
    };
    a.data().iter().zip(b.data()).map(step).collect()
}

/// The vector a, taken apart into a part along b and a part at a right angle to it.
#[derive(Clone, Debug)]
pub struct Shadow {
    /// The part along b: the shadow that a throws on the line through b.
    pub along: Vector<f64>,
    /// The rest, which points straight away from b.
    pub across: Vector<f64>,
    /// Length of the shadow, negative if it points against b.
    pub length: f64,
    /// Angle between a and b from 0 to π. NaN if one of them is zero.
    pub angle: f64,
}

/// Projects a on the line through b. The shadow of a zero vector, or on one, is zero.
///
/// # Panics
///
/// If the vectors have different lengths.
#[must_use]
pub fn shadow(a: &Vector<f64>, b: &Vector<f64>) -> Shadow {
    let size = b.norm();
    let length = if size > 0.0 { a.dot(b) / size } else { 0.0 };
    let along = b.map(|x| if size > 0.0 { length * x / size } else { 0.0 });
    let angle = if a.norm() * size > 0.0 {
        cosine_similarity(a, b).acos()
    } else {
        f64::NAN
    };
    Shadow {
        across: a.zip_map(&along, |a, along| a - along),
        along,
        length,
        angle,
    }
}

/// One column of a matrix × vector product.
#[derive(Clone, Debug)]
pub struct ColumnStep {
    /// Column j, as long as vⱼ says.
    pub part: Vector<f64>,
    /// The sum of the parts up to this one.
    pub sum: Vector<f64>,
}

/// The product A v as a mix of the columns of A. The last sum is A v.
///
/// # Panics
///
/// If v does not have one number for each column.
#[must_use]
pub fn column_steps(a: &Matrix<f64>, v: &Vector<f64>) -> Vec<ColumnStep> {
    assert_eq!(a.cols(), v.rows(), "v needs one number for each column");
    let mut sum = Vector::from_slice(&vec![0.0; a.rows()]);
    let step = |j: usize| {
        let part: Vec<f64> = (0..a.rows()).map(|i| a.get(i, j) * v.get(j)).collect();
        let part = Vector::from_slice(&part);
        sum = sum.zip_map(&part, |sum, part| sum + part);
        ColumnStep {
            part,
            sum: sum.clone(),
        }
    };
    (0..a.cols()).map(step).collect()
}
