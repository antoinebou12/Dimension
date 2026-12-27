//! The Kelly criterion: which share of your money to risk on a bet that is in your favor.
//!
//! Players who always bet the same share of their money multiply it with each bet, by one number
//! for a win and by a smaller one for a loss. The logarithm turns the products into sums.
//! After many bets, the logarithm of the money has therefore grown by about the same amount per
//! bet, and the Kelly share makes this amount as large as possible. The average money says little
//! here, because a few very lucky players carry it.
//!
//! The growth is a curve that bends down everywhere, so it has one peak. Newton's method with a
//! fence around it finds the peak in a few steps, for any list of outcomes.
//!
//! Sources:
//! - J. L. Kelly, "A New Interpretation of Information Rate", Bell System Technical Journal, 1956,
//!   for the growth rate and for bets at even odds.
//! - E. O. Thorp, "The Kelly Criterion in Blackjack, Sports Betting, and the Stock Market", 2006,
//!   section 2, for uneven payouts and for the share at which the growth is zero.

use crate::more_statistic::Pcg32;
use std::error::Error;
use std::fmt;

/// A bet that does not make sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KellyError {
    /// A chance is not between 0 and 1, or the chances of all outcomes do not sum to 1.
    Chance,
    /// A payout is not positive, or an outcome takes more than what was staked.
    Payout,
    /// A share is not between 0 and 1.
    Share,
    /// There are no players or no bets.
    Empty,
}

impl fmt::Display for KellyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Chance => "the chances must lie between 0 and 1 and sum to 1",
            Self::Payout => "a payout must be positive, and nobody loses more than the stake",
            Self::Share => "a share must lie between 0 and 1",
            Self::Empty => "there must be at least one player and one bet",
        })
    }
}

impl Error for KellyError {}

/// The Kelly share `p − q / b` for a bet that wins with chance `p`, and loses with `q = 1 − p`.
///
/// The payout `b` is the gain for each unit staked, so 1 doubles the stake. A bet without an edge
/// gives a share of 0.
///
/// # Examples
/// ```
/// use algorithms::optimization::kelly::kelly_share;
///
/// // A coin that lands on your side in 60 % of all throws, and pays as much as you stake.
/// assert!((kelly_share(0.6, 1.0) - 0.2).abs() < 1e-12);
/// assert_eq!(kelly_share(0.5, 1.0), 0.0);
/// ```
#[must_use]
pub fn kelly_share(chance: f64, payout: f64) -> f64 {
    (chance - (1.0 - chance) / payout).max(0.0)
}

/// One way in which a bet can end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// How likely it is, from 0 to 1.
    pub chance: f64,
    /// What each unit of the stake gains. A lost stake is −1.
    pub gain: f64,
}

/// The two outcomes of a bet that wins `payout` for each unit staked, or loses the stake.
#[must_use]
pub fn win_or_lose(chance: f64, payout: f64) -> [Outcome; 2] {
    [
        Outcome {
            chance,
            gain: payout,
        },
        Outcome {
            chance: 1.0 - chance,
            gain: -1.0,
        },
    ]
}

/// All outcomes of `count` equal bets at the same time, with the same stake on each.
///
/// Bets that do not know of each other win `k` times with the chance of the binomial distribution.
/// The gain counts for the sum of all stakes. Equal stakes are the best ones here: the bets are
/// alike and the growth bends down, so no uneven split can do better than the even one.
///
/// # Errors
/// [`KellyError`] if a number is out of range.
pub fn several_bets(chance: f64, payout: f64, count: u32) -> Result<Vec<Outcome>, KellyError> {
    if !(0.0..=1.0).contains(&chance) {
        return Err(KellyError::Chance);
    }
    if !(payout.is_finite() && payout > 0.0) {
        return Err(KellyError::Payout);
    }
    if count == 0 {
        return Err(KellyError::Empty);
    }
    // One bet after the other: k wins come from k wins before, or from k − 1 wins and one more.
    let mut chances = vec![0.0; count as usize + 1];
    chances[0] = 1.0;
    for bets in 1..chances.len() {
        for k in (0..=bets).rev() {
            let one_less = if k > 0 { chances[k - 1] } else { 0.0 };
            chances[k] = (1.0 - chance) * chances[k] + chance * one_less;
        }
    }
    let gain = |wins: usize| wins as f64 * (payout + 1.0) / f64::from(count) - 1.0;
    let outcomes = chances.iter().enumerate();
    Ok(outcomes
        .map(|(wins, &chance)| Outcome {
            chance,
            gain: gain(wins),
        })
        .collect())
}

/// Average growth of the logarithm of the money per bet, if `share` of the money is at stake.
///
/// `exp(growth · n)` is what a typical player has after many bets `n`. The result is −∞ if the
/// stake is everything and can be lost.
#[must_use]
pub fn growth(outcomes: &[Outcome], share: f64) -> f64 {
    let possible = outcomes.iter().filter(|outcome| outcome.chance > 0.0);
    possible
        .map(|outcome| outcome.chance * (share * outcome.gain).ln_1p())
        .sum()
}

/// The share between 0 and 1 with the highest growth, for any list of outcomes.
///
/// The slope of the growth falls all the way, so the peak is where it becomes zero. Newton's
/// method looks for this place. When it would leave the piece that must contain the peak, the
/// middle of the piece takes its place.
///
/// # Errors
/// [`KellyError`] if the chances do not sum to 1, or an outcome loses more than the stake.
///
/// # Examples
/// ```
/// use algorithms::optimization::kelly::{Outcome, best_share};
///
/// // A wheel that triples the stake, gives it back, or takes it.
/// let wheel = [(0.3, 2.0), (0.4, 0.0), (0.3, -1.0)];
/// let wheel = wheel.map(|(chance, gain)| Outcome { chance, gain });
/// assert!((best_share(&wheel)? - 0.25).abs() < 1e-9);
/// # Ok::<(), algorithms::optimization::kelly::KellyError>(())
/// ```
pub fn best_share(outcomes: &[Outcome]) -> Result<f64, KellyError> {
    let sum: f64 = outcomes.iter().map(|outcome| outcome.chance).sum();
    if outcomes.iter().any(|o| !(0.0..=1.0).contains(&o.chance)) || (sum - 1.0).abs() > 1e-9 {
        return Err(KellyError::Chance);
    }
    if !outcomes
        .iter()
        .all(|o| o.gain.is_finite() && o.gain >= -1.0)
    {
        return Err(KellyError::Payout);
    }
    // Slope of the growth, and how fast the slope falls.
    let slope = |share: f64| {
        let possible = outcomes.iter().filter(|outcome| outcome.chance > 0.0);
        possible.fold([0.0, 0.0], |[slope, bend], outcome| {
            let pull = outcome.gain / (1.0 + share * outcome.gain);
            [
                slope + outcome.chance * pull,
                bend + outcome.chance * pull * pull,
            ]
        })
    };
    // An edge that is this small is only the rounding of a fair bet.
    if slope(0.0)[0] <= 1e-12 {
        return Ok(0.0);
    }
    let [mut low, mut high] = [0.0, 1.0];
    if slope(high)[0] >= 0.0 {
        return Ok(1.0);
    }
    let mut share = 0.5;
    for _ in 0..100 {
        let [rise, bend] = slope(share);
        if rise > 0.0 {
            low = share;
        } else {
            high = share;
        }
        let jump = share + rise / bend;
        let next = if jump > low && jump < high {
            jump
        } else {
            0.5 * (low + high)
        };
        // The second check ends the search when no number is left between the two ends.
        if (next - share).abs() < 1e-15 || next <= low || next >= high {
            break;
        }
        share = next;
    }
    Ok(share)
}

/// The share above the best one at which the growth has fallen to zero.
///
/// Players who stake more end up with almost nothing, although each bet is in their favor.
/// `None` if there is no such share, because the bet has no edge or cannot take everything.
///
/// # Errors
/// [`KellyError`] if the outcomes are not a bet, as in [`best_share`].
pub fn break_even_share(outcomes: &[Outcome]) -> Result<Option<f64>, KellyError> {
    let best = best_share(outcomes)?;
    let [mut low, mut high] = [best, 1.0];
    if best == 0.0 || growth(outcomes, high) >= 0.0 {
        return Ok(None);
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if growth(outcomes, middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(Some(0.5 * (low + high)))
}

/// Players who always stake the same share.
#[derive(Debug, Clone)]
struct Group {
    /// Added to the logarithm of the money by a win, and by a loss.
    win: f64,
    loss: f64,
    /// The lowest logarithm that each player ever had.
    lowest: Vec<f64>,
}

impl Group {
    /// The order of wins and losses does not matter, only how many there were.
    fn money(&self, wins: u32, rounds: u32) -> f64 {
        let losses = rounds - wins;
        // Nobody loses here if there was no loss, also when a loss takes everything.
        let lost = if losses == 0 {
            0.0
        } else {
            f64::from(losses) * self.loss
        };
        f64::from(wins) * self.win + lost
    }
}

/// Many players who make the same bet again and again, in groups with different stakes.
///
/// Player 7 of each group sees the same wins and losses, so only the stakes differ. All amounts of
/// money are natural logarithms and compare to the start: 0 is what a player started with, and −∞
/// is nothing at all.
#[derive(Debug, Clone)]
pub struct Crowd {
    chance: f64,
    rounds: u32,
    wins: Vec<u32>,
    groups: Vec<Group>,
    random: Pcg32,
}

impl Crowd {
    /// Puts `players` in each group. Each group stakes one of the `shares`.
    ///
    /// # Errors
    /// [`KellyError`] if a number is out of range or there are no players.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::kelly::Crowd;
    ///
    /// // The Kelly share for this coin is 0.2. The second group stakes twice as much.
    /// let mut crowd = Crowd::new(0.6, 1.0, &[0.2, 0.4], 1000, 1)?;
    /// for _ in 0..200 {
    ///     crowd.play();
    /// }
    /// // The typical player of the first group has a lot more, but the average says the opposite.
    /// assert!(crowd.quantile(0, 0.5) > crowd.quantile(1, 0.5) + 2.0);
    /// assert!(crowd.average(0) < crowd.average(1));
    /// # Ok::<(), algorithms::optimization::kelly::KellyError>(())
    /// ```
    pub fn new(
        chance: f64,
        payout: f64,
        shares: &[f64],
        players: usize,
        seed: u64,
    ) -> Result<Self, KellyError> {
        if !(0.0..=1.0).contains(&chance) {
            return Err(KellyError::Chance);
        }
        if !(payout.is_finite() && payout > 0.0) {
            return Err(KellyError::Payout);
        }
        if shares.iter().any(|share| !(0.0..=1.0).contains(share)) {
            return Err(KellyError::Share);
        }
        if players == 0 || shares.is_empty() {
            return Err(KellyError::Empty);
        }
        let groups = shares.iter().map(|&share| Group {
            win: (share * payout).ln_1p(),
            loss: (-share).ln_1p(),
            lowest: vec![0.0; players],
        });
        Ok(Self {
            chance,
            rounds: 0,
            wins: vec![0; players],
            groups: groups.collect(),
            random: Pcg32::new(seed),
        })
    }

    /// Everybody makes one more bet.
    pub fn play(&mut self) {
        self.rounds += 1;
        for (player, wins) in self.wins.iter_mut().enumerate() {
            let won = self.random.unit() < self.chance;
            *wins += u32::from(won);
            if !won {
                for group in &mut self.groups {
                    let money = group.money(*wins, self.rounds);
                    group.lowest[player] = group.lowest[player].min(money);
                }
            }
        }
    }

    /// Bets that everybody has made.
    #[must_use]
    pub fn rounds(&self) -> u32 {
        self.rounds
    }

    /// The money of one player.
    ///
    /// # Panics
    /// If there is no such group or player, as in the functions below.
    #[must_use]
    pub fn money(&self, group: usize, player: usize) -> f64 {
        self.groups[group].money(self.wins[player], self.rounds)
    }

    /// The money that a part `q` of the group does not exceed. The median has `q` = 0.5.
    #[must_use]
    pub fn quantile(&self, group: usize, q: f64) -> f64 {
        // More wins are more money in each group, so the wins alone give the order.
        let mut wins = self.wins.clone();
        let place = (q.clamp(0.0, 1.0) * (wins.len() - 1) as f64).round() as usize;
        let (_, &mut wins, _) = wins.select_nth_unstable(place);
        self.groups[group].money(wins, self.rounds)
    }

    /// Logarithm of the average money of a group.
    #[must_use]
    pub fn average(&self, group: usize) -> f64 {
        let all = (0..self.wins.len()).map(|player| self.money(group, player));
        let most = all.clone().fold(f64::NEG_INFINITY, f64::max);
        if most == f64::NEG_INFINITY {
            return most;
        }
        // Compared to the richest player, so that nothing is too large for a number.
        let sum: f64 = all.map(|money| (money - most).exp()).sum();
        most + (sum / self.wins.len() as f64).ln()
    }

    /// Part of the group that has less than at the start.
    #[must_use]
    pub fn below_start(&self, group: usize) -> f64 {
        let players = 0..self.wins.len();
        let below = players.filter(|&player| self.money(group, player) < 0.0);
        below.count() as f64 / self.wins.len() as f64
    }

    /// Part of the group that had `part` of the start or less at some time.
    #[must_use]
    pub fn fell_to(&self, group: usize, part: f64) -> f64 {
        let level = part.ln() + 1e-12;
        let lowest = &self.groups[group].lowest;
        lowest.iter().filter(|&&money| money <= level).count() as f64 / lowest.len() as f64
    }
}
