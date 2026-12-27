//! Proximal gradient: finds the lowest point of a function that has a smooth part and a part with
//! kinks or walls.
//!
//! At a kink there is no slope, so walking downhill jumps from one side to the other. This method
//! splits each step in two. First it walks down the slope of the smooth part. Then it asks for the
//! best place close to there for the other part alone:
//!
//! ```text
//! the x with the smallest  other(x) + |x − here|² / (2 · length)
//! ```
//!
//! For many functions this has a short formula. For the size of a number it is [`shrink`], which
//! gives exact zeros, and for walls it is the closest allowed point.
//!
//! The most common use is a [`Fit`] that should only use a few of its columns, called the lasso. It
//! finds the few causes behind many measurements.
//!
//! Sources:
//! - Parikh and Boyd, "Proximal algorithms", 2014.
//! - Beck and Teboulle, "A fast iterative shrinkage-thresholding algorithm for linear inverse
//!   problems", 2009, for the fast version.
//! - O'Donoghue and Candès, "Adaptive restart for accelerated gradient schemes", 2015.

/// Moves a number towards 0 by `by`, and stops there. This is the second half of a step for the
/// function `by · |x|`.
///
/// # Examples
///
/// ```
/// use algorithms::optimization::proximal::shrink;
///
/// assert_eq!(shrink(5.0, 2.0), 3.0);
/// assert_eq!(shrink(-5.0, 2.0), -3.0);
/// assert_eq!(shrink(1.5, 2.0), 0.0);
/// ```
#[must_use]
pub fn shrink(value: f64, by: f64) -> f64 {
    value.signum() * (value.abs() - by).max(0.0)
}

/// Moves a point to the closest one that is at most `radius` away from the origin.
pub fn into_ball(point: &mut [f64], radius: f64) {
    let size = point.iter().map(|x| x * x).sum::<f64>().sqrt();
    if size > radius {
        for x in point {
            *x *= radius / size;
        }
    }
}

/// A search for the lowest point of `smooth(x) + other(x)`.
///
/// # Examples
///
/// ```
/// use algorithms::optimization::proximal::{ProximalGradient, shrink};
///
/// // (x − 3)² / 2 + (y − 0.4)² / 2 + |x| + |y| is lowest at (2, 0).
/// let mut search = ProximalGradient::new(vec![-4.0, 5.0], false);
/// for _ in 0..100 {
///     search.step(
///         0.5,
///         |at, slope| (slope[0], slope[1]) = (at[0] - 3.0, at[1] - 0.4),
///         |x, length| x.iter_mut().for_each(|x| *x = shrink(*x, length)),
///     );
/// }
/// assert!((search.place()[0] - 2.0).abs() < 1e-9);
/// assert_eq!(search.place()[1], 0.0);
/// ```
#[derive(Debug, Clone)]
pub struct ProximalGradient {
    place: Vec<f64>,
    /// Where the next step starts. The fast version runs a bit ahead.
    ahead: Vec<f64>,
    slope: Vec<f64>,
    momentum: f64,
    fast: bool,
}

impl ProximalGradient {
    /// Starts at `place`. The `fast` version keeps a part of its last movement. Its error shrinks
    /// with the square of the number of steps, and not only with the number itself.
    #[must_use]
    pub fn new(place: Vec<f64>, fast: bool) -> Self {
        Self {
            ahead: place.clone(),
            slope: vec![0.0; place.len()],
            momentum: 1.0,
            place,
            fast,
        }
    }

    /// Where the search is.
    #[must_use]
    pub fn place(&self) -> &[f64] {
        &self.place
    }

    /// One step of this length, which should be at most 1 divided by the largest curvature of the
    /// smooth part.
    ///
    /// `slope` writes the slope of the smooth part at a place. `other` gets the place after the
    /// walk downhill and the length of the step, and moves the place to its best one nearby.
    /// Returns how far the search moved.
    pub fn step(
        &mut self,
        length: f64,
        slope: impl FnOnce(&[f64], &mut [f64]),
        other: impl FnOnce(&mut [f64], f64),
    ) -> f64 {
        slope(&self.ahead, &mut self.slope);
        let mut next: Vec<f64> = self
            .ahead
            .iter()
            .zip(&self.slope)
            .map(|(x, s)| x - length * s)
            .collect();
        other(&mut next, length);

        // If the last movement does not help any more, start again without it.
        let mut uphill = 0.0;
        for ((ahead, next), place) in self.ahead.iter().zip(&next).zip(&self.place) {
            uphill += (ahead - next) * (next - place);
        }
        if !self.fast || uphill > 0.0 {
            self.momentum = 1.0;
        }
        let momentum = 0.5 * (1.0 + (1.0 + 4.0 * self.momentum * self.momentum).sqrt());
        let carry = if self.fast {
            (self.momentum - 1.0) / momentum
        } else {
            0.0
        };
        self.momentum = momentum;

        let mut moved = 0.0;
        for ((ahead, next), place) in self.ahead.iter_mut().zip(&next).zip(&self.place) {
            let by = next - place;
            *ahead = next + carry * by;
            moved += by * by;
        }
        self.place = next;
        moved.sqrt()
    }
}

/// How well `table · x` fits a goal, with a price on the size of `x`:
/// `|table · x − goal|² / 2 + price · (|x₁| + |x₂| + …)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    table: Vec<f64>,
    goal: Vec<f64>,
    columns: usize,
    /// The price of using a column. A higher price leaves more columns out.
    pub price: f64,
}

impl Fit {
    /// A fit with one row of the table for each number of the goal.
    ///
    /// # Panics
    ///
    /// If the table does not have `goal.len() * columns` entries.
    #[must_use]
    pub fn new(table: Vec<f64>, columns: usize, goal: Vec<f64>, price: f64) -> Self {
        assert_eq!(table.len(), goal.len() * columns, "wrong size of the table");
        Self {
            table,
            goal,
            columns,
            price,
        }
    }

    /// `table · x − goal`.
    fn misses(&self, x: &[f64]) -> impl Iterator<Item = f64> {
        let rows = self.table.chunks_exact(self.columns.max(1));
        rows.zip(&self.goal).map(|(row, goal)| dot(row, x) - goal)
    }

    /// The number that should be small.
    #[must_use]
    pub fn value(&self, x: &[f64]) -> f64 {
        let miss: f64 = self.misses(x).map(|m| m * m).sum();
        0.5 * miss + self.price * x.iter().map(|x| x.abs()).sum::<f64>()
    }

    /// The slope of the smooth part, without the price.
    pub fn slope(&self, x: &[f64], out: &mut [f64]) {
        out.fill(0.0);
        for (row, miss) in self
            .table
            .chunks_exact(self.columns.max(1))
            .zip(self.misses(x))
        {
            for (out, entry) in out.iter_mut().zip(row) {
                *out += miss * entry;
            }
        }
    }

    /// The largest curvature of the smooth part, from repeated multiplication. One divided by it is
    /// the longest safe step.
    #[must_use]
    pub fn curvature(&self) -> f64 {
        // Any start works that is not at a right angle to the answer.
        let mut x: Vec<f64> = (0..self.columns)
            .map(|i| 1.0 + 0.1 * (i % 7) as f64)
            .collect();
        let mut out = vec![0.0; self.columns];
        let plain = Self {
            goal: vec![0.0; self.goal.len()],
            ..self.clone()
        };
        let mut size = 0.0;
        for _ in 0..200 {
            let length = dot(&x, &x).sqrt();
            if length == 0.0 {
                return 0.0;
            }
            x.iter_mut().for_each(|x| *x /= length);
            plain.slope(&x, &mut out);
            size = dot(&out, &out).sqrt();
            std::mem::swap(&mut x, &mut out);
        }
        size
    }

    /// The price from which on no column is worth it.
    #[must_use]
    pub fn highest_price(&self) -> f64 {
        let mut slope = vec![0.0; self.columns];
        self.slope(&vec![0.0; self.columns], &mut slope);
        slope.iter().fold(0.0, |most, s| most.max(s.abs()))
    }

    /// One step of the search for the best `x`.
    pub fn improve(&self, search: &mut ProximalGradient, length: f64) -> f64 {
        search.step(
            length,
            |x, slope| self.slope(x, slope),
            |x, length| {
                x.iter_mut()
                    .for_each(|x| *x = shrink(*x, length * self.price))
            },
        )
    }

    /// The best `x`, found with fast steps until one moves less than `tolerance`, or after `most`
    /// steps. Returns `x` and the number of steps.
    #[must_use]
    pub fn best(&self, tolerance: f64, most: usize) -> (Vec<f64>, usize) {
        let mut search = ProximalGradient::new(vec![0.0; self.columns], true);
        let curvature = self.curvature();
        if curvature == 0.0 {
            return (search.place, 0);
        }
        let steps = (1..=most).find(|_| self.improve(&mut search, 1.0 / curvature) <= tolerance);
        (search.place, steps.unwrap_or(most))
    }

    /// For comparison: one step downhill that treats the kink like a slope. It only gets to the
    /// lowest point if the steps become shorter and shorter, and it never gives an exact 0.
    pub fn walk(&self, x: &mut [f64], length: f64) {
        let mut slope = vec![0.0; self.columns];
        self.slope(x, &mut slope);
        for (x, slope) in x.iter_mut().zip(slope) {
            let side = if *x == 0.0 { 0.0 } else { x.signum() };
            *x -= length * (slope + self.price * side);
        }
    }
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
