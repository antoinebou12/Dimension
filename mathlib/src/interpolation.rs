//! Curves through given points.
//!
//! - [`Spline`]: the natural cubic spline, smooth and without surprises between the points.
//! - [`Polynomial`]: the one polynomial through all points. It swings widely near the ends if there
//!   are many points at equal distances (Runge's phenomenon).
//! - [`linear`]: straight lines from point to point.
//!
//! References: C. de Boor, "A Practical Guide to Splines", Springer 1978,
//! <https://doi.org/10.1007/978-1-4612-6333-3>; J.-P. Berrut and L. N. Trefethen, "Barycentric
//! Lagrange Interpolation", SIAM Review 46(3), 2004, <https://doi.org/10.1137/S0036144502417715>.

use std::fmt;

/// Why there is no curve through the points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationError {
    /// A curve needs at least two points, and as many `y` as `x`.
    TooFew,
    /// The `x` must be numbers that grow from point to point.
    NotSorted,
}

impl fmt::Display for InterpolationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooFew => "a curve needs at least two points, with one y for each x",
            Self::NotSorted => "each x must be greater than the one before",
        })
    }
}

impl std::error::Error for InterpolationError {}

fn check(x: &[f64], y: &[f64]) -> Result<(), InterpolationError> {
    if x.len() < 2 || x.len() != y.len() {
        return Err(InterpolationError::TooFew);
    }
    if x.windows(2).all(|pair| pair[0] < pair[1]) {
        Ok(())
    } else {
        Err(InterpolationError::NotSorted)
    }
}

/// Number of the piece that holds `at`: the first or last piece for places outside.
fn piece(x: &[f64], at: f64) -> usize {
    x[1..x.len() - 1].partition_point(|&knot| knot <= at)
}

/// Straight lines from point to point. Outside of the points, the first or last line goes on.
///
/// # Errors
///
/// Fails if there are fewer than two points or the `x` do not grow.
pub fn linear(x: &[f64], y: &[f64], at: f64) -> Result<f64, InterpolationError> {
    check(x, y)?;
    let i = piece(x, at);
    let t = (at - x[i]) / (x[i + 1] - x[i]);
    Ok(y[i] + t * (y[i + 1] - y[i]))
}

/// A natural cubic spline: one cubic between each pair of neighbors. Value, slope and bend agree
/// where two pieces meet, and the bend is zero at both ends.
#[derive(Clone, Debug)]
pub struct Spline {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Second derivative at each point.
    bend: Vec<f64>,
}

impl Spline {
    /// The spline through the points. The bends follow from a tridiagonal linear system, so this
    /// takes time proportional to the number of points.
    ///
    /// # Errors
    ///
    /// Fails if there are fewer than two points or the `x` do not grow.
    ///
    /// # Examples
    ///
    /// ```
    /// use mathlib::interpolation::Spline;
    ///
    /// let spline = Spline::new(&[0.0, 1.0, 2.0], &[0.0, 1.0, 0.0])?;
    /// assert_eq!(spline.value(1.0), 1.0);
    /// assert!((spline.value(0.5) - 0.6875).abs() < 1e-15);
    /// # Ok::<(), mathlib::interpolation::InterpolationError>(())
    /// ```
    pub fn new(x: &[f64], y: &[f64]) -> Result<Self, InterpolationError> {
        check(x, y)?;
        let inner = x.len() - 2;
        let gap = |i: usize| x[i + 1] - x[i];
        let rise = |i: usize| (y[i + 1] - y[i]) / gap(i);
        let below: Vec<f64> = (0..inner).map(gap).collect();
        let middle: Vec<f64> = (0..inner).map(|i| 2.0 * (gap(i) + gap(i + 1))).collect();
        let above: Vec<f64> = (0..inner).map(|i| gap(i + 1)).collect();
        let mut right: Vec<f64> = (0..inner).map(|i| 6.0 * (rise(i + 1) - rise(i))).collect();
        solve_tridiagonal(&below, &middle, &above, &mut right);
        let mut bend = vec![0.0; x.len()];
        bend[1..=inner].copy_from_slice(&right);
        Ok(Self {
            x: x.to_vec(),
            y: y.to_vec(),
            bend,
        })
    }

    /// Height of the curve. Outside of the points, the first or last cubic goes on.
    #[must_use]
    pub fn value(&self, at: f64) -> f64 {
        let (i, h, a, b) = self.locate(at);
        let bends = (a.powi(3) - a) * self.bend[i] + (b.powi(3) - b) * self.bend[i + 1];
        a * self.y[i] + b * self.y[i + 1] + bends * h * h / 6.0
    }

    /// Slope of the curve.
    #[must_use]
    pub fn slope(&self, at: f64) -> f64 {
        let (i, h, a, b) = self.locate(at);
        let bends = (3.0 * b * b - 1.0) * self.bend[i + 1] - (3.0 * a * a - 1.0) * self.bend[i];
        (self.y[i + 1] - self.y[i]) / h + bends * h / 6.0
    }

    /// Second derivative at each point.
    #[must_use]
    pub fn bends(&self) -> &[f64] {
        &self.bend
    }

    /// Area under the curve from the first to the last point.
    #[must_use]
    pub fn integral(&self) -> f64 {
        (0..self.x.len() - 1)
            .map(|i| {
                let h = self.x[i + 1] - self.x[i];
                h * (self.y[i] + self.y[i + 1]) / 2.0
                    - h.powi(3) * (self.bend[i] + self.bend[i + 1]) / 24.0
            })
            .sum()
    }

    /// Piece, its width, and how much the left and the right end count at a place.
    fn locate(&self, at: f64) -> (usize, f64, f64, f64) {
        let i = piece(&self.x, at);
        let h = self.x[i + 1] - self.x[i];
        let b = (at - self.x[i]) / h;
        (i, h, 1.0 - b, b)
    }
}

/// The polynomial of the smallest degree through all points, in barycentric form.
#[derive(Clone, Debug)]
pub struct Polynomial {
    x: Vec<f64>,
    y: Vec<f64>,
    weights: Vec<f64>,
}

impl Polynomial {
    /// The polynomial through the points.
    ///
    /// # Errors
    ///
    /// Fails if there are fewer than two points or the `x` do not grow.
    pub fn new(x: &[f64], y: &[f64]) -> Result<Self, InterpolationError> {
        check(x, y)?;
        // Distances are measured in quarters of the width, which keeps the products near 1.
        let scale = 4.0 / (x[x.len() - 1] - x[0]);
        let weights = (0..x.len())
            .map(|i| {
                let others = x.iter().enumerate().filter(|(k, _)| *k != i);
                1.0 / others
                    .map(|(_, &other)| scale * (x[i] - other))
                    .product::<f64>()
            })
            .collect();
        Ok(Self {
            x: x.to_vec(),
            y: y.to_vec(),
            weights,
        })
    }

    /// Height of the curve.
    #[must_use]
    pub fn value(&self, at: f64) -> f64 {
        let (mut above, mut below) = (0.0, 0.0);
        for ((&x, &y), &weight) in self.x.iter().zip(&self.y).zip(&self.weights) {
            let distance = at - x;
            if distance == 0.0 {
                return y;
            }
            above += weight / distance * y;
            below += weight / distance;
        }
        above / below
    }
}

/// Solves a linear system with entries only on the diagonal and right next to it (Thomas
/// algorithm): row `i` is `below[i]·x[i-1] + middle[i]·x[i] + above[i]·x[i+1] = right[i]`. The
/// solution replaces `right`. `below[0]` and the last entry of `above` are not used.
///
/// It takes time proportional to the number of rows, where a full matrix needs the cube of it.
/// There is no pivoting, so each `middle` should be at least as large as its two neighbors
/// together, as in splines and heat problems.
///
/// # Panics
///
/// Panics if the slices differ in length.
///
/// # Examples
///
/// ```
/// use mathlib::interpolation::solve_tridiagonal;
///
/// let mut x = [1.0, 0.0, 1.0];
/// solve_tridiagonal(&[-1.0; 3], &[2.0; 3], &[-1.0; 3], &mut x);
/// assert!(x.iter().all(|x| (x - 1.0).abs() < 1e-15));
/// ```
pub fn solve_tridiagonal(below: &[f64], middle: &[f64], above: &[f64], right: &mut [f64]) {
    let n = right.len();
    assert!(
        below.len() == n && middle.len() == n && above.len() == n,
        "all diagonals need one entry per row"
    );
    if n == 0 {
        return;
    }
    // Downwards: remove the entry left of the diagonal.
    let mut scaled = vec![0.0; n];
    scaled[0] = above[0] / middle[0];
    right[0] /= middle[0];
    for i in 1..n {
        let pivot = middle[i] - below[i] * scaled[i - 1];
        scaled[i] = above[i] / pivot;
        right[i] = (right[i] - below[i] * right[i - 1]) / pivot;
    }
    // Upwards: insert what is known.
    for i in (0..n - 1).rev() {
        right[i] -= scaled[i] * right[i + 1];
    }
}
