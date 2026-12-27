//! Bindings of `algorithms::optimization::minimax` for the page about games.

use algorithms::more_statistic::Pcg32;
use algorithms::optimization::minimax::{
    GameError, Learner, Match, answers_to_column, answers_to_row, draw, solve,
};
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The value of a game, then the best mix of the row player and the best mix of the column player.
#[wasm_bindgen(js_name = minimaxSolve)]
pub fn solution(payoffs: &[f64], columns: usize) -> Result<Vec<f64>, String> {
    let game = solve(payoffs, columns).map_err(text)?;
    Ok([game.value]
        .into_iter()
        .chain(game.row)
        .chain(game.column)
        .collect())
}

/// What the row player gets for each action of the other, if it plays this mix.
#[wasm_bindgen(js_name = minimaxAnswers)]
pub fn answers(payoffs: &[f64], columns: usize, mix: &[f64]) -> Result<Vec<f64>, String> {
    if columns == 0 || payoffs.len() != columns * mix.len() {
        return Err(text(GameError::Size));
    }
    Ok(answers_to_row(payoffs, columns, mix))
}

/// What every mix of three actions guarantees, as a triangle in a picture of `size` × `size` cells.
///
/// The first action is the corner on top, the second is on the left and the third on the right.
/// Cells outside of the triangle are NaN.
#[wasm_bindgen(js_name = minimaxTriangle)]
pub fn triangle(payoffs: &[f64], columns: usize, size: usize) -> Result<Vec<f32>, String> {
    if columns == 0 || payoffs.len() != 3 * columns || !(1..=1000).contains(&size) {
        return Err(text(GameError::Size));
    }
    let cells = (0..size * size).map(|i| {
        let first = 1.0 - ((i / size) as f64 + 0.5) / size as f64;
        let third = ((i % size) as f64 + 0.5) / size as f64 - 0.5 * first;
        let mix = [first, 1.0 - first - third, third];
        if mix.iter().any(|part| *part < 0.0) {
            return f32::NAN;
        }
        let answers = answers_to_row(payoffs, columns, &mix);
        answers.into_iter().fold(f64::INFINITY, f64::min) as f32
    });
    Ok(cells.collect())
}

/// Two players who learn a game from each other.
#[wasm_bindgen]
pub struct MinimaxMatch {
    players: Match,
}

#[wasm_bindgen]
impl MinimaxMatch {
    #[wasm_bindgen(constructor)]
    pub fn new(payoffs: &[f64], columns: usize, seed: u32) -> Result<Self, String> {
        let players = Match::new(payoffs, columns, seed.into()).map_err(text)?;
        Ok(Self { players })
    }

    /// Plays some rounds. Returns the actions of the last one.
    pub fn play(&mut self, times: u32) -> Vec<usize> {
        (0..times.min(1_000_000))
            .fold([0, 0], |_, _| self.players.play())
            .to_vec()
    }

    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> f64 {
        self.players.rounds() as f64
    }

    /// What both could still win together with a better answer.
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> f64 {
        self.players.gap()
    }

    /// What the row player got per round.
    #[wasm_bindgen(getter)]
    pub fn earned(&self) -> f64 {
        self.players.earned()
    }

    /// Average mix of player 0 or 1.
    pub fn average(&self, player: usize) -> Vec<f64> {
        self.players.players()[player.min(1)].average()
    }

    /// Mix of player 0 or 1 for the next round.
    pub fn mix(&self, player: usize) -> Vec<f64> {
        self.players.players()[player.min(1)].mix()
    }
}

/// The computer as the column player, against somebody at the keyboard.
#[wasm_bindgen]
pub struct MinimaxOpponent {
    payoffs: Vec<f64>,
    columns: usize,
    best: Vec<f64>,
    learner: Learner,
    learns: bool,
    random: Pcg32,
}

#[wasm_bindgen]
impl MinimaxOpponent {
    /// With `learns`, it watches the other player. Otherwise it plays its best mix.
    #[wasm_bindgen(constructor)]
    pub fn new(payoffs: &[f64], columns: usize, learns: bool, seed: u32) -> Result<Self, String> {
        let best = solve(payoffs, columns).map_err(text)?.column;
        Ok(Self {
            payoffs: payoffs.to_vec(),
            columns,
            best,
            learner: Learner::new(columns),
            learns,
            random: Pcg32::new(seed.into()),
        })
    }

    /// How often it takes each action in the next round.
    pub fn mix(&self) -> Vec<f64> {
        if self.learns {
            self.learner.mix()
        } else {
            self.best.clone()
        }
    }

    /// Takes an action against the `row` of the other player, and learns from the round.
    pub fn answer(&mut self, row: usize) -> Result<usize, String> {
        let Some(line) = self.payoffs.chunks_exact(self.columns).nth(row) else {
            return Err("there is no such action".into());
        };
        let taken = draw(&self.mix(), &mut self.random);
        let paid: Vec<f64> = line.iter().map(|payoff| -payoff).collect();
        self.learner.learn(taken, &paid);
        Ok(taken)
    }

    /// What the other player would have got with the best single action against these answers.
    #[wasm_bindgen(js_name = bestAnswer)]
    pub fn best_answer(&self, mix: &[f64]) -> f64 {
        answers_to_column(&self.payoffs, self.columns, mix)
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: [f64; 9] = [0.0, -1.0, 1.0, 1.0, 0.0, -1.0, -1.0, 1.0, 0.0];

    #[test]
    fn the_triangle_has_its_top_at_the_best_mix() {
        for payoffs in [GAME, [0.0, -1.0, 2.0, 1.0, 0.0, -1.0, -2.0, 1.0, 0.0]] {
            let game = solution(&payoffs, 3).unwrap();
            let cells = triangle(&payoffs, 3, 300).unwrap();
            let inside = cells.iter().filter(|v| !v.is_nan());
            let top = inside.clone().fold(f32::MIN, |m, &v| m.max(v));
            assert!(f64::from(top) <= game[0] + 1e-6 && f64::from(top) > game[0] - 0.02);
            // Half of the square is in the triangle.
            assert!((inside.count() as f64 / 45_000.0 - 1.0).abs() < 0.02);
        }
    }

    #[test]
    fn extreme_tables_stay_numbers() {
        for payoffs in [[9.0; 9], [-9.0, 9.0, -9.0, 9.0, -9.0, 9.0, -9.0, 9.0, 9.0]] {
            assert!(solution(&payoffs, 3).unwrap().iter().all(|v| v.is_finite()));
            let mut both = MinimaxMatch::new(&payoffs, 3, 1).unwrap();
            both.play(5000);
            assert!(both.gap().is_finite() && both.earned().is_finite());
            assert!(
                both.average(0)
                    .iter()
                    .chain(&both.mix(1))
                    .all(|v| v.is_finite())
            );
        }
    }

    #[test]
    fn the_opponent_learns_what_the_reader_does() {
        let mut opponent = MinimaxOpponent::new(&GAME, 3, true, 1).unwrap();
        for _ in 0..60 {
            opponent.answer(0).unwrap();
        }
        // Someone who only takes rock meets paper.
        assert!(opponent.mix()[1] > 0.99);
        let calm = MinimaxOpponent::new(&GAME, 3, false, 1).unwrap();
        assert!(
            calm.mix()
                .iter()
                .all(|part| (part - 1.0 / 3.0).abs() < 1e-9)
        );
        assert!((opponent.best_answer(&[0.0, 1.0, 0.0]) - 1.0).abs() < 1e-12);
        assert!(opponent.answer(3).is_err());
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(solution(&[1.0; 5], 3).is_err() && answers(&GAME, 3, &[1.0]).is_err());
        assert!(triangle(&GAME, 0, 10).is_err() && triangle(&GAME, 3, 0).is_err());
        assert!(MinimaxMatch::new(&[], 3, 1).is_err());
    }
}
