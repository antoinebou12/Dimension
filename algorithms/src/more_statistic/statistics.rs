//! What a sample tells about the whole: mean, spread, intervals, a test and a line.
//!
//! A sample is only a part, so every answer comes with its uncertainty. A confidence interval of
//! 95% is made by a recipe that catches the true value in 95 of 100 samples. All functions here
//! are for values that vary roughly like a bell curve. They need one pass over the data.

use super::distributions::{student_cdf, student_quantile};
use std::fmt;

/// Why a sample gives no answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatisticsError {
    /// There are not enough values to see how much they vary.
    TooFew {
        /// How many values the function needs at least.
        needed: usize,
        /// How many there are.
        found: usize,
    },
    /// All values are equal, so there is nothing to compare or no direction for a line.
    NoSpread,
    /// The level of an interval must lie between 0 and 1.
    Level(f64),
}

impl fmt::Display for StatisticsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew { needed, found } => {
                write!(f, "at least {needed} values are needed, got {found}")
            }
            Self::NoSpread => write!(f, "all values are equal"),
            Self::Level(level) => write!(f, "the level must be between 0 and 1, got {level}"),
        }
    }
}

impl std::error::Error for StatisticsError {}

/// Number, mean and spread of the values so far, without keeping the values.
///
/// Welford (1962): each value moves the mean a bit, and the sum of squares grows by the distance
/// to the old mean times the distance to the new one. This stays exact where the textbook formula
/// with Σx² − (Σx)² / n loses all of its digits.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::statistics::Summary;
///
/// let summary = Summary::of(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);
/// assert_eq!(summary.mean(), 5.0);
/// assert_eq!(summary.variance(), 32.0 / 7.0);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Summary {
    count: usize,
    mean: f64,
    /// Sum of the squared distances to the mean.
    squares: f64,
}

impl Summary {
    /// The summary of a list.
    #[must_use]
    pub fn of(values: &[f64]) -> Self {
        let mut summary = Self::default();
        for &value in values {
            summary.add(value);
        }
        summary
    }

    /// Takes one more value into account.
    #[inline]
    pub fn add(&mut self, value: f64) {
        self.count += 1;
        let before = value - self.mean;
        self.mean += before / self.count as f64;
        self.squares += before * (value - self.mean);
    }

    /// How many values there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// The mean of the values, or 0 if there are none.
    #[must_use]
    pub fn mean(&self) -> f64 {
        self.mean
    }

    /// The mean squared distance to the true mean, estimated from the sample.
    ///
    /// It divides by n − 1 instead of n, because the values are always a little closer to their own
    /// mean than to the true one (Bessel). NaN for fewer than two values.
    #[must_use]
    pub fn variance(&self) -> f64 {
        if self.count < 2 {
            return f64::NAN;
        }
        self.squares / (self.count - 1) as f64
    }

    /// The root of the variance, in the unit of the values.
    #[must_use]
    pub fn deviation(&self) -> f64 {
        self.variance().sqrt()
    }

    /// How far the mean of such a sample is from the true mean, typically. It falls with √n, so
    /// half of the error costs four times the values.
    #[must_use]
    pub fn standard_error(&self) -> f64 {
        self.deviation() / (self.count as f64).sqrt()
    }

    /// The confidence interval for the true mean, from its lower to its upper end.
    ///
    /// # Errors
    ///
    /// If there are fewer than two values, or if the level is not between 0 and 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::more_statistic::statistics::Summary;
    ///
    /// let summary = Summary::of(&[9.8, 10.2, 10.4, 9.8, 10.0, 10.2, 9.6]);
    /// let (low, high) = summary.interval(0.95)?;
    /// assert!((low - 9.738).abs() < 1e-3 && (high - 10.262).abs() < 1e-3);
    /// # Ok::<(), algorithms::more_statistic::statistics::StatisticsError>(())
    /// ```
    pub fn interval(&self, level: f64) -> Result<(f64, f64), StatisticsError> {
        enough(self.count, 2)?;
        let reach = reach(level, self.count as f64 - 1.0)? * self.standard_error();
        Ok((self.mean - reach, self.mean + reach))
    }
}

/// How many standard errors an interval reaches to each side.
fn reach(level: f64, degrees: f64) -> Result<f64, StatisticsError> {
    if level > 0.0 && level < 1.0 {
        Ok(student_quantile(0.5 + 0.5 * level, degrees))
    } else {
        Err(StatisticsError::Level(level))
    }
}

fn enough(found: usize, needed: usize) -> Result<(), StatisticsError> {
    if found < needed {
        return Err(StatisticsError::TooFew { needed, found });
    }
    Ok(())
}

/// The answer of [`t_test`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TTest {
    /// The difference of the two means, measured in its standard error.
    pub t: f64,
    /// Degrees of freedom of the Student t distribution that `t` belongs to.
    pub degrees: f64,
    /// The chance of a difference at least as large, if both true means are equal.
    pub p_value: f64,
}

/// Do two groups have different means, or can the difference be luck?
///
/// This is the test of Welch (1947), which works for groups of different size and spread.
///
/// # Errors
///
/// If a group has fewer than two values, or if no value differs from the others of its group.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::statistics::{t_test, Summary};
///
/// let old = Summary::of(&[20.1, 19.8, 20.4, 20.0]);
/// let new = Summary::of(&[21.0, 21.4, 20.9, 21.2]);
/// assert!(t_test(&old, &new)?.p_value < 0.01);
/// # Ok::<(), algorithms::more_statistic::statistics::StatisticsError>(())
/// ```
pub fn t_test(a: &Summary, b: &Summary) -> Result<TTest, StatisticsError> {
    enough(a.count.min(b.count), 2)?;
    let square = |s: &Summary| s.variance() / s.count as f64;
    let (from_a, from_b) = (square(a), square(b));
    let both = from_a + from_b;
    if both == 0.0 {
        return Err(StatisticsError::NoSpread);
    }
    let t = (a.mean - b.mean) / both.sqrt();
    let share = |square: f64, s: &Summary| square * square / (s.count - 1) as f64;
    let degrees = both * both / (share(from_a, a) + share(from_b, b));
    let p_value = 2.0 * student_cdf(-t.abs(), degrees);
    Ok(TTest {
        t,
        degrees,
        p_value,
    })
}

/// The straight line through a cloud of points with the smallest sum of squared errors in y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Height of the line at x = 0.
    pub intercept: f64,
    /// How much y grows for each unit of x.
    pub slope: f64,
    /// The share of the variance of y that the line explains, from 0 to 1.
    pub r_squared: f64,
    /// Typical distance of a point from the line, in the unit of y. NaN for two points.
    pub deviation: f64,
    count: usize,
    mean_x: f64,
    /// Sum of the squared distances of all x to their mean.
    spread_x: f64,
}

/// Fits a [`Line`] to points in one pass.
///
/// # Errors
///
/// If there are fewer than two points, or if all of them have the same x.
///
/// # Panics
///
/// If there are not as many x as y.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::statistics::fit_line;
///
/// let line = fit_line(&[0.0, 1.0, 2.0, 3.0], &[1.0, 3.1, 4.9, 7.0])?;
/// assert!((line.slope - 1.98).abs() < 1e-12);
/// assert!(line.r_squared > 0.99);
/// # Ok::<(), algorithms::more_statistic::statistics::StatisticsError>(())
/// ```
pub fn fit_line(x: &[f64], y: &[f64]) -> Result<Line, StatisticsError> {
    assert_eq!(x.len(), y.len(), "each x needs a y");
    enough(x.len(), 2)?;
    let (mut all_x, mut all_y) = (Summary::default(), Summary::default());
    let mut together = 0.0;
    for (&x, &y) in x.iter().zip(y) {
        let from_mean_x = x - all_x.mean;
        all_x.add(x);
        all_y.add(y);
        together += from_mean_x * (y - all_y.mean);
    }
    if all_x.squares == 0.0 {
        return Err(StatisticsError::NoSpread);
    }
    let slope = together / all_x.squares;
    let intercept = all_y.mean - slope * all_x.mean;
    let errors: f64 = x
        .iter()
        .zip(y)
        .map(|(&x, &y)| (y - (intercept + slope * x)).powi(2))
        .sum();
    let flat = all_y.squares == 0.0;
    Ok(Line {
        intercept,
        slope,
        r_squared: if flat {
            1.0
        } else {
            1.0 - errors / all_y.squares
        },
        deviation: if x.len() > 2 {
            (errors / (x.len() - 2) as f64).sqrt()
        } else {
            f64::NAN
        },
        count: x.len(),
        mean_x: all_x.mean,
        spread_x: all_x.squares,
    })
}

impl Line {
    /// Height of the line at `x`.
    #[inline]
    #[must_use]
    pub fn at(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }

    /// Typical error of the slope.
    #[must_use]
    pub fn slope_error(&self) -> f64 {
        self.deviation / self.spread_x.sqrt()
    }

    /// Typical error of the height of the line at `x`. It is smallest in the middle of the points.
    #[must_use]
    pub fn error_at(&self, x: f64) -> f64 {
        let away = x - self.mean_x;
        self.deviation * (1.0 / self.count as f64 + away * away / self.spread_x).sqrt()
    }

    /// How many standard errors a confidence interval of this level reaches to each side.
    ///
    /// The band around the line reaches `reach(level)? * error_at(x)` up and down.
    ///
    /// # Errors
    ///
    /// If the line has fewer than three points, or if the level is not between 0 and 1.
    pub fn reach(&self, level: f64) -> Result<f64, StatisticsError> {
        enough(self.count, 3)?;
        reach(level, self.count as f64 - 2.0)
    }

    /// The chance of a slope at least as steep, if y does not depend on x at all.
    ///
    /// # Errors
    ///
    /// If the line has fewer than three points.
    pub fn p_value(&self) -> Result<f64, StatisticsError> {
        enough(self.count, 3)?;
        let t = self.slope / self.slope_error();
        Ok(2.0 * student_cdf(-t.abs(), self.count as f64 - 2.0))
    }
}
