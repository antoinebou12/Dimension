//! Gaussians: a bell curve in 1D, a hill in 2D and a soft blob in 3D.
//!
//! A Gaussian has a mean, which says where it is, and a covariance, which says how wide it is and in
//! which directions. In 1D the covariance is one number, the square of the standard deviation. In
//! more dimensions it is a symmetric matrix. Its Cholesky factor L, a triangular matrix with
//! L·Lᵀ = covariance, does all of the work: it stretches a round bell into the given shape, and
//! solving with it turns the shape back into a round bell. For the few dimensions here, each
//! operation costs a handful of multiplications.
//!
//! The formulas for the density, for the product and for the samples are those of Rasmussen and
//! Williams, *Gaussian Processes for Machine Learning*, 2006, appendix A.2.

use super::Pcg32;
use super::distributions::{normal, normal_cdf};
use std::f64::consts::TAU;
use std::fmt;

/// There is no Gaussian with this covariance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadCovariance {
    /// The entries on both sides of the diagonal differ.
    NotSymmetric,
    /// In some direction, the width is zero, not a number, or the square root of a negative number.
    NotPositive,
}

impl fmt::Display for BadCovariance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSymmetric => "a covariance matrix must be symmetric",
            Self::NotPositive => "a covariance matrix must have a width in every direction",
        })
    }
}

impl std::error::Error for BadCovariance {}

/// A Gaussian in `N` dimensions, usually 1, 2 or 3.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::gaussian::Gaussian;
///
/// // Wide in x, narrow in y, and turned, because the entries beside the diagonal are not 0.
/// let hill = Gaussian::new([1.0, 2.0], [[4.0, 1.2], [1.2, 1.0]])?;
/// assert!(hill.density([1.0, 2.0]) > hill.density([1.0, 3.0]));
/// // Along the long side, the way down is less steep.
/// assert!(hill.density([3.0, 2.6]) > hill.density([3.0, 1.4]));
/// # Ok::<(), algorithms::more_statistic::gaussian::BadCovariance>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gaussian<const N: usize> {
    mean: [f64; N],
    covariance: [[f64; N]; N],
    /// The Cholesky factor of the covariance. Everything above the diagonal is 0.
    factor: [[f64; N]; N],
    /// The density at the mean.
    peak: f64,
}

impl<const N: usize> Gaussian<N> {
    /// Takes the middle and the covariance matrix.
    ///
    /// # Errors
    ///
    /// [`BadCovariance`] if the matrix is not symmetric, or if it is flat in some direction.
    pub fn new(mean: [f64; N], covariance: [[f64; N]; N]) -> Result<Self, BadCovariance> {
        let mut factor = [[0.0; N]; N];
        for i in 0..N {
            for j in 0..=i {
                let difference = (covariance[i][j] - covariance[j][i]).abs();
                if difference > 1e-9 * (covariance[i][i] * covariance[j][j]).abs().sqrt() {
                    return Err(BadCovariance::NotSymmetric);
                }
                let known: f64 = (0..j).map(|k| factor[i][k] * factor[j][k]).sum();
                let rest = covariance[i][j] - known;
                factor[i][j] = if i > j {
                    rest / factor[j][j]
                } else if rest > 1e-14 * covariance[i][i] && rest.is_finite() {
                    rest.sqrt()
                } else {
                    return Err(BadCovariance::NotPositive);
                };
            }
        }
        // The determinant of L is the product of its diagonal, and the root of that of L·Lᵀ.
        let volume: f64 = (0..N).map(|i| factor[i][i] * TAU.sqrt()).product();
        Ok(Self {
            mean,
            covariance,
            factor,
            peak: 1.0 / volume,
        })
    }

    /// The middle.
    #[must_use]
    pub fn mean(&self) -> [f64; N] {
        self.mean
    }

    /// The covariance matrix. Its diagonal has the square of the standard deviation along each axis.
    #[must_use]
    pub fn covariance(&self) -> [[f64; N]; N] {
        self.covariance
    }

    /// The Cholesky factor of the covariance.
    #[must_use]
    pub fn factor(&self) -> [[f64; N]; N] {
        self.factor
    }

    /// The height of the bell, hill or blob at a point. Together, all heights sum up to 1.
    #[must_use]
    pub fn density(&self, point: [f64; N]) -> f64 {
        self.peak * (-0.5 * self.squared_distance(point)).exp()
    }

    /// The square of the distance from the middle, counted in standard deviations.
    ///
    /// This is the distance of Mahalanobis. All points with the distance 1 form an ellipse in 2D,
    /// and an ellipsoid in 3D.
    #[must_use]
    pub fn squared_distance(&self, point: [f64; N]) -> f64 {
        let round = self.unstretch(std::array::from_fn(|i| point[i] - self.mean[i]));
        round.iter().map(|v| v * v).sum()
    }

    /// Solves L·y = x from the first row to the last one. If x comes from this Gaussian with the
    /// mean 0, then y comes from the round one with the width 1.
    fn unstretch(&self, x: [f64; N]) -> [f64; N] {
        let mut y = [0.0; N];
        for i in 0..N {
            let known: f64 = (0..i).map(|k| self.factor[i][k] * y[k]).sum();
            y[i] = (x[i] - known) / self.factor[i][i];
        }
        y
    }

    /// Draws a random point: a round cloud, stretched and turned by L, and moved to the mean.
    pub fn sample(&self, random: &mut Pcg32) -> [f64; N] {
        let round: [f64; N] = std::array::from_fn(|_| normal(random, 0.0, 1.0));
        std::array::from_fn(|i| self.mean[i] + dot(&self.factor[i], &round))
    }

    /// The sum of a random point from this Gaussian and an independent one from another Gaussian.
    ///
    /// It is a Gaussian again. The means add up, and the covariances too.
    ///
    /// # Errors
    ///
    /// [`BadCovariance`] if the numbers are too large for an `f64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::more_statistic::gaussian::Gaussian;
    ///
    /// // Widths of 3 and 4 give 5, as in a triangle with a right angle.
    /// let a = Gaussian::new([10.0], [[9.0]])?;
    /// let b = Gaussian::new([20.0], [[16.0]])?;
    /// assert_eq!(a.plus(&b)?, Gaussian::new([30.0], [[25.0]])?);
    /// # Ok::<(), algorithms::more_statistic::gaussian::BadCovariance>(())
    /// ```
    pub fn plus(&self, other: &Self) -> Result<Self, BadCovariance> {
        let mean = std::array::from_fn(|i| self.mean[i] + other.mean[i]);
        Self::new(mean, self.added_covariance(other))
    }

    fn added_covariance(&self, other: &Self) -> [[f64; N]; N] {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| self.covariance[i][j] + other.covariance[i][j])
        })
    }

    /// The product of both densities at every point. It is a Gaussian again, times a factor.
    ///
    /// Use it to combine two measurements of the same thing. The result lies between both, closer to
    /// the sharper one, and it is sharper than each of them. The factor is small if both disagree.
    ///
    /// # Errors
    ///
    /// [`BadCovariance`] if the widths are so different that rounding eats the result.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::more_statistic::gaussian::Gaussian;
    ///
    /// let a = Gaussian::new([0.0], [[1.0]])?;
    /// let b = Gaussian::new([4.0], [[1.0]])?;
    /// let (factor, both) = a.times(&b)?;
    /// // Halfway between both, and half of the variance.
    /// assert!((both.mean()[0] - 2.0).abs() < 1e-12);
    /// assert!((both.covariance()[0][0] - 0.5).abs() < 1e-12);
    /// let here = a.density([1.3]) * b.density([1.3]);
    /// assert!((factor * both.density([1.3]) - here).abs() < 1e-15);
    /// # Ok::<(), algorithms::more_statistic::gaussian::BadCovariance>(())
    /// ```
    pub fn times(&self, other: &Self) -> Result<(f64, Self), BadCovariance> {
        // The covariance is A·(A + B)⁻¹·B. With L·Lᵀ = A + B, this is (L⁻¹A)ᵀ·(L⁻¹B).
        let sum = Self::new(other.mean, self.added_covariance(other))?;
        let a = self.covariance.map(|column| sum.unstretch(column));
        let b = other.covariance.map(|column| sum.unstretch(column));
        let way = sum.unstretch(std::array::from_fn(|i| other.mean[i] - self.mean[i]));
        let mean = std::array::from_fn(|i| self.mean[i] + dot(&a[i], &way));
        // Both halves are equal, except for rounding.
        let covariance = std::array::from_fn(|i| {
            std::array::from_fn(|j| 0.5 * (dot(&a[i], &b[j]) + dot(&a[j], &b[i])))
        });
        Ok((sum.density(self.mean), Self::new(mean, covariance)?))
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The share of a Gaussian in 1D that is not further from the mean than this many standard
/// deviations.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::gaussian::share_within;
///
/// let shares = [1.0, 2.0, 3.0].map(|k| format!("{:.1}%", 100.0 * share_within(k)));
/// assert_eq!(shares, ["68.3%", "95.4%", "99.7%"]);
/// ```
#[must_use]
pub fn share_within(deviations: f64) -> f64 {
    1.0 - 2.0 * normal_cdf(-deviations.abs())
}

/// The share of a Gaussian in 2D inside of the ellipse at this many standard deviations.
///
/// It is less than in 1D, because a point can miss in two directions.
///
/// # Examples
///
/// ```
/// assert!((algorithms::more_statistic::gaussian::share_inside(1.0) - 0.3935).abs() < 1e-4);
/// ```
#[must_use]
pub fn share_inside(deviations: f64) -> f64 {
    // The share further out is e to the power of −k²/2, so this is 1 minus it without rounding.
    -(-0.5 * deviations * deviations).exp_m1()
}

/// The shape of a Gaussian in 2D: where it is widest and narrowest, and how wide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    /// The standard deviations along both axes. The first one is the larger one.
    pub radii: [f64; 2],
    /// The direction of the long axis, with length 1. The short axis is at a right angle to it.
    pub direction: [f64; 2],
}

impl Ellipse {
    /// The axes of the ellipse, from the eigenvectors and eigenvalues of a covariance matrix.
    ///
    /// A symmetric matrix of 2 × 2 numbers needs no iteration. Its eigenvalues lie at the same
    /// distance on both sides of the middle of its diagonal. A negative one, which can only come
    /// from rounding, counts as 0.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::more_statistic::gaussian::Ellipse;
    ///
    /// let ellipse = Ellipse::of([[2.5, 1.5], [1.5, 2.5]]);
    /// assert_eq!(ellipse.radii, [2.0, 1.0]);
    /// // The long axis goes up at 45 degrees.
    /// assert!((ellipse.direction[0] - ellipse.direction[1]).abs() < 1e-15);
    /// ```
    #[must_use]
    pub fn of([[xx, xy], [_, yy]]: [[f64; 2]; 2]) -> Self {
        let middle = 0.5 * (xx + yy);
        let half = 0.5 * (xx - yy);
        let distance = half.hypot(xy);
        let angle = 0.5 * xy.atan2(half);
        Self {
            radii: [middle + distance, middle - distance].map(|v| v.max(0.0).sqrt()),
            direction: [angle.cos(), angle.sin()],
        }
    }

    /// The way back: the covariance matrix of a Gaussian with these axes.
    #[must_use]
    pub fn covariance(&self) -> [[f64; 2]; 2] {
        let [c, s] = self.direction;
        let [long, short] = self.radii.map(|r| r * r);
        let xy = (long - short) * c * s;
        [
            [long * c * c + short * s * s, xy],
            [xy, long * s * s + short * c * c],
        ]
    }
}

/// A board of pins, where each ball falls to the left or to the right of one pin in every row.
///
/// Francis Galton built one to show why so many things follow a bell curve. The place of a ball is
/// the sum of many small steps by chance, and such sums always come close to a Gaussian.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::{Pcg32, gaussian::PinBoard};
///
/// let mut board = PinBoard::new(8, 0.5);
/// let mut random = Pcg32::new(1);
/// for _ in 0..1000 {
///     board.drop_ball(&mut random);
/// }
/// assert_eq!(board.bins().iter().sum::<u32>(), 1000);
/// assert!(board.bins()[4] > board.bins()[1]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PinBoard {
    right: f64,
    bins: Vec<u32>,
}

impl PinBoard {
    /// A board with this many rows. `right` is the chance to go to the right at a pin.
    ///
    /// # Panics
    ///
    /// If there are more than 32 rows.
    #[must_use]
    pub fn new(rows: usize, right: f64) -> Self {
        assert!(rows <= 32, "the path of a ball has 32 bits");
        Self {
            right,
            bins: vec![0; rows + 1],
        }
    }

    /// Lets one ball fall, and returns its path. Bit 0 is the first row, and a 1 means right. The
    /// number of ones is the number of the bin at the end.
    pub fn drop_ball(&mut self, random: &mut Pcg32) -> u32 {
        let rows = self.bins.len() - 1;
        let path = (0..rows).fold(0, |path, row| {
            path | u32::from(random.unit() < self.right) << row
        });
        self.bins[path.count_ones() as usize] += 1;
        path
    }

    /// The number of balls in each bin, from the left.
    #[must_use]
    pub fn bins(&self) -> &[u32] {
        &self.bins
    }

    /// The Gaussian that the balls come close to, counted in bins.
    ///
    /// One pin has the mean p and the variance p·(1 − p), and both add up over the rows.
    ///
    /// # Errors
    ///
    /// [`BadCovariance`] if there is no chance in it: no rows, or a ball that always goes the same
    /// way.
    pub fn bell(&self) -> Result<Gaussian<1>, BadCovariance> {
        let rows = (self.bins.len() - 1) as f64;
        let mean = rows * self.right;
        Gaussian::new([mean], [[mean * (1.0 - self.right)]])
    }
}
