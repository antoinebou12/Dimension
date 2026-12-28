//! Games of two players where one wins what the other loses, and the best way to play them.
//!
//! A table tells what the row player gets from the column player for each pair of actions. Someone
//! who always does the same can be beaten, so good players mix their actions by chance. John von
//! Neumann proved that such a game has a value: the row player has a mix that gets at least the
//! value on average, and the column player has a mix that pays at most the value.
//!
//! [`solve`] finds both mixes as a linear program with the simplex method. [`Match`] finds them in
//! another way: two players who know nothing play many rounds, and each one prefers the actions
//! that it regrets not to have taken. The average of what they do comes close to the best mixes.
//!
//! Sources:
//! - J. von Neumann, "Zur Theorie der Gesellschaftsspiele", Mathematische Annalen, 1928.
//! - S. Boyd and L. Vandenberghe, "Convex Optimization", 2004, section 5.2.5, for the game as a
//!   linear program.
//! - S. Hart and A. Mas-Colell, "A Simple Adaptive Procedure Leading to Correlated Equilibrium",
//!   Econometrica, 2000, and T. Neller and M. Lanctot, "An Introduction to Counterfactual Regret
//!   Minimization", 2013, for learning from regret.

use crate::more_statistic::Pcg32;
use std::error::Error;
use std::fmt;

/// A table that is not a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GameError {
    /// The table is empty, or its last row is not full.
    Size,
    /// A payoff is infinite or not a number.
    Value,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Size => "each row of the table needs a payoff for each column",
            Self::Value => "a payoff must be a number",
        })
    }
}

impl Error for GameError {}

fn check(payoffs: &[f64], columns: usize) -> Result<usize, GameError> {
    if payoffs.is_empty() || columns == 0 || !payoffs.len().is_multiple_of(columns) {
        return Err(GameError::Size);
    }
    if !payoffs.iter().all(|payoff| payoff.is_finite()) {
        return Err(GameError::Value);
    }
    Ok(payoffs.len() / columns)
}

/// The best way to play a game.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution {
    /// What the row player gets per round on average, if both play well.
    pub value: f64,
    /// How often the row player should take each action. The numbers sum to 1.
    pub row: Vec<f64>,
    /// How often the column player should take each action.
    pub column: Vec<f64>,
}

/// Finds the value of a game and a best mix for both players.
///
/// `payoffs` is the table row by row: what the column player pays to the row player. If a player
/// has several best mixes, the result is one of them.
///
/// The column player looks for the smallest payment `v`. After dividing all by `v`, the task is to
/// make the sum of `z = mix / v` as large as possible, while no row gets more than 1. This is a
/// linear program that starts at zero, so the simplex method can begin at once.
///
/// # Errors
/// [`GameError`] if the table is empty, not full, or has something else than numbers.
///
/// # Examples
/// ```
/// use algorithms::optimization::minimax::solve;
///
/// // Rock, paper, scissors, where a win with rock counts double.
/// let game = solve(&[0.0, -1.0, 2.0,   1.0, 0.0, -1.0,   -2.0, 1.0, 0.0], 3)?;
/// assert!(game.value.abs() < 1e-12);
/// // Paper beats rock, so both play it more often.
/// assert!((game.row[1] - 0.5).abs() < 1e-12);
/// # Ok::<(), algorithms::optimization::minimax::GameError>(())
/// ```
pub fn solve(payoffs: &[f64], columns: usize) -> Result<Solution, GameError> {
    let rows = check(payoffs, columns)?;
    // With payoffs between 1 and 2, the value is positive and all numbers have a similar size.
    let least = payoffs.iter().fold(f64::INFINITY, |m, &v| m.min(v));
    let most = payoffs.iter().fold(f64::NEG_INFINITY, |m, &v| m.max(v));
    let range = if most > least { most - least } else { 1.0 };

    // One line for each row: the payoffs, one column for what is left up to 1, and the limit 1.
    // The last line is the sum that should grow, with its sign turned around.
    let width = columns + rows + 1;
    let mut table = vec![0.0; (rows + 1) * width];
    for row in 0..rows {
        let line = &mut table[row * width..][..width];
        for (cell, payoff) in line.iter_mut().zip(&payoffs[row * columns..][..columns]) {
            *cell = 1.0 + (payoff - least) / range;
        }
        line[columns + row] = 1.0;
        line[width - 1] = 1.0;
    }
    table[rows * width..][..columns].fill(-1.0);
    let mut basis: Vec<usize> = (columns..columns + rows).collect();

    // Bland's rule takes the first column that helps, so that the search never goes in circles.
    while let Some(column) = (0..width - 1).find(|c| table[rows * width + c] < -1e-11) {
        let limit = |row: usize| table[row * width + width - 1] / table[row * width + column];
        let Some(pivot) = (0..rows)
            .filter(|row| table[row * width + column] > 1e-11)
            .min_by(|&a, &b| limit(a).total_cmp(&limit(b)).then(basis[a].cmp(&basis[b])))
        else {
            break;
        };
        basis[pivot] = column;
        let scale = 1.0 / table[pivot * width + column];
        let line: Vec<f64> = table[pivot * width..][..width]
            .iter()
            .map(|cell| cell * scale)
            .collect();
        for (row, other) in table.chunks_exact_mut(width).enumerate() {
            if row == pivot {
                other.copy_from_slice(&line);
                continue;
            }
            let factor = other[column];
            for (cell, cell_of_pivot) in other.iter_mut().zip(&line) {
                *cell -= factor * cell_of_pivot;
            }
        }
    }

    let last = &table[rows * width..];
    let sum = last[width - 1];
    let mut column = vec![0.0; columns];
    for (row, &variable) in basis.iter().enumerate() {
        if variable < columns {
            column[variable] = table[row * width + width - 1];
        }
    }
    Ok(Solution {
        value: (1.0 / sum - 1.0) * range + least,
        // The prices of the limits are the mix of the other player.
        row: normalized(&last[columns..columns + rows]),
        column: normalized(&column),
    })
}

/// Turns numbers into parts of 1. If none is positive, all parts are equal.
fn normalized(numbers: &[f64]) -> Vec<f64> {
    let sum: f64 = numbers.iter().map(|v| v.max(0.0)).sum();
    if sum > 0.0 {
        numbers.iter().map(|v| v.max(0.0) / sum).collect()
    } else {
        vec![1.0 / numbers.len() as f64; numbers.len()]
    }
}

/// What the row player gets on average for each action of the column player, if it mixes its own
/// actions like this. The smallest number is what the mix guarantees.
#[must_use]
pub fn answers_to_row(payoffs: &[f64], columns: usize, mix: &[f64]) -> Vec<f64> {
    let mut answers = vec![0.0; columns];
    for (line, part) in payoffs.chunks_exact(columns).zip(mix) {
        for (answer, payoff) in answers.iter_mut().zip(line) {
            *answer += part * payoff;
        }
    }
    answers
}

/// What the row player gets on average for each own action, if the column player mixes like this.
/// The largest number is what the column player has to pay at most.
#[must_use]
pub fn answers_to_column(payoffs: &[f64], columns: usize, mix: &[f64]) -> Vec<f64> {
    payoffs
        .chunks_exact(columns)
        .map(|line| {
            line.iter()
                .zip(mix)
                .map(|(payoff, part)| part * payoff)
                .sum()
        })
        .collect()
}

/// Picks an action with the chances of a mix.
#[must_use]
pub fn draw(mix: &[f64], random: &mut Pcg32) -> usize {
    let mut left = random.unit();
    for (action, part) in mix.iter().enumerate() {
        left -= part;
        if left < 0.0 {
            return action;
        }
    }
    // The parts can sum to a little less than 1.
    mix.iter().rposition(|&part| part > 0.0).unwrap_or(0)
}

/// A player who learns from regret.
///
/// After each round, it adds up how much more every other action would have earned. The next mix
/// takes each action in proportion to its regret, and leaves out those without one.
#[derive(Debug, Clone, PartialEq)]
pub struct Learner {
    regrets: Vec<f64>,
    /// Sum of all mixes so far.
    played: Vec<f64>,
}

impl Learner {
    /// Knows nothing yet, and takes each of the `actions` equally often.
    #[must_use]
    pub fn new(actions: usize) -> Self {
        Self {
            regrets: vec![0.0; actions],
            played: vec![0.0; actions],
        }
    }

    /// How often it takes each action in the next round.
    #[must_use]
    pub fn mix(&self) -> Vec<f64> {
        normalized(&self.regrets)
    }

    /// Learns from a round: `earned[i]` is what action `i` earned or would have earned.
    ///
    /// # Panics
    /// If there is no such action.
    pub fn learn(&mut self, taken: usize, earned: &[f64]) {
        let mix = self.mix();
        for (sum, part) in self.played.iter_mut().zip(mix) {
            *sum += part;
        }
        for (regret, value) in self.regrets.iter_mut().zip(earned) {
            *regret += value - earned[taken];
        }
    }

    /// Average of all mixes so far. This is what comes close to the best mix.
    #[must_use]
    pub fn average(&self) -> Vec<f64> {
        normalized(&self.played)
    }
}

/// Two learners who play a game against each other.
#[derive(Debug, Clone)]
pub struct Match {
    payoffs: Vec<f64>,
    columns: usize,
    players: [Learner; 2],
    rounds: u64,
    total: f64,
    random: Pcg32,
}

impl Match {
    /// Two players who have never seen the game.
    ///
    /// # Errors
    /// [`GameError`] if the table is not a game, as in [`solve`].
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::minimax::Match;
    ///
    /// let mut players = Match::new(&[0.0, -1.0, 1.0, 1.0, 0.0, -1.0, -1.0, 1.0, 0.0], 3, 1)?;
    /// for _ in 0..20_000 {
    ///     players.play();
    /// }
    /// // Nobody could still win much more with another way to play.
    /// assert!(players.gap() < 0.03);
    /// # Ok::<(), algorithms::optimization::minimax::GameError>(())
    /// ```
    pub fn new(payoffs: &[f64], columns: usize, seed: u64) -> Result<Self, GameError> {
        let rows = check(payoffs, columns)?;
        Ok(Self {
            payoffs: payoffs.to_vec(),
            columns,
            players: [Learner::new(rows), Learner::new(columns)],
            rounds: 0,
            total: 0.0,
            random: Pcg32::new(seed),
        })
    }

    /// Plays one round. Returns the actions of the row player and the column player.
    pub fn play(&mut self) -> [usize; 2] {
        let mixes = [self.players[0].mix(), self.players[1].mix()];
        let [row, column] = mixes.map(|mix| draw(&mix, &mut self.random));
        let line = &self.payoffs[row * self.columns..][..self.columns];
        self.total += line[column];
        self.rounds += 1;
        // The column player pays, so its earnings are the payoffs with the other sign.
        let paid: Vec<f64> = line.iter().map(|payoff| -payoff).collect();
        let lines = self.payoffs.chunks_exact(self.columns);
        let got: Vec<f64> = lines.map(|line| line[column]).collect();
        self.players[0].learn(row, &got);
        self.players[1].learn(column, &paid);
        [row, column]
    }

    /// The row player and the column player.
    #[must_use]
    pub fn players(&self) -> &[Learner; 2] {
        &self.players
    }

    /// Rounds so far.
    #[must_use]
    pub fn rounds(&self) -> u64 {
        self.rounds
    }

    /// What the row player got per round so far.
    #[must_use]
    pub fn earned(&self) -> f64 {
        self.total / self.rounds.max(1) as f64
    }

    /// How much both players together could still win with a better answer to the average mixes.
    ///
    /// It is zero only if both average mixes are best ones.
    #[must_use]
    pub fn gap(&self) -> f64 {
        let [row, column] = [self.players[0].average(), self.players[1].average()];
        let best = answers_to_column(&self.payoffs, self.columns, &column);
        let worst = answers_to_row(&self.payoffs, self.columns, &row);
        best.into_iter().fold(f64::NEG_INFINITY, f64::max)
            - worst.into_iter().fold(f64::INFINITY, f64::min)
    }
}
