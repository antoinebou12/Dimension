//! Full-text search with BM25.

use algorithms::language::bm25::{Scoring, SearchIndex, best, words};
use wasm_bindgen::prelude::*;

fn scoring(name: &str, k1: f64, b: f64) -> Result<Scoring, String> {
    match name {
        "tf-idf" => Ok(Scoring::TfIdf),
        "bm25" if k1 >= 0.0 && (0.0..=1.0).contains(&b) => Ok(Scoring::Bm25 { k1, b }),
        "bm25" => Err(format!("k1 = {k1} or b = {b} is out of range")),
        _ => Err(format!("unknown scoring {name}")),
    }
}

/// An index of some texts. `scoring` is always `bm25` or `tf-idf`, and the latter ignores k1 and b.
#[wasm_bindgen]
#[derive(Default)]
pub struct TextIndex {
    index: SearchIndex,
}

#[wasm_bindgen]
impl TextIndex {
    /// An index without texts.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a text and returns its number.
    pub fn add(&mut self, text: &str) -> u32 {
        self.index.add(text)
    }

    /// Number of words in each text.
    pub fn lengths(&self) -> Vec<u32> {
        self.index.lengths().to_vec()
    }

    /// Number of words in an average text.
    #[wasm_bindgen(getter, js_name = averageLength)]
    pub fn average_length(&self) -> f64 {
        self.index.average_length()
    }

    /// The texts with a word: number of the text and count of the word, one pair for each.
    pub fn list(&self, word: &str) -> Vec<u32> {
        let list = self.index.list(&word.to_lowercase());
        list.iter().flat_map(|p| [p.text, p.count]).collect()
    }

    /// The best texts: number and score, one pair for each.
    pub fn search(
        &self,
        query: &str,
        limit: usize,
        scoring_name: &str,
        k1: f64,
        b: f64,
    ) -> Result<Vec<f64>, String> {
        let hits = self
            .index
            .search(query, limit, scoring(scoring_name, k1, b)?);
        let pairs = hits.iter().flat_map(|hit| [f64::from(hit.text), hit.score]);
        Ok(pairs.collect())
    }

    /// The parts of a score. Four numbers for each word of the search: its count in the text, the
    /// number of texts with it, its rarity and its weight.
    pub fn explain(
        &self,
        query: &str,
        text: u32,
        scoring_name: &str,
        k1: f64,
        b: f64,
    ) -> Result<Vec<f64>, String> {
        if text as usize >= self.index.texts() {
            return Err(format!("there is no text {text}"));
        }
        let parts = self
            .index
            .explain(query, text, scoring(scoring_name, k1, b)?);
        let numbers = parts.iter().flat_map(|part| {
            [
                f64::from(part.count),
                part.with_word as f64,
                part.rarity,
                part.weight,
            ]
        });
        Ok(numbers.collect())
    }
}

/// Numbers of the largest scores above zero, the best one first.
#[wasm_bindgen(js_name = bestScores)]
pub fn best_scores(scores: &[f64], limit: usize) -> Vec<u32> {
    best(scores, limit).iter().map(|hit| hit.text).collect()
}

/// The words of a text in lower case.
#[wasm_bindgen(js_name = wordsOf)]
pub fn words_of(text: &str) -> Vec<String> {
    words(text).map(str::to_lowercase).collect()
}

/// Cuts a text at its words. The second, fourth, sixth … piece is a word, and the others are what
/// lies between.
#[wasm_bindgen(js_name = wordsAndGaps)]
pub fn words_and_gaps(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut done = 0;
    for word in words(text) {
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        pieces.push(text[done..start].to_owned());
        pieces.push(word.to_owned());
        done = start + word.len();
    }
    pieces.push(text[done..].to_owned());
    pieces
}

/// What `count` copies of a word are worth in a text of `length` words.
#[wasm_bindgen(js_name = wordWeight)]
pub fn word_weight(
    scoring_name: &str,
    count: u32,
    length: u32,
    average: f64,
    k1: f64,
    b: f64,
) -> Result<f64, String> {
    Ok(scoring(scoring_name, k1, b)?.weight(count, length, average))
}

/// How much a word counts if it is in `with_word` of all `texts`.
#[wasm_bindgen(js_name = wordRarity)]
pub fn word_rarity(scoring_name: &str, texts: usize, with_word: usize) -> Result<f64, String> {
    Ok(scoring(scoring_name, 0.0, 0.0)?.rarity(texts, with_word))
}
