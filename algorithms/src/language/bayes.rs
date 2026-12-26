//! Naive Bayes: sorts texts into classes by counting words.
//!
//! The training counts how often each word is in the texts of each class. A new text then goes to
//! the class in which its words are most common. The method is called naive because it treats the
//! words as if they had nothing to do with each other. That is wrong, but the class is still right
//! surprisingly often, and learning is only counting.
//!
//! This is the multinomial version with add-one smoothing, as in Manning, Raghavan and Schütze,
//! *Introduction to Information Retrieval*, 2008, chapter 13.

use super::bm25::words;
use std::collections::HashMap;

/// A classifier with a fixed number of classes, which learns from each text that you add.
///
/// # Examples
///
/// ```
/// use algorithms::language::bayes::NaiveBayes;
///
/// // Class 0 is about food and class 1 is about trains.
/// let mut classifier = NaiveBayes::new(2);
/// classifier.learn("hot soup and bread", 0);
/// classifier.learn("the train is late", 1);
/// let chances = classifier.probabilities("late soup, hot bread");
/// assert!(chances[0] > 0.7);
/// ```
#[derive(Debug, Clone)]
pub struct NaiveBayes {
    classes: usize,
    /// Place of each word in `counts`, times the number of classes.
    words: HashMap<String, usize>,
    /// For each word, how often it is in the texts of each class.
    counts: Vec<u32>,
    /// Number of words in the texts of each class.
    totals: Vec<u32>,
    /// Number of texts of each class.
    texts: Vec<u32>,
}

impl NaiveBayes {
    /// Starts without any knowledge.
    #[must_use]
    pub fn new(classes: usize) -> Self {
        Self {
            classes,
            words: HashMap::new(),
            counts: Vec::new(),
            totals: vec![0; classes],
            texts: vec![0; classes],
        }
    }

    /// Counts the words of an example.
    ///
    /// # Panics
    ///
    /// If there is no such class.
    pub fn learn(&mut self, text: &str, class: usize) {
        self.texts[class] += 1;
        for word in words(text) {
            let new = self.counts.len();
            let place = *self.words.entry(word.to_lowercase()).or_insert(new);
            if place == new {
                self.counts.resize(new + self.classes, 0);
            }
            self.counts[place + class] += 1;
            self.totals[class] += 1;
        }
    }

    /// Number of different words.
    #[must_use]
    pub fn vocabulary(&self) -> usize {
        self.words.len()
    }

    /// How often a word, in lower case, is in the texts of a class.
    #[must_use]
    pub fn count(&self, word: &str, class: usize) -> u32 {
        self.words.get(word).map_or(0, |w| self.counts[w + class])
    }

    /// Number of words in the texts of a class.
    #[must_use]
    pub fn total(&self, class: usize) -> u32 {
        self.totals[class]
    }

    /// How likely a word is in a text of a class: (count + 1) / (all words + vocabulary).
    ///
    /// Without the added 1, a word that a class has never seen would have probability 0, and this
    /// one word would decide everything.
    #[must_use]
    pub fn word_probability(&self, word: &str, class: usize) -> f64 {
        let all = f64::from(self.totals[class]) + self.vocabulary() as f64;
        f64::from(self.count(word, class) + 1) / all
    }

    /// Share of the examples that belong to a class. Without examples, all classes are the same.
    #[must_use]
    pub fn class_probability(&self, class: usize) -> f64 {
        match self.texts.iter().sum::<u32>() {
            0 => 1.0 / self.classes as f64,
            all => f64::from(self.texts[class]) / f64::from(all),
        }
    }

    /// Probability of each class for a text.
    ///
    /// Words that were in no example say nothing and are left out. The products of many small
    /// probabilities would become 0, so this adds up their logarithms.
    #[must_use]
    pub fn probabilities(&self, text: &str) -> Vec<f64> {
        let mut scores: Vec<f64> = (0..self.classes)
            .map(|class| self.class_probability(class).ln())
            .collect();
        for word in self.known(text) {
            for (class, score) in scores.iter_mut().enumerate() {
                *score += self.word_probability(&word, class).ln();
            }
        }
        let largest = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let powers = scores.iter().map(|score| (score - largest).exp());
        let sum: f64 = powers.clone().sum();
        powers.map(|power| power / sum).collect()
    }

    /// How far each word of a text pushes the decision toward class `a` (positive) or class `b`
    /// (negative): the logarithm of how many times more likely it is in `a` than in `b`.
    ///
    /// The sum of all pushes, plus the same logarithm for the classes themselves, decides.
    #[must_use]
    pub fn pushes(&self, text: &str, a: usize, b: usize) -> Vec<(String, f64)> {
        self.known(text)
            .map(|word| {
                let ratio = self.word_probability(&word, a) / self.word_probability(&word, b);
                (word, ratio.ln())
            })
            .collect()
    }

    /// The words of a text that were in at least one example, in lower case.
    fn known<'a>(&'a self, text: &'a str) -> impl Iterator<Item = String> + 'a {
        words(text)
            .map(str::to_lowercase)
            .filter(|word| self.words.contains_key(word))
    }
}
