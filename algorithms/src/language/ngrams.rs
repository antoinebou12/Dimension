//! N-grams: short rows of words or letters, and how often a text has them.
//!
//! Counting them is the oldest way to describe a language. A table of pairs is already a small
//! language model: it says what often comes after a word. Its loss is the number that a model with
//! a real memory has to beat.
//!
//! Shannon, *A Mathematical Theory of Communication*, 1948, writes text with such tables.

use std::collections::HashMap;
use std::hash::Hash;

/// All rows of `n` items with their counts, the most frequent first. Rows with the same count stay
/// in the order of the text. The items can be words, letters or tokens.
///
/// # Examples
///
/// ```
/// use algorithms::language::ngrams::count_ngrams;
///
/// let words: Vec<_> = "to be or not to be".split(' ').collect();
/// let pairs = count_ngrams(&words, 2);
/// assert_eq!(pairs[0], (&["to", "be"][..], 2));
/// assert_eq!(pairs.len(), 4);
/// ```
#[must_use]
pub fn count_ngrams<T: Eq + Hash>(items: &[T], n: usize) -> Vec<(&[T], u32)> {
    if n == 0 {
        return Vec::new();
    }
    let mut places = HashMap::new();
    let mut counts: Vec<(&[T], u32)> = Vec::new();
    for row in items.windows(n) {
        let place = *places.entry(row).or_insert(counts.len());
        match counts.get_mut(place) {
            Some((_, count)) => *count += 1,
            None => counts.push((row, 1)),
        }
    }
    counts.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    counts
}

/// The simplest language model: how often each token comes after each other one.
///
/// # Examples
///
/// ```
/// use algorithms::language::ngrams::PairModel;
///
/// let model = PairModel::new(&[0, 1, 0, 1, 0, 2], 3);
/// // After 0 came 1 twice and 2 once. Each count gets one more, so that nothing is impossible.
/// assert_eq!(model.probability(0, 1), 3.0 / 6.0);
/// assert_eq!(model.probability(0, 0), 1.0 / 6.0);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairModel {
    vocabulary: usize,
    /// One row for each token, with the counts of the tokens after it.
    counts: Vec<u32>,
}

impl PairModel {
    /// Counts the pairs of a text.
    ///
    /// # Panics
    ///
    /// If a token is not below `vocabulary`.
    #[must_use]
    pub fn new(tokens: &[u32], vocabulary: usize) -> Self {
        let mut counts = vec![0; vocabulary * vocabulary];
        for pair in tokens.windows(2) {
            let row = &mut counts[pair[0] as usize * vocabulary..][..vocabulary];
            row[pair[1] as usize] += 1;
        }
        Self { vocabulary, counts }
    }

    /// How likely `next` comes after `token`, with one added to every count.
    #[must_use]
    pub fn probability(&self, token: u32, next: u32) -> f64 {
        let row = &self.counts[token as usize * self.vocabulary..][..self.vocabulary];
        let all = row.iter().sum::<u32>() as usize + self.vocabulary;
        f64::from(row[next as usize] + 1) / all as f64
    }

    /// Average of −ln(probability of the token that really came next) in a text, or NaN if it has
    /// fewer than two tokens.
    #[must_use]
    pub fn loss(&self, tokens: &[u32]) -> f64 {
        let pairs = tokens.windows(2);
        let count = pairs.len() as f64;
        let surprise = pairs.map(|pair| -self.probability(pair[0], pair[1]).ln());
        surprise.sum::<f64>() / count
    }
}
