//! A BitTorrent swarm in rounds: rarest pieces first, tit for tat, and a SHA-256 hash for each piece.
//!
//! Every peer knows all others, and a transfer takes one round. Real swarms have a tracker or a hash
//! table to find peers, and their connections differ in speed.
//!
//! Cohen, *Incentives Build Robustness in BitTorrent*, 2003.

use crate::distributed::sha256::digest;

/// Real pieces have 16 KiB or more.
const PIECE_BYTES: usize = 256;

/// The bytes of a made-up file.
fn content(piece: usize) -> Vec<u8> {
    (0..PIECE_BYTES)
        .map(|i| (31 * piece + 7 * i) as u8)
        .collect()
}

/// Strategy for selecting which missing piece a peer requests next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PiecePolicy {
    /// Request the rarest missing piece across connected neighbors.
    RarestFirst,
    /// Request the lowest-index missing piece sequentially.
    Sequential,
}

/// One peer in [`TorrentSwarm`].
#[derive(Debug, Clone)]
pub struct SwarmPeer {
    /// Peer index (`0` = initial seeder).
    pub id: usize,
    /// True if peer holds a verified copy of piece `i`.
    pub pieces: Vec<bool>,
    /// Upload credits earned from peer `j` (used for tit-for-tat unchoking).
    pub uploaded_from: Vec<u32>,
    /// Active unchoke targets (`true` if this peer is currently uploading to `j`).
    pub unchoked: Vec<bool>,
    /// True if piece `i` failed hash verification on last receive (flash indicator).
    pub hash_rejected: Vec<bool>,
    /// Total verified pieces received.
    pub downloaded: u32,
    /// Total corrupt pieces rejected via hash mismatch.
    pub rejected_count: u32,
}

/// Recent transfer event inside the swarm for drawing lines.
#[derive(Debug, Clone, Copy)]
pub struct PieceTransfer {
    /// Sender peer index.
    pub from: usize,
    /// Receiver peer index.
    pub to: usize,
    /// Piece index transferred.
    pub piece: usize,
    /// False if the chunk failed SHA hash check and was dropped.
    pub valid: bool,
}

/// Multi-peer BitTorrent swarm simulation.
#[derive(Debug, Clone)]
pub struct TorrentSwarm {
    /// Peers in the swarm (`peers[0]` starts as full seeder).
    pub peers: Vec<SwarmPeer>,
    /// Number of pieces in the torrent.
    pub piece_count: usize,
    /// Active piece selection policy.
    pub policy: PiecePolicy,
    /// Current simulation round.
    pub round: u32,
    /// Transfers executed during the most recent round.
    pub last_transfers: Vec<PieceTransfer>,
    /// Queue a corrupt piece injection on the next round.
    corrupt_next: bool,
    /// The right hash of each piece. Everybody knows them before the download starts.
    hashes: Vec<[u8; 32]>,
    /// Total valid piece transfers completed across all rounds.
    pub valid_transfers: u32,
    /// Total corrupt piece transfers dropped across all rounds.
    pub dropped_corrupt: u32,
}

impl TorrentSwarm {
    /// Creates a swarm with `peer_count` peers (1 seeder + `peer_count - 1` leechers) and `piece_count` pieces.
    #[must_use]
    pub fn new(peer_count: usize, piece_count: usize, policy: PiecePolicy) -> Self {
        let np = peer_count.clamp(3, 10);
        let mp = piece_count.clamp(6, 20);
        let peers = (0..np)
            .map(|id| SwarmPeer {
                id,
                pieces: vec![id == 0; mp],
                uploaded_from: vec![0; np],
                unchoked: vec![false; np],
                hash_rejected: vec![false; mp],
                downloaded: if id == 0 { mp as u32 } else { 0 },
                rejected_count: 0,
            })
            .collect();
        Self {
            peers,
            piece_count: mp,
            policy,
            round: 0,
            last_transfers: Vec::new(),
            corrupt_next: false,
            hashes: (0..mp).map(|i| digest(&content(i))).collect(),
            valid_transfers: 0,
            dropped_corrupt: 0,
        }
    }

    /// Arms a corrupt piece injection on the next round to demonstrate hash verification.
    pub fn inject_corrupt(&mut self) {
        self.corrupt_next = true;
    }

    /// Global availability count of each piece across the swarm.
    #[must_use]
    pub fn availability(&self) -> Vec<usize> {
        let mut counts = vec![0usize; self.piece_count];
        for p in &self.peers {
            for (i, &has) in p.pieces.iter().enumerate() {
                if has {
                    counts[i] += 1;
                }
            }
        }
        counts
    }

    /// Fraction of all peer-piece slots currently completed (`0..=1`).
    #[must_use]
    pub fn progress(&self) -> f64 {
        let total = self.peers.len() * self.piece_count;
        let done: usize = self
            .peers
            .iter()
            .map(|p| p.pieces.iter().filter(|&&h| h).count())
            .sum();
        done as f64 / total as f64
    }

    /// Advances one BitTorrent unchoke + piece exchange round.
    pub fn step(&mut self) {
        self.round += 1;
        self.last_transfers.clear();
        let np = self.peers.len();
        let avail = self.availability();

        // Reset temporary hash rejection flash marks.
        for p in &mut self.peers {
            p.hash_rejected.fill(false);
            p.unchoked.fill(false);
        }

        // Tit-for-tat unchoking: each peer unchokes its top 2 uploaders + 1 rotating optimistic slot.
        let opt_slot = (self.round as usize) % np;
        let mut planned: Vec<PieceTransfer> = Vec::new();
        for sender in 0..np {
            let mut candidates: Vec<usize> = (0..np).filter(|&r| r != sender).collect();
            candidates.sort_by(|&a, &b| {
                self.peers[sender].uploaded_from[b]
                    .cmp(&self.peers[sender].uploaded_from[a])
                    .then_with(|| {
                        ((a + self.round as usize) % np).cmp(&((b + self.round as usize) % np))
                    })
            });
            let mut unchoke_list: Vec<usize> = candidates.iter().take(2).copied().collect();
            if opt_slot != sender && !unchoke_list.contains(&opt_slot) {
                unchoke_list.push(opt_slot);
            }
            for receiver in unchoke_list {
                self.peers[sender].unchoked[receiver] = true;
                // Choose a piece sender has and receiver needs.
                let mut missing: Vec<usize> = (0..self.piece_count)
                    .filter(|&k| self.peers[sender].pieces[k] && !self.peers[receiver].pieces[k])
                    .collect();
                if missing.is_empty() {
                    continue;
                }
                let piece = match self.policy {
                    PiecePolicy::RarestFirst => {
                        missing.sort_by_key(|&k| (avail[k], (k + receiver) % self.piece_count));
                        missing[0]
                    }
                    PiecePolicy::Sequential => missing[0],
                };
                planned.push(PieceTransfer {
                    from: sender,
                    to: receiver,
                    piece,
                    valid: true,
                });
            }
        }

        // Apply transfers with hash check.
        for mut tr in planned {
            let mut bytes = content(tr.piece);
            if self.corrupt_next && tr.to != 0 {
                self.corrupt_next = false;
                bytes[0] ^= 1;
            }
            tr.valid = digest(&bytes) == self.hashes[tr.piece];
            if !tr.valid {
                self.peers[tr.to].hash_rejected[tr.piece] = true;
                self.peers[tr.to].rejected_count += 1;
                self.dropped_corrupt += 1;
            } else if !self.peers[tr.to].pieces[tr.piece] {
                self.peers[tr.to].pieces[tr.piece] = true;
                self.peers[tr.to].downloaded += 1;
                self.peers[tr.to].uploaded_from[tr.from] += 1;
                self.valid_transfers += 1;
            }
            self.last_transfers.push(tr);
        }
    }
}
