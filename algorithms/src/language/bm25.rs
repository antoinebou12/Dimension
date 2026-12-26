//! Full-text search: which texts fit a few words best?
//!
//! An inverted index stores for each word the list of texts that contain it, like the index at the
//! end of a book. A search only reads the lists of its words. BM25 then gives points: a rare word
//! counts more than a common one, the tenth copy of a word adds less than the first, and a long
//! text gets less for the same count.
//!
//! Robertson and Zaragoza, *The Probabilistic Relevance Framework: BM25 and Beyond*, 2009. The
//! rarity of a word is the version of the search library Lucene, which is never negative.

use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap};

/// The words of a text: everything between characters that are not a letter or a digit.
///
/// This works for all languages that put something between their words. Chinese, Japanese and Thai
/// need a dictionary to find the words. Accents must be part of their letter (é as one character,
/// Unicode form NFC), which is how nearly all texts are stored.
///
/// # Examples
///
/// ```
/// use algorithms::language::bm25::words;
///
/// let found: Vec<_> = words("Où est l'été? Route 66!").collect();
/// assert_eq!(found, ["Où", "est", "l", "été", "Route", "66"]);
/// ```
pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

/// How to give points to a text for a word of the search.
///
/// The points are always `rarity` × `weight`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scoring {
    /// The simple idea: count × ln(all texts / texts with the word).
    TfIdf,
    /// BM25 with its two settings.
    Bm25 {
        /// How fast more copies of a word stop to matter. 0 means that only the first one counts.
        k1: f64,
        /// How much a long text loses, from 0 (nothing) to 1 (in proportion to its length).
        b: f64,
    },
}

impl Default for Scoring {
    /// BM25 with the settings that search engines start with.
    fn default() -> Self {
        Self::Bm25 { k1: 1.2, b: 0.75 }
    }
}

impl Scoring {
    /// How much a word counts, because it is in only `with_word` of all `texts` (inverse document
    /// frequency).
    #[must_use]
    pub fn rarity(self, texts: usize, with_word: usize) -> f64 {
        let (n, d) = (texts as f64, with_word as f64);
        match self {
            Self::TfIdf => (n / d).ln(),
            Self::Bm25 { .. } => (1.0 + (n - d + 0.5) / (d + 0.5)).ln(),
        }
    }

    /// What `count` copies of a word are worth in a text of `length` words, if the average text has
    /// `average` words. For BM25 this grows with the count, but it stays below k1 + 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::language::bm25::Scoring;
    ///
    /// let weight = |count, length| Scoring::default().weight(count, length, 20.0);
    /// assert_eq!(weight(1, 20), 1.0);
    /// assert!(weight(10, 20) < 2.0, "ten copies are not worth two words");
    /// assert!(weight(1, 60) < 0.6, "a long text gets less");
    /// ```
    #[must_use]
    pub fn weight(self, count: u32, length: u32, average: f64) -> f64 {
        let count = f64::from(count);
        match self {
            Self::TfIdf => count,
            Self::Bm25 { k1, b } => {
                let penalty = 1.0 - b + b * f64::from(length) / average;
                count * (k1 + 1.0) / (count + k1 * penalty)
            }
        }
    }
}

/// One entry in the list of a word: a text, and how often the word is in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Posting {
    /// Number of the text.
    pub text: u32,
    /// How often the word is in the text.
    pub count: u32,
}

/// A text that was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Number of the text.
    pub text: u32,
    /// Sum of the points for all words of the search.
    pub score: f64,
}

/// The points of a text for one word of the search, with the numbers behind them.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The word in lower case.
    pub word: String,
    /// How often the word is in the text.
    pub count: u32,
    /// Number of texts with the word.
    pub with_word: usize,
    /// See [`Scoring::rarity`].
    pub rarity: f64,
    /// See [`Scoring::weight`].
    pub weight: f64,
}

/// An inverted index, which grows with each text that you add.
///
/// # Examples
///
/// ```
/// use algorithms::language::bm25::{Scoring, SearchIndex};
///
/// let mut index = SearchIndex::default();
/// for text in ["A cat and a dog", "The dog eats", "Birds sing"] {
///     index.add(text);
/// }
/// let hits = index.search("dog eats", 10, Scoring::default());
/// assert_eq!(hits.iter().map(|h| h.text).collect::<Vec<_>>(), [1, 0]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct SearchIndex {
    /// Number of each word, which is its place in `lists`.
    words: HashMap<String, u32>,
    /// For each word, the texts that contain it, in the order in which they were added.
    lists: Vec<Vec<Posting>>,
    /// Number of words in each text.
    lengths: Vec<u32>,
    all_words: u64,
}

impl SearchIndex {
    /// Adds a text and returns its number: 0 for the first one, then 1, and so on.
    pub fn add(&mut self, text: &str) -> u32 {
        let number = self.lengths.len() as u32;
        let mut length = 0;
        for word in words(text) {
            length += 1;
            let new = self.lists.len() as u32;
            let place = *self.words.entry(word.to_lowercase()).or_insert(new);
            if place == new {
                self.lists.push(Vec::new());
            }
            let list = &mut self.lists[place as usize];
            // The texts come one after the other, so this text can only be the last entry.
            match list.last_mut() {
                Some(last) if last.text == number => last.count += 1,
                _ => list.push(Posting {
                    text: number,
                    count: 1,
                }),
            }
        }
        self.lengths.push(length);
        self.all_words += u64::from(length);
        number
    }

    /// Number of texts.
    #[must_use]
    pub fn texts(&self) -> usize {
        self.lengths.len()
    }

    /// Number of words in each text.
    #[must_use]
    pub fn lengths(&self) -> &[u32] {
        &self.lengths
    }

    /// Number of words in an average text.
    #[must_use]
    pub fn average_length(&self) -> f64 {
        self.all_words as f64 / self.lengths.len().max(1) as f64
    }

    /// The texts that contain a word, which must be in lower case.
    #[must_use]
    pub fn list(&self, word: &str) -> &[Posting] {
        self.words
            .get(word)
            .map_or(&[], |&place| &self.lists[place as usize])
    }

    /// Finds the texts with the most points, the best one first.
    ///
    /// A text needs at least one word of the search, not all of them. A word that is twice in the
    /// search counts twice.
    #[must_use]
    pub fn search(&self, query: &str, limit: usize, scoring: Scoring) -> Vec<Hit> {
        let average = self.average_length();
        let mut scores = vec![0.0; self.texts()];
        for word in words(query) {
            let list = self.list(&word.to_lowercase());
            let rarity = scoring.rarity(self.texts(), list.len());
            for posting in list {
                let text = posting.text as usize;
                let weight = scoring.weight(posting.count, self.lengths[text], average);
                scores[text] += rarity * weight;
            }
        }
        best(&scores, limit)
    }

    /// Where the points of one text come from: one part for each word of the search.
    ///
    /// # Panics
    ///
    /// If there is no text with this number.
    #[must_use]
    pub fn explain(&self, query: &str, text: u32, scoring: Scoring) -> Vec<Part> {
        let length = self.lengths[text as usize];
        let part = |word: &str| {
            let word = word.to_lowercase();
            let list = self.list(&word);
            let found = list.binary_search_by_key(&text, |posting| posting.text);
            let count = found.map_or(0, |place| list[place].count);
            let nothing = count == 0;
            Part {
                with_word: list.len(),
                rarity: scoring.rarity(self.texts(), list.len()),
                weight: if nothing {
                    0.0
                } else {
                    scoring.weight(count, length, self.average_length())
                },
                word,
                count,
            }
        };
        words(query).map(part).collect()
    }
}

/// The largest scores above zero, sorted.
///
/// Sorting all scores would be a waste if you only want ten. A heap keeps the best ones so far with
/// the worst of them on top, and most texts lose against that one at once.
#[must_use]
pub fn best(scores: &[f64], limit: usize) -> Vec<Hit> {
    let mut heap = BinaryHeap::with_capacity(limit.min(scores.len()) + 1);
    for (text, &score) in scores.iter().enumerate().filter(|(_, score)| **score > 0.0) {
        let text = text as u32;
        heap.push(Reverse(Hit { text, score }));
        if heap.len() > limit {
            heap.pop();
        }
    }
    // Sorted from the smallest `Reverse` to the largest, which is from the best hit to the worst.
    let sorted = heap.into_sorted_vec();
    sorted.into_iter().map(|Reverse(hit)| hit).collect()
}

impl Ord for Hit {
    /// A hit is better if it has more points, or the same points and a lower number.
    fn cmp(&self, other: &Self) -> Ordering {
        let points = self.score.total_cmp(&other.score);
        points.then(other.text.cmp(&self.text))
    }
}

impl PartialOrd for Hit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for Hit {}
