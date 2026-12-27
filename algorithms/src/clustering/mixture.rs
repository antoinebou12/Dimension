//! Mixtures of Gaussians: groups with soft borders, each with its own size, place and shape.
//!
//! The model says that every point comes from one of k bell curves, but nobody saw from which one.
//! Expectation-maximization (EM) finds the bells in two steps that take turns. The E step asks how
//! likely each bell is for each point, and the M step moves every bell to its points, where a point
//! counts as much as it belongs to the bell. The likelihood of the data never falls. One round
//! costs n·k·d² for n points in d dimensions.
//!
//! Dempster, Laird and Rubin, *Maximum Likelihood from Incomplete Data via the EM Algorithm*, 1977.
//! The formulas are those of Bishop, *Pattern Recognition and Machine Learning*, 2006, chapter 9.

use super::kmeans::{BadInput, LARGEST, check, kmeans};
use crate::more_statistic::{Pcg32, distributions::normal};
use std::f64::consts::TAU;
use std::fmt;

/// [`fit`] stops after this many rounds.
pub const MAX_ROUNDS: usize = 500;

/// [`fit`] also stops when a round makes the log-likelihood larger by less than this per point.
pub const GROWTH: f64 = 1e-7;

/// Finds `k` bells that explain the points well.
///
/// The bells start as the groups of [`kmeans`]. Like k-means, EM only climbs to the next hilltop,
/// so other random numbers may give a better result. The log-likelihood tells which one it is.
///
/// # Errors
///
/// [`BadInput`] if `k` is 0 or larger than the number of points, if a point is incomplete, or if a
/// coordinate is not a number.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
/// use algorithms::clustering::mixture::fit;
///
/// let points = [0.0, 1.0, 2.0, 10.0, 12.0];
/// let found = fit(&points, 1, 2, &mut Pcg32::new(1))?;
/// let mut means = found.mixture.means().to_vec();
/// means.sort_by(f64::total_cmp);
/// assert!((means[0] - 1.0).abs() < 1e-3 && (means[1] - 11.0).abs() < 1e-3);
/// # Ok::<(), algorithms::clustering::kmeans::BadInput>(())
/// ```
pub fn fit(
    points: &[f64],
    dimensions: usize,
    k: usize,
    random: &mut Pcg32,
) -> Result<Fit, BadInput> {
    let groups = kmeans(points, dimensions, k, random)?;
    let mut run = Em::from_labels(points, dimensions, k, &groups.labels)?;
    let least = GROWTH * (points.len() / dimensions) as f64;
    let mut log_likelihood = run.e_step();
    let mut rounds = 1;
    while rounds < MAX_ROUNDS {
        run.m_step();
        let now = run.e_step();
        rounds += 1;
        let growth = now - log_likelihood;
        log_likelihood = now;
        if growth < least {
            break;
        }
    }
    Ok(Fit {
        mixture: run.mixture,
        shares: run.shares,
        log_likelihood,
        rounds,
    })
}

/// What [`fit`] found.
#[derive(Debug, Clone)]
pub struct Fit {
    /// The bells.
    pub mixture: Mixture,
    /// For each point, the probability of each of the k bells. They add up to 1.
    pub shares: Vec<f64>,
    /// The logarithm of the density of all points together. Larger is better.
    pub log_likelihood: f64,
    /// How many E steps it took.
    pub rounds: usize,
}

/// Several bell curves with weights that add up to 1.
///
/// # Examples
///
/// Two bells in 1D. The point 1 is in the middle, but the first bell has more weight:
///
/// ```
/// use algorithms::clustering::mixture::Mixture;
///
/// let bells = Mixture::new(1, vec![0.75, 0.25], vec![0.0, 2.0], vec![1.0, 1.0])?;
/// let mut shares = [0.0; 2];
/// bells.share(&[1.0], &mut shares);
/// assert!((shares[0] - 0.75).abs() < 1e-12);
/// # Ok::<(), algorithms::clustering::mixture::BadMixture>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Mixture {
    dimensions: usize,
    weights: Vec<f64>,
    /// One mean after the other.
    means: Vec<f64>,
    /// One matrix after the other, row by row.
    covariances: Vec<f64>,
    /// L with L Lᵀ = covariance, and zeros above the diagonal.
    factors: Vec<f64>,
    /// The inverse of L. It turns a stretched bell into a round one with the width 1.
    rounders: Vec<f64>,
    /// The logarithm of weight times density in the middle of each bell.
    peaks: Vec<f64>,
}

/// Why these numbers are not a mixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadMixture {
    /// The lists do not have k, k·d and k·d² finite numbers, with k and d of at least 1.
    Size,
    /// The weights are negative, or they do not add up to 1.
    Weights,
    /// The covariance of this bell is not symmetric, or it is flat in some direction.
    Shape {
        /// The number of the bell.
        bell: usize,
    },
}

impl fmt::Display for BadMixture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => write!(f, "weights, means and covariances do not fit together"),
            Self::Weights => write!(f, "the weights must be positive and add up to 1"),
            Self::Shape { bell } => write!(f, "the covariance of bell {bell} is not a shape"),
        }
    }
}

impl std::error::Error for BadMixture {}

impl Mixture {
    /// Takes k weights, k means with d coordinates each, and k covariances with d × d numbers.
    ///
    /// # Errors
    ///
    /// [`BadMixture`] if the sizes do not fit, if the weights do not add up to 1, or if a
    /// covariance is not symmetric and positive definite.
    pub fn new(
        dimensions: usize,
        weights: Vec<f64>,
        means: Vec<f64>,
        covariances: Vec<f64>,
    ) -> Result<Self, BadMixture> {
        let (k, square) = (weights.len(), dimensions * dimensions);
        let usable = |list: &[f64]| list.iter().all(|v| v.abs() <= LARGEST);
        if k * dimensions == 0
            || means.len() != k * dimensions
            || covariances.len() != k * square
            || !(usable(&weights) && usable(&means) && usable(&covariances))
        {
            return Err(BadMixture::Size);
        }
        if weights.iter().any(|&w| w < 0.0) || (weights.iter().sum::<f64>() - 1.0).abs() > 1e-9 {
            return Err(BadMixture::Weights);
        }
        for (bell, covariance) in covariances.chunks_exact(square).enumerate() {
            let symmetric = (0..square).all(|i| {
                let mirror = covariance[i % dimensions * dimensions + i / dimensions];
                (covariance[i] - mirror).abs() <= 1e-9 * mirror.abs()
            });
            if !symmetric || !cholesky(covariance, &mut vec![0.0; square], 0.0) {
                return Err(BadMixture::Shape { bell });
            }
        }
        let mut new = Self::empty(dimensions, k);
        (new.weights, new.means, new.covariances) = (weights, means, covariances);
        for bell in 0..k {
            new.prepare(bell, 0.0);
        }
        Ok(new)
    }

    fn empty(dimensions: usize, k: usize) -> Self {
        let square = vec![0.0; k * dimensions * dimensions];
        Self {
            dimensions,
            weights: vec![0.0; k],
            means: vec![0.0; k * dimensions],
            covariances: square.clone(),
            factors: square.clone(),
            rounders: square,
            peaks: vec![0.0; k],
        }
    }

    /// Computes what the density needs from the weight and the covariance of one bell. The caller
    /// knows that no direction of the bell has a variance below `least`.
    fn prepare(&mut self, bell: usize, least: f64) {
        let d = self.dimensions;
        let place = bell * d * d..(bell + 1) * d * d;
        let factor = &mut self.factors[place.clone()];
        cholesky(&self.covariances[place.clone()], factor, least);
        invert_lower(factor, &mut self.rounders[place], d);
        let widths: f64 = (0..d).map(|i| factor[i * d + i].ln()).sum();
        self.peaks[bell] = self.weights[bell].ln() - 0.5 * d as f64 * TAU.ln() - widths;
    }

    /// The logarithm of weight times density for each bell at a point, written to `parts`.
    ///
    /// A density may be as small as 10⁻⁵⁰⁰, which an `f64` rounds to 0. Its logarithm is an
    /// ordinary number, about −1151.
    ///
    /// # Panics
    ///
    /// If the point does not have `dimensions` coordinates, or `parts` not one place per bell.
    pub fn log_parts(&self, point: &[f64], parts: &mut [f64]) {
        let d = self.dimensions;
        assert_eq!(point.len(), d, "coordinates of the point");
        assert_eq!(parts.len(), self.weights.len(), "one place for each bell");
        let means = self.means.chunks_exact(d);
        let bells = means.zip(self.rounders.chunks_exact(d * d));
        for ((part, (mean, rounder)), peak) in parts.iter_mut().zip(bells).zip(&self.peaks) {
            // The distance from the middle, counted in standard deviations of this direction.
            let mut squared = 0.0;
            for (i, row) in rounder.chunks_exact(d).enumerate() {
                let steps = row[..=i].iter().zip(point.iter().zip(mean));
                let step: f64 = steps.map(|(w, (x, m))| w * (x - m)).sum();
                squared += step * step;
            }
            *part = peak - 0.5 * squared;
        }
    }

    /// The probability of each bell for a point, written to `shares`. Returns the logarithm of
    /// the density of the whole mixture at this point.
    ///
    /// The largest logarithm is subtracted from all of them before the exponential function. So
    /// one of the numbers is 1, and their sum is never 0. If a point is so far away that even the
    /// logarithms are infinite, all bells get the same share.
    ///
    /// # Panics
    ///
    /// If the point does not have `dimensions` coordinates, or `shares` not one place per bell.
    pub fn share(&self, point: &[f64], shares: &mut [f64]) -> f64 {
        self.log_parts(point, shares);
        let largest = shares.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if largest == f64::NEG_INFINITY {
            shares.fill(1.0 / shares.len() as f64);
            return largest;
        }
        let mut total = 0.0;
        for share in &mut *shares {
            *share = (*share - largest).exp();
            total += *share;
        }
        for share in shares {
            *share /= total;
        }
        largest + total.ln()
    }

    /// The density of the mixture at a point, as a logarithm.
    ///
    /// # Panics
    ///
    /// If the point does not have `dimensions` coordinates.
    #[must_use]
    pub fn log_density(&self, point: &[f64]) -> f64 {
        self.share(point, &mut vec![0.0; self.weights.len()])
    }

    /// Draws a random point: first one of the bells, and then a place in it.
    pub fn sample(&self, random: &mut Pcg32) -> Vec<f64> {
        let d = self.dimensions;
        let mut left = random.unit();
        let bell = self.weights.iter().position(|weight| {
            left -= weight;
            left < 0.0
        });
        let bell = bell.unwrap_or(self.weights.len() - 1);
        let round: Vec<f64> = (0..d).map(|_| normal(random, 0.0, 1.0)).collect();
        let rows = self.factors[bell * d * d..][..d * d].chunks_exact(d);
        let stretched = rows.map(|row| row.iter().zip(&round).map(|(l, z)| l * z).sum::<f64>());
        let mean = &self.means[bell * d..][..d];
        mean.iter().zip(stretched).map(|(m, s)| m + s).collect()
    }

    /// The number of coordinates of a point.
    #[must_use]
    pub fn dimensions(&self) -> usize {
        self.dimensions
    }

    /// The part of the points that comes from each bell.
    #[must_use]
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// The middles of the bells, one after the other.
    #[must_use]
    pub fn means(&self) -> &[f64] {
        &self.means
    }

    /// The d × d covariances, one after the other, row by row.
    #[must_use]
    pub fn covariances(&self) -> &[f64] {
        &self.covariances
    }

    /// The matrices L with L Lᵀ = covariance. If z goes around a circle with the radius 1, then
    /// mean + L z draws the ellipse one standard deviation away from the mean.
    #[must_use]
    pub fn factors(&self) -> &[f64] {
        &self.factors
    }
}

/// EM one step at a time.
///
/// # Examples
///
/// ```
/// use algorithms::clustering::mixture::Em;
///
/// let points = [0.0, 1.0, 2.0, 10.0, 11.0, 12.0];
/// let mut run = Em::from_centers(&points, 1, vec![0.0, 1.0])?;
/// let mut before = run.e_step();
/// for _ in 0..50 {
///     run.m_step();
///     let now = run.e_step();
///     assert!(now >= before - 1e-9);
///     before = now;
/// }
/// let means = run.mixture().means();
/// assert!((means[0] - 1.0).abs() < 1e-3 && (means[1] - 11.0).abs() < 1e-3);
/// # Ok::<(), algorithms::clustering::kmeans::BadInput>(())
/// ```
#[derive(Debug, Clone)]
pub struct Em<'a> {
    points: &'a [f64],
    mixture: Mixture,
    shares: Vec<f64>,
    /// No direction of a bell may have a smaller variance than this.
    floor: f64,
    // Space that every round uses again.
    sizes: Vec<f64>,
    sums: Vec<f64>,
}

impl<'a> Em<'a> {
    /// Starts from given bells. The points have as many coordinates as the bells.
    ///
    /// No bell may become thinner than a millionth of the average variance of the points, so a
    /// start that is thinner becomes wider first.
    ///
    /// # Errors
    ///
    /// [`BadInput`], as for [`fit`].
    pub fn new(points: &'a [f64], start: Mixture) -> Result<Self, BadInput> {
        let mut new = Self::with_space(points, start)?;
        for bell in 0..new.sizes.len() {
            new.keep_wide(bell);
        }
        Ok(new)
    }

    /// Starts with round bells of the same size around given centers, which stand one after the
    /// other. The variance of each bell is that of all points, divided by the number of bells.
    ///
    /// # Errors
    ///
    /// [`BadInput`], as for [`fit`]. The centers follow the same rules as the points.
    pub fn from_centers(
        points: &'a [f64],
        dimensions: usize,
        centers: Vec<f64>,
    ) -> Result<Self, BadInput> {
        let k = check(&centers, dimensions, 1)?;
        check(points, dimensions, 1)?;
        let mut start = Mixture::empty(dimensions, k);
        start.weights.fill(1.0 / k as f64);
        start.means = centers;
        let variance = average_variance(points, dimensions) / k as f64;
        for covariance in start.covariances.chunks_exact_mut(dimensions * dimensions) {
            for diagonal in covariance.iter_mut().step_by(dimensions + 1) {
                *diagonal = variance;
            }
        }
        Self::new(points, start)
    }

    /// Starts with the bells that fit to finished groups, such as those of k-means.
    ///
    /// # Errors
    ///
    /// [`BadInput`], as for [`fit`].
    ///
    /// # Panics
    ///
    /// If there is not one label below `k` for each point.
    pub fn from_labels(
        points: &'a [f64],
        dimensions: usize,
        k: usize,
        labels: &[u32],
    ) -> Result<Self, BadInput> {
        let count = check(points, dimensions, k)?;
        assert_eq!(labels.len(), count, "one label for each point");
        let mut new = Self::with_space(points, Mixture::empty(dimensions, k))?;
        for (shares, &label) in new.shares.chunks_exact_mut(k).zip(labels) {
            shares[label as usize] = 1.0;
        }
        // A bell without points stays here, with the weight 0 and the smallest width.
        for mean in new.mixture.means.chunks_exact_mut(dimensions) {
            mean.copy_from_slice(&points[..dimensions]);
        }
        new.m_step();
        Ok(new)
    }

    fn with_space(points: &'a [f64], mixture: Mixture) -> Result<Self, BadInput> {
        let (k, d) = (mixture.weights.len(), mixture.dimensions);
        let count = check(points, d, 1)?;
        let variance = average_variance(points, d);
        // If all points are the same, any small width will do.
        let scale = if variance > 0.0 { variance } else { 1.0 };
        Ok(Self {
            points,
            shares: vec![0.0; count * k],
            floor: (1e-6 * scale).max(1e-90),
            sizes: vec![0.0; k],
            sums: vec![0.0; k * d],
            mixture,
        })
    }

    /// Expectation: how much of each point belongs to each bell? Returns the log-likelihood of
    /// all points.
    pub fn e_step(&mut self) -> f64 {
        let points = self.points.chunks_exact(self.mixture.dimensions);
        let shares = self.shares.chunks_exact_mut(self.sizes.len());
        let pairs = points.zip(shares);
        pairs
            .map(|(point, shares)| self.mixture.share(point, shares))
            .sum()
    }

    /// Maximization: every bell takes the weight, the mean and the covariance of its points,
    /// where each point counts with its share.
    pub fn m_step(&mut self) {
        let d = self.mixture.dimensions;
        let k = self.sizes.len();
        self.sizes.fill(0.0);
        self.sums.fill(0.0);
        let pairs = || self.points.chunks_exact(d).zip(self.shares.chunks_exact(k));
        for (point, shares) in pairs() {
            for (j, share) in shares.iter().enumerate() {
                self.sizes[j] += share;
                for (sum, x) in self.sums[j * d..][..d].iter_mut().zip(point) {
                    *sum += share * x;
                }
            }
        }
        // A bell with almost no points keeps its place and its shape. The likelihood still never
        // falls, because its weight is right.
        let least = 1e-9;
        for (j, &size) in self.sizes.iter().enumerate() {
            self.mixture.weights[j] = size / (self.points.len() / d) as f64;
            if size > least {
                let mean = &mut self.mixture.means[j * d..][..d];
                for (mean, sum) in mean.iter_mut().zip(&self.sums[j * d..]) {
                    *mean = sum / size;
                }
                self.mixture.covariances[j * d * d..][..d * d].fill(0.0);
            }
        }
        for (point, shares) in pairs() {
            for (j, &share) in shares.iter().enumerate() {
                if self.sizes[j] <= least || share == 0.0 {
                    continue;
                }
                let part = share / self.sizes[j];
                let mean = &self.mixture.means[j * d..][..d];
                let covariance = &mut self.mixture.covariances[j * d * d..][..d * d];
                // The matrix is symmetric, so its lower half is enough for now.
                for (row, line) in covariance.chunks_exact_mut(d).enumerate() {
                    let scaled = part * (point[row] - mean[row]);
                    for (sum, (x, m)) in line[..=row].iter_mut().zip(point.iter().zip(mean)) {
                        *sum += scaled * (x - m);
                    }
                }
            }
        }
        for covariance in self.mixture.covariances.chunks_exact_mut(d * d) {
            for row in 0..d {
                for column in 0..row {
                    covariance[column * d + row] = covariance[row * d + column];
                }
            }
        }
        for bell in 0..k {
            self.keep_wide(bell);
        }
    }

    /// Without a limit, a bell could shrink onto a single point, where its density and with it the
    /// likelihood grow to infinity. So no direction of a bell may be thinner than the floor.
    ///
    /// Raising only the directions that are too thin is the best covariance that keeps to this
    /// limit, so the likelihood still never falls. Ingrassia and Rocci, *Constrained Monotone EM
    /// Algorithms for Finite Mixture of Multivariate Gaussians*, 2007.
    fn keep_wide(&mut self, bell: usize) {
        let d = self.mixture.dimensions;
        let covariance = &mut self.mixture.covariances[bell * d * d..][..d * d];
        let mut narrow = covariance.to_vec();
        for i in 0..d {
            narrow[i * d + i] -= self.floor;
        }
        // If the rest is still positive in every direction, then nothing is too thin.
        if !cholesky(&narrow, &mut vec![0.0; d * d], 0.0) {
            raise_eigenvalues(covariance, d, self.floor);
        }
        self.mixture.prepare(bell, self.floor);
    }

    /// The bells.
    #[must_use]
    pub fn mixture(&self) -> &Mixture {
        &self.mixture
    }

    /// For each point, the share of each bell, as the last E step found them.
    #[must_use]
    pub fn shares(&self) -> &[f64] {
        &self.shares
    }
}

/// The variance of the points, averaged over the coordinates.
fn average_variance(points: &[f64], dimensions: usize) -> f64 {
    let count = (points.len() / dimensions) as f64;
    let along = |axis: usize| {
        let values = || points.iter().skip(axis).step_by(dimensions);
        let mean = values().sum::<f64>() / count;
        values().map(|x| (x - mean) * (x - mean)).sum::<f64>()
    };
    (0..dimensions).map(along).sum::<f64>() / points.len() as f64
}

/// Finds L with L Lᵀ = `matrix`, like a square root. Returns whether the matrix is wider than 0 in
/// every direction. If it is not, `factor` is of no use.
///
/// The numbers under the roots are never smaller than the smallest variance in any direction. A
/// caller who knows a limit for it gives it as `least`, and then no rounding error can make a
/// root of 0 or less.
fn cholesky(matrix: &[f64], factor: &mut [f64], least: f64) -> bool {
    let d = matrix.len().isqrt();
    let mut wide = true;
    for i in 0..d {
        for j in 0..=i {
            let known: f64 = (0..j).map(|m| factor[i * d + m] * factor[j * d + m]).sum();
            let rest = matrix[i * d + j] - known;
            factor[i * d + j] = if i == j {
                wide &= rest > 0.0;
                rest.max(least).sqrt()
            } else {
                rest / factor[j * d + j]
            };
        }
    }
    wide
}

/// The inverse of a matrix with zeros above the diagonal, which has the same zeros.
fn invert_lower(factor: &[f64], inverse: &mut [f64], d: usize) {
    for column in 0..d {
        for row in column..d {
            let known: f64 = (column..row)
                .map(|m| factor[row * d + m] * inverse[m * d + column])
                .sum();
            let unit = f64::from(u8::from(row == column));
            inverse[row * d + column] = (unit - known) / factor[row * d + row];
        }
    }
}

/// Makes the variance of a symmetric matrix at least `floor` in every direction.
///
/// Jacobi's method turns the coordinates, two axes at a time, until the matrix is diagonal. The
/// diagonal has the variances along the new axes, which are easy to raise. Then the way back.
fn raise_eigenvalues(matrix: &mut [f64], d: usize, floor: f64) {
    let mut axes = vec![0.0; d * d];
    for i in 0..d {
        axes[i * d + i] = 1.0;
    }
    // Each sweep squares the size of what is left, so a few are always enough.
    for _ in 0..30 {
        let mut ready = true;
        for p in 0..d {
            for q in p + 1..d {
                let slope = matrix[p * d + q];
                if slope.abs() <= 1e-18 * (matrix[p * d + p].abs() + matrix[q * d + q].abs()) {
                    continue;
                }
                ready = false;
                let ratio = (matrix[q * d + q] - matrix[p * d + p]) / (2.0 * slope);
                let tangent = ratio.signum() / (ratio.abs() + ratio.hypot(1.0));
                let cosine = 1.0 / tangent.hypot(1.0);
                let sine = tangent * cosine;
                let turn = |list: &mut [f64], a: usize, b: usize| {
                    (list[a], list[b]) = (
                        cosine * list[a] - sine * list[b],
                        sine * list[a] + cosine * list[b],
                    );
                };
                for i in 0..d {
                    turn(matrix, i * d + p, i * d + q);
                    turn(&mut axes, i * d + p, i * d + q);
                }
                for i in 0..d {
                    turn(matrix, p * d + i, q * d + i);
                }
                (matrix[p * d + q], matrix[q * d + p]) = (0.0, 0.0);
            }
        }
        if ready {
            break;
        }
    }
    let widths: Vec<f64> = (0..d).map(|i| matrix[i * d + i].max(floor)).collect();
    for i in 0..d {
        for j in 0..=i {
            let sum = (0..d).map(|m| axes[i * d + m] * widths[m] * axes[j * d + m]);
            matrix[i * d + j] = sum.sum();
            matrix[j * d + i] = matrix[i * d + j];
        }
    }
}
