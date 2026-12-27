//! Arbitrage: a round trip through prices that ends with more than it started.
//!
//! Exchange rates are a graph. Each currency is a point, and each rate is an arrow that multiplies
//! the money. A loop pays if the product of its rates is above 1. The number `−ln(rate)` turns
//! products into sums, so a loop that pays is a loop with a negative length. The algorithm of
//! Bellman and Ford finds one: it looks for the shortest ways from a start and notes the last trade
//! of each. If these notes lead around in a circle, the circle has a negative length. For `n`
//! currencies this costs O(n³), and O(n⁴) with the check after each improvement.
//!
//! A trade also moves the price. In a pool with two currencies and a fixed product of the amounts,
//! a whole round trip is a fraction of two straight lines, and the best amount has a formula.
//!
//! Sources:
//! - R. Sedgewick and K. Wayne, "Algorithms", 4th edition, 2011, section 4.4, for rates as a graph
//!   and the search for a negative loop.
//! - G. Angeris and others, "An Analysis of Uniswap Markets", 2019, section 2, for pools with a
//!   fixed product and a fee.

use std::error::Error;
use std::fmt;

/// Prices that cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArbitrageError {
    /// The table of rates is not square, or the start is not in it.
    Size,
    /// A rate, an amount or odds are negative, infinite or not a number.
    Value,
}

impl fmt::Display for ArbitrageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Size => "the table must have a row and a column for each currency",
            Self::Value => "prices and amounts must be positive numbers",
        })
    }
}

impl Error for ArbitrageError {}

/// A better way to a currency that the search has found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Improvement {
    /// Round of the search, from 1.
    pub round: usize,
    /// The last trade of the way.
    pub from: usize,
    /// The currency that is now cheaper to reach.
    pub to: usize,
    /// Length of the way, the sum of `−ln(rate)`. One unit at the start becomes `exp(−length)`.
    pub length: f64,
}

/// What the search has found.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// Every improvement, in the order in which they happened. The last one closes the loop, if
    /// there is one.
    pub improvements: Vec<Improvement>,
    /// Currencies of a loop that pays, each once and in the order of the trades.
    pub pays: Option<Vec<usize>>,
}

/// Differences below this are rounding, not money.
const ROUNDING: f64 = 1e-12;

/// Looks for a round trip that pays, with the algorithm of Bellman and Ford.
///
/// `rates[from * count + to]` tells how much of `to` one unit of `from` buys, after all fees. A
/// rate of 0 means that nobody trades this pair. The search finds a loop if there is one that the
/// start can reach. It stops at the first one, and others may pay more.
///
/// # Errors
/// [`ArbitrageError`] if the table has the wrong size or a rate is negative or not a number.
///
/// # Examples
/// ```
/// use algorithms::optimization::arbitrage::{find_loop, gain};
///
/// // 1 acorn buys 2 buttons, 1 button buys 3 corks, and 5 corks buy 1 acorn.
/// let rates = [1.0, 2.0, 0.0,   0.0, 1.0, 3.0,   0.2, 0.0, 1.0];
/// let round_trip = find_loop(&rates, 3, 0)?.pays.expect("2 · 3 · 0.2 is more than 1");
/// assert!((gain(&rates, 3, &round_trip) - 1.2).abs() < 1e-12);
/// # Ok::<(), algorithms::optimization::arbitrage::ArbitrageError>(())
/// ```
pub fn find_loop(rates: &[f64], count: usize, start: usize) -> Result<Search, ArbitrageError> {
    if Some(rates.len()) != count.checked_mul(count) || start >= count {
        return Err(ArbitrageError::Size);
    }
    if !rates.iter().all(|rate| rate.is_finite() && *rate >= 0.0) {
        return Err(ArbitrageError::Value);
    }
    let mut length = vec![f64::INFINITY; count];
    // The last trade on the best way to each currency starts here.
    let mut before = vec![None; count];
    length[start] = 0.0;
    let mut improvements = Vec::new();
    // Without a loop that pays, no way has more than `count - 1` trades, so round `count` finds
    // nothing better.
    for round in 1..=count {
        let known = improvements.len();
        for from in 0..count {
            for to in (0..count).filter(|&to| to != from) {
                let way = length[from] - rates[from * count + to].ln();
                if way >= length[to] - ROUNDING || way == f64::INFINITY {
                    continue;
                }
                length[to] = way;
                before[to] = Some(from);
                improvements.push(Improvement {
                    round,
                    from,
                    to,
                    length: way,
                });
                let pays = walk_back(&before, to);
                if pays.is_some() {
                    return Ok(Search { improvements, pays });
                }
            }
        }
        if improvements.len() == known {
            break;
        }
    }
    Ok(Search {
        improvements,
        pays: None,
    })
}

/// Follows the best ways backwards. If this leads to `end` again, the loop between them pays.
fn walk_back(before: &[Option<usize>], end: usize) -> Option<Vec<usize>> {
    let mut round_trip = vec![end];
    let mut at = before[end]?;
    while at != end {
        round_trip.push(at);
        at = before[at]?;
    }
    round_trip.reverse();
    Some(round_trip)
}

/// What one unit becomes on a round trip: the product of its rates.
///
/// # Panics
/// If a currency of the loop is not in the table.
#[must_use]
pub fn gain(rates: &[f64], count: usize, round_trip: &[usize]) -> f64 {
    let next = round_trip.iter().cycle().skip(1);
    let trades = round_trip.iter().zip(next);
    trades.map(|(from, to)| rates[from * count + to]).product()
}

/// Two currencies in one pot. Anybody can put some of one in and take some of the other out.
///
/// The rule of the pool is that the product of both amounts stays the same. Who takes a lot makes
/// the rest expensive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pool {
    /// Amount of the currency that the trader pays.
    pub paid: f64,
    /// Amount of the currency that the trader gets.
    pub got: f64,
}

impl Pool {
    /// Price for a tiny trade without a fee.
    #[must_use]
    pub fn rate(&self) -> f64 {
        self.got / self.paid
    }

    /// Puts `amount` in and returns what comes out.
    ///
    /// Of each payment, only the part `keep` counts, for example 0.997 with a fee of 0.3 %. The
    /// fee stays in the pool.
    pub fn trade(&mut self, amount: f64, keep: f64) -> f64 {
        let counts = keep * amount;
        let out = self.got * counts / (self.paid + counts);
        self.paid += amount;
        self.got -= out;
        out
    }
}

/// The best amount for one round trip, and what it earns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundTrip {
    /// Amount to start with.
    pub amount: f64,
    /// What comes back on top of the amount.
    pub profit: f64,
}

/// Finds the amount that earns the most on a round trip through pools.
///
/// `pools` are in the order of the trades, each seen from the side of the trader. `None` if every
/// amount loses.
///
/// A trade turns `x` into `got · keep · x / (paid + keep · x)`. A second trade after it has the
/// form `a · x / (b + c · x)` again, and so has the whole loop. The profit is this minus `x`, and
/// its slope is zero at `x = (√(a · b) − b) / c`.
///
/// # Errors
/// [`ArbitrageError::Value`] if a pool is empty or `keep` is not between 0 and 1.
///
/// # Examples
/// ```
/// use algorithms::optimization::arbitrage::{Pool, best_round_trip};
///
/// let mut pools = [(100.0, 220.0), (200.0, 200.0), (200.0, 100.0)]
///     .map(|(paid, got)| Pool { paid, got });
/// let best = best_round_trip(&pools, 1.0)?.expect("2.2 · 1 · 0.5 is more than 1");
/// let back = pools.iter_mut().fold(best.amount, |x, pool| pool.trade(x, 1.0));
/// assert!((back - best.amount - best.profit).abs() < 1e-9);
/// // The trade has moved the prices, and now the loop pays nothing.
/// assert!(best_round_trip(&pools, 1.0)?.is_none_or(|next| next.profit < 1e-9));
/// # Ok::<(), algorithms::optimization::arbitrage::ArbitrageError>(())
/// ```
pub fn best_round_trip(pools: &[Pool], keep: f64) -> Result<Option<RoundTrip>, ArbitrageError> {
    let filled = |amount: f64| amount.is_finite() && amount > 0.0;
    let all = pools.iter();
    if !all
        .clone()
        .all(|pool| filled(pool.paid) && filled(pool.got))
        || !(0.0..=1.0).contains(&keep)
    {
        return Err(ArbitrageError::Value);
    }
    // The loop gives a · x / (b + c · x). At first it does nothing. After each pool, all three are
    // divided by the same number, so that long loops do not overflow.
    let [a, b, c] = all.fold([1.0, 1.0, 0.0], |[a, b, c], pool| {
        let out = keep * pool.got * a / pool.paid;
        [out, b, c + keep * a / pool.paid]
    });
    if a <= b {
        return Ok(None);
    }
    Ok(Some(RoundTrip {
        amount: ((a * b).sqrt() - b) / c,
        profit: (a.sqrt() - b.sqrt()).powi(2) / c,
    }))
}

/// Stakes on every outcome of an event, so that each of them pays the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Stakes {
    /// Part of the money for each outcome. All parts sum to 1.
    pub shares: Vec<f64>,
    /// What comes back for each unit of money, whatever happens. Above 1 this is a sure win.
    pub returns: f64,
}

/// Splits money over all outcomes of an event, of which exactly one happens.
///
/// `odds[i]` is what one unit on outcome `i` pays if it happens, with the stake. Odds of 4 mean a
/// chance of 1/4 if the bet is fair. If these chances sum to less than 1, the bets together win.
///
/// # Errors
/// [`ArbitrageError::Value`] if there are no odds, or some are not positive.
///
/// # Examples
/// ```
/// use algorithms::optimization::arbitrage::equal_payout;
///
/// // 1/2.5 + 1/2 = 0.9 is less than 1.
/// let stakes = equal_payout(&[2.5, 2.0])?;
/// assert!((stakes.returns - 1.0 / 0.9).abs() < 1e-12);
/// assert!((stakes.shares[0] * 2.5 - stakes.shares[1] * 2.0).abs() < 1e-12);
/// # Ok::<(), algorithms::optimization::arbitrage::ArbitrageError>(())
/// ```
pub fn equal_payout(odds: &[f64]) -> Result<Stakes, ArbitrageError> {
    if odds.is_empty() || !odds.iter().all(|odds| odds.is_finite() && *odds > 0.0) {
        return Err(ArbitrageError::Value);
    }
    let sum: f64 = odds.iter().map(|odds| 1.0 / odds).sum();
    Ok(Stakes {
        shares: odds.iter().map(|odds| 1.0 / odds / sum).collect(),
        returns: 1.0 / sum,
    })
}
