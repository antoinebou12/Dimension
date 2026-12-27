//! Hidden Markov models: a chain that nobody sees, and the signs that it leaves.
//!
//! A casino swaps a fair die for a loaded one from time to time. You only see the numbers. Which
//! die was it at each throw? The number of possible stories doubles with each throw, but the chain
//! only remembers its last state, so one row of chances per throw is enough. All functions here
//! cost O(T · n²) for T signs and n states.
//!
//! - [`HiddenMarkov::believe`] gives the chance of each state at each time (forward–backward).
//! - [`HiddenMarkov::best_story`] finds the single most likely sequence of states (Viterbi).
//! - [`HiddenMarkov::learn`] improves the model with nothing but the signs (Baum and Welch).
//!
//! Rabiner, *A Tutorial on Hidden Markov Models and Selected Applications in Speech Recognition*,
//! 1989.

use super::Pcg32;
use super::markov::{MarkovChain, pick};
use std::fmt;

/// Why some numbers are not a hidden Markov model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenError {
    /// The chances of the first state do not add up to 1, or there is not one for each state.
    Start,
    /// The table of signs does not have the same number of entries for each state.
    Shape,
    /// The chances of the signs in this state do not add up to 1.
    Signs(usize),
}

impl fmt::Display for HiddenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start => write!(f, "the first state needs one chance for each state"),
            Self::Shape => write!(f, "each state needs the same number of signs"),
            Self::Signs(state) => {
                write!(f, "the chances of the signs of state {state} are not 1")
            }
        }
    }
}

impl std::error::Error for HiddenError {}

/// A chain of hidden states. Each state shows a sign, with its own chances.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::hidden_markov::HiddenMarkov;
/// use algorithms::more_statistic::markov::MarkovChain;
///
/// // A fair coin and one that shows heads (0) nine times out of ten. They are rarely swapped.
/// let swaps = MarkovChain::new(2, vec![0.9, 0.1, 0.1, 0.9])?;
/// let model = HiddenMarkov::new(vec![0.5, 0.5], swaps, vec![0.5, 0.5, 0.9, 0.1])?;
/// let seen = [1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0];
/// let (story, _) = model.best_story(&seen).expect("the model can show these signs");
/// assert_eq!(story, [0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct HiddenMarkov {
    start: Vec<f64>,
    chain: MarkovChain,
    signs: usize,
    /// The chance that state `i` shows sign `k` is at `i * signs + k`.
    shows: Vec<f64>,
}

/// The chance of each hidden state at each time. Row `t` has one entry for each state.
#[derive(Debug, Clone, PartialEq)]
pub struct Belief {
    /// If you only know the signs up to time `t`.
    pub so_far: Vec<f64>,
    /// If you know all signs, also the later ones.
    pub in_hindsight: Vec<f64>,
    /// Logarithm of the chance that the model shows exactly these signs.
    pub log_chance: f64,
}

/// Results of one pass over the signs in each direction.
struct Passes {
    forward: Vec<f64>,
    backward: Vec<f64>,
    /// The chance of each sign, if one knows the signs before it.
    expected: Vec<f64>,
}

impl HiddenMarkov {
    /// Takes the chances of the first state, the chain, and a table with one row of signs for each
    /// state.
    ///
    /// # Errors
    ///
    /// If a list of chances has the wrong length or does not add up to 1.
    pub fn new(start: Vec<f64>, chain: MarkovChain, shows: Vec<f64>) -> Result<Self, HiddenError> {
        let states = chain.states();
        let adds_up = |chances: &[f64]| {
            let sum: f64 = chances.iter().sum();
            chances.iter().all(|&chance| chance >= 0.0) && (sum - 1.0).abs() <= 1e-9
        };
        if start.len() != states || !adds_up(&start) {
            return Err(HiddenError::Start);
        }
        let signs = shows.len() / states;
        if signs == 0 || !shows.len().is_multiple_of(states) {
            return Err(HiddenError::Shape);
        }
        if let Some(state) = shows.chunks_exact(signs).position(|row| !adds_up(row)) {
            return Err(HiddenError::Signs(state));
        }
        Ok(Self {
            start,
            chain,
            signs,
            shows,
        })
    }

    /// The chances of the first state.
    #[must_use]
    pub fn start(&self) -> &[f64] {
        &self.start
    }

    /// The hidden chain.
    #[must_use]
    pub fn chain(&self) -> &MarkovChain {
        &self.chain
    }

    /// The number of different signs.
    #[must_use]
    pub fn signs(&self) -> usize {
        self.signs
    }

    /// The chance of each sign in this state.
    #[inline]
    #[must_use]
    pub fn shows(&self, state: usize) -> &[f64] {
        &self.shows[state * self.signs..][..self.signs]
    }

    /// Lets the chain run. Returns the hidden states and the signs.
    #[must_use]
    pub fn run(&self, length: usize, random: &mut Pcg32) -> (Vec<usize>, Vec<usize>) {
        let mut state = pick(&self.start, random.unit());
        let mut out = (Vec::with_capacity(length), Vec::with_capacity(length));
        for _ in 0..length {
            out.0.push(state);
            out.1.push(pick(self.shows(state), random.unit()));
            state = self.chain.jump(state, random);
        }
        out
    }

    /// The chance of each state at each time, or `None` if the model cannot show these signs.
    ///
    /// # Panics
    ///
    /// If a sign is not less than the number of [`signs`](Self::signs), as in all functions below.
    #[must_use]
    pub fn believe(&self, seen: &[usize]) -> Option<Belief> {
        let passes = self.passes(seen)?;
        let both = passes.forward.iter().zip(&passes.backward);
        Some(Belief {
            in_hindsight: both.map(|(a, b)| a * b).collect(),
            log_chance: passes.expected.iter().map(|chance| chance.ln()).sum(),
            so_far: passes.forward,
        })
    }

    /// One pass forward and one backward.
    ///
    /// The chance of a long sequence is too small for a computer number. So each row is scaled to
    /// the sum 1, and the factors are kept.
    fn passes(&self, seen: &[usize]) -> Option<Passes> {
        let n = self.chain.states();
        let mut forward = vec![0.0; n * seen.len()];
        let mut expected = Vec::with_capacity(seen.len());
        for (t, &sign) in seen.iter().enumerate() {
            let (before, now) = forward.split_at_mut(t * n);
            let now = &mut now[..n];
            if t == 0 {
                now.copy_from_slice(&self.start);
            } else {
                self.chain.step(&before[(t - 1) * n..], now);
            }
            for (i, chance) in now.iter_mut().enumerate() {
                *chance *= self.shows(i)[sign];
            }
            let sum: f64 = now.iter().sum();
            if sum <= 0.0 {
                return None;
            }
            now.iter_mut().for_each(|chance| *chance /= sum);
            expected.push(sum);
        }

        let mut backward = vec![1.0; n * seen.len()];
        for t in (1..seen.len()).rev() {
            let (before, after) = backward.split_at_mut(t * n);
            for (i, value) in before[(t - 1) * n..].iter_mut().enumerate() {
                let ways = self.chain.row(i).iter().zip(&after[..n]).enumerate();
                let sum: f64 = ways.map(|(j, (p, b))| p * self.shows(j)[seen[t]] * b).sum();
                *value = sum / expected[t];
            }
        }
        Some(Passes {
            forward,
            backward,
            expected,
        })
    }

    /// The most likely sequence of states, and the logarithm of its chance together with the signs.
    /// Returns `None` if the model cannot show these signs.
    ///
    /// For each state, only the best way to get there matters. This is dynamic programming, found
    /// by Viterbi in 1967.
    #[must_use]
    pub fn best_story(&self, seen: &[usize]) -> Option<(Vec<usize>, f64)> {
        let Some((&first, later)) = seen.split_first() else {
            return Some((Vec::new(), 0.0));
        };
        let n = self.chain.states();
        let larger = |a: (usize, f64), b: (usize, f64)| if b.1 > a.1 { b } else { a };
        let mut best: Vec<f64> = (0..n)
            .map(|i| self.start[i].ln() + self.shows(i)[first].ln())
            .collect();
        let mut next = vec![0.0; n];
        // Where the best way to each state came from.
        let mut origins = Vec::with_capacity(n * later.len());
        for &sign in later {
            for (j, value) in next.iter_mut().enumerate() {
                let ways = (0..n).map(|i| (i, best[i] + self.chain.row(i)[j].ln()));
                let (origin, chance) = ways.reduce(larger)?;
                origins.push(origin);
                *value = chance + self.shows(j)[sign].ln();
            }
            std::mem::swap(&mut best, &mut next);
        }
        let (mut state, chance) = best.into_iter().enumerate().reduce(larger)?;
        if chance == f64::NEG_INFINITY {
            return None;
        }
        let mut story = vec![state; seen.len()];
        for (t, row) in origins.chunks_exact(n).enumerate().rev() {
            state = row[state];
            story[t] = state;
        }
        Some((story, chance))
    }

    /// A model that explains the signs better, or `None` if this one cannot show them.
    ///
    /// It counts how often each jump and each sign happened, where every story counts as much as
    /// it is likely, and takes the counted shares as the new chances. Baum and others showed in
    /// 1970 that the signs never get less likely. Repeat this until nothing changes. The result
    /// depends on the start, and two equal states stay equal forever, so start with some
    /// difference.
    #[must_use]
    pub fn learn(&self, seen: &[usize]) -> Option<Self> {
        if seen.is_empty() {
            return Some(self.clone());
        }
        let n = self.chain.states();
        let Passes {
            forward,
            backward,
            expected,
        } = self.passes(seen)?;
        let mut jumps = vec![0.0; n * n];
        let mut shows = vec![0.0; n * self.signs];
        for (t, &sign) in seen.iter().enumerate() {
            let after = &backward[t * n..][..n];
            for i in 0..n {
                shows[i * self.signs + sign] += forward[t * n + i] * after[i];
                if t > 0 {
                    let before = forward[(t - 1) * n + i] / expected[t];
                    for j in 0..n {
                        let jump = self.chain.row(i)[j] * self.shows(j)[sign];
                        jumps[i * n + j] += before * jump * after[j];
                    }
                }
            }
        }
        for (i, row) in jumps.chunks_exact_mut(n).enumerate() {
            to_shares(row, self.chain.row(i));
        }
        for (i, row) in shows.chunks_exact_mut(self.signs).enumerate() {
            to_shares(row, self.shows(i));
        }
        let mut start: Vec<f64> = (0..n).map(|i| forward[i] * backward[i]).collect();
        to_shares(&mut start, &self.start);
        Some(Self {
            start,
            chain: MarkovChain::new(n, jumps).expect("each row was divided by its sum"),
            signs: self.signs,
            shows,
        })
    }
}

/// Divides counts by their sum. A state that never happened keeps its old chances.
fn to_shares(counts: &mut [f64], old: &[f64]) {
    let sum: f64 = counts.iter().sum();
    if sum > 0.0 {
        counts.iter_mut().for_each(|count| *count /= sum);
    } else {
        counts.copy_from_slice(old);
    }
}

/// The casino that is sometimes dishonest. State 0 is a fair die. State 1 is a loaded one, which
/// shows a six (sign 5) with the chance `six` and the other numbers equally often.
///
/// Durbin, Eddy, Krogh and Mitchison, *Biological Sequence Analysis*, 1998, use this example with
/// the chances 0.05 to cheat, 0.1 to stop, and 0.5 for a six.
///
/// # Panics
///
/// If one of the numbers is not a chance.
#[must_use]
pub fn casino(cheat: f64, stop: f64, six: f64) -> HiddenMarkov {
    let chain = MarkovChain::new(2, vec![1.0 - cheat, cheat, stop, 1.0 - stop]);
    let mut shows = vec![1.0 / 6.0; 6];
    shows.extend([(1.0 - six) / 5.0; 5]);
    shows.push(six);
    let chain = chain.expect("the numbers must be chances");
    HiddenMarkov::new(vec![1.0, 0.0], chain, shows).expect("the numbers must be chances")
}
