//! A small GPT: reads tokens and gives a score to every token that could come next.
//!
//! Each token becomes a vector. Several blocks change the vectors: in each block, attention moves
//! information from earlier tokens to later ones, and then a small network works on every token
//! alone. The last vector becomes the scores. Training shows real text to the model and moves all
//! weights so that the token that really came next gets a better score. The gradients are written
//! out by hand here, so nothing is hidden in a library.
//!
//! The parts are the same as in large models: root mean square normalization (Zhang and Sennrich,
//! 2019), rotary positions (Su et al., 2021), attention with several heads (Vaswani et al., 2017)
//! and a network with one hidden layer, each with a shortcut around it. Reading `n` tokens takes
//! about `n` × weights multiplications, and n² × width more for attention.

use super::adam::{AdamW, limit_length};
use super::attention::{dot, rotary_speeds, softmax, turn};
use crate::more_statistic::Pcg32;
use std::ops::Range;

/// Number of weights that share one scale in [`LanguageModel::to_bytes`].
pub const GROUP: usize = 64;

/// The size of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// Number of different tokens.
    pub vocabulary: usize,
    /// Number of tokens that the model can look back at, including the last one.
    pub context: usize,
    /// Numbers in the vector of a token.
    pub width: usize,
    /// Number of heads that share the width in each attention.
    pub heads: usize,
    /// Number of blocks.
    pub blocks: usize,
}

impl Shape {
    /// Number of weights of a model with this shape.
    #[must_use]
    pub fn weights(&self) -> usize {
        self.output().end
    }

    /// Numbers that each head works with.
    fn head(&self) -> usize {
        self.width / self.heads
    }

    /// Units in the hidden layer of a block. Four times the width is the usual choice.
    fn hidden(&self) -> usize {
        4 * self.width
    }

    /// Where the matrices of a block are in the list of weights: query, key, value, answer, up and
    /// down.
    fn block(&self, index: usize) -> [Range<usize>; 6] {
        let square = self.width * self.width;
        let long = self.width * self.hidden();
        let sizes = [square, square, square, square, long, long];
        let mut start = self.vocabulary * self.width + index * (4 * square + 2 * long);
        sizes.map(|size| {
            start += size;
            start - size..start
        })
    }

    /// Where the matrix that makes the scores is.
    fn output(&self) -> Range<usize> {
        let start = self.block(self.blocks)[0].start;
        start..start + self.width * self.vocabulary
    }

    fn check(&self) {
        let sizes = [self.vocabulary, self.context, self.heads, self.blocks];
        assert!(!sizes.contains(&0), "a model has no size of 0");
        assert!(
            self.width > 0 && self.width.is_multiple_of(2 * self.heads),
            "each head needs an even number of values, because positions turn them in pairs"
        );
    }
}

/// The model: its shape and all of its weights in one list.
///
/// The list has the vectors of the tokens, then the six matrices of each block, and at last the
/// matrix that makes the scores. A matrix has one row for each number that goes in.
///
/// # Examples
///
/// ```
/// use algorithms::language::language_model::{LanguageModel, Memory, Shape, Trainer};
///
/// // Learns to count 0, 1, 2, 0, 1, 2 and so on.
/// let shape = Shape { vocabulary: 3, context: 8, width: 8, heads: 2, blocks: 1 };
/// let mut model = LanguageModel::new(shape, 1);
/// let mut trainer = Trainer::new(&model);
/// let text = [0, 1, 2, 0, 1, 2, 0, 1, 2];
/// for _ in 0..100 {
///     trainer.read(&model, &text);
///     trainer.update(&mut model, 0.01);
/// }
///
/// // Reads two tokens, and then only the new one. The memory keeps what the model has seen.
/// let mut memory = Memory::new(shape);
/// model.read(&[1, 2], &mut memory);
/// let scores = model.read(&[0], &mut memory);
/// assert!(scores[1] > scores[0] && scores[1] > scores[2]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageModel {
    shape: Shape,
    weights: Vec<f32>,
}

impl LanguageModel {
    /// Starts with small random weights.
    ///
    /// The standard deviation is 1/√width, so that a vector keeps its size on the way through a
    /// matrix. The last matrix on each side road gets less, because all side roads add up (this
    /// factor is from GPT-2).
    ///
    /// # Panics
    ///
    /// If a size is 0, or if `width` is not a multiple of 2 × `heads`.
    #[must_use]
    pub fn new(shape: Shape, seed: u64) -> Self {
        shape.check();
        let mut random = Pcg32::new(seed);
        let deviation = 1.0 / (shape.width as f64).sqrt();
        let mut weights: Vec<f32> = (0..shape.weights())
            .map(|_| (deviation * normal(&mut random)) as f32)
            .collect();
        let calm = 1.0 / (2.0 * shape.blocks as f32).sqrt();
        for block in 0..shape.blocks {
            let [.., answer, _, down] = shape.block(block);
            weights[answer].iter_mut().for_each(|w| *w *= calm);
            weights[down].iter_mut().for_each(|w| *w *= calm);
        }
        // Scores close to zero: at the start, every token is equally likely.
        weights[shape.output()].iter_mut().for_each(|w| *w *= 0.1);
        Self { shape, weights }
    }

    /// Takes weights that were trained before. Returns `None` if there are too many or too few.
    #[must_use]
    pub fn from_weights(shape: Shape, weights: Vec<f32>) -> Option<Self> {
        shape.check();
        (weights.len() == shape.weights()).then_some(Self { shape, weights })
    }

    /// The weights as bytes, to store them. Four times smaller than `f32`, and about as good.
    ///
    /// Each weight becomes a whole number from −127 to 127. Every [`GROUP`] weights share one scale,
    /// which is stored in front of them, because some parts of a model have larger weights.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.weights.len() * (GROUP + 4) / GROUP + 4);
        for group in self.weights.chunks(GROUP) {
            let largest = group.iter().fold(0.0, |m: f32, w| m.max(w.abs()));
            let scale = largest.max(f32::MIN_POSITIVE) / 127.0;
            bytes.extend(scale.to_le_bytes());
            bytes.extend(group.iter().map(|w| (w / scale).round() as i8 as u8));
        }
        bytes
    }

    /// Reads the weights from [`to_bytes`](Self::to_bytes). Returns `None` if the length is wrong.
    #[must_use]
    pub fn from_bytes(shape: Shape, bytes: &[u8]) -> Option<Self> {
        let mut weights = Vec::with_capacity(bytes.len());
        for group in bytes.chunks(GROUP + 4) {
            let (scale, numbers) = group.split_first_chunk()?;
            let scale = f32::from_le_bytes(*scale);
            weights.extend(numbers.iter().map(|&n| f32::from(n as i8) * scale));
        }
        Self::from_weights(shape, weights)
    }

    /// The size of the model.
    #[must_use]
    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// All weights.
    #[must_use]
    pub fn weights(&self) -> &[f32] {
        &self.weights
    }

    /// All weights, to change them.
    pub fn weights_mut(&mut self) -> &mut [f32] {
        &mut self.weights
    }

    /// Reads the next tokens of a text and returns the scores for the token after each of them, one
    /// row for each token that was read.
    ///
    /// `memory` holds the keys and values of the tokens before, so they are not computed again.
    /// When it is full, each new token pushes out the oldest one.
    ///
    /// # Panics
    ///
    /// If there are more tokens than the context holds, if a token is not in the vocabulary, or if
    /// the memory belongs to a model of another shape.
    pub fn read<'m>(&self, tokens: &[u32], memory: &'m mut Memory) -> &'m [f32] {
        let shape = self.shape;
        let (width, head) = (shape.width, shape.head());
        let count = tokens.len();
        assert_eq!(memory.shape, shape, "this memory belongs to another model");
        assert!(count <= shape.context, "more tokens than the context holds");
        let first = memory.seen;
        memory.seen += count;
        memory.count = count;

        for (&token, vector) in tokens.iter().zip(memory.stream.chunks_exact_mut(width)) {
            vector.copy_from_slice(&self.weights[token as usize * width..][..width]);
        }
        let speeds = rotary_speeds(head);
        for (i, turns) in memory.turns.chunks_exact_mut(head / 2).enumerate() {
            for (t, speed) in turns.iter_mut().zip(&speeds) {
                *t = ((first + i) as f32 * speed).sin_cos();
            }
        }

        for (index, block) in memory.blocks.iter_mut().enumerate() {
            let matrices = shape.block(index).map(|range| &self.weights[range]);
            let [query, key, value, answer, up, down] = matrices;

            // One token after the other: in a full memory, the key of a new token takes the place of
            // the oldest one, which the token before it still has to see.
            for i in 0..count {
                let (row, slot) = (row(i, width), row((first + i) % shape.context, width));
                block.scale[i] =
                    normalize(&memory.stream[row.clone()], &mut block.input[row.clone()]);
                let input = &block.input[row.clone()];
                multiply(input, query, &mut block.queries[row.clone()]);
                multiply(input, key, &mut block.keys[slot.clone()]);
                multiply(input, value, &mut block.values[slot.clone()]);
                let turns = memory.turns[i * head / 2..].iter().take(head / 2).cycle();
                let queries = block.queries[row.clone()].as_chunks_mut().0;
                let keys = block.keys[slot].as_chunks_mut().0;
                for ((q, k), &t) in queries.iter_mut().zip(keys).zip(turns) {
                    turn(q, t);
                    turn(k, t);
                }
                block.look_around(shape, first + i, i);
                add_product(&block.mixed[row.clone()], answer, &mut memory.stream[row]);
            }

            for i in 0..count {
                let vector = &mut memory.stream[row(i, width)];
                let input = &mut block.network_input[row(i, width)];
                let hidden = &mut block.hidden[row(i, shape.hidden())];
                block.network_scale[i] = normalize(vector, input);
                multiply(input, up, hidden);
                hidden.iter_mut().for_each(|h| *h = h.max(0.0));
                add_product(hidden, down, vector);
            }
        }

        let output = &self.weights[shape.output()];
        for i in 0..count {
            let vector = &mut memory.output_input[row(i, width)];
            memory.output_scale[i] = normalize(&memory.stream[row(i, width)], vector);
            multiply(vector, output, &mut memory.scores[row(i, shape.vocabulary)]);
        }
        &memory.scores[..count * shape.vocabulary]
    }
}

/// Average of −ln(probability of the token that really came next). `scores` has one row for each
/// token in `right`.
///
/// This is 0 for perfect guesses, and ln(vocabulary) if all tokens are equally likely.
#[must_use]
pub fn loss(scores: &[f32], right: &[u32]) -> f32 {
    let rows = scores.chunks_exact(scores.len() / right.len());
    let mut sum = 0.0;
    for (row, &token) in rows.zip(right) {
        let mut probabilities = row.to_vec();
        softmax(&mut probabilities);
        sum -= probabilities[token as usize].max(f32::MIN_POSITIVE).ln();
    }
    sum / right.len() as f32
}

/// Place of row `i` in a table with rows of `width` numbers.
#[inline]
fn row(i: usize, width: usize) -> Range<usize> {
    i * width..(i + 1) * width
}

/// What a model remembers while it reads: the keys and values of the last tokens, and every step of
/// the last call to [`LanguageModel::read`].
#[derive(Debug, Clone)]
pub struct Memory {
    shape: Shape,
    /// Number of tokens since the start.
    seen: usize,
    /// Number of tokens in the last call.
    count: usize,
    /// Sine and cosine for the position of each token.
    turns: Vec<(f32, f32)>,
    /// The vector of each token on its way through the blocks.
    stream: Vec<f32>,
    blocks: Vec<BlockMemory>,
    output_input: Vec<f32>,
    output_scale: Vec<f32>,
    scores: Vec<f32>,
}

/// The steps inside of one block. Every table has one row for each token.
#[derive(Debug, Clone)]
struct BlockMemory {
    input: Vec<f32>,
    scale: Vec<f32>,
    queries: Vec<f32>,
    /// Keys and values of the last tokens. The token at position `p` is in row `p` % context.
    keys: Vec<f32>,
    values: Vec<f32>,
    /// One table for each head: how much each token (row) looks at each earlier one (column).
    shares: Vec<f32>,
    mixed: Vec<f32>,
    network_input: Vec<f32>,
    network_scale: Vec<f32>,
    hidden: Vec<f32>,
}

impl Memory {
    /// An empty memory for a model of this shape.
    #[must_use]
    pub fn new(shape: Shape) -> Self {
        shape.check();
        let rows = |width: usize| vec![0.0; shape.context * width];
        let block = BlockMemory {
            input: rows(shape.width),
            scale: rows(1),
            queries: rows(shape.width),
            keys: rows(shape.width),
            values: rows(shape.width),
            shares: rows(shape.context * shape.heads),
            mixed: rows(shape.width),
            network_input: rows(shape.width),
            network_scale: rows(1),
            hidden: rows(shape.hidden()),
        };
        Self {
            shape,
            seen: 0,
            count: 0,
            turns: vec![(0.0, 1.0); shape.context * shape.head() / 2],
            stream: rows(shape.width),
            blocks: vec![block; shape.blocks],
            output_input: rows(shape.width),
            output_scale: rows(1),
            scores: rows(shape.vocabulary),
        }
    }

    /// Forgets the text, to start a new one.
    pub fn clear(&mut self) {
        self.seen = 0;
        self.count = 0;
    }

    /// Number of tokens that were read since the start.
    #[must_use]
    pub fn seen(&self) -> usize {
        self.seen
    }

    /// How a head shares its attention, for one token of the last call: one number for each token
    /// that it can see, from the oldest to the token itself.
    ///
    /// # Panics
    ///
    /// If there is no such block, head or token.
    #[must_use]
    pub fn attention(&self, block: usize, head: usize, token: usize) -> &[f32] {
        assert!(head < self.shape.heads && token < self.count);
        let context = self.shape.context;
        let visible = (self.seen - self.count + token + 1).min(context);
        &self.blocks[block].shares[(head * context + token) * context..][..visible]
    }
}

impl BlockMemory {
    /// Attention: the token at `position`, which is in row `i` of this call, takes what it needs
    /// from the values of itself and of the tokens before it.
    fn look_around(&mut self, shape: Shape, position: usize, i: usize) {
        let (context, width, size) = (shape.context, shape.width, shape.head());
        let oldest = (position + 1).saturating_sub(context);
        let divisor = 1.0 / (size as f32).sqrt();
        for head in 0..shape.heads {
            let part = head * size..(head + 1) * size;
            let query = &self.queries[row(i, width)][part.clone()];
            let shares =
                &mut self.shares[(head * context + i) * context..][..position + 1 - oldest];
            for (share, p) in shares.iter_mut().zip(oldest..) {
                let key = &self.keys[row(p % context, width)][part.clone()];
                *share = dot(query, key) * divisor;
            }
            softmax(shares);
            let mixed = &mut self.mixed[row(i, width)][part.clone()];
            mixed.fill(0.0);
            for (share, p) in shares.iter().zip(oldest..) {
                add_scaled(
                    *share,
                    &self.values[row(p % context, width)][part.clone()],
                    mixed,
                );
            }
        }
    }
}

/// Learns from text: collects the gradient of some examples and then moves the weights.
#[derive(Debug, Clone)]
pub struct Trainer {
    memory: Memory,
    optimizer: AdamW,
    /// Sum of the gradients since the last update, one number for each weight.
    gradient: Vec<f32>,
    examples: usize,
    // From here on: how the loss changes with each number that the model computed on its way.
    stream: Vec<f32>,
    queries: Vec<f32>,
    keys: Vec<f32>,
    values: Vec<f32>,
    mixed: Vec<f32>,
    hidden: Vec<f32>,
    input: Vec<f32>,
    pulls: Vec<f32>,
}

impl Trainer {
    /// Gets ready to train a model.
    #[must_use]
    pub fn new(model: &LanguageModel) -> Self {
        let shape = model.shape;
        let mut optimizer = AdamW::new(shape.weights());
        // The training is short, so the average of the squares must follow faster than usual.
        optimizer.keep_square = 0.99;
        let table = vec![0.0; shape.context * shape.width];
        Self {
            memory: Memory::new(shape),
            optimizer,
            gradient: vec![0.0; shape.weights()],
            examples: 0,
            stream: table.clone(),
            queries: table.clone(),
            keys: table.clone(),
            values: table.clone(),
            mixed: table,
            hidden: vec![0.0; shape.hidden()],
            input: vec![0.0; shape.width],
            pulls: vec![0.0; shape.context],
        }
    }

    /// The optimizer, which knows how often it has changed the weights.
    #[must_use]
    pub fn optimizer(&self) -> &AdamW {
        &self.optimizer
    }

    /// Sum of the gradients since the last update, in the order of the weights.
    #[must_use]
    pub fn gradient(&self) -> &[f32] {
        &self.gradient
    }

    /// Reads one example and adds its gradient to the others. Returns the [`loss`].
    ///
    /// The model sees all tokens but the last, and guesses the next one after each of them.
    ///
    /// # Panics
    ///
    /// If there are fewer than 2 tokens or more than the context + 1, if a token is not in the
    /// vocabulary, or if the model has another shape.
    pub fn read(&mut self, model: &LanguageModel, tokens: &[u32]) -> f32 {
        let shape = model.shape;
        let (width, vocabulary) = (shape.width, shape.vocabulary);
        let Some((_, text)) = tokens.split_last().filter(|(_, text)| !text.is_empty()) else {
            panic!("an example needs at least two tokens");
        };
        self.memory.clear();
        model.read(text, &mut self.memory);
        self.examples += 1;
        let gradient = &mut self.gradient;

        let loss = loss(&self.memory.scores[..text.len() * vocabulary], &tokens[1..]);
        // The loss changes with a score by the probability of the token, and by 1 less for the
        // right token.
        let output = shape.output();
        for (i, &right) in tokens[1..].iter().enumerate() {
            let slopes = &mut self.memory.scores[row(i, vocabulary)];
            softmax(slopes);
            slopes[right as usize] -= 1.0;
            slopes.iter_mut().for_each(|s| *s /= text.len() as f32);

            let vector = &self.memory.output_input[row(i, width)];
            self.input.fill(0.0);
            let matrix = &model.weights[output.clone()];
            multiply_back(
                vector,
                matrix,
                slopes,
                &mut self.input,
                &mut gradient[output.clone()],
            );
            let stream = &mut self.stream[row(i, width)];
            stream.fill(0.0);
            normalize_back(vector, self.memory.output_scale[i], &self.input, stream);
        }

        for index in (0..shape.blocks).rev() {
            self.back_through_network(model, index, text.len());
            self.back_through_attention(model, index, text.len());
        }

        for (i, &token) in text.iter().enumerate() {
            let vector = &mut self.gradient[row(token as usize, width)];
            add_scaled(1.0, &self.stream[row(i, width)], vector);
        }
        loss
    }

    /// The second half of a block, from its end to its start.
    fn back_through_network(&mut self, model: &LanguageModel, index: usize, count: usize) {
        let shape = model.shape;
        let width = shape.width;
        let block = &self.memory.blocks[index];
        let [.., up, down] = shape.block(index);
        for i in 0..count {
            let stream = &mut self.stream[row(i, width)];
            let hidden = &block.hidden[row(i, shape.hidden())];
            let down_rows = model.weights[down.clone()].chunks_exact(width);
            let down_slopes = self.gradient[down.clone()].chunks_exact_mut(width);
            let units = hidden.iter().zip(&mut self.hidden);
            for (((h, slope), matrix), matrix_slope) in units.zip(down_rows).zip(down_slopes) {
                // A unit that is off passes nothing on, and learns nothing.
                *slope = 0.0;
                if *h > 0.0 {
                    *slope = dot(stream, matrix);
                    add_scaled(*h, stream, matrix_slope);
                }
            }
            let input = &block.network_input[row(i, width)];
            let (matrix, slopes) = (&model.weights[up.clone()], &mut self.gradient[up.clone()]);
            self.input.fill(0.0);
            multiply_back(input, matrix, &self.hidden, &mut self.input, slopes);
            normalize_back(input, block.network_scale[i], &self.input, stream);
        }
    }

    /// The first half of a block, from its end to its start.
    fn back_through_attention(&mut self, model: &LanguageModel, index: usize, count: usize) {
        let shape = model.shape;
        let (width, size) = (shape.width, shape.head());
        let block = &self.memory.blocks[index];
        let [query, key, value, answer, ..] = shape.block(index);
        for table in [
            &mut self.queries,
            &mut self.keys,
            &mut self.values,
            &mut self.mixed,
        ] {
            table[..count * width].fill(0.0);
        }
        for i in 0..count {
            let row = row(i, width);
            let (matrix, slopes) = (
                &model.weights[answer.clone()],
                &mut self.gradient[answer.clone()],
            );
            let mixed = &mut self.mixed[row.clone()];
            multiply_back(
                &block.mixed[row.clone()],
                matrix,
                &self.stream[row],
                mixed,
                slopes,
            );
        }

        let divisor = 1.0 / (size as f32).sqrt();
        for head in 0..shape.heads {
            // The part of this head in the row of token `i`.
            let part = |i: usize| i * width + head * size..i * width + (head + 1) * size;
            for i in 0..count {
                let shares = &block.shares[(head * shape.context + i) * shape.context..][..=i];
                let mixed = &self.mixed[part(i)];
                // A value pulls at the loss. If it pulls more than the average, its share changes
                // the loss, and so do the query and the key behind it.
                let mut average = 0.0;
                for (j, (pull, share)) in self.pulls.iter_mut().zip(shares).enumerate() {
                    *pull = dot(mixed, &block.values[part(j)]);
                    average += share * *pull;
                }
                for (j, (pull, share)) in self.pulls.iter().zip(shares).enumerate() {
                    let score = share * (pull - average) * divisor;
                    add_scaled(score, &block.keys[part(j)], &mut self.queries[part(i)]);
                    add_scaled(score, &block.queries[part(i)], &mut self.keys[part(j)]);
                    add_scaled(*share, mixed, &mut self.values[part(j)]);
                }
            }
        }

        for i in 0..count {
            let row = row(i, width);
            // Queries and keys were turned by their position, so turn the slopes back.
            let turns = self.memory.turns[i * size / 2..]
                .iter()
                .take(size / 2)
                .cycle();
            let queries = self.queries[row.clone()].as_chunks_mut().0;
            let keys = self.keys[row.clone()].as_chunks_mut().0;
            for ((q, k), &(sin, cos)) in queries.iter_mut().zip(keys).zip(turns) {
                turn(q, (-sin, cos));
                turn(k, (-sin, cos));
            }
            let input = &block.input[row.clone()];
            self.input.fill(0.0);
            let tables = [
                (&query, &self.queries),
                (&key, &self.keys),
                (&value, &self.values),
            ];
            for (range, slopes) in tables {
                let matrix = &model.weights[range.clone()];
                let matrix_slopes = &mut self.gradient[range.clone()];
                multiply_back(
                    input,
                    matrix,
                    &slopes[row.clone()],
                    &mut self.input,
                    matrix_slopes,
                );
            }
            normalize_back(input, block.scale[i], &self.input, &mut self.stream[row]);
        }
    }

    /// Moves the weights with the average gradient of all examples since the last update.
    pub fn update(&mut self, model: &mut LanguageModel, rate: f32) {
        if self.examples == 0 {
            return;
        }
        let part = 1.0 / self.examples as f32;
        self.gradient.iter_mut().for_each(|g| *g *= part);
        limit_length(&mut self.gradient, 1.0);
        self.optimizer
            .update(&mut model.weights, &self.gradient, rate);
        self.gradient.fill(0.0);
        self.examples = 0;
    }
}

/// `to` += `factor` × `from`
#[inline]
fn add_scaled(factor: f32, from: &[f32], to: &mut [f32]) {
    for (t, f) in to.iter_mut().zip(from) {
        *t += factor * f;
    }
}

/// `out` = `vector` × `matrix`. The matrix has one row for each number of the vector.
fn multiply(vector: &[f32], matrix: &[f32], out: &mut [f32]) {
    out.fill(0.0);
    add_product(vector, matrix, out);
}

/// `out` += `vector` × `matrix`
fn add_product(vector: &[f32], matrix: &[f32], out: &mut [f32]) {
    for (v, matrix_row) in vector.iter().zip(matrix.chunks_exact(out.len())) {
        if *v != 0.0 {
            add_scaled(*v, matrix_row, out);
        }
    }
}

/// The way back through `vector` × `matrix`: from the slopes of the product to those of the vector
/// and of the matrix. Both are added to what is there.
fn multiply_back(
    vector: &[f32],
    matrix: &[f32],
    product_slopes: &[f32],
    vector_slopes: &mut [f32],
    matrix_slopes: &mut [f32],
) {
    let width = product_slopes.len();
    let rows = matrix
        .chunks_exact(width)
        .zip(matrix_slopes.chunks_exact_mut(width));
    for ((v, slope), (matrix_row, row_slopes)) in vector.iter().zip(vector_slopes).zip(rows) {
        *slope += dot(product_slopes, matrix_row);
        add_scaled(*v, product_slopes, row_slopes);
    }
}

/// Divides a vector by the root of its mean square, and returns this number.
///
/// Then the next matrix always gets numbers of about the same size. The original method also
/// multiplies by a learned factor, which the next matrix can do as well.
fn normalize(vector: &[f32], out: &mut [f32]) -> f32 {
    // The small number avoids a division by zero.
    let scale = (dot(vector, vector) / vector.len() as f32 + 1e-6).sqrt();
    for (o, v) in out.iter_mut().zip(vector) {
        *o = v / scale;
    }
    scale
}

/// The way back through [`normalize`]. A longer vector gives the same result, so the part of the
/// slopes along the vector drops out.
fn normalize_back(result: &[f32], scale: f32, result_slopes: &[f32], slopes: &mut [f32]) {
    let along = dot(result, result_slopes) / result.len() as f32;
    for ((s, r), result_slope) in slopes.iter_mut().zip(result).zip(result_slopes) {
        *s += (result_slope - along * r) / scale;
    }
}

/// A random number from the normal distribution (Box and Muller, 1958).
fn normal(random: &mut Pcg32) -> f64 {
    let radius = (-2.0 * (1.0 - random.unit()).ln()).sqrt();
    radius * (std::f64::consts::TAU * random.unit()).cos()
}
