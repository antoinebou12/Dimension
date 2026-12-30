//! Bindings of `algorithms::networks::gossip` for its page.

use algorithms::networks::gossip::{self, Gossip};
use wasm_bindgen::prelude::*;

const MOST_PEERS: usize = 1000;

/// Peers that tell each other the news.
#[wasm_bindgen]
pub struct GossipPeers {
    gossip: Gossip,
}

impl GossipPeers {
    fn check(&self, peer: usize) -> Result<usize, String> {
        let exists = peer < self.gossip.here().len();
        exists.then_some(peer).ok_or(format!("no peer {peer}"))
    }
}

#[wasm_bindgen]
impl GossipPeers {
    /// Peers that each know `contacts` others.
    #[wasm_bindgen(constructor)]
    pub fn new(peers: usize, contacts: usize, seed: u32) -> Result<Self, String> {
        if !(2..=MOST_PEERS).contains(&peers) {
            return Err(format!("2 to {MOST_PEERS} peers"));
        }
        let gossip = Gossip::new(peers, contacts, seed.into());
        Ok(Self { gossip })
    }

    /// A peer learns the news from outside.
    pub fn tell(&mut self, peer: usize) -> Result<(), String> {
        let peer = self.check(peer)?;
        self.gossip.tell(peer);
        Ok(())
    }

    /// A peer leaves without a word, or comes back.
    #[wasm_bindgen(js_name = setHere)]
    pub fn set_here(&mut self, peer: usize, here: bool) -> Result<(), String> {
        let peer = self.check(peer)?;
        self.gossip.set_here(peer, here);
        Ok(())
    }

    /// One round. For each message: who sends, who should get it, and what happened (0 new,
    /// 1 known, 2 gone, 3 lost).
    pub fn round(&mut self, fanout: usize, loss: f64) -> Vec<u32> {
        let whispers = self.gossip.round(fanout, loss);
        let numbers =
            |w: &gossip::Whisper| [w.from as u32, w.to as u32, u32::from(w.outcome as u8)];
        whispers.iter().flat_map(numbers).collect()
    }

    /// The round in which each peer heard the news, or −1.
    pub fn heard(&self) -> Vec<i32> {
        let round = |round: &Option<u32>| round.map_or(-1, |round| round as i32);
        self.gossip.heard().iter().map(round).collect()
    }

    /// Whom a peer knows.
    pub fn contacts(&self, peer: usize) -> Result<Vec<u32>, String> {
        let list = &self.gossip.contacts()[self.check(peer)?];
        Ok(list.iter().map(|&other| other as u32).collect())
    }

    /// How many know the news.
    #[wasm_bindgen(getter)]
    pub fn informed(&self) -> usize {
        self.gossip.informed()
    }
}

/// Rounds until all know the news, on average over some runs where everybody knows everybody.
#[wasm_bindgen(js_name = gossipRounds)]
pub fn rounds(peers: usize, fanout: usize, runs: u32, seed: u32) -> Result<f64, String> {
    if !(2..=100_000).contains(&peers) || runs > 100 {
        return Err("2 to 100000 peers, and at most 100 runs".into());
    }
    Ok(gossip::average_rounds(peers, fanout, runs, seed.into()))
}

/// What the theory expects, up to a small constant.
#[wasm_bindgen(js_name = gossipTheory)]
pub fn theory(peers: f64, fanout: f64) -> f64 {
    gossip::expected_rounds(peers, fanout)
}
