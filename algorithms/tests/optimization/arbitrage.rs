use algorithms::more_statistic::Pcg32;
use algorithms::optimization::arbitrage::{
    ArbitrageError, Pool, best_round_trip, equal_payout, find_loop, gain,
};

/// The highest product of all round trips, by trying every one.
fn best_gain(rates: &[f64], count: usize) -> f64 {
    fn extend(rates: &[f64], count: usize, path: &mut Vec<usize>, best: &mut f64) {
        if path.len() > 1 {
            *best = best.max(gain(rates, count, path));
        }
        // Each loop is tried from its smallest member only.
        for next in path[0] + 1..count {
            if !path.contains(&next) {
                path.push(next);
                extend(rates, count, path, best);
                path.pop();
            }
        }
    }
    let mut best = 0.0;
    for first in 0..count {
        extend(rates, count, &mut vec![first], &mut best);
    }
    best
}

/// Rates that agree with each other up to some percent, less a fee.
fn market(random: &mut Pcg32, count: usize, noise: f64, keep: f64) -> Vec<f64> {
    let worth: Vec<f64> = (0..count).map(|_| 0.1 + 10.0 * random.unit()).collect();
    let mut rates = vec![1.0; count * count];
    for a in 0..count {
        for b in a + 1..count {
            let rate = worth[a] / worth[b] * (1.0 + noise * (random.unit() - 0.5));
            rates[a * count + b] = rate * keep;
            rates[b * count + a] = keep / rate;
        }
    }
    rates
}

#[test]
fn finds_a_loop_exactly_when_there_is_one() {
    let mut random = Pcg32::new(11);
    let mut found = 0;
    for round in 0..300 {
        let count = 3 + round % 4;
        let rates = market(&mut random, count, 0.06, 0.99);
        let best = best_gain(&rates, count);
        let search = find_loop(&rates, count, round % count).unwrap();
        match search.pays {
            Some(path) => {
                found += 1;
                assert!(gain(&rates, count, &path) > 1.0);
                let mut once = path.clone();
                once.sort_unstable();
                once.dedup();
                assert_eq!(once.len(), path.len());
            }
            None => assert!(best <= 1.0 + 1e-9, "missed a loop with {best}"),
        }
    }
    // Both cases happen often enough to mean something.
    assert!((50..250).contains(&found), "{found}");
}

#[test]
fn without_a_loop_it_finds_the_best_ways() {
    let mut random = Pcg32::new(2);
    let rates = market(&mut random, 5, 0.0, 0.99);
    let search = find_loop(&rates, 5, 0).unwrap();
    assert_eq!(search.pays, None);
    // Prices that agree make the direct trade the best one, because it pays the fee only once.
    for (to, direct) in rates.iter().enumerate().take(5).skip(1) {
        let last = search.improvements.iter().rfind(|step| step.to == to);
        assert!(((-last.unwrap().length).exp() - direct).abs() < 1e-9 * direct);
    }
}

#[test]
fn pairs_that_nobody_trades_are_left_out() {
    // 0 → 1 → 2 → 3 → 0 is the only loop.
    let mut rates = vec![0.0; 16];
    for (from, rate) in [2.0, 2.0, 0.5, 0.6].into_iter().enumerate() {
        rates[from * 4 + (from + 1) % 4] = rate;
    }
    let path = find_loop(&rates, 4, 0).unwrap().pays.unwrap();
    assert_eq!(path.len(), 4);
    assert!((gain(&rates, 4, &path) - 1.2).abs() < 1e-12);
    rates[12] = 0.4;
    assert_eq!(find_loop(&rates, 4, 0).unwrap().pays, None);
}

#[test]
fn no_other_amount_earns_more() {
    let mut random = Pcg32::new(4);
    for _ in 0..50 {
        let mut worth = [1.0, 0.0, 0.0, 0.0];
        worth[1..].fill_with(|| 0.2 + 5.0 * random.unit());
        let depth = 10.0 + 1000.0 * random.unit();
        let pools: Vec<Pool> = (0..4)
            .map(|i| Pool {
                paid: depth / worth[i],
                got: depth / worth[(i + 1) % 4] * (1.0 + 0.1 * random.unit()),
            })
            .collect();
        let keep = 0.98 + 0.02 * random.unit();
        let profit = |amount: f64| {
            let mut pools = pools.clone();
            pools.iter_mut().fold(amount, |x, pool| pool.trade(x, keep)) - amount
        };
        let Some(best) = best_round_trip(&pools, keep).unwrap() else {
            assert!(profit(1e-3) <= 0.0 && profit(1.0) <= 0.0);
            continue;
        };
        assert!((profit(best.amount) - best.profit).abs() < 1e-9 * depth);
        for factor in [0.1, 0.9, 0.99, 1.01, 1.1, 3.0] {
            assert!(profit(factor * best.amount) <= best.profit + 1e-12 * depth);
        }
        // Afterwards, a tiny round trip brings back what it cost.
        let mut after = pools.clone();
        after
            .iter_mut()
            .fold(best.amount, |x, pool| pool.trade(x, keep));
        let product: f64 = after.iter().map(|pool| keep * pool.rate()).product();
        assert!(product <= 1.0 + 1e-9);
    }
}

#[test]
fn a_pool_keeps_its_product() {
    let mut pool = Pool {
        paid: 400.0,
        got: 100.0,
    };
    let out = pool.trade(100.0, 1.0);
    assert!((out - 20.0).abs() < 1e-12);
    assert!((pool.paid * pool.got - 40_000.0).abs() < 1e-9);
    // With a fee, the pool grows. Even a huge amount cannot empty it.
    pool.trade(1e9, 0.99);
    assert!(pool.paid * pool.got > 40_000.0 && pool.got > 0.0);
}

#[test]
fn equal_payouts_are_equal() {
    let odds = [2.1, 3.9, 4.6];
    let stakes = equal_payout(&odds).unwrap();
    assert!((stakes.shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    for (share, odds) in stakes.shares.iter().zip(odds) {
        assert!((share * odds - stakes.returns).abs() < 1e-12);
    }
    // 1/2.1 + 1/3.9 + 1/4.6 = 0.9500 is less than 1.
    assert!((stakes.returns - 1.0526).abs() < 1e-3);
    assert!(equal_payout(&[1.9, 1.9]).unwrap().returns < 1.0);
}

#[test]
fn wrong_input_is_an_error() {
    assert_eq!(find_loop(&[1.0; 5], 2, 0), Err(ArbitrageError::Size));
    assert_eq!(find_loop(&[1.0; 4], 2, 2), Err(ArbitrageError::Size));
    assert_eq!(find_loop(&[], 0, 0), Err(ArbitrageError::Size));
    assert_eq!(
        find_loop(&[1.0, f64::NAN, 1.0, 1.0], 2, 0),
        Err(ArbitrageError::Value)
    );
    let empty = [Pool {
        paid: 0.0,
        got: 1.0,
    }];
    assert_eq!(best_round_trip(&empty, 1.0), Err(ArbitrageError::Value));
    assert!(equal_payout(&[]).is_err() && equal_payout(&[2.0, 0.0]).is_err());
}
