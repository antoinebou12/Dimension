//! How a loop walks through the memory of a matrix, and what a cache does with it.
//!
//! The processor never fetches a single number from main memory. It fetches a **cache line** of
//! 64 bytes, which holds 8 `f64` or 16 `f32`, and keeps it for a while. A loop that goes through
//! memory in order finds the next numbers already there. A loop that jumps from column to column
//! pays for a whole line to use one number of it.
//!
//! - [`Walk`] and [`walk`]: the memory positions in the order in which a loop touches them.
//! - [`CacheModel`]: counts how often a small cache has to fetch a line for such a walk.
//! - [`product_misses`]: the same for a matrix product in one of its loop orders.
//! - [`sum_walk`]: the sum over a matrix in both orders, to measure the difference.

use super::types::Storage;
use crate::linear::product::{LoopOrder, visit};
use crate::matrix::Matrix;
use std::ops::AddAssign;

/// Order of the two loops over a matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// The outer loop runs over the rows, the inner one along a row.
    ByRow,
    /// The outer loop runs over the columns, the inner one down a column.
    ByColumn,
}

/// Row and column that a loop reaches at each step, together with its position in memory:
/// `[row, column, position]`.
///
/// # Examples
///
/// ```
/// use mathlib::Storage;
/// use mathlib::structure::access::{Walk, walk};
///
/// let steps: Vec<usize> = walk(2, 3, Storage::Column, Walk::ByRow).map(|s| s[2]).collect();
/// assert_eq!(steps, [0, 2, 4, 1, 3, 5]);
/// ```
pub fn walk(
    rows: usize,
    cols: usize,
    storage: Storage,
    order: Walk,
) -> impl Iterator<Item = [usize; 3]> {
    (0..rows * cols).map(move |step| {
        let (i, j) = match order {
            Walk::ByRow => (step / cols, step % cols),
            Walk::ByColumn => (step % rows, step / rows),
        };
        let position = match storage {
            Storage::Column => i + j * rows,
            Storage::Row => i * cols + j,
        };
        [i, j, position]
    })
}

/// Adds all entries of a matrix, in the given loop order.
///
/// The entries are added one by one, so that both orders do the same work and differ only in the
/// way through memory.
pub fn sum_walk<T: Copy + From<u8> + AddAssign>(matrix: &Matrix<T>, order: Walk) -> T {
    // Neighbors in memory form runs: the columns of a column-major matrix.
    let (runs, length, along) = match matrix.storage() {
        Storage::Column => (matrix.cols(), matrix.rows(), order == Walk::ByColumn),
        Storage::Row => (matrix.rows(), matrix.cols(), order == Walk::ByRow),
    };
    let data = matrix.data();
    let mut sum = T::from(0);
    if along {
        for run in 0..runs {
            for step in 0..length {
                sum += data[run * length + step];
            }
        }
    } else {
        for step in 0..length {
            for run in 0..runs {
                sum += data[run * length + step];
            }
        }
    }
    sum
}

/// What a [`CacheModel`] did for one access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// The number was in the cache.
    Hit,
    /// The line had to be fetched. If the cache was full, the line `evicted` had to leave.
    Miss {
        /// Number of the line that made room.
        evicted: Option<usize>,
    },
}

/// A small cache that keeps the lines that were used last (LRU, fully associative).
///
/// Real caches have several levels, only a few places for each line, and fetch lines ahead when
/// they notice a pattern. This model leaves all of that out: it shows why the order matters, and
/// does not predict a time.
#[derive(Clone, Debug)]
pub struct CacheModel {
    per_line: usize,
    capacity: usize,
    /// Lines in the cache, the one that was used last at the end.
    lines: Vec<usize>,
    hits: usize,
    misses: usize,
}

impl CacheModel {
    /// A cache with room for `capacity` lines of `per_line` numbers.
    ///
    /// # Panics
    ///
    /// Panics if one of them is 0.
    #[must_use]
    pub fn new(per_line: usize, capacity: usize) -> Self {
        assert!(per_line > 0 && capacity > 0, "a cache needs room");
        Self {
            per_line,
            capacity,
            lines: Vec::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// Reads the number at a memory position.
    pub fn read(&mut self, position: usize) -> Access {
        let line = position / self.per_line;
        if let Some(at) = self.lines.iter().rposition(|&l| l == line) {
            self.lines.remove(at);
            self.lines.push(line);
            self.hits += 1;
            return Access::Hit;
        }
        self.misses += 1;
        self.lines.push(line);
        let full = self.lines.len() > self.capacity;
        let evicted = full.then(|| self.lines.remove(0));
        Access::Miss { evicted }
    }

    /// Numbers of the lines in the cache, the one that was used last at the end.
    #[must_use]
    pub fn lines(&self) -> &[usize] {
        &self.lines
    }

    /// How often the number was already there.
    #[must_use]
    pub fn hits(&self) -> usize {
        self.hits
    }

    /// How often a line had to be fetched.
    #[must_use]
    pub fn misses(&self) -> usize {
        self.misses
    }
}

/// How many lines a [`CacheModel`] fetches for the product C = A · B of two n × n matrices.
///
/// The three matrices lie one behind the other in memory, column by column. For each
/// multiplication, the loop reads one entry of A, of B and of C. `block` is explained at
/// [`visit`].
#[must_use]
pub fn product_misses(
    order: LoopOrder,
    n: usize,
    block: [usize; 2],
    per_line: usize,
    capacity: usize,
) -> usize {
    let mut cache = CacheModel::new(per_line, capacity);
    visit(order, [n; 3], block, |i, j, k| {
        cache.read(i + k * n);
        cache.read(n * n + k + j * n);
        cache.read(2 * n * n + i + j * n);
    });
    cache.misses()
}
