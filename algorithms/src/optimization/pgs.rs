//! Projected Gauss-Seidel: finds the bottom of a bowl when each number has a lower and an upper
//! limit.
//!
//! The bowl is `½ x · A x − b · x`. The method takes one unknown at a time, moves it to the lowest
//! point while all others wait, and pushes it back if it left its limits. The next unknown already
//! sees the new value. One pass over all of them is a sweep, and each sweep makes the result
//! better.
//!
//! Most physics engines in games find their contact forces in this way. The unknowns are the
//! forces, and a contact can push but never pull, so its lower limit is 0. A few sweeps give a
//! usable answer, but a tall [`stack`] needs many.
//!
//! Sources:
//! - Cottle, Pang and Stone, "The linear complementarity problem", 1992.
//! - Catto, "Iterative dynamics with temporal coherence", 2005, for contacts and warm starts.

use std::fmt;

/// Why there is no such problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundedError {
    /// The table is not square, or there is not one limit per unknown.
    Size,
    /// This row and its column differ.
    NotSymmetric(usize),
    /// The bowl does not curve upwards along this unknown.
    Flat(usize),
    /// The lower limit of this unknown is above the upper one.
    Limits(usize),
}

impl fmt::Display for BoundedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => f.write_str("the sizes do not match"),
            Self::NotSymmetric(row) => write!(f, "row {row} and column {row} differ"),
            Self::Flat(row) => write!(f, "unknown {row} does not curve upwards"),
            Self::Limits(row) => write!(f, "the limits of unknown {row} are swapped"),
        }
    }
}

impl std::error::Error for BoundedError {}

/// A bowl with walls.
///
/// # Examples
///
/// ```
/// use algorithms::optimization::pgs::Bounded;
///
/// // 2x + y = 1 and x + 2y = −4 meet at (2, −3). With x and y at least 0, (0.5, 0) is best.
/// let free = f64::INFINITY;
/// let bowl = Bounded::new(vec![2.0, 1.0, 1.0, 2.0], vec![1.0, -4.0], vec![0.0; 2], vec![free; 2])?;
/// let mut x = vec![0.0; 2];
/// bowl.sweep(&mut x, 0..2, 1.0);
/// assert_eq!(x, [0.5, 0.0]);
/// assert_eq!(bowl.error(&x), 0.0);
/// # Ok::<(), algorithms::optimization::pgs::BoundedError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Bounded {
    table: Vec<f64>,
    goal: Vec<f64>,
    low: Vec<f64>,
    high: Vec<f64>,
}

impl Bounded {
    /// A bowl from `A`, row by row, from `b`, and from the limits, which may be infinite.
    ///
    /// # Errors
    ///
    /// See [`BoundedError`]. A table that passes can still be a saddle, which is not checked.
    pub fn new(
        table: Vec<f64>,
        goal: Vec<f64>,
        low: Vec<f64>,
        high: Vec<f64>,
    ) -> Result<Self, BoundedError> {
        let n = goal.len();
        if table.len() != n * n || low.len() != n || high.len() != n {
            return Err(BoundedError::Size);
        }
        for row in 0..n {
            let scale = table[row * n + row];
            if scale.is_nan() || scale <= 0.0 {
                return Err(BoundedError::Flat(row));
            }
            let differs = |k: usize| (table[row * n + k] - table[k * n + row]).abs() > 1e-9 * scale;
            if (0..row).any(differs) {
                return Err(BoundedError::NotSymmetric(row));
            }
            if low[row].is_nan() || high[row].is_nan() || low[row] > high[row] {
                return Err(BoundedError::Limits(row));
            }
        }
        Ok(Self {
            table,
            goal,
            low,
            high,
        })
    }

    /// The number of unknowns.
    #[must_use]
    pub fn size(&self) -> usize {
        self.goal.len()
    }

    /// How high the bowl is at `x`.
    #[must_use]
    pub fn value(&self, x: &[f64]) -> f64 {
        let n = self.size();
        (0..n)
            .map(|i| x[i] * (0.5 * dot(&self.table[i * n..][..n], x) - self.goal[i]))
            .sum()
    }

    /// The lowest point along one unknown, without its limits.
    fn lowest(&self, x: &[f64], i: usize) -> f64 {
        let row = &self.table[i * self.size()..][..self.size()];
        x[i] + (self.goal[i] - dot(row, x)) / row[i]
    }

    /// Moves one unknown to its lowest point inside of the limits. An `overshoot` above 1 goes
    /// further than that, which can be faster. Below 2 it is safe.
    pub fn relax(&self, x: &mut [f64], i: usize, overshoot: f64) {
        let goal = x[i] + overshoot * (self.lowest(x, i) - x[i]);
        x[i] = goal.clamp(self.low[i], self.high[i]);
    }

    /// One pass over the unknowns in this order. Each one sees the new values of those before it.
    pub fn sweep(&self, x: &mut [f64], order: impl IntoIterator<Item = usize>, overshoot: f64) {
        for i in order {
            self.relax(x, i, overshoot);
        }
    }

    /// For comparison: moves all unknowns at the same time, so none of them sees a new value. This
    /// is easy to do in parallel, but slower, and it can fail.
    pub fn move_all(&self, x: &mut [f64]) {
        let old = x.to_vec();
        for (i, x) in x.iter_mut().enumerate() {
            *x = self.lowest(&old, i).clamp(self.low[i], self.high[i]);
        }
    }

    /// The furthest that any unknown still wants to move. At the solution it is 0.
    #[must_use]
    pub fn error(&self, x: &[f64]) -> f64 {
        (0..self.size())
            .map(|i| (self.lowest(x, i).clamp(self.low[i], self.high[i]) - x[i]).abs())
            .fold(0.0, f64::max)
    }

    /// Sweeps until the [error](Self::error) is below `tolerance`, or `most` times. Returns the
    /// number of sweeps. A good first `x`, such as the last solution, saves many of them.
    pub fn solve(&self, x: &mut [f64], tolerance: f64, most: usize) -> usize {
        for sweep in 0..most {
            if self.error(x) <= tolerance {
                return sweep;
            }
            self.sweep(x, 0..self.size(), 1.0);
        }
        most
    }
}

/// The forces between boxes that stand on top of each other, in units of the weight of a box with
/// mass 1. Unknown 0 is the force of the ground on the lowest box, and unknown `i` is the force
/// between box `i − 1` and box `i`. Each box can also be pulled up with a force of its own.
///
/// The forces must keep the boxes from falling into each other, so each one is at least 0, and it
/// is 0 where two boxes come apart. Without `lifts`, each force is the weight of all boxes above.
///
/// # Errors
///
/// [`BoundedError::Size`] if the lengths differ, and [`BoundedError::Flat`] if a mass is not
/// above 0.
pub fn stack(masses: &[f64], lifts: &[f64]) -> Result<Bounded, BoundedError> {
    let n = masses.len();
    if lifts.len() != n {
        return Err(BoundedError::Size);
    }
    if let Some(bad) = masses.iter().position(|m| m.is_nan() || *m <= 0.0) {
        return Err(BoundedError::Flat(bad));
    }
    // How fast each box speeds up without any contact.
    let alone = |i: usize| lifts[i] / masses[i] - 1.0;
    let (mut table, mut goal) = (vec![0.0; n * n], vec![0.0; n]);
    for i in 0..n {
        table[i * n + i] = 1.0 / masses[i];
        goal[i] = -alone(i);
        if i > 0 {
            table[i * n + i] += 1.0 / masses[i - 1];
            table[i * n + i - 1] = -1.0 / masses[i - 1];
            table[(i - 1) * n + i] = -1.0 / masses[i - 1];
            goal[i] += alone(i - 1);
        }
    }
    Bounded::new(table, goal, vec![0.0; n], vec![f64::INFINITY; n])
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
