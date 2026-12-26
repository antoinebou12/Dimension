//! Text: search, tokens, word vectors and language models.
//!
//! Search and simple tools: [`bm25`], [`edit_distance`], [`ngrams`] and [`bayes`]. Meaning as
//! arrows: [`word_vectors`]. The way to a language model: [`tokenizer`] makes numbers from text,
//! [`attention`] is its core, [`language_model`] puts everything together, [`adam`] trains it, and
//! [`sampling`] picks the next word.

pub mod adam;
pub mod attention;
pub mod bayes;
pub mod bm25;
pub mod edit_distance;
pub mod language_model;
pub mod ngrams;
pub mod sampling;
pub mod tokenizer;
pub mod word_vectors;
