//! Bindings of `algorithms::optimization::kelly` for the page about the Kelly criterion.

use algorithms::optimization::kelly::{
    Crowd, KellyError, Outcome, best_share, break_even_share, growth, kelly_share, several_bets,
    win_or_lose,
};
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Some equal bets at the same time, which count as one bet with more outcomes.
#[wasm_bindgen]
pub struct KellyBet {
    outcomes: Vec<Outcome>,
}

#[wasm_bindgen]
impl KellyBet {
    /// `chance` is from 0 to 1, `payout` the gain for each unit staked, `count` at most 100.
    #[wasm_bindgen(constructor)]
    pub fn new(chance: f64, payout: f64, count: u32) -> Result<Self, String> {
        let outcomes = several_bets(chance, payout, count.min(100)).map_err(text)?;
        Ok(Self { outcomes })
    }

    /// The best share, the growth there, and the share above it without growth, or NaN.
    pub fn peak(&self) -> Result<Vec<f64>, String> {
        let best = best_share(&self.outcomes).map_err(text)?;
        let zero = break_even_share(&self.outcomes).map_err(text)?;
        let most = growth(&self.outcomes, best);
        Ok(vec![best, most, zero.unwrap_or(f64::NAN)])
    }

    /// Growth of the logarithm of the money per round.
    pub fn growth(&self, share: f64) -> f64 {
        growth(&self.outcomes, share.clamp(0.0, 1.0))
    }

    /// Logarithm of the factor by which the average money grows per round.
    #[wasm_bindgen(js_name = averageGrowth)]
    pub fn average_growth(&self, share: f64) -> f64 {
        let gains = self.outcomes.iter().map(|o| o.chance * o.gain);
        (share.clamp(0.0, 1.0) * gains.sum::<f64>()).ln_1p()
    }

    /// `count` points of the curve as share and growth.
    pub fn curve(&self, count: u32) -> Vec<f64> {
        let last = f64::from(count.max(2) - 1);
        (0..count.max(2))
            .map(|i| f64::from(i) / last)
            .flat_map(|share| [share, self.growth(share)])
            .collect()
    }
}

/// The Kelly share for one bet.
#[wasm_bindgen(js_name = kellyShare)]
pub fn share(chance: f64, payout: f64) -> f64 {
    kelly_share(chance, payout).min(1.0)
}

/// Real growth for each believed chance, if someone stakes `part` of the Kelly share for it.
#[wasm_bindgen(js_name = kellyGuesses)]
pub fn guesses(chance: f64, payout: f64, part: f64, count: u32) -> Vec<f64> {
    let bet = win_or_lose(chance, payout);
    let last = f64::from(count.max(2) - 1);
    (0..count.max(2))
        .map(|i| f64::from(i) / last)
        .flat_map(|guess| {
            let stake = (part * share(guess, payout)).clamp(0.0, 1.0);
            [guess, growth(&bet, stake)]
        })
        .collect()
}

/// Players who make the same bets and stake different shares.
#[wasm_bindgen]
pub struct KellyCrowd {
    crowd: Crowd,
}

#[wasm_bindgen]
impl KellyCrowd {
    #[wasm_bindgen(constructor)]
    pub fn new(
        chance: f64,
        payout: f64,
        shares: &[f64],
        players: usize,
        seed: u32,
    ) -> Result<Self, String> {
        if players > 100_000 || shares.len() > 10 {
            return Err(text(KellyError::Empty));
        }
        let crowd = Crowd::new(chance, payout, shares, players, seed.into()).map_err(text)?;
        Ok(Self { crowd })
    }

    pub fn play(&mut self) {
        self.crowd.play();
    }

    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> u32 {
        self.crowd.rounds()
    }

    /// Natural logarithms of the money: of the median, of the average, and of the first players.
    pub fn money(&self, group: usize, players: usize) -> Vec<f64> {
        let crowd = &self.crowd;
        let first = (0..players).map(|player| crowd.money(group, player));
        [crowd.quantile(group, 0.5), crowd.average(group)]
            .into_iter()
            .chain(first)
            .collect()
    }

    /// Part of the players with less than at the start, and part of those who had half or less.
    pub fn losers(&self, group: usize) -> Vec<f64> {
        vec![
            self.crowd.below_start(group),
            self.crowd.fell_to(group, 0.5),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slider_of_the_page_gives_numbers() {
        for chance in [0.01, 0.5, 0.99] {
            for payout in [0.1, 1.0, 10.0] {
                for count in [1, 20] {
                    let bet = KellyBet::new(chance, payout, count).unwrap();
                    let peak = bet.peak().unwrap();
                    let numbers = peak[0].is_finite() && peak[1].is_finite() && peak[1] >= 0.0;
                    assert!(numbers, "{chance} {payout} {count}: {peak:?}");
                    assert!(bet.average_growth(0.99).is_finite());
                    let curve = bet.curve(201);
                    // Only the stake of everything can end at minus infinity.
                    assert!(curve[..400].iter().all(|v| v.is_finite()));
                }
                let guesses = guesses(chance, payout, 0.5, 101);
                assert!(guesses.iter().all(|v| v.is_finite()));
            }
        }
        assert!(KellyBet::new(f64::NAN, 1.0, 1).is_err());
        assert!(KellyCrowd::new(0.5, 1.0, &[2.0], 10, 1).is_err());
    }

    #[test]
    fn the_example_of_the_page_is_true() {
        // 55 % is true and 62 % is believed. The full share shrinks and half of it grows.
        let real = win_or_lose(0.55, 1.0);
        let stake = share(0.62, 1.0);
        assert!((stake - 0.24).abs() < 1e-12);
        assert!(growth(&real, stake) < -0.004);
        assert!(growth(&real, 0.5 * stake) > 0.95 * growth(&real, 0.1));
    }
}
