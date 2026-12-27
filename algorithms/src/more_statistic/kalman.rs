//! The Kalman filter: the best guess of a moving thing from noisy measurements.
//!
//! The filter keeps a guess and how sure it is, as the mean and the covariance of a Gaussian. It
//! repeats two steps. *Predict* moves the guess ahead in time, and the Gaussian gets wider, because
//! nobody knows exactly what happens. *Correct* mixes the guess with a new measurement. The sharper
//! of the two counts more, and the result is sharper than both. A step costs a few products of
//! small matrices, and no old measurement has to be kept.
//!
//! If the motion is linear and all errors are Gaussians, no other method has a smaller mean squared
//! error.
//!
//! Sources:
//! - R. E. Kalman, "A New Approach to Linear Filtering and Prediction Problems", Journal of Basic
//!   Engineering 82, 1960.
//! - G. Welch and G. Bishop, "An Introduction to the Kalman Filter", 2004, equations 1.9 to 1.13.
//!   Here, the covariance after a measurement comes from the longer formula of Joseph instead of
//!   their 1.13, see [`Estimate::correct`].

use crate::linear::{Singular, solve_in_place};
use std::collections::VecDeque;

/// How the state of a thing changes from one moment to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion<const N: usize> {
    /// The next state is this matrix times the state. Books call it A or F.
    pub step: [[f64; N]; N],
    /// What is added to the state for sure, for example by a motor.
    pub push: [f64; N],
    /// Covariance of what nobody knows: wind, slipping wheels, a driver. Books call it Q.
    pub noise: [[f64; N]; N],
}

/// What a sensor tells about the state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensor<const M: usize, const N: usize> {
    /// The measurement is this matrix times the state, plus noise. Books call it H.
    pub view: [[f64; N]; M],
    /// Covariance of the noise. Books call it R.
    pub noise: [[f64; M]; M],
}

/// A guess of the state, and how far it may be off.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::kalman::{Estimate, Sensor};
///
/// // A first guess of 10 ± 2, and a measurement of 14 ± 2. Both are worth the same.
/// let mut length = Estimate { mean: [10.0], covariance: [[4.0]] };
/// let ruler = Sensor { view: [[1.0]], noise: [[4.0]] };
/// length.correct(&ruler, [14.0])?;
/// assert_eq!(length.mean, [12.0]);
/// assert_eq!(length.covariance, [[2.0]]);
/// # Ok::<(), algorithms::linear::Singular>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate<const N: usize> {
    /// The most likely state.
    pub mean: [f64; N],
    /// The covariance of the error. Its diagonal has the squares of the standard deviations.
    pub covariance: [[f64; N]; N],
}

/// How a measurement changed the guess.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correction<const M: usize, const N: usize> {
    /// How much of the surprise goes into each part of the state. Books call it K.
    pub gain: [[f64; M]; N],
    /// The measurement minus what the filter expected.
    pub surprise: [f64; M],
    /// The square of the surprise, counted in the standard deviations that the filter expected. If
    /// motion and sensor are described well, it is `M` on average.
    pub distance: f64,
}

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// `matrix` times `covariance` times the transposed `matrix`: how uncertainty looks after a step
/// or through a sensor.
///
/// One half is computed and the other half is copied, so the result is exactly symmetric.
fn carried<const M: usize, const N: usize>(
    matrix: &[[f64; N]; M],
    covariance: &[[f64; N]; N],
) -> [[f64; M]; M] {
    // A covariance is its own mirror image, so its rows are its columns.
    let half = matrix.map(|row| covariance.map(|column| dot(&row, &column)));
    let mut out = [[0.0; M]; M];
    for i in 0..M {
        for j in 0..=i {
            out[i][j] = dot(&half[i], &matrix[j]);
            out[j][i] = out[i][j];
        }
    }
    out
}

fn sum<const N: usize>(a: [[f64; N]; N], b: &[[f64; N]; N]) -> [[f64; N]; N] {
    std::array::from_fn(|i| std::array::from_fn(|j| a[i][j] + b[i][j]))
}

impl<const N: usize> Estimate<N> {
    /// Moves the guess ahead in time. It gets less sure by the noise of the motion.
    pub fn predict(&mut self, motion: &Motion<N>) {
        self.mean = std::array::from_fn(|i| dot(&motion.step[i], &self.mean) + motion.push[i]);
        self.covariance = sum(carried(&motion.step, &self.covariance), &motion.noise);
    }

    /// Improves the guess with a measurement.
    ///
    /// The new covariance comes from the formula of Joseph, (I − K H) P (I − K H)ᵀ + K R Kᵀ. The
    /// short form (I − K H) P is the same on paper, but it subtracts two numbers that can be almost
    /// equal. After rounding, the filter may then believe that it knows the state exactly, or even
    /// get a negative variance. The long form only adds up matrices that are symmetric and never
    /// negative.
    ///
    /// # Errors
    ///
    /// [`Singular`] if guess and sensor both claim to be exact in the same direction. The guess
    /// stays as it was.
    pub fn correct<const M: usize>(
        &mut self,
        sensor: &Sensor<M, N>,
        measured: [f64; M],
    ) -> Result<Correction<M, N>, Singular> {
        // How far measurements may be off: by the guess and by the sensor.
        let spread = sum(carried(&sensor.view, &self.covariance), &sensor.noise);
        let surprise = std::array::from_fn(|i| measured[i] - dot(&sensor.view[i], &self.mean));
        let solve = |mut right: [f64; M]| {
            solve_in_place(spread.clone().as_flattened_mut(), &mut right).map(|()| right)
        };
        let distance = dot(&surprise, &solve(surprise)?);
        // The gain is P Hᵀ divided by the spread. Row i of P Hᵀ is what the state i and the
        // measurements have in common.
        let mut gain = [[0.0; M]; N];
        for (row, shared) in gain.iter_mut().zip(&self.covariance) {
            *row = solve(sensor.view.map(|view| dot(&view, shared)))?;
        }
        for (mean, row) in self.mean.iter_mut().zip(&gain) {
            *mean += dot(row, &surprise);
        }
        // Part of each state that stays from the old guess: I − K H.
        let kept: [[f64; N]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let taken: f64 = (0..M).map(|k| gain[i][k] * sensor.view[k][j]).sum();
                f64::from(u8::from(i == j)) - taken
            })
        });
        self.covariance = sum(
            carried(&kept, &self.covariance),
            &carried(&gain, &sensor.noise),
        );
        Ok(Correction {
            gain,
            surprise,
            distance,
        })
    }
}

/// A thing in the plane that goes on straight at the same speed, except for random pushes.
///
/// The state is x, y, and the speed in both directions. During each step of `time`, an unknown
/// acceleration acts, whose standard deviation is `unrest`. It changes the speed by `time` and the
/// place by `time`² / 2 of it, so the errors of place and speed go together.
#[must_use]
pub fn straight_on(time: f64, unrest: f64) -> Motion<4> {
    let effect = [0.5 * time * time * unrest, time * unrest];
    let noise = |i: usize, j: usize| {
        // x and y get different pushes.
        if i % 2 == j % 2 {
            effect[i / 2] * effect[j / 2]
        } else {
            0.0
        }
    };
    Motion {
        step: [
            [1.0, 0.0, time, 0.0],
            [0.0, 1.0, 0.0, time],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        push: [0.0; 4],
        noise: std::array::from_fn(|i| std::array::from_fn(|j| noise(i, j))),
    }
}

/// A sensor that sees the place of a thing in the plane, with these errors in x and in y.
#[must_use]
pub fn place_sensor([x, y]: [f64; 2]) -> Sensor<2, 4> {
    Sensor {
        view: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]],
        noise: [[x * x, 0.0], [0.0, y * y]],
    }
}

/// The gain that the filter settles to for one number that drifts.
///
/// `drift` is the standard deviation of what happens between two measurements, and `error` that of
/// a measurement. Right before a measurement, the variance p then always has the same value. It
/// solves the equation of Riccati, p = p − p² / (p + error²) + drift².
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::kalman::steady_gain;
///
/// // If nothing ever changes, new measurements count less and less.
/// assert_eq!(steady_gain(0.0, 1.0), 0.0);
/// // If drift and error are equal, the gain is one divided by the golden ratio.
/// assert!((steady_gain(1.0, 1.0) - 0.618_034).abs() < 1e-6);
/// ```
#[must_use]
pub fn steady_gain(drift: f64, error: f64) -> f64 {
    let (q, r) = (drift * drift, error * error);
    let before = 0.5 * (q + (q * q + 4.0 * q * r).sqrt());
    before / (before + r)
}

/// The mean of the last few measurements. It is here to compare: it is simple and calm, but it is
/// always late when something moves.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::kalman::MovingAverage;
///
/// let mut average = MovingAverage::new(2);
/// assert_eq!([1.0, 3.0, 9.0].map(|v| average.add([v])), [[1.0], [2.0], [6.0]]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct MovingAverage<const N: usize> {
    size: usize,
    recent: VecDeque<[f64; N]>,
}

impl<const N: usize> MovingAverage<N> {
    /// Averages the last `size` measurements, or fewer at the start.
    ///
    /// # Panics
    ///
    /// If `size` is 0.
    #[must_use]
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "there is no mean of no measurements");
        Self {
            size,
            recent: VecDeque::with_capacity(size),
        }
    }

    /// Adds a measurement, forgets the oldest one, and returns the mean.
    pub fn add(&mut self, measured: [f64; N]) -> [f64; N] {
        if self.recent.len() == self.size {
            self.recent.pop_front();
        }
        self.recent.push_back(measured);
        let count = self.recent.len() as f64;
        std::array::from_fn(|i| self.recent.iter().map(|m| m[i]).sum::<f64>() / count)
    }
}
