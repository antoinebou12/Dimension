//! Bindings of `algorithms::networks::kademlia` for its page.

use algorithms::networks::kademlia::{self, Lookup, Network, Question};
use wasm_bindgen::prelude::*;

const MOST_PEERS: usize = 5000;

fn check_bits(bits: u32) -> Result<u32, String> {
    let fits = (1..=32).contains(&bits);
    fits.then_some(bits)
        .ok_or("an id has 1 to 32 bits".to_owned())
}

/// The distance of two ids: their exclusive or.
#[wasm_bindgen(js_name = idDistance)]
pub fn id_distance(a: u32, b: u32) -> u32 {
    kademlia::distance(a, b)
}

/// The bucket of `own` that another id belongs to, or −1 for the same id.
#[wasm_bindgen(js_name = idBucket)]
pub fn id_bucket(own: u32, other: u32) -> i32 {
    kademlia::bucket_index(own, other).map_or(-1, |index| index as i32)
}

/// The id of a name.
#[wasm_bindgen(js_name = idOfName)]
pub fn id_of_name(name: &str, bits: u32) -> Result<u32, String> {
    Ok(kademlia::key(name, check_bits(bits)?))
}

/// What a search did.
#[wasm_bindgen]
pub struct DhtSearch {
    lookup: Lookup,
}

#[wasm_bindgen]
impl DhtSearch {
    /// How many rounds of questions there were.
    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> usize {
        self.lookup.rounds.len()
    }

    /// Rounds until the closest peer was asked.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> usize {
        self.lookup.steps()
    }

    /// The value, if somebody had it.
    #[wasm_bindgen(getter)]
    pub fn value(&self) -> Option<String> {
        self.lookup.value.clone()
    }

    /// The peers that the searcher knew at the start, the closest first.
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> Vec<u32> {
        self.lookup.start.clone()
    }

    /// The closest peers that answered, the closest first.
    #[wasm_bindgen(getter)]
    pub fn closest(&self) -> Vec<u32> {
        self.lookup.closest.clone()
    }

    /// The peers that were asked in a round.
    pub fn asked(&self, round: usize) -> Vec<u32> {
        self.questions(round)
            .map(|question| question.peer)
            .collect()
    }

    /// The peers that somebody named in a round. Nothing if there was no answer.
    pub fn named(&self, round: usize, peer: u32) -> Option<Vec<u32>> {
        let mut questions = self.questions(round);
        questions.find(|q| q.peer == peer)?.named.clone()
    }
}

impl DhtSearch {
    fn questions(&self, round: usize) -> impl Iterator<Item = &Question> {
        self.lookup.rounds.get(round).into_iter().flatten()
    }
}

/// Peers that keep names and values together.
#[wasm_bindgen]
pub struct DhtNetwork {
    bits: u32,
    network: Network,
}

#[wasm_bindgen]
impl DhtNetwork {
    /// `size` peers fit into a bucket, and as many keep each value.
    #[wasm_bindgen(constructor)]
    pub fn new(
        bits: u32,
        size: usize,
        parallel: usize,
        peers: usize,
        seed: u32,
    ) -> Result<Self, String> {
        if size == 0 || parallel == 0 || peers > MOST_PEERS {
            return Err("a search needs peers to ask, and not too many".into());
        }
        let mut network = Network::new(check_bits(bits)?, size, parallel, seed.into());
        network.grow(peers);
        Ok(Self { bits, network })
    }

    /// The ids of all peers, from small to large.
    pub fn ids(&self) -> Vec<u32> {
        self.network.ids().collect()
    }

    /// The peers in one bucket of a peer.
    pub fn bucket(&self, id: u32, index: usize) -> Vec<u32> {
        let table = self.network.table(id);
        let bucket = table.and_then(|table| table.buckets().get(index));
        bucket.cloned().unwrap_or_default()
    }

    /// Searches for the peers that are closest to an id.
    pub fn lookup(&self, from: u32, target: u32) -> DhtSearch {
        let lookup = self.network.lookup(from, target);
        DhtSearch { lookup }
    }

    /// Searches for the value of a key.
    pub fn find(&self, from: u32, key: u32) -> DhtSearch {
        let lookup = self.network.find(from, key);
        DhtSearch { lookup }
    }

    /// Gives a value to the peers that are closest to its key.
    pub fn store(&mut self, from: u32, key: u32, value: &str) -> DhtSearch {
        let lookup = self.network.store(from, key, value);
        DhtSearch { lookup }
    }

    /// The peers that keep the value of a key.
    pub fn holders(&self, key: u32) -> Vec<u32> {
        self.network.holders(key).collect()
    }

    /// A peer is gone, without a word.
    pub fn leave(&mut self, id: u32) {
        self.network.leave(id);
    }

    /// A peer joins with an empty shelf.
    pub fn join(&mut self, id: u32) -> Result<(), String> {
        if u64::from(id) >> self.bits != 0 {
            return Err(format!("an id has {} bits", self.bits));
        }
        self.network.join(id);
        Ok(())
    }

    /// Every peer stores its values again.
    #[wasm_bindgen(js_name = copyAgain)]
    pub fn copy_again(&mut self) {
        self.network.copy_again();
    }
}

/// The average and the most steps of a search in a network with this many peers.
#[wasm_bindgen(js_name = dhtSteps)]
pub fn steps(peers: usize, size: usize, searches: u32, seed: u32) -> Result<Vec<f64>, String> {
    if size == 0 || peers > MOST_PEERS {
        return Err("a search needs peers to ask, and not too many".into());
    }
    let (average, most) = kademlia::measure_steps(peers, size, searches, seed.into());
    Ok(vec![average, most as f64])
}
