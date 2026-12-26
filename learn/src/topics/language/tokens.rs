//! Byte pair encoding: the training step by step, and the finished tokenizer.

use algorithms::language::tokenizer::{Tokenizer, Training};
use wasm_bindgen::prelude::*;

/// Training of a tokenizer that you can watch.
#[wasm_bindgen]
pub struct TokenTraining {
    training: Training,
}

#[wasm_bindgen]
impl TokenTraining {
    /// Starts with the bytes of a text.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str) -> Self {
        Self {
            training: Training::new(text.as_bytes()),
        }
    }

    /// Joins the most frequent pair. Returns its left and right token, its count and the new token,
    /// or nothing if no pair is there twice.
    pub fn step(&mut self) -> Vec<u32> {
        let merge = self.training.step();
        merge.map_or(Vec::new(), |m| vec![m.pair.0, m.pair.1, m.count, m.token])
    }

    /// The most frequent pairs: left token, right token and count for each.
    #[wasm_bindgen(js_name = bestPairs)]
    pub fn best_pairs(&self, limit: usize) -> Vec<u32> {
        let pairs = self.training.best_pairs(limit);
        pairs.iter().flat_map(|&((a, b), n)| [a, b, n]).collect()
    }

    /// The text as tokens.
    pub fn tokens(&self) -> Vec<u32> {
        self.training.tokens().to_vec()
    }

    /// Number of different tokens, with the 256 bytes.
    #[wasm_bindgen(getter)]
    pub fn vocabulary(&self) -> usize {
        self.training.tokenizer().vocabulary()
    }

    /// The bytes of a token.
    pub fn piece(&self, token: u32) -> Result<Vec<u8>, String> {
        piece(self.training.tokenizer(), token)
    }
}

fn piece(tokenizer: &Tokenizer, token: u32) -> Result<Vec<u8>, String> {
    let piece = tokenizer.piece(token).map(<[u8]>::to_vec);
    piece.ok_or_else(|| format!("there is no token {token}"))
}

/// A tokenizer that is ready to use.
#[wasm_bindgen]
pub struct TextTokenizer {
    tokenizer: Tokenizer,
}

#[wasm_bindgen]
impl TextTokenizer {
    /// Learns from a text until there are `vocabulary` tokens.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, vocabulary: usize) -> Self {
        Self {
            tokenizer: Tokenizer::train(text.as_bytes(), vocabulary),
        }
    }

    /// Number of different tokens.
    #[wasm_bindgen(getter)]
    pub fn vocabulary(&self) -> usize {
        self.tokenizer.vocabulary()
    }

    /// Cuts a text into tokens.
    pub fn encode(&self, text: &str) -> Vec<u32> {
        self.tokenizer.encode(text.as_bytes())
    }

    /// Puts tokens together to a text again.
    pub fn decode(&self, tokens: &[u32]) -> Result<String, String> {
        let bytes = self.tokenizer.decode(tokens).map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|_| "these tokens end inside of a character".into())
    }

    /// The bytes of a token.
    pub fn piece(&self, token: u32) -> Result<Vec<u8>, String> {
        piece(&self.tokenizer, token)
    }
}
