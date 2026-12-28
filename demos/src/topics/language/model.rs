//! A small language model that learns to write a story, letter by letter.

use algorithms::language::language_model::{LanguageModel, Memory, Shape, Trainer, loss};
use algorithms::language::ngrams::PairModel;
use algorithms::language::sampling::{Sampler, draw};
use algorithms::language::tokenizer::Letters;
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// The text that the model learns from, written for this page.
const STORY: &str = include_str!("story.txt");
/// Letters that the model can look back at.
const CONTEXT: usize = 64;
/// Examples for each change of the weights.
const BATCH: u32 = 4;
/// After this many steps, the learning rate has reached its lowest value.
const SLOW_DOWN: f32 = 2000.0;

/// One weight to look at. It belongs to the queries of the first block.
const WATCHED: usize = 2000;

/// The model, its text and its training. The seeds are fixed, so it always learns the same way.
#[wasm_bindgen]
pub struct StoryModel {
    letters: Letters,
    /// The first 90% of the story.
    train: Vec<u32>,
    /// The rest, which the model never learns from.
    test: Vec<u32>,
    model: LanguageModel,
    trainer: Trainer,
    memory: Memory,
    /// Letters of `test` that the model has read since `startLook`, and its memory of them.
    looked: usize,
    look_memory: Memory,
    random: Pcg32,
    examples: u32,
    /// The last change of the weight number `WATCHED`.
    change: [f32; 5],
}

#[wasm_bindgen]
impl StoryModel {
    /// A model that knows nothing yet.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        // Git may have changed the line ends of the file.
        let story = STORY.replace('\r', "");
        let letters = Letters::new(&story);
        let mut train = letters.encode(&story).expect("the letters are from here");
        let test = train.split_off(train.len() * 9 / 10);
        let shape = Shape {
            vocabulary: letters.count(),
            context: CONTEXT,
            width: 48,
            heads: 4,
            blocks: 2,
        };
        let model = LanguageModel::new(shape, 1);
        Self {
            letters,
            train,
            test,
            trainer: Trainer::new(&model),
            model,
            memory: Memory::new(shape),
            looked: 0,
            look_memory: Memory::new(shape),
            random: Pcg32::new(2),
            examples: 0,
            change: [0.0; 5],
        }
    }

    /// Learns from one piece of the story, and changes the weights after every fourth one. Returns
    /// the loss of this piece.
    pub fn study(&mut self) -> f32 {
        let start = self.random.below((self.train.len() - CONTEXT) as u32) as usize;
        let piece = &self.train[start..=start + CONTEXT];
        let loss = self.trainer.read(&self.model, piece);
        self.examples += 1;
        if self.examples.is_multiple_of(BATCH) {
            // Careful first steps, then large ones, and small ones at the end.
            let step = self.trainer.optimizer().steps() as f32;
            let rate = 0.005 * (step / 50.0).clamp(0.02, 1.0) * (1.0 - step / SLOW_DOWN).max(0.1);
            let before = self.model.weights()[WATCHED];
            self.trainer.update(&mut self.model, rate);
            let (gradient, square) = self.trainer.optimizer().averages(WATCHED);
            let after = self.model.weights()[WATCHED];
            self.change = [before, gradient, square, rate, after];
        }
        loss
    }

    /// Number of times that the weights were changed.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> u32 {
        self.trainer.optimizer().steps().unsigned_abs()
    }

    /// The last change of one weight: its value before, its average gradient, the root of its average
    /// squared gradient, the learning rate, and its value after.
    #[wasm_bindgen(js_name = lastChange)]
    pub fn last_change(&self) -> Vec<f32> {
        self.change.to_vec()
    }

    /// Letters that the model has read, counting repeated ones.
    #[wasm_bindgen(getter, js_name = lettersRead)]
    pub fn letters_read(&self) -> u32 {
        self.examples * CONTEXT as u32
    }

    /// Vocabulary, context, width, heads, blocks, weights, and the letters to learn from.
    pub fn sizes(&self) -> Vec<u32> {
        let shape = self.model.shape();
        let sizes = [
            shape.vocabulary,
            shape.context,
            shape.width,
            shape.heads,
            shape.blocks,
            shape.weights(),
            self.train.len(),
        ];
        sizes.map(|size| size as u32).to_vec()
    }

    /// All different characters of the story, in the order of their numbers.
    pub fn letters(&self) -> String {
        let all: Vec<u32> = (0..self.letters.count() as u32).collect();
        self.letters.decode(&all)
    }

    /// The end of the story, which the model never learns from.
    #[wasm_bindgen(js_name = unseenText)]
    pub fn unseen_text(&self) -> String {
        self.letters.decode(&self.test)
    }

    /// Goes back to the first letter of the end of the story, for `look`.
    #[wasm_bindgen(js_name = startLook)]
    pub fn start_look(&mut self) {
        self.looked = 0;
        self.look_memory.clear();
    }

    /// Reads the next letters of the end of the story, at most `count`. Returns how likely the model
    /// thought the letter after each of them was, and nothing if the text is over. The page calls
    /// this once per frame with a few letters, so that the picture never stops. It must not train
    /// before the text is over, because the memory belongs to the current weights.
    pub fn look(&mut self, count: usize) -> Vec<f32> {
        let vocabulary = self.letters.count();
        let end = (self.looked + count.min(CONTEXT)).min(self.test.len() - 1);
        let (read, right) = (self.looked..end, self.looked + 1..end + 1);
        if read.is_empty() {
            return Vec::new();
        }
        self.looked = end;
        let scores = self.model.read(&self.test[read], &mut self.look_memory);
        let rows = scores.chunks_exact(vocabulary).zip(&self.test[right]);
        rows.map(|(row, &right)| (-loss(row, &[right])).exp())
            .collect()
    }

    /// Loss of a table that counts which letter follows which one, on the end of the story.
    #[wasm_bindgen(js_name = pairLoss)]
    pub fn pair_loss(&self) -> f64 {
        PairModel::new(&self.train, self.letters.count()).loss(&self.test)
    }

    fn numbers(&self, text: &str) -> Result<Vec<u32>, String> {
        let numbers = self.letters.encode(text);
        numbers.filter(|n| !n.is_empty()).ok_or_else(|| {
            "the text needs at least one letter, and only letters of the story".into()
        })
    }

    /// Continues a text by `count` letters.
    pub fn write(
        &mut self,
        start: &str,
        count: usize,
        temperature: f32,
        seed: u32,
    ) -> Result<String, String> {
        let mut last = self.scores_after(start)?;
        let sampler = Sampler {
            temperature,
            ..Sampler::default()
        };
        let mut random = Pcg32::new(seed.into());
        let mut written = Vec::with_capacity(count);
        for _ in 0..count {
            let letter = draw(&sampler.probabilities(&last), random.unit_f32()) as u32;
            written.push(letter);
            // Only the new letter goes through the model. The memory has the rest.
            last.copy_from_slice(self.model.read(&[letter], &mut self.memory));
        }
        Ok(self.letters.decode(&written))
    }

    /// Reads a text, of which the last 64 letters count, and returns the score of every letter that
    /// could come next.
    #[wasm_bindgen(js_name = scoresAfter)]
    pub fn scores_after(&mut self, text: &str) -> Result<Vec<f32>, String> {
        let tokens = self.numbers(text)?;
        let visible = &tokens[tokens.len().saturating_sub(CONTEXT)..];
        self.memory.clear();
        let scores = self.model.read(visible, &mut self.memory);
        Ok(scores[scores.len() - self.letters.count()..].to_vec())
    }

    /// How a head shared its attention in the last call of `scoresAfter`: one row for each letter,
    /// with 0 for all letters after it.
    #[wasm_bindgen(js_name = attentionOf)]
    pub fn attention_of(&self, block: usize, head: usize) -> Result<Vec<f32>, String> {
        let shape = self.model.shape();
        if block >= shape.blocks || head >= shape.heads {
            return Err(format!("there is no head {head} in block {block}"));
        }
        let count = self.memory.seen().min(CONTEXT);
        let mut table = vec![0.0; count * count];
        for (letter, row) in table.chunks_exact_mut(count).enumerate() {
            row[..=letter].copy_from_slice(self.memory.attention(block, head, letter));
        }
        Ok(table)
    }

    /// The weights with 8 bits each.
    pub fn store(&self) -> Vec<u8> {
        self.model.to_bytes()
    }

    /// Takes weights that were trained before.
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.model = LanguageModel::from_bytes(self.model.shape(), bytes)
            .ok_or("this file does not fit the model")?;
        self.trainer = Trainer::new(&self.model);
        Ok(())
    }
}

impl StoryModel {
    /// Loss on the whole end of the story.
    pub fn unseen_loss(&mut self) -> f32 {
        self.start_look();
        let mut sum = 0.0;
        loop {
            let guesses = self.look(CONTEXT);
            if guesses.is_empty() {
                return sum / self.looked as f32;
            }
            sum -= guesses.iter().map(|p| p.ln()).sum::<f32>();
        }
    }
}

impl Default for StoryModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Turns scores into probabilities. The words that top-k and top-p drop get 0.
#[wasm_bindgen(js_name = samplerProbabilities)]
pub fn sampler_probabilities(
    scores: &[f32],
    temperature: f32,
    top_k: usize,
    top_p: f32,
) -> Vec<f32> {
    let sampler = Sampler {
        temperature,
        top_k,
        top_p,
    };
    sampler.probabilities(scores)
}

/// Number of the letter at `random`, a number from 0 to 1, if all probabilities lie side by side.
#[wasm_bindgen(js_name = drawFrom)]
pub fn draw_from(probabilities: &[f32], random: f32) -> usize {
    draw(probabilities, random)
}
