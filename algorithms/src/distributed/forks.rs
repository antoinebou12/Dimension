//! Miners that hear of each other's blocks too late, and how their chains come together again.
//!
//! News needs time to travel. If two miners find a block at almost the same time, there are two
//! valid chains with equal work, and each miner goes on with the block that it saw first. This is a
//! fork. It ends as soon as one side finds the next block, because then one chain has more work and
//! all miners switch to it. The block on the other side is lost. So blocks must be rare compared to
//! the delay: Bitcoin aims at one in ten minutes.
//!
//! Every miner has its own [`Chain`] with real headers, hashes and work. Only the time that mining
//! takes comes from random numbers, so that the simulation is fast.
//!
//! Decker and Wattenhofer, *Information Propagation in the Bitcoin Network*, 2013.

use super::blockchain::{BlockHeader, Chain, mine};
use super::merkle::Hash;
use crate::more_statistic::Pcg32;
use std::collections::VecDeque;

/// A target where every second hash is good enough.
const EASY: u32 = 0x207f_ffff;

/// A block as the whole network sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// Who found it, or `None` for the first block.
    pub miner: Option<usize>,
    /// When it was found.
    pub time: f64,
    /// Number of the block before it. The first block has itself.
    pub parent: usize,
    /// How many blocks come before it.
    pub height: u64,
}

/// A few miners with a delay between them.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::forks::MiningRace;
///
/// // Two equal miners find a block every 10 seconds, and news takes 3 seconds.
/// let mut race = MiningRace::new(&[0.5, 0.5], 10.0, 3.0, 1);
/// race.run_until(10_000.0);
/// let lost = race.blocks().len() - race.valid(0).len();
/// assert!(lost > 50);
/// ```
#[derive(Debug, Clone)]
pub struct MiningRace {
    shares: Vec<f64>,
    interval: f64,
    delay: f64,
    random: Pcg32,
    now: f64,
    /// When the next block will be found.
    next: f64,
    chains: Vec<Chain>,
    /// Blocks on their way: when they arrive, at which miner, and their number. All have the same
    /// delay, so they arrive in the order in which they start.
    messages: VecDeque<(f64, usize, usize)>,
    found: Vec<Found>,
    headers: Vec<BlockHeader>,
}

impl MiningRace {
    /// Miners with these shares of the power. All together find a block every `interval` seconds on
    /// average, and hear of the blocks of others after `delay` seconds.
    #[must_use]
    pub fn new(shares: &[f64], interval: f64, delay: f64, seed: u64) -> Self {
        let first = solved_header([0; 32], 0, 0);
        let chain = Chain::new(first).expect("the header is solved");
        let mut new = Self {
            shares: shares.to_vec(),
            interval,
            delay,
            random: Pcg32::new(seed),
            now: 0.0,
            next: 0.0,
            chains: vec![chain; shares.len()],
            messages: VecDeque::new(),
            found: vec![Found {
                miner: None,
                time: 0.0,
                parent: 0,
                height: 0,
            }],
            headers: vec![first],
        };
        new.next = new.waiting_time();
        new
    }

    /// Time until the next block. Every try has the same small chance, no matter how many came
    /// before, and that gives an exponential distribution.
    fn waiting_time(&mut self) -> f64 {
        -self.interval * (1.0 - self.random.unit()).ln()
    }

    /// Changes how long news takes, for blocks that are found from now on. They still arrive after
    /// all blocks that are on their way.
    pub fn set_delay(&mut self, delay: f64) {
        let last = self.messages.back().map_or(0.0, |&(time, _, _)| time);
        self.delay = delay.max(last - self.now);
    }

    /// Handles everything up to a time.
    pub fn run_until(&mut self, time: f64) {
        loop {
            let arrival = self
                .messages
                .front()
                .map_or(f64::INFINITY, |&(at, _, _)| at);
            if arrival.min(self.next) > time {
                break;
            }
            if arrival <= self.next {
                self.now = arrival;
                if let Some((_, miner, block)) = self.messages.pop_front() {
                    // The parent came before, so this block always fits.
                    let _ = self.chains[miner].add(self.headers[block]);
                }
            } else {
                self.now = self.next;
                self.find_block();
                self.next = self.now + self.waiting_time();
            }
        }
        self.now = time;
    }

    fn find_block(&mut self) {
        // The chance to be first is the share of the power.
        let total: f64 = self.shares.iter().sum();
        let mut left = self.random.unit() * total;
        let mut miner = 0;
        while miner + 1 < self.shares.len() && left >= self.shares[miner] {
            left -= self.shares[miner];
            miner += 1;
        }
        let chain = &mut self.chains[miner];
        let before = chain.blocks()[chain.tip()];
        let number = self.found.len();
        let header = solved_header(before.hash, number as u32, self.now as u32);
        let parent = self.headers.iter().rposition(|h| *h == before.header);
        let _ = chain.add(header);
        self.headers.push(header);
        self.found.push(Found {
            miner: Some(miner),
            time: self.now,
            parent: parent.unwrap_or(0),
            height: before.height + 1,
        });
        for other in (0..self.shares.len()).filter(|&other| other != miner) {
            self.messages
                .push_back((self.now + self.delay, other, number));
        }
    }

    /// All blocks that anyone found.
    #[must_use]
    pub fn blocks(&self) -> &[Found] {
        &self.found
    }

    /// Numbers of the blocks in the valid chain of a miner, from the last one back to the first.
    ///
    /// # Panics
    ///
    /// If there is no such miner.
    #[must_use]
    pub fn valid(&self, miner: usize) -> Vec<usize> {
        let chain = &self.chains[miner];
        let last = chain.blocks()[chain.tip()].header;
        let tip = self.headers.iter().rposition(|h| *h == last);
        let mut numbers = vec![tip.unwrap_or(0)];
        while let Some(&number) = numbers.last()
            && number > 0
        {
            numbers.push(self.found[number].parent);
        }
        numbers
    }
}

/// A header whose hash is small enough for [`EASY`]. The number of the block is its content.
fn solved_header(previous: Hash, number: u32, time: u32) -> BlockHeader {
    let mut content = [0; 32];
    content[..4].copy_from_slice(&number.to_le_bytes());
    let mut header = BlockHeader {
        version: 1,
        previous,
        merkle_root: content,
        time,
        target_bits: EASY,
        nonce: 0,
    };
    header.nonce = mine(&header, u32::MAX).expect("every second hash is small enough");
    header
}
