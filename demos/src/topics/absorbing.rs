//! Bindings of `algorithms::more_statistic::absorbing` for the page about walks with an end.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::absorbing::{
    Absorbing, LADDERS_AND_SNAKES, arrivals, betting, board_game,
};
use algorithms::more_statistic::markov::MarkovChain;
use wasm_bindgen::prelude::*;

const SQUARES: usize = 100;

/// Snakes and ladders with a die, for one player.
#[wasm_bindgen]
pub struct BoardGame {
    jumps: Vec<(usize, usize)>,
    chain: MarkovChain,
    answers: Absorbing,
    random: Pcg32,
}

#[wasm_bindgen]
impl BoardGame {
    #[wasm_bindgen(constructor)]
    pub fn new(ladders: bool, snakes: bool, seed: u32) -> Result<Self, String> {
        let kept = |&(from, to): &(usize, usize)| if to > from { ladders } else { snakes };
        let jumps: Vec<_> = LADDERS_AND_SNAKES.into_iter().filter(kept).collect();
        let chain = board_game(SQUARES, 6, &jumps);
        Ok(Self {
            answers: Absorbing::new(&chain).map_err(|e| e.to_string())?,
            jumps,
            chain,
            random: Pcg32::new(seed.into()),
        })
    }

    /// Where each jump starts and ends.
    pub fn jumps(&self) -> Vec<u32> {
        let ends = self.jumps.iter().flat_map(|&(from, to)| [from, to]);
        ends.map(|square| square as u32).collect()
    }

    /// Moves that are left on average, from square 0 to 100.
    pub fn steps(&self) -> Vec<f64> {
        (0..=SQUARES).map(|from| self.answers.steps(from)).collect()
    }

    /// How much the length of a game varies.
    pub fn spread(&self) -> f64 {
        self.answers.spread(0)
    }

    /// The chance that a game ends with move 0, 1, 2 and so on.
    pub fn arrivals(&self, most: usize) -> Vec<f64> {
        arrivals(&self.chain, 0, most.min(1000))
    }

    /// Rolls the die. Returns its number, the square after it, and the one after a jump.
    pub fn roll(&mut self, from: usize) -> Vec<u32> {
        let die = self.random.below(6) + 1;
        let landed = from + die as usize;
        let landed = if landed > SQUARES { from } else { landed };
        let jump = self.jumps.iter().find(|(start, _)| *start == landed);
        let end = jump.map_or(landed, |(_, end)| *end);
        vec![die, landed as u32, end as u32]
    }

    /// Plays whole games and returns the number of moves of each.
    pub fn play(&mut self, games: usize) -> Vec<u32> {
        let play = |_| {
            let (mut square, mut moves) = (0, 0);
            while square < SQUARES && moves < 100_000 {
                square = self.roll(square)[2] as usize;
                moves += 1;
            }
            moves
        };
        (0..games.min(100_000)).map(play).collect()
    }
}

/// For each number of coins from 0 to `goal`: the chance to get to the goal, and the average number
/// of rounds until the end, one after the other.
#[wasm_bindgen(js_name = bettingOdds)]
pub fn betting_odds(goal: usize, win: f64) -> Result<Vec<f64>, String> {
    if !(1..=200).contains(&goal) || !(win > 0.0 && win < 1.0) {
        return Err("a goal from 1 to 200 and a chance between 0 and 1 are needed".into());
    }
    let game = Absorbing::new(&betting(goal, win)).map_err(|e| e.to_string())?;
    let odds = (0..=goal).flat_map(|coins| [game.reaches(coins)[1], game.steps(coins)]);
    Ok(odds.collect())
}

/// The coins of a player after each round, until 0 or the goal, or for `most` rounds.
#[wasm_bindgen(js_name = bettingWalk)]
pub fn betting_walk(goal: u32, win: f64, start: u32, most: usize, seed: u32) -> Vec<u32> {
    let mut random = Pcg32::new(seed.into());
    let mut walk = vec![start];
    let mut coins = start;
    while coins > 0 && coins < goal && walk.len() <= most {
        coins = if random.unit() < win {
            coins + 1
        } else {
            coins - 1
        };
        walk.push(coins);
    }
    walk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn played_games_agree_with_the_equations() {
        for (ladders, snakes) in [(true, true), (false, false), (true, false), (false, true)] {
            let mut game = BoardGame::new(ladders, snakes, 3).unwrap();
            let count = 20_000;
            let sum: u32 = game.play(count).iter().sum();
            let mean = f64::from(sum) / count as f64;
            let expected = game.steps()[0];
            let error = game.spread() / (count as f64).sqrt();
            assert!((mean - expected).abs() < 4.0 * error, "{mean}, {expected}");
        }
        let game = BoardGame::new(true, true, 0).unwrap();
        assert!((game.steps()[0] - 39.2).abs() < 0.05);
        assert!((game.arrivals(400).iter().sum::<f64>() - 1.0).abs() < 1e-3);
        assert_eq!(game.jumps().len(), 38);
    }

    #[test]
    fn a_small_disadvantage_ruins_a_player() {
        // The red of a wheel with one zero wins 18 of 37 times.
        let odds = betting_odds(100, 18.0 / 37.0).unwrap();
        let expected = 1.0 / ((19.0_f64 / 18.0).powi(50) + 1.0);
        assert!((odds[2 * 50] - expected).abs() < 1e-9);
        let won = (0..4000).filter(|seed| {
            let walk = betting_walk(10, 0.4, 5, 10_000, *seed);
            walk.last() == Some(&10)
        });
        let share = won.count() as f64 / 4000.0;
        assert!((share - betting_odds(10, 0.4).unwrap()[10]).abs() < 0.03);
        assert!(betting_odds(0, 0.5).is_err() && betting_odds(5, 1.0).is_err());
    }
}
