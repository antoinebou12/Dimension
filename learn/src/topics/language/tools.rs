//! Edit distance, n-grams and naive Bayes.

use algorithms::language::bayes::NaiveBayes;
use algorithms::language::bm25::words;
use algorithms::language::edit_distance::{Edit, edits, suggestions, table};
use algorithms::language::ngrams::count_ngrams;
use wasm_bindgen::prelude::*;

fn letters(word: &str) -> Vec<char> {
    word.chars().collect()
}

/// The table of distances between the starts of two words, row by row. The rows belong to `a`.
#[wasm_bindgen(js_name = editTable)]
pub fn edit_table(a: &str, b: &str) -> Vec<usize> {
    table(&letters(a), &letters(b))
}

/// The edits from `a` to `b`: 0 keeps a letter, 1 replaces, 2 inserts and 3 deletes one.
#[wasm_bindgen(js_name = editPath)]
pub fn edit_path(a: &str, b: &str) -> Vec<u8> {
    let number = |edit: &Edit| match edit {
        Edit::Keep => 0,
        Edit::Replace => 1,
        Edit::Insert => 2,
        Edit::Delete => 3,
    };
    edits(&letters(a), &letters(b)).iter().map(number).collect()
}

/// The words of a list that are at most `most` edits away, the closest first.
#[wasm_bindgen(js_name = spellingSuggestions)]
pub fn spelling_suggestions(
    word: &str,
    list: Vec<String>,
    most: usize,
    limit: usize,
) -> Vec<String> {
    let list: Vec<&str> = list.iter().map(String::as_str).collect();
    let found = suggestions(word, &list, most, limit);
    found.into_iter().map(|(word, _)| word.to_owned()).collect()
}

/// Rows of words or letters with their counts.
#[wasm_bindgen]
pub struct NgramCounts {
    rows: Vec<String>,
    counts: Vec<u32>,
}

#[wasm_bindgen]
impl NgramCounts {
    /// The rows as text, the most frequent first.
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> Vec<String> {
        self.rows.clone()
    }

    /// How often each row is in the text.
    #[wasm_bindgen(getter)]
    pub fn counts(&self) -> Vec<u32> {
        self.counts.clone()
    }
}

/// Counts all rows of `n` words, or of `n` letters.
#[wasm_bindgen(js_name = countNgrams)]
pub fn ngram_counts(text: &str, n: usize, of_words: bool) -> NgramCounts {
    let text = text.to_lowercase();
    let (items, between): (Vec<String>, _) = if of_words {
        (words(&text).map(str::to_owned).collect(), " ")
    } else {
        (text.chars().map(String::from).collect(), "")
    };
    let found = count_ngrams(&items, n);
    NgramCounts {
        rows: found.iter().map(|(row, _)| row.join(between)).collect(),
        counts: found.iter().map(|(_, count)| *count).collect(),
    }
}

/// Sorts messages into two classes.
#[wasm_bindgen]
pub struct MessageSorter {
    classifier: NaiveBayes,
}

#[wasm_bindgen]
impl MessageSorter {
    /// Knows nothing yet.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            classifier: NaiveBayes::new(2),
        }
    }

    /// Learns from an example of class 0 or 1.
    pub fn learn(&mut self, text: &str, class: usize) -> Result<(), String> {
        if class > 1 {
            return Err(format!("there is no class {class}"));
        }
        self.classifier.learn(text, class);
        Ok(())
    }

    /// Probability that a text belongs to class 0.
    pub fn probability(&self, text: &str) -> f64 {
        self.classifier.probabilities(text)[0]
    }

    /// The words of a text that the examples know.
    #[wasm_bindgen(js_name = knownWords)]
    pub fn known_words(&self, text: &str) -> Vec<String> {
        let pushes = self.classifier.pushes(text, 0, 1);
        pushes.into_iter().map(|(word, _)| word).collect()
    }

    /// How far each known word pushes toward class 0 (positive) or class 1 (negative).
    pub fn pushes(&self, text: &str) -> Vec<f64> {
        let pushes = self.classifier.pushes(text, 0, 1);
        pushes.into_iter().map(|(_, push)| push).collect()
    }

    /// The numbers behind the push of a word: its count in class 0 and 1, all words of class 0 and
    /// 1, and the number of different words.
    #[wasm_bindgen(js_name = countsOf)]
    pub fn counts_of(&self, word: &str) -> Vec<u32> {
        let c = &self.classifier;
        let vocabulary = c.vocabulary() as u32;
        let counts = [c.count(word, 0), c.count(word, 1), c.total(0), c.total(1)];
        [&counts[..], &[vocabulary]].concat()
    }
}

impl Default for MessageSorter {
    fn default() -> Self {
        Self::new()
    }
}
