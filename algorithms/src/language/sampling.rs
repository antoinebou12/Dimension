//! Picks the next word from the scores of a language model.
//!
//! Always taking the best word gives dull text that goes in circles, and drawing from all words
//! picks nonsense now and then. The usual way lies in between: change how bold the draw is with a
//! temperature, drop the unlikely words, and draw from the rest.
//!
//! Top-k: Fan et al., *Hierarchical Neural Story Generation*, 2018. Top-p: Holtzman et al., *The
//! Curious Case of Neural Text Degeneration*, 2020.

use super::attention::softmax;

/// How to turn scores into probabilities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sampler {
    /// Scores are divided by this. Below 1 the best words win more often, above 1 the choice is
    /// wilder, and 0 always takes the best one.
    pub temperature: f32,
    /// Keeps only this many of the best words. 0 keeps all.
    pub top_k: usize,
    /// Keeps the smallest group of best words that has at least this probability together. 1 keeps
    /// all.
    pub top_p: f32,
}

impl Default for Sampler {
    /// Draws from the probabilities of the model as they are.
    fn default() -> Self {
        Self {
            temperature: 1.0,
            top_k: 0,
            top_p: 1.0,
        }
    }
}

impl Sampler {
    /// Probability of each word, in the order of the scores. The words that are dropped get 0.
    ///
    /// First comes the temperature, then top-k, then top-p on what is left.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::language::sampling::Sampler;
    ///
    /// let scores = [1.0, 3.0, 2.0, 0.0];
    /// let two = Sampler { top_k: 2, ..Sampler::default() }.probabilities(&scores);
    /// assert_eq!([two[0], two[3]], [0.0, 0.0]);
    /// assert!((two[1] - 0.731).abs() < 0.001);
    ///
    /// let greedy = Sampler { temperature: 0.0, ..Sampler::default() };
    /// assert_eq!(greedy.probabilities(&scores), [0.0, 1.0, 0.0, 0.0]);
    /// ```
    #[must_use]
    pub fn probabilities(&self, scores: &[f32]) -> Vec<f32> {
        // Word numbers from the best score to the worst.
        let mut order: Vec<usize> = (0..scores.len()).collect();
        order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));

        let greedy = self.temperature <= 0.0;
        let temperature = if greedy { 1.0 } else { self.temperature };
        order.truncate(match self.top_k {
            _ if greedy => 1,
            0 => scores.len(),
            k => k,
        });
        let mut kept: Vec<f32> = order.iter().map(|&i| scores[i] / temperature).collect();
        softmax(&mut kept);

        let mut sum = 0.0;
        let enough = kept.iter().position(|p| {
            sum += p;
            sum >= self.top_p
        });
        if let Some(last) = enough {
            kept.truncate(last + 1);
        }
        let sum: f32 = kept.iter().sum();
        let mut probabilities = vec![0.0; scores.len()];
        for (&word, p) in order.iter().zip(&kept) {
            probabilities[word] = p / sum;
        }
        probabilities
    }
}

/// Draws a word: lays the probabilities side by side from 0 to 1 and returns the one at `random`,
/// a random number from 0 to 1.
///
/// # Examples
///
/// ```
/// use algorithms::language::sampling::draw;
///
/// assert_eq!(draw(&[0.2, 0.5, 0.3], 0.1), 0);
/// assert_eq!(draw(&[0.2, 0.5, 0.3], 0.6), 1);
/// assert_eq!(draw(&[0.2, 0.5, 0.3], 0.999), 2);
/// ```
#[must_use]
pub fn draw(probabilities: &[f32], random: f32) -> usize {
    let mut sum = 0.0;
    let mut last = 0;
    for (word, &p) in probabilities.iter().enumerate() {
        if p > 0.0 {
            sum += p;
            last = word;
            if random < sum {
                return word;
            }
        }
    }
    // The numbers are rounded, so the sum can stay a little below 1.
    last
}
