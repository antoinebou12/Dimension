//! Bindings of `algorithms::more_statistic::memory` for the page about choices with a memory.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::markov::MarkovChain;
use algorithms::more_statistic::memory::{Counts, Guesser};
use wasm_bindgen::prelude::*;

/// Someone presses one of two buttons, and the computer guesses which one.
#[wasm_bindgen]
pub struct GuessGame {
    guesser: Guesser,
    counts: Counts,
    last: Option<usize>,
}

#[wasm_bindgen]
impl GuessGame {
    /// The guesses depend on at most `longest` presses before.
    #[wasm_bindgen(constructor)]
    pub fn new(longest: usize) -> Self {
        Self {
            guesser: Guesser::new(2, longest.min(12)),
            counts: Counts::new(2, 2),
            last: None,
        }
    }

    /// The guess for the next press.
    pub fn guess(&self) -> usize {
        self.guesser.guess()
    }

    /// How many presses the next guess looks back.
    pub fn memory(&self) -> usize {
        self.guesser.memory()
    }

    /// Takes a press, 0 or 1, and tells whether the guess was right.
    pub fn press(&mut self, choice: usize) -> bool {
        let choice = choice.min(1);
        if let Some(last) = self.last {
            self.counts.add(last, choice);
        }
        self.last = Some(choice);
        self.guesser.tell(choice)
    }

    /// How often each button followed each button.
    pub fn counts(&self) -> Vec<u32> {
        [self.counts.row(0), self.counts.row(1)].concat()
    }

    /// The share of button 1 after button 0 and after button 1, each with both ends of its range
    /// at 95%. They are NaN without a count.
    pub fn shares(&self) -> Vec<f64> {
        let shares = (0..2).map(|row| self.counts.share(row, 1, 0.95));
        shares
            .flat_map(|share| share.map_or([f64::NAN; 3], |s| [s.low, s.value, s.high]))
            .collect()
    }

    /// The chance that presses without a memory look at least like this.
    #[wasm_bindgen(js_name = pValue)]
    pub fn p_value(&self) -> f64 {
        self.counts.independence().p_value
    }
}

/// Repeats one experiment `times` times: record `length` steps of a chain with two states that
/// stays with the chance `stay`, and test it for a memory. Returns the p-values.
#[wasm_bindgen(js_name = memoryTests)]
pub fn memory_tests(stay: f64, length: usize, times: usize, seed: u32) -> Result<Vec<f64>, String> {
    let chances = vec![stay, 1.0 - stay, 1.0 - stay, stay];
    let chain = MarkovChain::new(2, chances).map_err(|e| e.to_string())?;
    let mut random = Pcg32::new(seed.into());
    let test = |_| {
        let start = usize::from(random.unit() < 0.5);
        let mut walk = vec![start];
        for i in 0..length.min(100_000) {
            walk.push(chain.jump(walk[i], &mut random));
        }
        Counts::of_walk(2, &walk).independence().p_value
    };
    Ok((0..times.min(10_000)).map(test).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_guessed_and_found() {
        let mut game = GuessGame::new(4);
        let right = (0..100).filter(|i| game.press(i % 2)).count();
        assert!(right > 90);
        assert_eq!(game.counts(), [0, 50, 49, 0]);
        assert!(game.p_value() < 1e-6);
        assert!(game.shares()[1] > 0.99 && game.shares()[4] < 0.01);
    }

    #[test]
    fn a_fair_coin_gives_a_false_alarm_in_5_of_100_cases() {
        let alarms = |stay| {
            let values = memory_tests(stay, 100, 2000, 7).unwrap();
            values.iter().filter(|p| **p < 0.05).count()
        };
        assert!((70..135).contains(&alarms(0.5)), "{}", alarms(0.5));
        assert!(alarms(0.7) > 1800);
        assert!(memory_tests(1.5, 10, 1, 0).is_err());
    }
}
