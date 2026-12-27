//! A simulated memory cache, and loops to try it out.
//!
//! The memory of a computer is large and slow. A cache is a small and fast copy of the parts that
//! were used last. It always loads a whole line of bytes, usually 64, because a program often needs
//! the neighbors next. So the same amount of work can be several times faster if a loop goes
//! through memory in order.
//!
//! The loops here do no arithmetic. They only tell a closure which numbers they would read or
//! write. So one loop can feed the simulation, and the same loop can read real memory for a
//! measurement.
//!
//! Drepper, *What Every Programmer Should Know About Memory*, 2007.

use crate::more_statistic::Pcg32;

/// A cache that throws away the line that was not used for the longest time.
///
/// The memory is divided into lines, and each line may only go to one set of the cache. A set has
/// room for a few lines, its ways. With one way, two lines from the same set throw each other out
/// again and again, although the rest of the cache may be empty.
///
/// # Examples
///
/// ```
/// use algorithms::structures::cache::{Cache, columns, rows};
///
/// // 32 KB in lines of 64 bytes, like the first cache of many processors.
/// let mut cache = Cache::new(64, 8, 64);
/// rows(256, &mut |number| {
///     cache.read(8 * number);
/// });
/// assert_eq!(cache.misses(), 256 * 256 / 8); // A line has 8 numbers.
///
/// let mut cache = Cache::new(64, 8, 64);
/// columns(256, &mut |number| {
///     cache.read(8 * number);
/// });
/// assert_eq!(cache.misses(), 256 * 256);
/// ```
#[derive(Debug, Clone)]
pub struct Cache {
    line: usize,
    ways: usize,
    /// Which line of the memory is in each place. The places of the first set come first.
    lines: Vec<Option<usize>>,
    /// The time of the last use of each place, or 0 if it is empty.
    used: Vec<u64>,
    time: u64,
    reads: u64,
    misses: u64,
}

/// What happens for one address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    /// Whether the line was already in the cache.
    pub hit: bool,
    /// The place in the cache where the line is now.
    pub place: usize,
}

impl Cache {
    /// An empty cache. It has room for `sets` × `ways` lines with `line` bytes each.
    ///
    /// # Panics
    ///
    /// If one of the numbers is 0.
    #[must_use]
    pub fn new(sets: usize, ways: usize, line: usize) -> Self {
        assert!(sets > 0 && ways > 0 && line > 0, "a cache needs some room");
        Self {
            line,
            ways,
            lines: vec![None; sets * ways],
            used: vec![0; sets * ways],
            time: 0,
            reads: 0,
            misses: 0,
        }
    }

    /// Reads or writes the byte at an address, and loads its line if it is not there yet.
    pub fn read(&mut self, address: usize) -> Access {
        let line = address / self.line;
        let sets = self.lines.len() / self.ways;
        let start = line % sets * self.ways;
        let set = start..start + self.ways;
        self.time += 1;
        let found = set.clone().find(|&place| self.lines[place] == Some(line));
        // Without the line, take the place that was not used for the longest time.
        let place = found.or_else(|| set.min_by_key(|&place| self.used[place]));
        let place = place.unwrap_or(start);
        self.reads += 1;
        self.misses += u64::from(found.is_none());
        self.lines[place] = Some(line);
        self.used[place] = self.time;
        Access {
            hit: found.is_some(),
            place,
        }
    }

    /// The line of the memory in each place of the cache, set after set.
    #[must_use]
    pub fn lines(&self) -> &[Option<usize>] {
        &self.lines
    }

    /// How often a line was not there.
    #[must_use]
    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// The share of misses, from 0 to 1.
    #[must_use]
    pub fn miss_rate(&self) -> f64 {
        self.misses as f64 / self.reads.max(1) as f64
    }

    /// Starts to count again, and keeps the lines.
    pub fn reset_counts(&mut self) {
        (self.reads, self.misses) = (0, 0);
    }
}

// The loops. They name numbers of 8 bytes, counted from the start of the memory.

/// Adds up a matrix with n × n numbers, row by row. The rows are one after the other in memory.
pub fn rows(n: usize, touch: &mut impl FnMut(usize)) {
    for i in 0..n {
        for j in 0..n {
            touch(i * n + j);
        }
    }
}

/// Adds up the same matrix column by column, so each step jumps over a whole row.
pub fn columns(n: usize, touch: &mut impl FnMut(usize)) {
    for j in 0..n {
        for i in 0..n {
            touch(i * n + j);
        }
    }
}

/// Reads n numbers that are `step` numbers apart.
///
/// With a step of 1, it goes through a list of numbers. With a larger step, it reads one field of
/// each object, while the other fields are in between.
pub fn every(step: usize, n: usize, touch: &mut impl FnMut(usize)) {
    for i in 0..n {
        touch(i * step);
    }
}

/// The first `count` rows of the matrix product C = A · B, as in the textbook: for each number of C,
/// a row of A meets a column of B.
///
/// The three matrices have n × n numbers and are one after the other in memory.
pub fn multiply_by_columns(n: usize, count: usize, touch: &mut impl FnMut(usize)) {
    let (b, c) = (n * n, 2 * n * n);
    for i in 0..count {
        for j in 0..n {
            for k in 0..n {
                touch(i * n + k);
                touch(b + k * n + j);
            }
            touch(c + i * n + j);
        }
    }
}

/// The same product with the two inner loops swapped. Now all steps go along rows.
pub fn multiply_by_rows(n: usize, count: usize, touch: &mut impl FnMut(usize)) {
    multiply_in_blocks(n, count, n, touch);
}

/// The same product in blocks: a square of B stays in the cache until all rows have used it.
///
/// # Panics
///
/// If the size of a block is 0.
pub fn multiply_in_blocks(n: usize, count: usize, block: usize, touch: &mut impl FnMut(usize)) {
    let (b, c) = (n * n, 2 * n * n);
    for top in (0..n).step_by(block) {
        for left in (0..n).step_by(block) {
            for i in 0..count {
                for k in top..n.min(top + block) {
                    touch(i * n + k);
                    for j in left..n.min(left + block) {
                        touch(b + k * n + j);
                        touch(c + i * n + j);
                    }
                }
            }
        }
    }
}

/// A linked list of n items in random places. Item i is followed by item `next[i]`, and the last
/// one leads back to the first.
///
/// The way of Sattolo, 1986: like shuffling, but it always makes one single circle.
#[must_use]
pub fn random_list(n: u32, random: &mut Pcg32) -> Vec<u32> {
    let mut next: Vec<u32> = (0..n).collect();
    for i in (1..n).rev() {
        next.swap(i as usize, random.below(i) as usize);
    }
    next
}

/// Follows a list for `count` steps. Each item has 2 numbers: its value and the link to the next
/// one.
///
/// # Panics
///
/// If the list is empty.
pub fn follow(next: &[u32], count: usize, touch: &mut impl FnMut(usize)) {
    let mut item = 0;
    for _ in 0..count {
        touch(2 * item);
        item = next[item] as usize;
    }
}
