//! Peer-to-peer overlays: Kademlia XOR distance routing and epidemic gossip broadcast.
//!
//! Without a central server, peers organize into a Distributed Hash Table (DHT) to find any key
//! in `O(log n)` hops, and use randomized gossip to spread announcements quickly across the mesh.

use crate::more_statistic::Pcg32;

/// Kademlia XOR distance metric between two 16-bit peer or key identifiers.
///
/// XOR satisfies symmetry, zero self-distance, and the triangle inequality, so every hop that
/// reduces the highest differing bit cuts the remaining search space in half.
#[must_use]
pub const fn xor_distance(first: u16, second: u16) -> u16 {
    first ^ second
}

/// One hop visited during an iterative DHT lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DhtHop {
    /// Index of the peer queried on this hop.
    pub peer_index: usize,
    /// Identifier of that peer.
    pub peer_id: u16,
    /// XOR distance from that peer to the target key.
    pub distance: u16,
}

/// Result of a greedy Kademlia lookup across a small ring of peers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DhtLookup {
    /// Target identifier requested.
    pub target_id: u16,
    /// Ordered sequence of hops from start peer to closest reachable peer.
    pub hops: Vec<DhtHop>,
    /// True if a peer with the exact target identifier was found.
    pub found_exact: bool,
}

/// Small peer-to-peer DHT overlay with k-bucket-style routing lists.
#[derive(Clone, Debug)]
pub struct DhtNetwork {
    /// Deterministic 16-bit identifiers for each peer.
    pub peer_ids: Vec<u16>,
    /// Adjacency list of known neighbor peer indices per peer.
    pub buckets: Vec<Vec<usize>>,
}

impl DhtNetwork {
    /// Builds a deterministic DHT of `count` peers with up to `bucket_k` contacts per bit bucket.
    #[must_use]
    pub fn new(count: usize, bucket_k: usize, seed: u64) -> Self {
        let mut rng = Pcg32::new(seed);
        let n = count.clamp(2, 64);
        let k = bucket_k.clamp(1, 8);
        let mut peer_ids = Vec::with_capacity(n);
        for _ in 0..n {
            let mut candidate = (rng.next_u32() & 0xffff) as u16;
            while peer_ids.contains(&candidate) {
                candidate = candidate.wrapping_add(1);
            }
            peer_ids.push(candidate);
        }
        peer_ids.sort_unstable();

        // Populate k-buckets: for each bit position (0..16), pick up to `k` peers sharing that
        // prefix length so greedy XOR routing always halves distance.
        let mut buckets = vec![Vec::new(); n];
        for src in 0..n {
            let id = peer_ids[src];
            let mut by_bit: Vec<Vec<(u16, usize)>> = vec![Vec::new(); 16];
            for (dst, &other) in peer_ids.iter().enumerate() {
                if dst == src {
                    continue;
                }
                let dist = xor_distance(id, other);
                let bucket = 15usize.saturating_sub(dist.leading_zeros() as usize);
                by_bit[bucket].push((dist, dst));
            }
            for list in &mut by_bit {
                list.sort_by_key(|&(d, _)| d);
                for &(_, dst) in list.iter().take(k) {
                    buckets[src].push(dst);
                }
            }
            // Also guarantee ring neighbors so lookups never stall even at small `k`.
            let left = (src + n - 1) % n;
            let right = (src + 1) % n;
            for neighbor in [left, right] {
                if !buckets[src].contains(&neighbor) {
                    buckets[src].push(neighbor);
                }
            }
        }

        Self { peer_ids, buckets }
    }

    /// Runs a greedy iterative lookup from `start_idx` toward `target_id`.
    #[must_use]
    pub fn lookup(&self, start_idx: usize, target_id: u16) -> DhtLookup {
        let start = start_idx.min(self.peer_ids.len() - 1);
        let mut current = start;
        let mut current_dist = xor_distance(self.peer_ids[current], target_id);
        let mut hops = vec![DhtHop {
            peer_index: current,
            peer_id: self.peer_ids[current],
            distance: current_dist,
        }];

        while current_dist > 0 {
            let mut best = None;
            for &neighbor in &self.buckets[current] {
                let d = xor_distance(self.peer_ids[neighbor], target_id);
                if d < current_dist && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, neighbor));
                }
            }
            let Some((next_dist, next_peer)) = best else {
                break;
            };
            current = next_peer;
            current_dist = next_dist;
            hops.push(DhtHop {
                peer_index: current,
                peer_id: self.peer_ids[current],
                distance: current_dist,
            });
        }

        DhtLookup {
            target_id,
            found_exact: current_dist == 0,
            hops,
        }
    }
}

/// Result of one epidemic gossip broadcast across a peer mesh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GossipRun {
    /// Round index in which each peer first received the message (`u32::MAX` if never reached).
    pub round_reached: Vec<u32>,
    /// Number of informed peers after each round (index 0 is round 0 with just the seed peer).
    pub cumulative: Vec<usize>,
    /// Total gossip messages sent across all rounds.
    pub messages_sent: u32,
}

/// Randomized gossip broadcast simulator over an overlay graph.
#[derive(Clone, Debug)]
pub struct GossipNetwork {
    /// Number of peers in the overlay.
    pub peer_count: usize,
    /// Undirected neighbor lists for visualization.
    pub neighbors: Vec<Vec<usize>>,
}

impl GossipNetwork {
    /// Creates a connected overlay of `count` peers.
    #[must_use]
    pub fn new(count: usize, seed: u64) -> Self {
        let n = count.clamp(4, 48);
        let mut rng = Pcg32::new(seed);
        let mut neighbors = vec![Vec::new(); n];
        for i in 0..n {
            let next = (i + 1) % n;
            add_edge(&mut neighbors, i, next);
            // Two random shortcut links per peer make it a small-world mesh.
            for _ in 0..2 {
                let target = rng.below(n as u32) as usize;
                if target != i {
                    add_edge(&mut neighbors, i, target);
                }
            }
        }
        Self {
            peer_count: n,
            neighbors,
        }
    }

    /// Runs push-gossip from `origin`: each informed peer forwards to `fanout` random peers per
    /// round, subject to `loss_rate`.
    #[must_use]
    pub fn run(&self, origin: usize, fanout: usize, loss_rate: f64, seed: u64) -> GossipRun {
        let n = self.peer_count;
        let k = fanout.clamp(1, 8);
        let loss = loss_rate.clamp(0.0, 0.9);
        let mut rng = Pcg32::new(seed);

        let mut round_reached = vec![u32::MAX; n];
        let start = origin.min(n - 1);
        round_reached[start] = 0;
        let mut cumulative = vec![1usize];
        let mut messages_sent = 0u32;

        for round in 1..=16u32 {
            let informed: Vec<usize> = (0..n).filter(|&i| round_reached[i] < round).collect();
            let mut newly_informed = Vec::new();
            for sender in informed {
                let pool = &self.neighbors[sender];
                if pool.is_empty() {
                    continue;
                }
                for _ in 0..k {
                    let target = pool[rng.below(pool.len() as u32) as usize];
                    messages_sent += 1;
                    if rng.unit() >= loss && round_reached[target] == u32::MAX {
                        newly_informed.push(target);
                    }
                }
            }
            for peer in newly_informed {
                if round_reached[peer] == u32::MAX {
                    round_reached[peer] = round;
                }
            }
            let total = round_reached.iter().filter(|&&r| r != u32::MAX).count();
            cumulative.push(total);
            if total == n {
                break;
            }
        }

        GossipRun {
            round_reached,
            cumulative,
            messages_sent,
        }
    }
}

fn add_edge(adj: &mut [Vec<usize>], a: usize, b: usize) {
    if !adj[a].contains(&b) {
        adj[a].push(b);
    }
    if !adj[b].contains(&a) {
        adj[b].push(a);
    }
}
