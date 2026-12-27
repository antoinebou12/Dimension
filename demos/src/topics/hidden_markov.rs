//! Bindings of `algorithms::more_statistic::hidden_markov` for the page about hidden Markov models.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::hidden_markov::{HiddenMarkov, casino};
use algorithms::more_statistic::markov::MarkovChain;
use wasm_bindgen::prelude::*;

/// A casino that sometimes swaps a fair die (0) for a loaded one (1), and what someone who only
/// sees the numbers can know about it.
#[wasm_bindgen]
pub struct CasinoLab {
    truth: HiddenMarkov,
    model: HiddenMarkov,
    hidden: Vec<usize>,
    seen: Vec<usize>,
}

#[wasm_bindgen]
impl CasinoLab {
    /// `cheat` is the chance to take the loaded die, `stop` the one to put it back, and `six` the
    /// chance of a six with the loaded die. The first model is the truth.
    #[wasm_bindgen(constructor)]
    pub fn new(cheat: f64, stop: f64, six: f64, length: usize, seed: u32) -> Result<Self, String> {
        if [cheat, stop, six].iter().any(|p| !(0.0..=1.0).contains(p)) {
            return Err("a chance must be from 0 to 1".into());
        }
        let truth = casino(cheat, stop, six);
        let (hidden, seen) = truth.run(length.min(100_000), &mut Pcg32::new(seed.into()));
        Ok(Self {
            model: truth.clone(),
            truth,
            hidden,
            seen,
        })
    }

    /// The die behind each number.
    pub fn hidden(&self) -> Vec<u32> {
        self.hidden.iter().map(|&die| die as u32).collect()
    }

    /// The numbers from 1 to 6.
    pub fn numbers(&self) -> Vec<u32> {
        self.seen.iter().map(|&sign| sign as u32 + 1).collect()
    }

    /// The chance of the loaded die at each time, from the numbers up to there.
    #[wasm_bindgen(js_name = soFar)]
    pub fn so_far(&self) -> Vec<f64> {
        let belief = self.model.believe(&self.seen);
        belief.map_or_else(Vec::new, |b| {
            b.so_far.into_iter().skip(1).step_by(2).collect()
        })
    }

    /// The same from all numbers, also the later ones.
    #[wasm_bindgen(js_name = inHindsight)]
    pub fn in_hindsight(&self) -> Vec<f64> {
        let belief = self.model.believe(&self.seen);
        belief.map_or_else(Vec::new, |b| {
            b.in_hindsight.into_iter().skip(1).step_by(2).collect()
        })
    }

    /// The most likely sequence of dice.
    #[wasm_bindgen(js_name = bestStory)]
    pub fn best_story(&self) -> Vec<u32> {
        let story = self.model.best_story(&self.seen);
        story.map_or_else(Vec::new, |(story, _)| {
            story.into_iter().map(|die| die as u32).collect()
        })
    }

    /// Forgets the truth and starts with a rough guess: both dice are almost fair, and they change
    /// often.
    pub fn forget(&mut self, seed: u32) -> Result<(), String> {
        let mut random = Pcg32::new(seed.into());
        let mut shows = Vec::new();
        for _ in 0..2 {
            let row: Vec<f64> = (0..6).map(|_| 0.6 + 0.8 * random.unit()).collect();
            let sum: f64 = row.iter().sum();
            shows.extend(row.iter().map(|x| x / sum));
        }
        let chain = MarkovChain::new(2, vec![0.7, 0.3, 0.3, 0.7]).map_err(|e| e.to_string())?;
        self.model = HiddenMarkov::new(vec![0.5, 0.5], chain, shows).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Improves the model with the numbers, some times.
    pub fn learn(&mut self, times: u32) {
        for _ in 0..times {
            let Some(better) = self.model.learn(&self.seen) else {
                return;
            };
            self.model = better;
        }
    }

    /// The logarithm of the chance of all numbers, first with the model and then with the truth.
    #[wasm_bindgen(js_name = logChances)]
    pub fn log_chances(&self) -> Vec<f64> {
        let of = |model: &HiddenMarkov| {
            let belief = model.believe(&self.seen);
            belief.map_or(f64::NEG_INFINITY, |belief| belief.log_chance)
        };
        vec![of(&self.model), of(&self.truth)]
    }

    /// The chance to change the die and the chances of the six numbers, for each die of the model.
    pub fn model(&self) -> Vec<f64> {
        numbers_of(&self.model)
    }

    /// The same for the truth.
    pub fn truth(&self) -> Vec<f64> {
        numbers_of(&self.truth)
    }
}

fn numbers_of(model: &HiddenMarkov) -> Vec<f64> {
    let die = |k: usize| {
        let change = model.chain().row(k)[1 - k];
        std::iter::once(change).chain(model.shows(k).iter().copied())
    };
    (0..2).flat_map(die).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hindsight_is_right_more_often() {
        let lab = CasinoLab::new(0.05, 0.1, 0.5, 5000, 2).unwrap();
        let hidden = lab.hidden();
        let right = |belief: Vec<f64>| {
            let pairs = belief.iter().zip(&hidden);
            pairs.filter(|(p, die)| (**p > 0.5) == (**die == 1)).count()
        };
        let (now, later) = (right(lab.so_far()), right(lab.in_hindsight()));
        assert!(later > now && now > 3500, "{now} and {later}");
        assert_eq!(lab.best_story().len(), 5000);
        assert!(lab.numbers().iter().all(|n| (1..=6).contains(n)));
    }

    #[test]
    fn learning_explains_the_numbers_better_each_time() {
        let mut lab = CasinoLab::new(0.05, 0.1, 0.5, 3000, 4).unwrap();
        assert_eq!(lab.model(), lab.truth());
        lab.forget(1).unwrap();
        let mut last = lab.log_chances()[0];
        for _ in 0..60 {
            lab.learn(1);
            let now = lab.log_chances()[0];
            assert!(now >= last - 1e-9);
            last = now;
        }
        assert_eq!(lab.model().len(), 14);
        assert!(CasinoLab::new(2.0, 0.1, 0.5, 10, 0).is_err());
    }
}
