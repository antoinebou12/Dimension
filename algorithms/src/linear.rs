//! A small solver for systems of linear equations.
//!
//! Circuits and trusses have a few dozen unknowns, where elimination on one flat array is the
//! fastest way. For large or sparse systems, use the crate `mathlib`.

use std::fmt;

/// The equations have no solution, or more than one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Singular {
    /// The unknown that no equation determines.
    pub column: usize,
}

impl fmt::Display for Singular {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no equation determines unknown {}", self.column)
    }
}

impl std::error::Error for Singular {}

/// Solves `a x = b` by Gaussian elimination with row pivoting, in O(n³).
///
/// `a` holds the n × n matrix row by row and is used as scratch space. The solution replaces `b`.
///
/// # Errors
///
/// [`Singular`] if a pivot is zero, compared to the largest entry of `a`.
///
/// # Panics
///
/// If `a` does not have the square of the length of `b` entries.
///
/// # Examples
///
/// ```
/// // 2x + y = 3 and x + 3y = 5
/// let mut a = [2.0, 1.0, 1.0, 3.0];
/// let mut b = [3.0, 5.0];
/// algorithms::linear::solve_in_place(&mut a, &mut b)?;
/// assert!((b[0] - 0.8).abs() < 1e-12 && (b[1] - 1.4).abs() < 1e-12);
/// # Ok::<(), algorithms::linear::Singular>(())
/// ```
pub fn solve_in_place(a: &mut [f64], b: &mut [f64]) -> Result<(), Singular> {
    let n = b.len();
    assert_eq!(a.len(), n * n, "the matrix must be square");
    let largest = a.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    for column in 0..n {
        let mut pivot = column;
        for row in column + 1..n {
            if a[row * n + column].abs() > a[pivot * n + column].abs() {
                pivot = row;
            }
        }
        let size = a[pivot * n + column].abs();
        if size.is_nan() || size <= 1e-13 * largest {
            return Err(Singular { column });
        }
        if pivot != column {
            let (above, below) = a.split_at_mut(pivot * n);
            above[column * n..][..n].swap_with_slice(&mut below[..n]);
            b.swap(pivot, column);
        }
        let (above, below) = a.split_at_mut((column + 1) * n);
        let top = &above[column * n..];
        for (row, line) in below.chunks_exact_mut(n).enumerate() {
            let factor = line[column] / top[column];
            if factor != 0.0 {
                for (x, y) in line[column..].iter_mut().zip(&top[column..]) {
                    *x -= factor * y;
                }
                b[column + 1 + row] -= factor * b[column];
            }
        }
    }
    for row in (0..n).rev() {
        let line = &a[row * n..][..n];
        let known: f64 = (row + 1..n).map(|k| line[k] * b[k]).sum();
        b[row] = (b[row] - known) / line[row];
    }
    Ok(())
}
