//! Does the next thing depend on the last one? Learning a Markov chain from data, and testing it.
//!
//! [`Counts`] is a table of what followed what. Its shares are the chances of a chain, with an
//! interval that says how sure they are. The chi-square test tells whether the table could come
//! from things without any memory. [`Guesser`] uses such tables to guess the next choice of a
//! person, who is never as random as a coin.

use super::distributions::{chi_square_cdf, normal_quantile};
use super::markov::MarkovChain;

/// How often each thing (the column) followed each state (the row).
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::memory::Counts;
///
/// // 0 and 1 in turns, 41 times. Nobody would call this luck.
/// let walk: Vec<usize> = (0..41).map(|i| i % 2).collect();
/// let counts = Counts::of_walk(2, &walk);
/// assert_eq!(counts.row(0), [0, 20]);
/// assert!(counts.independence().p_value < 1e-6);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    columns: usize,
    counts: Vec<u32>,
}

/// A counted share, and the range that contains the true chance at some level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Share {
    /// Lower end of the range.
    pub low: f64,
    /// The share.
    pub value: f64,
    /// Upper end of the range.
    pub high: f64,
}

/// Result of a test whether rows and columns of a table have to do with each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Independence {
    /// Sum of (counted − expected)² / expected over the table.
    pub statistic: f64,
    /// How many counts are free if the sums of rows and columns are known.
    pub degrees: f64,
    /// The chance that luck alone gives a table that is at least this odd.
    pub p_value: f64,
    /// The smallest count that one expects without a connection. Below about 5, the test is only
    /// a rough guess.
    pub least_expected: f64,
}

impl Counts {
    /// An empty table.
    ///
    /// # Panics
    ///
    /// If there is no row or no column.
    #[must_use]
    pub fn new(rows: usize, columns: usize) -> Self {
        assert!(rows > 0 && columns > 0, "an empty table");
        Self {
            columns,
            counts: vec![0; rows * columns],
        }
    }

    /// Counts the jumps in a walk between states.
    ///
    /// # Panics
    ///
    /// If the walk has a state that is not less than `states`.
    #[must_use]
    pub fn of_walk(states: usize, walk: &[usize]) -> Self {
        let mut counts = Self::new(states, states);
        for (&from, &to) in walk.iter().zip(walk.iter().skip(1)) {
            counts.add(from, to);
        }
        counts
    }

    /// Counts one more.
    ///
    /// # Panics
    ///
    /// If the table does not have this row and this column.
    #[inline]
    pub fn add(&mut self, row: usize, column: usize) {
        assert!(column < self.columns, "no such column");
        let count = &mut self.counts[row * self.columns + column];
        *count = count.saturating_add(1);
    }

    /// The counts after this state.
    #[inline]
    #[must_use]
    pub fn row(&self, row: usize) -> &[u32] {
        &self.counts[row * self.columns..][..self.columns]
    }

    /// The share of this column in its row, with the range that contains the true chance at this
    /// level, for example 0.95. It is `None` if the row is empty.
    ///
    /// The range is the one of Wilson (1927). Unlike "share ± 2 errors", it never leaves the
    /// numbers from 0 to 1, and it still has a width if something happened never or always.
    #[must_use]
    pub fn share(&self, row: usize, column: usize, level: f64) -> Option<Share> {
        let total: f64 = self.row(row).iter().map(|&count| f64::from(count)).sum();
        if total == 0.0 {
            return None;
        }
        let value = f64::from(self.row(row)[column]) / total;
        let z = normal_quantile(0.5 + 0.5 * level);
        let square = z * z / total;
        let middle = value + 0.5 * square;
        let reach = (value * (1.0 - value) * square + 0.25 * square * square).sqrt();
        Some(Share {
            low: ((middle - reach) / (1.0 + square)).clamp(0.0, value),
            value,
            high: ((middle + reach) / (1.0 + square)).clamp(value, 1.0),
        })
    }

    /// The chain with the counted shares as its chances, or `None` if the table is not square.
    ///
    /// `extra` is added to each count, so that jumps that never happened stay possible (Laplace
    /// used 1). A row without any count gets the same chance everywhere.
    #[must_use]
    pub fn chain(&self, extra: f64) -> Option<MarkovChain> {
        let n = self.columns;
        let mut chances = Vec::with_capacity(self.counts.len());
        for row in self.counts.chunks_exact(n) {
            let sum: f64 = row.iter().map(|&count| f64::from(count) + extra).sum();
            if sum > 0.0 {
                chances.extend(row.iter().map(|&count| (f64::from(count) + extra) / sum));
            } else {
                chances.extend(vec![1.0 / n as f64; n]);
            }
        }
        MarkovChain::new(n, chances).ok()
    }

    /// The chi-square test of Pearson: is what follows independent of the state before?
    ///
    /// Without a connection, each count should be the sum of its row times the sum of its column,
    /// divided by the sum of everything. Rows and columns without a count are left out.
    #[must_use]
    pub fn independence(&self) -> Independence {
        let mut rows = vec![0.0; self.counts.len() / self.columns];
        let mut columns = vec![0.0; self.columns];
        let cell = |i: usize| (i / self.columns, i % self.columns);
        for (i, &count) in self.counts.iter().enumerate() {
            rows[cell(i).0] += f64::from(count);
            columns[cell(i).1] += f64::from(count);
        }
        let total: f64 = rows.iter().sum();
        let mut result = Independence {
            statistic: 0.0,
            degrees: 0.0,
            p_value: 1.0,
            least_expected: total,
        };
        for (i, &count) in self.counts.iter().enumerate() {
            let sums = rows[cell(i).0] * columns[cell(i).1];
            if sums > 0.0 {
                let expected = sums / total;
                result.statistic += (f64::from(count) - expected).powi(2) / expected;
                result.least_expected = result.least_expected.min(expected);
            }
        }
        let free = |sums: &[f64]| sums.iter().filter(|&&sum| sum > 0.0).count() as f64 - 1.0;
        result.degrees = free(&rows).max(0.0) * free(&columns).max(0.0);
        if result.degrees > 0.0 {
            result.p_value = 1.0 - chi_square_cdf(result.statistic, result.degrees);
        }
        result
    }
}

/// Guesses the next choice of a person from their last ones.
///
/// It keeps one table for each length of memory, from 0 to `longest` choices. Each table makes its
/// own guess, and the one that was right most often lately decides. People avoid long runs and
/// repeat short patterns, so this wins against most of them. It cannot win against a real coin.
///
/// Claude Shannon built a machine with this idea in 1953.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::memory::Guesser;
///
/// let mut guesser = Guesser::new(2, 4);
/// let pattern = [0, 0, 1].into_iter().cycle();
/// let right = pattern.take(300).filter(|&press| guesser.tell(press)).count();
/// assert!(right > 280);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Guesser {
    options: usize,
    /// One table for each length of memory. A row stands for the last choices, as a number.
    tables: Vec<Counts>,
    /// How often each table was right. Old guesses count less and less.
    scores: Vec<f64>,
    /// The last choices, the newest first.
    recent: Vec<usize>,
}

impl Guesser {
    /// How much of an old score stays with each new choice.
    const KEEP: f64 = 0.92;
    /// Rows of the longest table, at most.
    const MOST_ROWS: usize = 1 << 20;

    /// `options` is the number of different choices.
    ///
    /// # Panics
    ///
    /// If there is no option, or if the longest table would have more than a million rows.
    #[must_use]
    pub fn new(options: usize, longest: usize) -> Self {
        let mut tables = vec![Counts::new(1, options)];
        for _ in 0..longest {
            let rows = tables[tables.len() - 1].counts.len();
            assert!(rows <= Self::MOST_ROWS, "too many choices to remember");
            tables.push(Counts::new(rows, options));
        }
        Self {
            options,
            tables,
            scores: vec![0.0; longest + 1],
            recent: Vec::new(),
        }
    }

    /// The row of the table with this memory, or `None` if there were not enough choices yet.
    fn row(&self, memory: usize) -> Option<usize> {
        let last = self.recent.get(..memory)?;
        let row = last
            .iter()
            .fold(0, |row, choice| row * self.options + choice);
        Some(row)
    }

    /// What the table with this memory guesses, if it has seen the situation before.
    fn guess_of(&self, memory: usize) -> Option<usize> {
        let counts = self.tables[memory].row(self.row(memory)?);
        let most = counts.iter().max().filter(|&&most| most > 0)?;
        counts.iter().position(|count| count == most)
    }

    /// How many of the last choices the next guess depends on.
    #[must_use]
    pub fn memory(&self) -> usize {
        let known = (0..self.tables.len()).filter(|&memory| self.guess_of(memory).is_some());
        let better = |a: usize, b: usize| {
            if self.scores[b] > self.scores[a] {
                b
            } else {
                a
            }
        };
        known.reduce(better).unwrap_or(0)
    }

    /// The most likely next choice, or 0 before the first one.
    #[must_use]
    pub fn guess(&self) -> usize {
        self.guess_of(self.memory()).unwrap_or(0)
    }

    /// Learns the real choice, and returns whether the guess was right.
    ///
    /// # Panics
    ///
    /// If the choice is not less than the number of options.
    pub fn tell(&mut self, choice: usize) -> bool {
        assert!(choice < self.options, "no such choice");
        let right = self.guess() == choice;
        for memory in 0..self.tables.len() {
            let hit = self.guess_of(memory) == Some(choice);
            self.scores[memory] = Self::KEEP * self.scores[memory] + f64::from(hit);
            if let Some(row) = self.row(memory) {
                self.tables[memory].add(row, choice);
            }
        }
        self.recent.insert(0, choice);
        self.recent.truncate(self.tables.len());
        right
    }
}
