//! Words as arrows: words that are used in the same way point in the same direction.
//!
//! "You shall know a word by the company it keeps" (Firth, 1957). The simple way is to count which
//! words are neighbors, and to compare the counts with what chance would give (pointwise mutual
//! information). Skip-gram learns short arrows instead: it pulls the arrows of neighbors together
//! and pushes random words apart. Both find about the same thing (Levy and Goldberg, *Neural Word
//! Embedding as Implicit Matrix Factorization*, 2014).
//!
//! Mikolov et al., *Distributed Representations of Words and Phrases and their Compositionality*,
//! 2013, which is known as word2vec.

use super::attention::dot;
use crate::more_statistic::Pcg32;

/// Cosine of the angle between two arrows: 1 for the same direction, 0 for a right angle and −1 for
/// opposite directions. An arrow of length 0 gives 0.
///
/// # Examples
///
/// ```
/// use algorithms::language::word_vectors::cosine;
///
/// assert_eq!(cosine(&[1.0, 0.0], &[5.0, 0.0]), 1.0);
/// assert_eq!(cosine(&[1.0, 0.0], &[0.0, 2.0]), 0.0);
/// ```
#[must_use]
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let lengths = (dot(a, a) * dot(b, b)).sqrt();
    if lengths > 0.0 {
        dot(a, b) / lengths
    } else {
        0.0
    }
}

/// The words whose arrows point most in the direction of the arrow of `word`, with the cosines.
/// `vectors` has one row of `size` numbers for each word.
#[must_use]
pub fn nearest(vectors: &[f32], size: usize, word: usize, limit: usize) -> Vec<(usize, f32)> {
    let own = &vectors[word * size..][..size];
    let rows = vectors.chunks_exact(size).enumerate();
    let others = rows.filter(|&(other, _)| other != word);
    let mut found: Vec<_> = others.map(|(i, row)| (i, cosine(own, row))).collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(limit);
    found
}

/// Counts how often each word (row) has each other word (column) at most `window` places away.
///
/// The words are numbers below `vocabulary`, and no count reaches over the end of a sentence.
#[must_use]
pub fn count_neighbors(sentences: &[&[u32]], vocabulary: usize, window: usize) -> Vec<f32> {
    let mut counts = vec![0.0; vocabulary * vocabulary];
    for sentence in sentences {
        for (i, &word) in sentence.iter().enumerate() {
            for &other in &sentence[i + 1..sentence.len().min(i + 1 + window)] {
                counts[word as usize * vocabulary + other as usize] += 1.0;
                counts[other as usize * vocabulary + word as usize] += 1.0;
            }
        }
    }
    counts
}

/// Compares each count with what chance would give: ln(count × all / (row sum × column sum)).
///
/// 0 means that two words meet as often as chance says, and 0.69 means twice as often. Negative
/// values are set to 0, because "less often than chance" says little if there is not much text.
/// The rows of the result are word vectors, long ones with many zeros.
///
/// # Examples
///
/// ```
/// use algorithms::language::word_vectors::positive_mutual_information;
///
/// // Words 0 and 1 only meet each other, twice as often as chance says.
/// let table = positive_mutual_information(&[0.0, 5.0, 5.0, 0.0], 2);
/// assert_eq!(table, [0.0, 2_f32.ln(), 2_f32.ln(), 0.0]);
/// ```
#[must_use]
pub fn positive_mutual_information(counts: &[f32], vocabulary: usize) -> Vec<f32> {
    let sums: Vec<f32> = counts
        .chunks_exact(vocabulary)
        .map(|row| row.iter().sum())
        .collect();
    let all: f32 = sums.iter().sum();
    let mut table = Vec::with_capacity(counts.len());
    for (row, row_sum) in counts.chunks_exact(vocabulary).zip(&sums) {
        // The table of neighbors is symmetric, so the sum of a column is the sum of its row.
        table.extend(row.iter().zip(&sums).map(|(&count, column_sum)| {
            let more_than_chance = count * all / (row_sum * column_sum);
            // This also turns 0 / 0 into 0, for words that have no neighbors.
            more_than_chance.max(1.0).ln()
        }));
    }
    table
}

/// Skip-gram with negative sampling.
///
/// Every word has two arrows. One is for the word in the middle, and this is the result. The other
/// one is for the word as a neighbor. For each pair of neighbors, the training pulls the two
/// arrows together, and pushes the arrows of a few random words away.
#[derive(Debug, Clone)]
pub struct SkipGram {
    size: usize,
    /// Arrows of the words in the middle, one row for each word.
    centers: Vec<f32>,
    /// Arrows of the words as neighbors.
    neighbors: Vec<f32>,
    /// Running sum of the chance of each word to be drawn as a random word.
    chances: Vec<f32>,
    random: Pcg32,
    /// Change of the center, collected over one pair and its random words.
    change: Vec<f32>,
}

/// Turns any number into a probability: 1 / (1 + e⁻ˣ).
#[inline]
#[must_use]
pub fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

impl SkipGram {
    /// Starts with short random arrows of `size` numbers. `counts` says how often each word is in
    /// the text.
    ///
    /// # Panics
    ///
    /// If `size` is 0 or if no word has a count.
    #[must_use]
    pub fn new(counts: &[u32], size: usize, seed: u64) -> Self {
        assert!(size > 0, "an arrow needs at least one number");
        let mut random = Pcg32::new(seed);
        // The power 3/4 is from the paper: rare words are drawn a bit more often than they appear.
        let mut sum = 0.0;
        let mut chances: Vec<f32> = Vec::with_capacity(counts.len());
        for &count in counts {
            sum += (count as f32).powf(0.75);
            chances.push(sum);
        }
        assert!(sum > 0.0, "there are no words");
        chances.iter_mut().for_each(|chance| *chance /= sum);
        Self {
            size,
            centers: (0..counts.len() * size)
                .map(|_| (random.unit_f32() - 0.5) / size as f32)
                .collect(),
            neighbors: vec![0.0; counts.len() * size],
            chances,
            random,
            change: vec![0.0; size],
        }
    }

    /// Numbers in each arrow.
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }

    /// The arrows of all words, one row of `size` numbers for each.
    #[must_use]
    pub fn vectors(&self) -> &[f32] {
        &self.centers
    }

    /// The arrows of all words in their role as neighbors.
    #[must_use]
    pub fn neighbor_vectors(&self) -> &[f32] {
        &self.neighbors
    }

    /// Learns from one sentence: each word with each neighbor at most `window` places away, against
    /// `negatives` random words each. Returns the sum of the losses and the number of pairs.
    ///
    /// The loss of a pair is −ln σ(center · neighbor) − Σ ln σ(−center · random word), where σ is
    /// the [`sigmoid`]. It is small if the model tells real neighbors from random words.
    ///
    /// `rate` is the size of a step. 0.05 works well for small texts. At 0.5 the steps are too
    /// large, and the arrows grow longer and longer.
    ///
    /// # Panics
    ///
    /// If a word has no count.
    pub fn learn(
        &mut self,
        sentence: &[u32],
        window: usize,
        negatives: usize,
        rate: f32,
    ) -> (f32, usize) {
        let size = self.size;
        let (mut loss, mut pairs) = (0.0, 0);
        for (i, &word) in sentence.iter().enumerate() {
            let place = word as usize * size..(word as usize + 1) * size;
            let near = i.saturating_sub(window)..sentence.len().min(i + window + 1);
            for j in near.filter(|&j| j != i) {
                self.change.fill(0.0);
                // The first round takes the real neighbor, and the others take random words.
                for round in 0..=negatives {
                    let real = round == 0;
                    let other = if real {
                        sentence[j]
                    } else {
                        self.random_word()
                    };
                    if real || other != sentence[j] {
                        let center = &self.centers[place.clone()];
                        let other = &mut self.neighbors[other as usize * size..][..size];
                        loss += compare(center, other, real, rate, &mut self.change);
                    }
                }
                let center = &mut self.centers[place.clone()];
                center
                    .iter_mut()
                    .zip(&self.change)
                    .for_each(|(c, d)| *c += d);
                pairs += 1;
            }
        }
        (loss, pairs)
    }

    fn random_word(&mut self) -> u32 {
        let random = self.random.unit_f32();
        let place = self.chances.partition_point(|&chance| chance <= random);
        place.min(self.chances.len() - 1) as u32
    }
}

/// Compares the arrow of a word with the arrow of another one, which is a `real` neighbor or a
/// random word, and learns from it.
///
/// Moves `other` toward the center if the pair is real, and away if not. The same for the center is
/// only added to `change`, because it has to stay in place for the random words of the same pair.
/// Returns the loss, which is −ln of the probability that the model gave to the right answer.
pub fn compare(
    center: &[f32],
    other: &mut [f32],
    real: bool,
    rate: f32,
    change: &mut [f32],
) -> f32 {
    let guess = sigmoid(dot(center, other));
    // How wrong the guess is, from −1 to 1. This is the slope of the loss.
    let step = rate * (if real { 1.0 } else { 0.0 } - guess);
    for ((c, o), change) in center.iter().zip(other).zip(change) {
        *change += step * *o;
        *o += step * c;
    }
    let right = if real { guess } else { 1.0 - guess };
    -right.max(f32::MIN_POSITIVE).ln()
}

/// Finds the flat view that shows the most of all arrows (principal component analysis).
///
/// Writes two directions of `size` numbers into `axes`, one after the other. The search improves
/// what is already there, so if you call it again after a small change, the view turns only a
/// little. Start with any numbers that are not all the same.
///
/// The search multiplies the directions again and again with the arrows, which stretches them most
/// along the widest direction (power iteration).
///
/// # Panics
///
/// If `axes` does not have 2 × `size` numbers.
pub fn widest_view(vectors: &[f32], size: usize, axes: &mut [f32], rounds: usize) {
    assert_eq!(axes.len(), 2 * size, "a view has two directions");
    let middle = middle(vectors, size);
    let mut next = vec![0.0; size];
    for _ in 0..rounds {
        let (first, second) = axes.split_at_mut(size);
        for axis in [&mut *first, &mut *second] {
            next.fill(0.0);
            for row in vectors.chunks_exact(size) {
                let along = dot(row, axis) - dot(&middle, axis);
                for (n, (r, m)) in next.iter_mut().zip(row.iter().zip(&middle)) {
                    *n += along * (r - m);
                }
            }
            axis.copy_from_slice(&next);
        }
        // Without this, both directions would end up at the widest one.
        make_unit(first);
        let shared = dot(first, second);
        second
            .iter_mut()
            .zip(&*first)
            .for_each(|(s, f)| *s -= shared * f);
        make_unit(second);
    }
}

/// Places of all arrows in the flat view of [`widest_view`]: x and y for each.
#[must_use]
pub fn project(vectors: &[f32], size: usize, axes: &[f32]) -> Vec<f32> {
    let middle = middle(vectors, size);
    let (first, second) = axes.split_at(size);
    let rows = vectors.chunks_exact(size);
    rows.flat_map(|row| [first, second].map(|axis| dot(row, axis) - dot(&middle, axis)))
        .collect()
}

/// Average of all rows.
fn middle(vectors: &[f32], size: usize) -> Vec<f32> {
    let mut middle = vec![0.0; size];
    for row in vectors.chunks_exact(size) {
        middle.iter_mut().zip(row).for_each(|(m, r)| *m += r);
    }
    let count = (vectors.len() / size).max(1) as f32;
    middle.iter_mut().for_each(|m| *m /= count);
    middle
}

/// Makes an arrow 1 long. An arrow of length 0 stays as it is.
pub fn make_unit(vector: &mut [f32]) {
    let length = dot(vector, vector).sqrt();
    if length > 0.0 {
        vector.iter_mut().for_each(|v| *v /= length);
    }
}
