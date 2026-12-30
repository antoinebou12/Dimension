//! News that spreads from peer to peer, like a rumor or an epidemic, without a server.
//!
//! In each round, every peer that knows the news tells it to a few peers that it picks by chance.
//! The number of those is the fanout. At first nearly every message finds somebody new, so the
//! number of peers that know it multiplies in each round. At the end most messages are for peers
//! that know it already, and the last few need some extra rounds.
//!
//! No peer is special. If some leave without a word, messages to them are wasted, but there is no
//! part of the network that hears nothing because of one peer.
//!
//! Demers et al., *Epidemic algorithms for replicated database maintenance*, 1987. The number of
//! rounds is from Pittel, *On Spreading a Rumor*, 1987.

use crate::statistic::Pcg32;

/// What a message found where it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Somebody who hears the news for the first time.
    New,
    /// Somebody who knew it already.
    Known,
    /// Nobody, because the peer has left.
    Gone,
    /// Nothing. It got lost on the way.
    Lost,
}

/// One message of a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whisper {
    /// The peer that tells the news.
    pub from: usize,
    /// The peer that it picked.
    pub to: usize,
    /// What happened.
    pub outcome: Outcome,
}

/// Peers that know some other peers, and may know the news.
///
/// # Examples
///
/// ```
/// use algorithms::networks::gossip::Gossip;
///
/// let mut peers = Gossip::new(100, 8, 1);
/// peers.tell(0);
/// while peers.informed() < 100 {
///     peers.round(2, 0.0);
/// }
/// assert!(peers.rounds() < 15);
/// ```
#[derive(Debug, Clone)]
pub struct Gossip {
    /// Whom each peer knows. Empty if everybody knows everybody.
    contacts: Vec<Vec<usize>>,
    here: Vec<bool>,
    /// The round in which each peer heard the news.
    heard: Vec<Option<u32>>,
    rounds: u32,
    random: Pcg32,
}

impl Gossip {
    /// Peers that each know `contacts` others, picked by chance.
    #[must_use]
    pub fn new(peers: usize, contacts: usize, seed: u64) -> Self {
        let mut random = Pcg32::new(seed);
        let list = |peer: usize| {
            let mut others: Vec<usize> = (0..peers).filter(|&other| other != peer).collect();
            random.shuffle(&mut others);
            others.truncate(contacts);
            others
        };
        Self {
            contacts: (0..peers).map(list).collect(),
            here: vec![true; peers],
            heard: vec![None; peers],
            rounds: 0,
            random,
        }
    }

    /// Peers that all know each other. This needs little memory, also for many peers.
    #[must_use]
    pub fn everybody_knows_everybody(peers: usize, seed: u64) -> Self {
        Self {
            contacts: Vec::new(),
            here: vec![true; peers],
            heard: vec![None; peers],
            rounds: 0,
            random: Pcg32::new(seed),
        }
    }

    /// A peer learns the news from outside.
    pub fn tell(&mut self, peer: usize) {
        self.heard[peer].get_or_insert(self.rounds);
    }

    /// A peer leaves without a word, or comes back. It forgets the news when it leaves.
    pub fn set_here(&mut self, peer: usize, here: bool) {
        self.here[peer] = here;
        if !here {
            self.heard[peer] = None;
        }
    }

    /// Every peer that knows the news tells it to `fanout` of its contacts. A message gets lost
    /// with the chance `loss`. Peers that hear it now start to tell it in the next round.
    pub fn round(&mut self, fanout: usize, loss: f64) -> Vec<Whisper> {
        self.rounds += 1;
        let mut whispers = Vec::new();
        for from in 0..self.heard.len() {
            if self.heard[from].is_none_or(|round| round == self.rounds) {
                continue;
            }
            for to in self.pick(from, fanout) {
                let outcome = if self.random.unit() < loss {
                    Outcome::Lost
                } else if !self.here[to] {
                    Outcome::Gone
                } else if self.heard[to].is_some() {
                    Outcome::Known
                } else {
                    self.heard[to] = Some(self.rounds);
                    Outcome::New
                };
                whispers.push(Whisper { from, to, outcome });
            }
        }
        whispers
    }

    /// Different contacts of a peer, each with the same chance.
    fn pick(&mut self, peer: usize, count: usize) -> Vec<usize> {
        let known = self.contacts.get(peer);
        let most = known.map_or(self.here.len() - 1, Vec::len);
        let mut picked = Vec::with_capacity(count.min(most));
        while picked.len() < count.min(most) {
            let place = self.random.below(most as u32) as usize;
            // Without a list, the contacts are all numbers except the own one.
            let other = known.map_or(place + usize::from(place >= peer), |list| list[place]);
            if !picked.contains(&other) {
                picked.push(other);
            }
        }
        picked
    }

    /// Whom each peer knows. Empty if everybody knows everybody.
    #[must_use]
    pub fn contacts(&self) -> &[Vec<usize>] {
        &self.contacts
    }

    /// The round in which each peer heard the news.
    #[must_use]
    pub fn heard(&self) -> &[Option<u32>] {
        &self.heard
    }

    /// Whether each peer is there.
    #[must_use]
    pub fn here(&self) -> &[bool] {
        &self.here
    }

    /// How many peers know the news.
    #[must_use]
    pub fn informed(&self) -> usize {
        self.heard.iter().flatten().count()
    }

    /// How many rounds are over.
    #[must_use]
    pub const fn rounds(&self) -> u32 {
        self.rounds
    }
}

/// Rounds until all of `peers` know the news, on average over some runs. Everybody knows everybody
/// here, as in the theory. Two peers are the least.
#[must_use]
pub fn average_rounds(peers: usize, fanout: usize, runs: u32, seed: u64) -> f64 {
    let run = |seed| {
        let mut gossip = Gossip::everybody_knows_everybody(peers.max(2), seed);
        gossip.tell(0);
        let mut informed = 1;
        while informed < peers {
            let whispers = gossip.round(fanout.max(1), 0.0);
            let new = whispers.iter().filter(|w| w.outcome == Outcome::New);
            informed += new.count();
        }
        gossip.rounds()
    };
    let total: u32 = (0..runs).map(|i| run(seed + u64::from(i))).sum();
    f64::from(total) / f64::from(runs.max(1))
}

/// The number of rounds that the theory expects, up to a small constant: the time to multiply, and
/// the time to find the last ones.
///
/// log<sub>1+f</sub>(n) + ln(n) / f, for a fanout of f and n peers.
#[must_use]
pub fn expected_rounds(peers: f64, fanout: f64) -> f64 {
    peers.ln() / (1.0 + fanout).ln() + peers.ln() / fanout
}
