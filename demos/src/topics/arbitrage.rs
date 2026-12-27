//! Bindings of `algorithms::optimization::arbitrage` for the arbitrage page.

use algorithms::optimization::arbitrage::{Pool, best_round_trip, equal_payout, find_loop, gain};
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Pools for each pair of a few made-up currencies.
#[wasm_bindgen]
pub struct ArbitrageMarket {
    count: usize,
    /// Amounts of both currencies in the pool of each pair, at `a * count + b` for `a < b`.
    pools: Vec<[f64; 2]>,
    /// The square root of the product of the amounts in each pool.
    depth: f64,
}

#[wasm_bindgen]
impl ArbitrageMarket {
    /// `worth` is the value of each currency. All prices agree at first. A pool holds currency for
    /// `depth` units of value on each side.
    #[wasm_bindgen(constructor)]
    pub fn new(worth: &[f64], depth: f64) -> Result<Self, String> {
        let count = worth.len();
        let good = |v: &f64| v.is_finite() && *v > 0.0;
        if !(2..=8).contains(&count) || !worth.iter().all(good) || !good(&depth) {
            return Err("the market needs two to eight currencies with a value".into());
        }
        let mut market = Self {
            count,
            pools: vec![[1.0, 1.0]; count * count],
            depth,
        };
        for a in 0..count {
            for b in a + 1..count {
                market.pools[a * count + b] = [depth / worth[a], depth / worth[b]];
            }
        }
        Ok(market)
    }

    /// Changes what one unit of `a` buys of `b`, and keeps the product of the amounts.
    #[wasm_bindgen(js_name = setRate)]
    pub fn set_rate(&mut self, a: usize, b: usize, rate: f64) -> Result<(), String> {
        if a >= b || b >= self.count || !(rate.is_finite() && rate > 0.0) {
            return Err("no such pair".into());
        }
        let pool = &mut self.pools[a * self.count + b];
        let size = (pool[0] * pool[1]).sqrt();
        *pool = [size / rate.sqrt(), size * rate.sqrt()];
        Ok(())
    }

    fn pool(&self, from: usize, to: usize) -> Pool {
        let [a, b] = self.pools[from.min(to) * self.count + from.max(to)];
        let (paid, got) = if from < to { (a, b) } else { (b, a) };
        Pool { paid, got }
    }

    fn pools(&self, path: &[usize]) -> Result<Vec<Pool>, String> {
        let next = path.iter().cycle().skip(1);
        let pairs = path.iter().zip(next);
        if path.len() < 2
            || pairs
                .clone()
                .any(|(a, b)| a == b || a.max(b) >= &self.count)
        {
            return Err("this is not a round trip".into());
        }
        Ok(pairs.map(|(&a, &b)| self.pool(a, b)).collect())
    }

    /// What one unit of each currency buys of each other one in a tiny trade, after the fee.
    pub fn rates(&self, fee: f64) -> Vec<f64> {
        let count = self.count;
        (0..count * count)
            .map(|i| match (i / count, i % count) {
                (a, b) if a == b => 1.0,
                (a, b) => (1.0 - fee) * self.pool(a, b).rate(),
            })
            .collect()
    }

    /// Looks for a loop from the first currency.
    pub fn search(&self, fee: f64) -> Result<ArbitrageSearch, String> {
        let rates = self.rates(fee);
        let search = find_loop(&rates, self.count, 0).map_err(text)?;
        let mut path = search.pays.unwrap_or_default();
        // The same loop looks the same if it starts at its first currency.
        if let Some(first) = (0..path.len()).min_by_key(|&i| path[i]) {
            path.rotate_left(first);
        }
        let improvements = search.improvements.iter().flat_map(|step| {
            [
                step.round as f64,
                step.from as f64,
                step.to as f64,
                step.length,
            ]
        });
        Ok(ArbitrageSearch {
            improvements: improvements.collect(),
            gain: if path.is_empty() {
                1.0
            } else {
                gain(&rates, self.count, &path)
            },
            path,
        })
    }

    /// The best amount for a round trip and its profit, or two zeros if every amount loses.
    pub fn best(&self, path: &[usize], fee: f64) -> Result<Vec<f64>, String> {
        let best = best_round_trip(&self.pools(path)?, 1.0 - fee).map_err(text)?;
        Ok(best.map_or(vec![0.0, 0.0], |best| vec![best.amount, best.profit]))
    }

    /// Profit of a round trip for amounts from 0 to `most`, as amount and profit.
    pub fn profits(
        &self,
        path: &[usize],
        fee: f64,
        most: f64,
        count: u32,
    ) -> Result<Vec<f64>, String> {
        let pools = self.pools(path)?;
        let last = f64::from(count.max(2) - 1);
        let amounts = (0..count.max(2)).map(|i| most * f64::from(i) / last);
        Ok(amounts
            .flat_map(|amount| {
                let mut pools = pools.clone();
                let back = pools
                    .iter_mut()
                    .fold(amount, |x, pool| pool.trade(x, 1.0 - fee));
                [amount, back - amount]
            })
            .collect())
    }

    /// Goes around once and moves the prices. Returns the amount after each trade.
    pub fn trade(&mut self, path: &[usize], amount: f64, fee: f64) -> Result<Vec<f64>, String> {
        if !(amount.is_finite() && amount >= 0.0) {
            return Err("the amount must not be negative".into());
        }
        let mut pools = self.pools(path)?;
        let mut money = amount;
        let mut steps = vec![amount];
        for (i, pool) in pools.iter_mut().enumerate() {
            money = pool.trade(money, 1.0 - fee);
            steps.push(money);
            let (from, to) = (path[i], path[(i + 1) % path.len()]);
            self.pools[from.min(to) * self.count + from.max(to)] = if from < to {
                [pool.paid, pool.got]
            } else {
                [pool.got, pool.paid]
            };
        }
        Ok(steps)
    }

    #[wasm_bindgen(getter)]
    pub fn depth(&self) -> f64 {
        self.depth
    }
}

/// What the search did, and the loop that it found.
#[wasm_bindgen]
pub struct ArbitrageSearch {
    improvements: Vec<f64>,
    path: Vec<usize>,
    gain: f64,
}

#[wasm_bindgen]
impl ArbitrageSearch {
    /// Four numbers for each improvement: round, from, to, and the length of the way.
    pub fn improvements(&self) -> Vec<f64> {
        self.improvements.clone()
    }

    /// The currencies of the loop, or nothing.
    pub fn path(&self) -> Vec<usize> {
        self.path.clone()
    }

    /// What one unit becomes in the loop.
    #[wasm_bindgen(getter)]
    pub fn gain(&self) -> f64 {
        self.gain
    }
}

/// Splits money over all outcomes. `odds` has one line for each shop and `outcomes` numbers per line.
///
/// Returns what comes back for each unit of money, then the share of the money for each outcome,
/// and then the shop with the best odds for each outcome.
#[wasm_bindgen(js_name = arbitrageStakes)]
pub fn stakes(odds: &[f64], outcomes: usize) -> Result<Vec<f64>, String> {
    if outcomes == 0 || odds.is_empty() || !odds.len().is_multiple_of(outcomes) {
        return Err("each shop needs odds for each outcome".into());
    }
    let shops = odds.len() / outcomes;
    let best: Vec<usize> = (0..outcomes)
        .map(|outcome| {
            let at = |shop: usize| odds[shop * outcomes + outcome];
            // The first shop wins a tie.
            (1..shops).fold(
                0,
                |best, shop| if at(shop) > at(best) { shop } else { best },
            )
        })
        .collect();
    let chosen = best.iter().enumerate();
    let chosen: Vec<f64> = chosen
        .map(|(outcome, shop)| odds[shop * outcomes + outcome])
        .collect();
    let stakes = equal_payout(&chosen).map_err(text)?;
    let shops = best.iter().map(|&shop| shop as f64);
    Ok([stakes.returns]
        .into_iter()
        .chain(stakes.shares)
        .chain(shops)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four currencies of the page.
    const WORTH: [f64; 4] = [1.0, 0.5, 0.25, 0.2];

    #[test]
    fn trades_end_every_loop() {
        for fee in [0.0, 0.002, 0.03] {
            let mut market = ArbitrageMarket::new(&WORTH, 1000.0).unwrap();
            let mut rate = 0.8;
            for (a, x) in WORTH.into_iter().enumerate() {
                for (b, y) in WORTH.into_iter().enumerate().skip(a + 1) {
                    market.set_rate(a, b, rate * x / y).unwrap();
                    rate = 2.05 - rate;
                }
            }
            let mut trades = 0;
            loop {
                let search = market.search(fee).unwrap();
                if search.gain < 1.0 + 1e-4 {
                    break;
                }
                let best = market.best(&search.path, fee).unwrap();
                assert!(best[0] > 0.0 && best[1] > 0.0);
                let steps = market.trade(&search.path, best[0], fee).unwrap();
                assert!((steps.last().unwrap() - best[0] - best[1]).abs() < 1e-6);
                trades += 1;
                assert!(trades < 200, "no end with a fee of {fee}");
            }
            assert!(market.rates(fee).iter().all(|v| v.is_finite() && *v > 0.0));
        }
    }

    #[test]
    fn stakes_take_the_best_odds() {
        // The odds of the page. Each shop alone earns, and both together lose.
        let odds = [2.3, 3.3, 3.1, 1.95, 3.6, 4.1];
        let both = stakes(&odds, 3).unwrap();
        assert_eq!(both[4..], [0.0, 1.0, 1.0]);
        assert!((both[0] - 1.0455).abs() < 1e-3);
        for shop in [&odds[..3], &odds[3..]] {
            assert!(stakes(shop, 3).unwrap()[0] < 1.0);
        }
        assert!(stakes(&odds, 4).is_err() && stakes(&[], 3).is_err());
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(ArbitrageMarket::new(&[1.0], 1.0).is_err());
        assert!(ArbitrageMarket::new(&[1.0, f64::NAN], 1.0).is_err());
        let mut market = ArbitrageMarket::new(&WORTH, 1000.0).unwrap();
        assert!(market.set_rate(1, 0, 1.0).is_err() && market.set_rate(0, 9, 1.0).is_err());
        assert!(market.best(&[0, 0], 0.0).is_err() && market.best(&[0, 7], 0.0).is_err());
        assert!(market.trade(&[0, 1, 2], -1.0, 0.0).is_err());
        assert!(market.search(2.0).is_err());
    }
}
