//! Kademlia: a table of names and values that is spread over many peers, without a server. This is
//! called a distributed hash table (DHT).
//!
//! Every peer and every key has an id, which is just a number with a fixed count of bits. The
//! distance of two ids is their exclusive or, read as a number. So ids are close if they start with
//! the same bits, and all ids form a tree: the first bit says left or right, then the second one,
//! and so on. A value is stored on the peers whose ids are closest to its key.
//!
//! A peer cannot know all others. It keeps a few from each part of the tree that it is not in: from
//! the other half, from the other half of its own half, and so on ([`RoutingTable`]). So it always
//! knows somebody who shares at least one more bit with the target than itself. That peer knows
//! somebody who shares one more again. With n peers, the parts have no more peers after about
//! log₂ n halvings, and so a search ends after about as many steps ([`Network::lookup`]).
//!
//! Maymounkov and Mazières, *Kademlia: A Peer-to-Peer Information System Based on the XOR Metric*,
//! 2002. The ids here have up to 32 bits instead of 160, and values never get too old.

use crate::distributed::sha256;
use crate::statistic::Pcg32;
use std::collections::{BTreeMap, BTreeSet};

/// The distance between two ids.
///
/// # Examples
///
/// ```
/// use algorithms::networks::kademlia::distance;
///
/// assert_eq!(distance(0b1011, 0b1011), 0);
/// assert_eq!(distance(0b1011, 0b1010), 1); // only the last bit is different
/// assert_eq!(distance(0b1011, 0b0011), 8); // the first bit counts most
/// ```
#[must_use]
pub const fn distance(a: u32, b: u32) -> u32 {
    a ^ b
}

/// Which bucket of `own` another id belongs to: the place of the first different bit, counted from
/// the end. Bucket i has the ids with a distance from 2^i up to 2^(i+1) − 1. `None` for the own id.
#[must_use]
pub const fn bucket_index(own: u32, other: u32) -> Option<u32> {
    distance(own, other).checked_ilog2()
}

/// The id of a name: the first bits of its SHA-256 hash, so that names spread evenly.
///
/// # Panics
///
/// If `bits` is not from 1 to 32.
#[must_use]
pub fn key(name: &str, bits: u32) -> u32 {
    assert!((1..=32).contains(&bits), "an id has 1 to 32 bits");
    let [a, b, c, d, ..] = sha256::digest(name.as_bytes());
    u32::from_be_bytes([a, b, c, d]) >> (32 - bits)
}

/// The peers that one peer knows: at most `size` in each bucket.
#[derive(Debug, Clone)]
pub struct RoutingTable {
    own: u32,
    size: usize,
    /// The peer that was seen last is at the end.
    buckets: Vec<Vec<u32>>,
}

impl RoutingTable {
    /// An empty table for a peer with this id.
    #[must_use]
    pub fn new(own: u32, bits: u32, size: usize) -> Self {
        Self {
            own,
            size,
            buckets: vec![Vec::new(); bits as usize],
        }
    }

    /// Another peer sent something. If its bucket is full, the peer in it that was silent for the
    /// longest time has to answer. If it does, it stays and the new one is forgotten, because
    /// peers that were there for long mostly stay for long.
    pub fn seen(&mut self, other: u32, answers: impl Fn(u32) -> bool) {
        let Some(index) = bucket_index(self.own, other) else {
            return;
        };
        let bucket = &mut self.buckets[index as usize];
        if let Some(place) = bucket.iter().position(|&id| id == other) {
            bucket.remove(place);
        } else if bucket.len() >= self.size {
            let oldest = bucket.remove(0);
            if answers(oldest) {
                bucket.push(oldest);
                return;
            }
        }
        bucket.push(other);
    }

    /// Forgets a peer that does not answer.
    pub fn forget(&mut self, other: u32) {
        if let Some(index) = bucket_index(self.own, other) {
            self.buckets[index as usize].retain(|&id| id != other);
        }
    }

    /// The `count` known peers that are closest to an id, the closest first.
    #[must_use]
    pub fn closest(&self, target: u32, count: usize) -> Vec<u32> {
        let mut known: Vec<u32> = self.buckets.iter().flatten().copied().collect();
        if count < known.len() {
            known.select_nth_unstable_by_key(count, |&id| distance(id, target));
            known.truncate(count);
        }
        sort_by_distance(&mut known, target);
        known
    }

    /// The buckets, from the closest ids to the farthest half.
    #[must_use]
    pub fn buckets(&self) -> &[Vec<u32>] {
        &self.buckets
    }
}

fn sort_by_distance(ids: &mut [u32], target: u32) {
    ids.sort_unstable_by_key(|&id| distance(id, target));
}

/// One question to one peer, during a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Who was asked.
    pub peer: u32,
    /// The peers that it named, closest to the target first. `None` if it did not answer.
    pub named: Option<Vec<u32>>,
}

/// What a search did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    /// Who searched.
    pub from: u32,
    /// The id that it searched for.
    pub target: u32,
    /// The peers it already knew at the start, closest first.
    pub start: Vec<u32>,
    /// The questions that were asked at the same time, one round after the other.
    pub rounds: Vec<Vec<Question>>,
    /// The closest peers that answered, the closest first. The searcher itself can be one of them.
    pub closest: Vec<u32>,
    /// The value, if the search was for one and somebody had it.
    pub value: Option<String>,
}

impl Lookup {
    /// Rounds until the closest peer was asked. The rounds after it only make sure that there is no
    /// closer one.
    #[must_use]
    pub fn steps(&self) -> usize {
        let Some(&best) = self.closest.first() else {
            return self.rounds.len();
        };
        let asked = |round: &Vec<Question>| round.iter().any(|question| question.peer == best);
        self.rounds.iter().position(asked).map_or(0, |i| i + 1)
    }
}

/// When a search may stop.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// The closest peers have all answered.
    Closest,
    /// Somebody has the value.
    Value,
}

#[derive(Debug, Clone)]
struct Peer {
    table: RoutingTable,
    values: BTreeMap<u32, String>,
}

/// Many peers in one computer, as a simulation.
///
/// # Examples
///
/// ```
/// use algorithms::networks::kademlia::{Network, key};
///
/// let mut network = Network::new(16, 4, 3, 1);
/// network.grow(60);
/// let peers: Vec<u32> = network.ids().collect();
/// let song = key("song.mp3", 16);
/// network.store(peers[0], song, "at 203.0.113.5");
/// let found = network.find(peers[40], song);
/// assert_eq!(found.value.as_deref(), Some("at 203.0.113.5"));
/// ```
#[derive(Debug, Clone)]
pub struct Network {
    bits: u32,
    size: usize,
    parallel: usize,
    peers: BTreeMap<u32, Peer>,
    random: Pcg32,
}

impl Network {
    /// A network without peers. Its ids have `bits` bits. `size` is how many peers fit into a
    /// bucket, and also how many peers keep each value. A search asks `parallel` peers at once.
    /// The paper calls these two k and α, and proposes 20 and 3.
    ///
    /// # Panics
    ///
    /// If `bits` is not from 1 to 32, or if `size` or `parallel` is 0.
    #[must_use]
    pub fn new(bits: u32, size: usize, parallel: usize, seed: u64) -> Self {
        assert!((1..=32).contains(&bits), "an id has 1 to 32 bits");
        assert!(size > 0 && parallel > 0, "a search needs peers to ask");
        Self {
            bits,
            size,
            parallel,
            peers: BTreeMap::new(),
            random: Pcg32::new(seed),
        }
    }

    /// Lets peers with random ids join one after the other, until there are `count` of them, or
    /// until half of all ids are taken. Then each peer fills its table once more, because the first
    /// ones could not know those that came later. Real peers do this every hour.
    pub fn grow(&mut self, count: usize) {
        let most = (1_u64 << (self.bits - 1)) as usize;
        while self.peers.len() < count.min(most) {
            let id = self.random.next_u32() >> (32 - self.bits);
            self.join(id);
        }
        for id in self.ids().collect::<Vec<_>>() {
            self.refresh(id);
        }
    }

    /// The ids of all peers, from small to large.
    pub fn ids(&self) -> impl Iterator<Item = u32> {
        self.peers.keys().copied()
    }

    /// Whether a peer with this id is there.
    #[must_use]
    pub fn is_here(&self, id: u32) -> bool {
        self.peers.contains_key(&id)
    }

    /// The table of a peer.
    #[must_use]
    pub fn table(&self, id: u32) -> Option<&RoutingTable> {
        self.peers.get(&id).map(|peer| &peer.table)
    }

    /// The peers that keep the value of a key.
    pub fn holders(&self, key: u32) -> impl Iterator<Item = u32> {
        let has = move |(&id, peer): (&u32, &Peer)| peer.values.contains_key(&key).then_some(id);
        self.peers.iter().filter_map(has)
    }

    /// The `count` peers that really are closest to an id. Only somebody who sees the whole network
    /// can know that, so it is good for tests and pictures.
    #[must_use]
    pub fn truly_closest(&self, target: u32, count: usize) -> Vec<u32> {
        let mut ids: Vec<u32> = self.ids().collect();
        sort_by_distance(&mut ids, target);
        ids.truncate(count);
        ids
    }

    /// A peer joins. It has to know one peer that is there already. Then it searches for its own
    /// id, which tells it about its neighbors, and them about it. A search in each part of the
    /// tree that is farther away fills the other buckets.
    ///
    /// # Panics
    ///
    /// If the id has more bits than the network allows.
    pub fn join(&mut self, id: u32) {
        assert!(u64::from(id) >> self.bits == 0, "the id is too large");
        if self.is_here(id) {
            return;
        }
        let first = self.somebody();
        let mut table = RoutingTable::new(id, self.bits, self.size);
        if let Some(first) = first {
            table.seen(first, |_| true);
        }
        let values = BTreeMap::new();
        self.peers.insert(id, Peer { table, values });
        self.refresh(id);
    }

    /// A peer fills its table again, with searches for its own id and in each farther bucket.
    pub fn refresh(&mut self, id: u32) {
        let own = self.lookup(id, id);
        self.learn(&own);
        let neighbor = own.closest.iter().find(|&&other| other != id);
        let nearest = neighbor.and_then(|&other| bucket_index(id, other));
        for index in nearest.map_or(self.bits, |i| i + 1)..self.bits {
            let inside = self.random.next_u32() & ((1 << index) - 1);
            let found = self.lookup(id, id ^ (1 << index) ^ inside);
            self.learn(&found);
        }
    }

    /// A peer is gone, without a word. Its values are gone too, and the others still have it in
    /// their tables.
    pub fn leave(&mut self, id: u32) {
        self.peers.remove(&id);
    }

    fn somebody(&mut self) -> Option<u32> {
        let count = self.peers.len() as u32;
        if count == 0 {
            return None;
        }
        let place = self.random.below(count) as usize;
        self.ids().nth(place)
    }

    /// Searches for the peers that are closest to an id. The searcher asks the closest ones that
    /// it knows for even closer ones, again and again. It stops when the closest `size` peers have
    /// all answered. This does not change any table, see [`Self::learn`].
    #[must_use]
    pub fn lookup(&self, from: u32, target: u32) -> Lookup {
        self.search(from, target, Goal::Closest)
    }

    /// Searches for the value of a key. It stops as soon as a peer has it.
    #[must_use]
    pub fn find(&self, from: u32, key: u32) -> Lookup {
        self.search(from, key, Goal::Value)
    }

    /// Searches for the peers that are closest to a key, and gives them the value.
    pub fn store(&mut self, from: u32, key: u32, value: &str) -> Lookup {
        let lookup = self.lookup(from, key);
        for id in &lookup.closest {
            if let Some(peer) = self.peers.get_mut(id) {
                peer.values.insert(key, value.to_owned());
            }
        }
        self.learn(&lookup);
        lookup
    }

    /// Every peer stores its values again, so that there are enough copies after some peers have
    /// left. Real peers do this once per hour.
    pub fn copy_again(&mut self) {
        let mut all: BTreeMap<u32, (u32, String)> = BTreeMap::new();
        for (&id, peer) in &self.peers {
            for (&key, value) in &peer.values {
                all.entry(key).or_insert_with(|| (id, value.clone()));
            }
        }
        for (key, (id, value)) in all {
            self.store(id, key, &value);
        }
    }

    /// Both sides of a search remember each other: the searcher keeps who answered and forgets who
    /// did not, and those who were asked now know the searcher.
    pub fn learn(&mut self, lookup: &Lookup) {
        for question in lookup.rounds.iter().flatten() {
            if question.named.is_some() {
                self.meet(lookup.from, question.peer);
                self.meet(question.peer, lookup.from);
            } else if let Some(peer) = self.peers.get_mut(&lookup.from) {
                peer.table.forget(question.peer);
            }
        }
    }

    /// A peer got something from another one.
    fn meet(&mut self, id: u32, other: u32) {
        let Some(peer) = self.peers.get_mut(&id) else {
            return;
        };
        let mut table = std::mem::replace(&mut peer.table, RoutingTable::new(id, 0, 0));
        table.seen(other, |id| self.is_here(id));
        if let Some(peer) = self.peers.get_mut(&id) {
            peer.table = table;
        }
    }

    /// The closest peers that a peer knows. `None` if it is gone.
    fn ask(&self, peer: u32, target: u32) -> Option<Vec<u32>> {
        let table = self.table(peer)?;
        Some(table.closest(target, self.size))
    }

    fn value(&self, peer: u32, key: u32, goal: Goal) -> Option<String> {
        let peer = self.peers.get(&peer).filter(|_| goal == Goal::Value)?;
        peer.values.get(&key).cloned()
    }

    fn search(&self, from: u32, target: u32, goal: Goal) -> Lookup {
        let own = self.table(from);
        let start = own.map_or(Vec::new(), |table| table.closest(target, usize::MAX));
        let mut answered = Vec::new();
        // An id and its distance to the target say the same, and the closest one comes first.
        let mut waiting: BTreeSet<u32> = start.iter().map(|&id| distance(id, target)).collect();
        let mut asked = vec![distance(from, target)];
        let mut rounds: Vec<Vec<Question>> = Vec::new();
        let mut value = self.value(from, target, goal);
        while value.is_none() {
            // Only peers that may still be among the closest are worth a question.
            let limit = answered.get(self.size - 1).map(|&id| distance(id, target));
            let useful = |&next: &u32| limit.is_none_or(|limit| next < limit);
            let next = || waiting.pop_first().filter(useful);
            let next: Vec<u32> = std::iter::from_fn(next).take(self.parallel).collect();
            if next.is_empty() {
                break;
            }
            asked.extend(&next);
            let question = |away: &u32| Question {
                peer: away ^ target,
                named: self.ask(away ^ target, target),
            };
            let round: Vec<Question> = next.iter().map(question).collect();
            for (question, named) in round.iter().filter_map(|q| Some((q, q.named.as_ref()?))) {
                answered.push(question.peer);
                value = value.or_else(|| self.value(question.peer, target, goal));
                let named = named.iter().map(|&id| distance(id, target));
                waiting.extend(named.filter(|away| !asked.contains(away)));
            }
            sort_by_distance(&mut answered, target);
            rounds.push(round);
        }
        answered.extend(self.is_here(from).then_some(from));
        sort_by_distance(&mut answered, target);
        answered.truncate(self.size);
        Lookup {
            from,
            target,
            start,
            rounds,
            closest: answered,
            value,
        }
    }
}

/// How many steps a search needs in a network of `peers` peers with random ids: the average and the
/// most over `searches` searches from random peers for random ids. One peer is asked at a time.
///
/// # Panics
///
/// If `size` is 0.
#[must_use]
pub fn measure_steps(peers: usize, size: usize, searches: u32, seed: u64) -> (f64, usize) {
    let mut network = Network::new(32, size, 1, seed);
    network.grow(peers.max(2));
    let ids: Vec<u32> = network.ids().collect();
    let mut random = Pcg32::new(seed + 1);
    let (mut total, mut most) = (0, 0);
    for _ in 0..searches {
        let from = ids[random.below(ids.len() as u32) as usize];
        let steps = network.lookup(from, random.next_u32()).steps();
        total += steps;
        most = most.max(steps);
    }
    (total as f64 / f64::from(searches.max(1)), most)
}
