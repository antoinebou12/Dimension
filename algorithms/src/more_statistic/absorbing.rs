//! Markov chains that end: how long a walk takes, and where it stops.
//!
//! Some states are ends, which a walk never leaves: the last square of a board game, or an empty
//! wallet. Then the question is no longer how often the walk is in each state, but when it stops.
//! The answer needs no random number. The expected number of steps from a state is one, plus the
//! mean of the expected numbers of the states that follow. This gives one linear equation for each
//! state, and [`solve_in_place`] solves all of them in O(n³).
//!
//! Kemeny and Snell, *Finite Markov Chains*, 1960, chapter 3.

use super::markov::MarkovChain;
use crate::linear::solve_in_place;
use std::fmt;

/// From this state, a walk can never reach an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoEnd {
    /// The state.
    pub state: usize,
}

impl fmt::Display for NoEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a walk from state {} never ends", self.state)
    }
}

impl std::error::Error for NoEnd {}

/// What one can say about the end of a walk before it starts.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::absorbing::{Absorbing, betting};
///
/// // Start with 3 coins, bet one at a time on a fair coin, and stop at 0 or 10.
/// let game = Absorbing::new(&betting(10, 0.5))?;
/// assert!((game.steps(3) - 3.0 * 7.0).abs() < 1e-9);
/// assert!((game.reaches(3)[1] - 0.3).abs() < 1e-12);
/// # Ok::<(), algorithms::more_statistic::absorbing::NoEnd>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Absorbing {
    ends: Vec<usize>,
    steps: Vec<f64>,
    squares: Vec<f64>,
    /// The chance to go from `i` to end number `k` is at `i * ends.len() + k`.
    reaches: Vec<f64>,
}

impl Absorbing {
    /// Finds the ends and solves the equations. An end is a state that only leads to itself.
    ///
    /// # Errors
    ///
    /// If there is a state from which no end can be reached.
    pub fn new(chain: &MarkovChain) -> Result<Self, NoEnd> {
        let n = chain.states();
        let (ends, inner): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| is_end(chain, i));
        if let Some(state) = trapped(chain, &ends) {
            return Err(NoEnd { state });
        }

        // The matrix is 1 − Q, where Q holds the chances to go on without an end.
        let m = inner.len();
        let mut table = Vec::with_capacity(m * m);
        for &from in &inner {
            let row = chain.row(from);
            table.extend(inner.iter().map(|&to| f64::from(from == to) - row[to]));
        }
        // The answers for the inner states, spread over all states.
        let solve = |mut right: Vec<f64>| {
            solve_in_place(&mut table.clone(), &mut right).expect("every walk has an end");
            let mut all = vec![0.0; n];
            for (&state, value) in inner.iter().zip(right) {
                all[state] = value;
            }
            all
        };

        let steps = solve(vec![1.0; m]);
        // The mean of the square: (1 + rest)² = 1 + 2 · rest + rest², where rest is steps − 1.
        let squares = solve(inner.iter().map(|&i| 2.0 * steps[i] - 1.0).collect());
        let mut reaches = vec![0.0; n * ends.len()];
        for (k, &end) in ends.iter().enumerate() {
            let chances = solve(inner.iter().map(|&i| chain.row(i)[end]).collect());
            for (i, chance) in chances.into_iter().enumerate() {
                reaches[i * ends.len() + k] = chance + f64::from(i == end);
            }
        }
        Ok(Self {
            ends,
            steps,
            squares,
            reaches,
        })
    }

    /// The states that a walk never leaves.
    #[must_use]
    pub fn ends(&self) -> &[usize] {
        &self.ends
    }

    /// How many steps a walk takes from this state until its end, on average.
    #[must_use]
    pub fn steps(&self, from: usize) -> f64 {
        self.steps[from]
    }

    /// How much this number of steps varies (its standard deviation).
    #[must_use]
    pub fn spread(&self, from: usize) -> f64 {
        let mean = self.steps[from];
        (self.squares[from] - mean * mean).max(0.0).sqrt()
    }

    /// The chance to stop in each one of the [`ends`](Self::ends).
    #[must_use]
    pub fn reaches(&self, from: usize) -> &[f64] {
        &self.reaches[from * self.ends.len()..][..self.ends.len()]
    }
}

/// True if this state only leads to itself.
fn is_end(chain: &MarkovChain, state: usize) -> bool {
    let others = |(to, &chance): (usize, &f64)| to == state || chance == 0.0;
    chain.row(state).iter().enumerate().all(others)
}

/// A state from which no walk gets to an end, if there is one.
fn trapped(chain: &MarkovChain, ends: &[usize]) -> Option<usize> {
    let mut good = vec![false; chain.states()];
    ends.iter().for_each(|&end| good[end] = true);
    // Walk backwards from the ends.
    let mut open = ends.to_vec();
    while let Some(to) = open.pop() {
        for (from, good) in good.iter_mut().enumerate() {
            if !*good && chain.row(from)[to] > 0.0 {
                *good = true;
                open.push(from);
            }
        }
    }
    good.iter().position(|&good| !good)
}

/// The chance that a walk from `start` arrives at an end with step 0, 1, 2 and so on, up to `most`.
///
/// This moves the chances of all states step by step, and looks how much arrives. It costs O(n²)
/// for each step.
#[must_use]
pub fn arrivals(chain: &MarkovChain, start: usize, most: usize) -> Vec<f64> {
    let n = chain.states();
    let ends: Vec<usize> = (0..n).filter(|&i| is_end(chain, i)).collect();
    let arrived = |now: &[f64]| ends.iter().map(|&end| now[end]).sum::<f64>();
    let mut now = vec![0.0; n];
    now[start] = 1.0;
    let mut after = now.clone();
    let mut before = arrived(&now);
    let mut out = vec![before];
    for _ in 0..most {
        chain.step(&now, &mut after);
        std::mem::swap(&mut now, &mut after);
        let total = arrived(&now);
        out.push(total - before);
        before = total;
    }
    out
}

/// A player who bets one coin at a time and stops with `goal` coins or with none. The state is the
/// number of coins, and `win` is the chance to win a round.
///
/// # Panics
///
/// If `goal` is 0 or `win` is not a chance.
#[must_use]
pub fn betting(goal: usize, win: f64) -> MarkovChain {
    assert!(goal > 0 && (0.0..=1.0).contains(&win));
    let n = goal + 1;
    let mut chances = vec![0.0; n * n];
    chances[0] = 1.0;
    chances[n * n - 1] = 1.0;
    for coins in 1..goal {
        chances[coins * n + coins + 1] = win;
        chances[coins * n + coins - 1] = 1.0 - win;
    }
    MarkovChain::new(n, chances).expect("both chances add up to 1")
}

/// Ladders and snakes on the board of Milton Bradley, from where they start to where they end.
/// The first nine go up, and the other ten go down.
pub const LADDERS_AND_SNAKES: [(usize, usize); 19] = [
    (1, 38),
    (4, 14),
    (9, 31),
    (21, 42),
    (28, 84),
    (36, 44),
    (51, 67),
    (71, 91),
    (80, 100),
    (16, 6),
    (47, 26),
    (49, 11),
    (56, 53),
    (62, 19),
    (64, 60),
    (87, 24),
    (93, 73),
    (95, 75),
    (98, 78),
];

/// A board game where a die moves one piece from square 0 to the last square.
///
/// Who lands at the start of a jump goes to its end in the same move. Who would go beyond the last
/// square stays. A state is a square, and nobody ever rests at the start of a jump.
///
/// # Panics
///
/// If there is no square or no side of the die, or if a jump leaves the board.
#[must_use]
pub fn board_game(squares: usize, sides: usize, jumps: &[(usize, usize)]) -> MarkovChain {
    assert!(squares > 0 && sides > 0);
    let n = squares + 1;
    let mut lands: Vec<usize> = (0..n).collect();
    for &(from, to) in jumps {
        assert!(from < squares && to < n, "a jump leaves the board");
        lands[from] = to;
    }
    let mut chances = vec![0.0; n * n];
    for from in 0..squares {
        for roll in 1..=sides {
            let to = lands.get(from + roll).copied().unwrap_or(from);
            chances[from * n + to] += 1.0 / sides as f64;
        }
    }
    chances[n * n - 1] = 1.0;
    MarkovChain::new(n, chances).expect("each side of the die has the same chance")
}
