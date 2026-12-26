//! Attention with all steps, softmax and rotary positions.

use algorithms::language::attention::{Attention, attention, dot, multiply, rotary_speeds, rotate};
use algorithms::language::sampling::Sampler;
use wasm_bindgen::prelude::*;

/// All steps of one attention head.
#[wasm_bindgen]
pub struct AttentionSteps {
    queries: Vec<f32>,
    keys: Vec<f32>,
    values: Vec<f32>,
    steps: Attention,
}

/// Runs one head. `words` has one row of `width` numbers for each word. `matrices` holds the
/// matrices for queries, keys and values, one after the other, with `width` rows of `size` numbers
/// each. The word in row `i` has position `i`, which turns queries and keys if `positions` is set.
#[wasm_bindgen(js_name = attentionSteps)]
pub fn attention_steps(
    words: &[f32],
    matrices: &[f32],
    width: usize,
    size: usize,
    causal: bool,
    positions: bool,
) -> Result<AttentionSteps, String> {
    let fits = width > 0 && size > 0 && !words.is_empty() && words.len().is_multiple_of(width);
    if !fits || matrices.len() != 3 * width * size || (positions && !size.is_multiple_of(2)) {
        return Err("the sizes of the tables do not fit together".into());
    }
    let [mut queries, mut keys, values] =
        [0, 1, 2].map(|i| multiply(words, &matrices[i * width * size..][..width * size], width));
    if positions {
        let speeds = rotary_speeds(size);
        for table in [&mut queries, &mut keys] {
            for (position, row) in table.chunks_exact_mut(size).enumerate() {
                rotate(row, position as f32, &speeds);
            }
        }
    }
    let steps = attention(&queries, &keys, &values, size, causal);
    Ok(AttentionSteps {
        queries,
        keys,
        values,
        steps,
    })
}

#[wasm_bindgen]
impl AttentionSteps {
    /// What each word looks for.
    #[wasm_bindgen(getter)]
    pub fn queries(&self) -> Vec<f32> {
        self.queries.clone()
    }

    /// What each word offers.
    #[wasm_bindgen(getter)]
    pub fn keys(&self) -> Vec<f32> {
        self.keys.clone()
    }

    /// What each word passes on.
    #[wasm_bindgen(getter)]
    pub fn values(&self) -> Vec<f32> {
        self.values.clone()
    }

    /// Dot product of each query with each key.
    #[wasm_bindgen(getter)]
    pub fn scores(&self) -> Vec<f32> {
        self.steps.scores.clone()
    }

    /// The scores divided by √size, with −∞ for later words.
    #[wasm_bindgen(getter)]
    pub fn scaled(&self) -> Vec<f32> {
        self.steps.scaled.clone()
    }

    /// How each word shares its attention.
    #[wasm_bindgen(getter)]
    pub fn weights(&self) -> Vec<f32> {
        self.steps.weights.clone()
    }

    /// The answer for each word.
    #[wasm_bindgen(getter)]
    pub fn output(&self) -> Vec<f32> {
        self.steps.output.clone()
    }
}

/// Shares that add up to 1. The scores are divided by the temperature first.
#[wasm_bindgen(js_name = softmaxShares)]
pub fn softmax_shares(scores: &[f32], temperature: f32) -> Vec<f32> {
    let sampler = Sampler {
        temperature,
        ..Sampler::default()
    };
    sampler.probabilities(scores)
}

/// How far each pair of numbers turns from one position to the next, in radians.
#[wasm_bindgen(js_name = rotarySpeeds)]
pub fn speeds(size: usize) -> Vec<f32> {
    rotary_speeds(size)
}

/// Turns each pair of a vector by position × speed.
#[wasm_bindgen(js_name = rotaryTurn)]
pub fn rotary_turn(vector: &[f32], position: f32) -> Vec<f32> {
    let mut turned = vector.to_vec();
    rotate(&mut turned, position, &rotary_speeds(vector.len()));
    turned
}

/// Dot product of two vectors.
#[wasm_bindgen(js_name = dotProduct)]
pub fn dot_product(a: &[f32], b: &[f32]) -> f32 {
    dot(a, b)
}
