//! Attention: every word looks at the words before it and takes what it needs from them.
//!
//! Each word has three vectors. Its query says what it looks for, its key says what it offers, and
//! its value is what it passes on. The dot product of a query and a key says how well they fit,
//! softmax turns the fits into shares that add up to 1, and the output is a mix of the values with
//! these shares. For `n` words this takes n² dot products.
//!
//! Vaswani et al., *Attention Is All You Need*, 2017. The turning positions come from Su et al.,
//! *RoFormer: Enhanced Transformer with Rotary Position Embedding*, 2021.

/// Turns any scores into shares that are positive and add up to 1.
///
/// The share of a score is e^score, divided by the sum of all of them. A score that is larger by 1
/// gets 2.718 times the share. A score of −∞ gets nothing.
///
/// # Examples
///
/// ```
/// use algorithms::language::attention::softmax;
///
/// let mut shares = [2.0, 1.0, f32::NEG_INFINITY];
/// softmax(&mut shares);
/// assert!((shares[0] / shares[1] - 2.718).abs() < 0.001);
/// assert_eq!(shares[2], 0.0);
/// ```
pub fn softmax(scores: &mut [f32]) {
    // Without the largest score, every power is at most 1, so nothing can overflow.
    let largest = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0;
    for score in &mut *scores {
        *score = (*score - largest).exp();
        sum += *score;
    }
    for score in scores {
        *score /= sum;
    }
}

/// Dot product: multiplies the numbers in pairs and adds everything up.
#[inline]
#[must_use]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    // Eight sums side by side, because then the compiler can use vector instructions.
    let mut sums = [0.0; 8];
    let ((a_blocks, a_rest), (b_blocks, b_rest)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    for (x, y) in a_blocks.iter().zip(b_blocks) {
        for i in 0..8 {
            sums[i] += x[i] * y[i];
        }
    }
    let rest: f32 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    sums.iter().sum::<f32>() + rest
}

/// Multiplies each row of a table with a matrix, which has one row for each number of an input row.
///
/// This is how the vector of a word becomes its query, its key and its value: with three matrices,
/// which the training finds.
///
/// # Examples
///
/// ```
/// use algorithms::language::attention::multiply;
///
/// // Two rows with two numbers each, times a matrix that makes three numbers out of two.
/// let result = multiply(&[1.0, 0.0, 2.0, 1.0], &[1.0, 2.0, 3.0, 10.0, 20.0, 30.0], 2);
/// assert_eq!(result, [1.0, 2.0, 3.0, 12.0, 24.0, 36.0]);
/// ```
#[must_use]
pub fn multiply(rows: &[f32], matrix: &[f32], inputs: usize) -> Vec<f32> {
    let width = matrix.len() / inputs;
    let mut results = vec![0.0; rows.len() / inputs * width];
    for (row, result) in rows
        .chunks_exact(inputs)
        .zip(results.chunks_exact_mut(width))
    {
        for (x, matrix_row) in row.iter().zip(matrix.chunks_exact(width)) {
            for (r, m) in result.iter_mut().zip(matrix_row) {
                *r += x * m;
            }
        }
    }
    results
}

/// Every step of attention, to look at. Tables are stored row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Attention {
    /// Dot product of each query (row) with each key (column).
    pub scores: Vec<f32>,
    /// The scores divided by √size, and −∞ where the mask forbids to look.
    pub scaled: Vec<f32>,
    /// Shares: softmax of each row of `scaled`.
    pub weights: Vec<f32>,
    /// Mix of the values for each query.
    pub output: Vec<f32>,
}

/// Attention of one head: softmax(Q·Kᵀ / √size) · V.
///
/// `queries` and `keys` have rows of `size` numbers, and `values` has one row of any length for
/// each key. With `causal`, a word sees only itself and the words before it. A language model needs
/// that, because otherwise it could see the word that it has to guess.
///
/// # Panics
///
/// If the lengths do not fit together.
///
/// # Examples
///
/// ```
/// use algorithms::language::attention::attention;
///
/// // The second query fits the first key, so it takes most of its answer from the first value.
/// let queries = [0.0, 1.0, 3.0, 0.0];
/// let keys = [3.0, 0.0, 0.0, 3.0];
/// let result = attention(&queries, &keys, &[10.0, 20.0], 2, true);
/// assert_eq!(result.weights[..2], [1.0, 0.0]);
/// assert!(result.output[1] < 10.1);
/// ```
#[must_use]
pub fn attention(
    queries: &[f32],
    keys: &[f32],
    values: &[f32],
    size: usize,
    causal: bool,
) -> Attention {
    let (rows, columns) = (queries.len() / size, keys.len() / size);
    assert_eq!(queries.len(), rows * size, "the last query is too short");
    assert_eq!(keys.len(), columns * size, "the last key is too short");
    assert!(columns > 0, "a query needs at least one key");
    let width = values.len() / columns;
    let complete = width > 0 && values.len() == columns * width;
    assert!(complete, "every key needs a value of the same length");

    let mut scores = Vec::with_capacity(rows * columns);
    for query in queries.chunks_exact(size) {
        scores.extend(keys.chunks_exact(size).map(|key| dot(query, key)));
    }

    let divisor = (size as f32).sqrt();
    let mut scaled: Vec<f32> = scores.iter().map(|score| score / divisor).collect();
    if causal {
        for (i, row) in scaled.chunks_exact_mut(columns).enumerate() {
            row[(i + 1).min(columns)..].fill(f32::NEG_INFINITY);
        }
    }

    let mut weights = scaled.clone();
    weights.chunks_exact_mut(columns).for_each(softmax);

    let mut output = vec![0.0; rows * width];
    let answers = output.chunks_exact_mut(width);
    for (row, answer) in weights.chunks_exact(columns).zip(answers) {
        for (share, value) in row.iter().zip(values.chunks_exact(width)) {
            for (a, v) in answer.iter_mut().zip(value) {
                *a += share * v;
            }
        }
    }
    Attention {
        scores,
        scaled,
        weights,
        output,
    }
}

/// Attention with several heads: cuts each vector into `heads` equal parts, lets every head look
/// around with its own part, and puts the answers side by side again.
///
/// Each head can look for something else, and all of them together cost as much as one large head.
///
/// # Panics
///
/// If `width` is not a multiple of `heads`, or if the lengths do not fit together.
#[must_use]
pub fn multi_head(
    queries: &[f32],
    keys: &[f32],
    values: &[f32],
    width: usize,
    heads: usize,
    causal: bool,
) -> Vec<f32> {
    assert_eq!(width % heads, 0, "the heads must share the width equally");
    let size = width / heads;
    let part = |rows: &[f32], head: usize| -> Vec<f32> {
        let rows = rows.chunks_exact(width);
        rows.flat_map(|row| &row[head * size..][..size])
            .copied()
            .collect()
    };
    let mut output = vec![0.0; queries.len()];
    for head in 0..heads {
        let [q, k, v] = [queries, keys, values].map(|rows| part(rows, head));
        let answer = attention(&q, &k, &v, size, causal).output;
        for (out, part) in output
            .chunks_exact_mut(width)
            .zip(answer.chunks_exact(size))
        {
            out[head * size..][..size].copy_from_slice(part);
        }
    }
    output
}

/// How far each pair of numbers turns from one position to the next, in radians: 10000^(−2i / size)
/// for the pairs i = 0, 1, 2 and so on.
///
/// The first pair turns fast and tells close positions apart. The last pair turns slowly and tells
/// far positions apart, like the hands of a clock.
#[must_use]
pub fn rotary_speeds(size: usize) -> Vec<f32> {
    (0..size / 2)
        .map(|i| 10_000_f32.powf(-2.0 * i as f32 / size as f32))
        .collect()
}

/// Writes the position of a word into its query or key: turns each pair of numbers by
/// `position` × speed (rotary position embedding, RoPE).
///
/// The dot product of two vectors does not change if both turn by the same angle. So the score of a
/// query and a key depends only on the distance between their positions. A negative position turns
/// back.
///
/// # Examples
///
/// ```
/// use algorithms::language::attention::{dot, rotary_speeds, rotate};
///
/// let speeds = rotary_speeds(4);
/// let score = |query_position: f32, key_position: f32| {
///     let (mut query, mut key) = ([1.0, 2.0, 3.0, 4.0], [4.0, 1.0, 2.0, 3.0]);
///     rotate(&mut query, query_position, &speeds);
///     rotate(&mut key, key_position, &speeds);
///     dot(&query, &key)
/// };
/// assert!((score(5.0, 3.0) - score(105.0, 103.0)).abs() < 1e-3);
/// ```
pub fn rotate(vector: &mut [f32], position: f32, speeds: &[f32]) {
    for (pair, speed) in vector.as_chunks_mut().0.iter_mut().zip(speeds) {
        turn(pair, (position * speed).sin_cos());
    }
}

/// Turns one pair of numbers by an angle that is given as its sine and cosine.
#[inline]
pub(super) fn turn(pair: &mut [f32; 2], (sin, cos): (f32, f32)) {
    let [x, y] = *pair;
    *pair = [x * cos - y * sin, x * sin + y * cos];
}
