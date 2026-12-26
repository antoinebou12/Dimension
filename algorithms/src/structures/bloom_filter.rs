//! A Bloom filter: remembers a set of words in a few bits per word.
//!
//! It answers "surely not in the set" or "maybe in the set". Each word sets a few bits, at places
//! that come from its hash. If one of the bits of a word is still 0, nobody has added the word. If
//! all are 1, they can also come from other words, and then the answer is a false alarm. Databases
//! ask such a filter first, and save most of the reads for keys that do not exist.
//!
//! Bloom, *Space/Time Trade-offs in Hash Coding with Allowable Errors*, 1970.

use super::hashing::{fnv1a, mix};
use std::f64::consts::LN_2;

/// A set that can answer "maybe", but never forgets a word.
///
/// # Examples
///
/// ```
/// use algorithms::structures::bloom_filter::BloomFilter;
///
/// // 1000 words with one false alarm in 100 questions need only 1.2 KB.
/// let mut seen = BloomFilter::for_items(1000, 0.01);
/// assert_eq!((seen.bits(), seen.hashes()), (9586, 7));
///
/// seen.insert(b"apple");
/// assert!(seen.contains(b"apple"));
/// assert!(!seen.contains(b"stone"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloomFilter {
    words: Vec<u64>,
    bits: usize,
    hashes: u32,
}

impl BloomFilter {
    /// An empty filter with a number of bits, of which each word sets `hashes`.
    ///
    /// # Panics
    ///
    /// If one of the numbers is 0.
    #[must_use]
    pub fn new(bits: usize, hashes: u32) -> Self {
        assert!(bits > 0 && hashes > 0, "a filter needs bits and hashes");
        Self {
            words: vec![0; bits.div_ceil(64)],
            bits,
            hashes,
        }
    }

    /// The smallest filter that has this rate of false alarms with so many words in it.
    ///
    /// It has n · log₂(1/rate) / ln 2 bits, and each word sets log₂(1/rate) of them.
    ///
    /// # Panics
    ///
    /// If the rate is not between 0 and 1.
    #[must_use]
    pub fn for_items(items: usize, rate: f64) -> Self {
        assert!(rate > 0.0 && rate < 1.0, "no filter with a rate of {rate}");
        let hashes = -rate.log2();
        let bits = items as f64 * hashes / LN_2;
        Self::new(
            (bits.ceil() as usize).max(1),
            hashes.round().max(1.0) as u32,
        )
    }

    /// Number of bits.
    #[must_use]
    pub fn bits(&self) -> usize {
        self.bits
    }

    /// How many bits each word sets.
    #[must_use]
    pub fn hashes(&self) -> u32 {
        self.hashes
    }

    /// Whether a bit is set.
    ///
    /// # Panics
    ///
    /// If the filter does not have so many bits.
    #[must_use]
    pub fn bit(&self, place: usize) -> bool {
        self.words[place / 64] >> (place % 64) & 1 == 1
    }

    /// The bits that belong to a word.
    ///
    /// Two hashes are enough to make all of them: start at the first one and take steps of the
    /// second one (Kirsch and Mitzenmacher, *Less Hashing, Same Performance*, 2006).
    pub fn places(&self, word: &[u8]) -> impl Iterator<Item = usize> + use<> {
        let start = mix(fnv1a(word));
        let step = mix(start) | 1;
        let bits = self.bits as u64;
        (0..self.hashes).map(move |i| {
            let hash = start.wrapping_add(step.wrapping_mul(u64::from(i)));
            (hash % bits) as usize
        })
    }

    /// Adds a word.
    pub fn insert(&mut self, word: &[u8]) {
        for place in self.places(word) {
            self.words[place / 64] |= 1 << (place % 64);
        }
    }

    /// `false` means that the word was never added, and `true` means maybe.
    #[must_use]
    pub fn contains(&self, word: &[u8]) -> bool {
        self.places(word).all(|place| self.bit(place))
    }

    /// The expected share of false alarms after so many words: (1 − e^(−k·n/m))ᵏ for n words, m bits
    /// and k bits per word.
    #[must_use]
    pub fn false_alarms(&self, words: usize) -> f64 {
        let k = f64::from(self.hashes);
        let set = 1.0 - (-k * words as f64 / self.bits as f64).exp();
        set.powf(k)
    }
}
