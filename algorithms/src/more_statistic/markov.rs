//! Markov chains: the next state depends on the current one, and on nothing before it.
//!
//! A [`MarkovChain`] is a table with the chance of each jump. Walk through it with random numbers,
//! or move the chances of all states at once, which is a vector times a matrix. In most chains the
//! chances settle, always at the same values, wherever the walk started.
//!
//! A [`TextModel`] is a chain whose states are the last few letters of a text. It writes new text
//! that looks like the old one.

use super::Pcg32;
use std::fmt;

/// Why a table of numbers is not a Markov chain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkovError {
    /// The table does not have one row and one column for each state, or there is no state.
    Shape {
        /// The number of states.
        states: usize,
        /// The number of entries in the table.
        entries: usize,
    },
    /// The chances of this row are negative, or their sum is not 1.
    Row(usize),
}

impl fmt::Display for MarkovError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shape { states, entries } => {
                write!(f, "{states} states do not fit to {entries} chances")
            }
            Self::Row(row) => write!(f, "the chances in row {row} do not add up to 1"),
        }
    }
}

impl std::error::Error for MarkovError {}

/// A table with the chance of each jump from one state to another.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::markov::MarkovChain;
///
/// // Sunny days stay sunny with 90%, and rainy days stay rainy with 50%.
/// let weather = MarkovChain::new(2, vec![0.9, 0.1, 0.5, 0.5])?;
/// let (shares, _) = weather.settle(&[1.0, 0.0], 1e-12, 1000).expect("it settles");
/// assert!((shares[0] - 5.0 / 6.0).abs() < 1e-9);
/// # Ok::<(), algorithms::more_statistic::markov::MarkovError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct MarkovChain {
    states: usize,
    /// The chance to jump from `i` to `j` is at `i * states + j`.
    chances: Vec<f64>,
}

impl MarkovChain {
    /// Takes the table row by row. Row `i` holds the chances to jump from state `i` to each state.
    ///
    /// # Errors
    ///
    /// If the table is not square, or if a row is not a list of chances with the sum 1.
    pub fn new(states: usize, chances: Vec<f64>) -> Result<Self, MarkovError> {
        if states == 0 || states.checked_mul(states) != Some(chances.len()) {
            let entries = chances.len();
            return Err(MarkovError::Shape { states, entries });
        }
        for (i, row) in chances.chunks_exact(states).enumerate() {
            let valid = row.iter().all(|&chance| chance >= 0.0);
            if !valid || (row.iter().sum::<f64>() - 1.0).abs() > 1e-9 {
                return Err(MarkovError::Row(i));
            }
        }
        Ok(Self { states, chances })
    }

    /// The number of states.
    #[must_use]
    pub fn states(&self) -> usize {
        self.states
    }

    /// The chances to jump from this state to each state.
    #[inline]
    #[must_use]
    pub fn row(&self, from: usize) -> &[f64] {
        &self.chances[from * self.states..][..self.states]
    }

    /// Draws the state after `from`.
    #[inline]
    pub fn jump(&self, from: usize, random: &mut Pcg32) -> usize {
        pick(self.row(from), random.unit())
    }

    /// Moves the chances of all states by one step: `after[j]` is the sum of `now[i] · row(i)[j]`.
    ///
    /// # Panics
    ///
    /// If a slice does not have one entry for each state.
    pub fn step(&self, now: &[f64], after: &mut [f64]) {
        assert!(now.len() == self.states && after.len() == self.states);
        after.fill(0.0);
        for (&share, row) in now.iter().zip(self.chances.chunks_exact(self.states)) {
            for (sum, chance) in after.iter_mut().zip(row) {
                *sum += share * chance;
            }
        }
    }

    /// Repeats [`step`](Self::step) until the chances stay the same, and returns them with the
    /// number of steps. This is power iteration, and the result is a stationary distribution.
    ///
    /// Returns `None` if the sum of all changes is still larger than `tolerance` after `most`
    /// steps. A chain that goes around in a circle never settles. If a chain
    /// [`mixes`](Self::mixes), then it settles, and the start does not matter.
    ///
    /// # Panics
    ///
    /// If `start` does not have one entry for each state.
    #[must_use]
    pub fn settle(&self, start: &[f64], tolerance: f64, most: usize) -> Option<(Vec<f64>, usize)> {
        let mut now = start.to_vec();
        let mut after = vec![0.0; self.states];
        for steps in 1..=most {
            self.step(&now, &mut after);
            std::mem::swap(&mut now, &mut after);
            let change: f64 = now.iter().zip(&after).map(|(a, b)| (a - b).abs()).sum();
            if change <= tolerance {
                return Some((now, steps));
            }
        }
        None
    }

    /// True if, after some number of steps, every state can follow every state.
    ///
    /// This is the condition for exactly one stationary distribution that every walk approaches
    /// (Perron and Frobenius). It fails for chains with a fixed rhythm and for chains with parts
    /// that a walk cannot leave.
    #[must_use]
    pub fn mixes(&self) -> bool {
        let n = self.states;
        let mut reach: Vec<bool> = self.chances.iter().map(|&chance| chance > 0.0).collect();
        // If there is such a number of steps, then (n − 1)² + 1 steps are enough (Wielandt, 1950).
        // Going from a to b and on to c doubles the number of steps.
        let mut steps = 1;
        while steps < (n - 1) * (n - 1) + 1 {
            let twice = |a: usize, c: usize| (0..n).any(|b| reach[a * n + b] && reach[b * n + c]);
            reach = (0..n * n).map(|i| twice(i / n, i % n)).collect();
            steps *= 2;
        }
        reach.iter().all(|&possible| possible)
    }
}

/// Puts the chances next to each other on a line from 0 to 1, and finds the piece with `at`.
pub(super) fn pick(chances: &[f64], at: f64) -> usize {
    let mut end = 0.0;
    for (i, chance) in chances.iter().enumerate() {
        end += chance;
        if at < end {
            return i;
        }
    }
    // The sum of the chances can be a little less than 1. Then take the last one that is possible.
    chances.iter().rposition(|&c| c > 0.0).unwrap_or(0)
}

/// Learns which letter follows which, and writes text with the same habits.
///
/// Shannon (1948) did this by hand: open a book at a random place, look for the last few letters
/// that you wrote, and copy the letter behind them. Here, a sorted list of all places in the text
/// finds these letters at once. The end of the text goes on with its start, so there always is a
/// next letter.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::{markov::TextModel, Pcg32};
///
/// let model = TextModel::learn("banana ", 1).expect("the text is not empty");
/// assert_eq!(model.followers(&['a']), [(' ', 1), ('n', 2)]);
/// let text = model.write(20, &mut Pcg32::new(1));
/// assert!(!text.contains("nn"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextModel {
    /// The text, and then its first `order` letters once more.
    letters: Vec<char>,
    order: usize,
    /// Every start of `order` + 1 letters, sorted by these letters.
    places: Vec<u32>,
}

impl TextModel {
    /// Reads a text. A state of the chain is `order` letters long, and the text needs at least as
    /// many. Otherwise the result is `None`.
    #[must_use]
    pub fn learn(text: &str, order: usize) -> Option<Self> {
        let mut letters: Vec<char> = text.chars().collect();
        let count = u32::try_from(letters.len()).ok()?;
        if letters.is_empty() || letters.len() < order {
            return None;
        }
        letters.extend_from_within(..order);
        let mut places: Vec<u32> = (0..count).collect();
        places.sort_unstable_by_key(|&place| &letters[place as usize..][..=order]);
        Some(Self {
            letters,
            order,
            places,
        })
    }

    /// How many letters a state has.
    #[must_use]
    pub fn order(&self) -> usize {
        self.order
    }

    /// How many different states the text has.
    #[must_use]
    pub fn states(&self) -> usize {
        self.places
            .chunk_by(|&a, &b| self.state(a) == self.state(b))
            .count()
    }

    /// The letters that followed this state in the text, and how often, in the order of the
    /// alphabet.
    #[must_use]
    pub fn followers(&self, state: &[char]) -> Vec<(char, usize)> {
        self.places_of(state)
            .chunk_by(|&a, &b| self.follower(a) == self.follower(b))
            .map(|same| (self.follower(same[0]), same.len()))
            .collect()
    }

    /// Draws the next letter, or `None` if the text does not have this state. Letters that
    /// followed more often are more likely.
    pub fn next(&self, state: &[char], random: &mut Pcg32) -> Option<char> {
        let places = self.places_of(state);
        let count = u32::try_from(places.len()).ok().filter(|&n| n > 0)?;
        Some(self.follower(places[random.below(count) as usize]))
    }

    /// Writes a new text. It starts with a state from a random place.
    #[must_use]
    pub fn write(&self, length: usize, random: &mut Pcg32) -> String {
        let start = random.below(self.places.len() as u32);
        let mut out = self.state(start).to_vec();
        while out.len() < length {
            let state = &out[out.len() - self.order..];
            out.extend(self.next(state, random));
        }
        out[..length].iter().collect()
    }

    fn state(&self, place: u32) -> &[char] {
        &self.letters[place as usize..][..self.order]
    }

    fn follower(&self, place: u32) -> char {
        self.letters[place as usize + self.order]
    }

    /// The part of the sorted places that starts with this state.
    fn places_of(&self, state: &[char]) -> &[u32] {
        let from = self.places.partition_point(|&p| self.state(p) < state);
        let to = self.places.partition_point(|&p| self.state(p) <= state);
        &self.places[from..to]
    }
}
