//! Distributed systems: hashes, blockchains and agreement.

use algorithms::distributed::blockchain::{self, BlockHeader, Target};
use algorithms::distributed::forks::{Found, MiningRace};
use algorithms::distributed::merkle::{self, Hash};
use algorithms::distributed::raft::{Body, Cluster, Node, Role, Travel};
use algorithms::distributed::sha256;
use wasm_bindgen::prelude::*;

/// Exactly `N` items.
fn exactly<const N: usize, T: Copy>(what: &str, items: &[T]) -> Result<[T; N], String> {
    items
        .try_into()
        .map_err(|_| format!("{what} needs {N} items, got {}", items.len()))
}

/// The SHA-256 fingerprint of some bytes.
#[wasm_bindgen(js_name = sha256Digest)]
pub fn sha256_digest(data: &[u8]) -> Vec<u8> {
    sha256::digest(data).to_vec()
}

/// The data with its padding, so that its length is a multiple of 64.
#[wasm_bindgen(js_name = sha256Padded)]
pub fn sha256_padded(data: &[u8]) -> Vec<u8> {
    let (bytes, count) = sha256::padding(data.len() as u64);
    [data, &bytes[..count]].concat()
}

/// The eight words before the first block.
#[wasm_bindgen(js_name = sha256Start)]
pub fn sha256_start() -> Vec<u32> {
    sha256::START.to_vec()
}

/// The fixed words of the 64 rounds.
#[wasm_bindgen(js_name = sha256Constants)]
pub fn sha256_constants() -> Vec<u32> {
    sha256::ROUND_CONSTANTS.to_vec()
}

/// The 64 words that a block becomes.
#[wasm_bindgen(js_name = sha256Schedule)]
pub fn sha256_schedule(block: &[u8]) -> Result<Vec<u32>, String> {
    Ok(sha256::message_schedule(&exactly("a block", block)?).to_vec())
}

/// The eight words before the first round and after each of the 64 rounds, 65 × 8 numbers.
#[wasm_bindgen(js_name = sha256Rounds)]
pub fn sha256_rounds(state: &[u32], block: &[u8]) -> Result<Vec<u32>, String> {
    let mut state = exactly("the state", state)?;
    let words = sha256::message_schedule(&exactly("a block", block)?);
    let mut out = state.to_vec();
    for (word, constant) in words.into_iter().zip(sha256::ROUND_CONSTANTS) {
        state = sha256::round(state, word, constant);
        out.extend(state);
    }
    Ok(out)
}

/// The eight words after a whole block.
#[wasm_bindgen(js_name = sha256Compress)]
pub fn sha256_compress(state: &[u32], block: &[u8]) -> Result<Vec<u32>, String> {
    let mut state = exactly("the state", state)?;
    sha256::compress(&mut state, &exactly("a block", block)?);
    Ok(state.to_vec())
}

/// Turns each bit of the data around, one at a time, and counts how many bits of the fingerprint
/// change. One count for each bit.
#[wasm_bindgen(js_name = sha256Changes)]
pub fn sha256_changes(data: &[u8]) -> Vec<u32> {
    let before = sha256::digest(data);
    let mut changed = data.to_vec();
    let turn = |bit: usize| {
        changed[bit / 8] ^= 1 << (bit % 8);
        let after = sha256::digest(&changed);
        changed[bit / 8] ^= 1 << (bit % 8);
        let pairs = before.iter().zip(after);
        pairs.map(|(a, b)| (a ^ b).count_ones()).sum()
    };
    (0..8 * data.len()).map(turn).collect()
}

/// SHA-256 twice, as in Bitcoin.
#[wasm_bindgen(js_name = doubleSha256)]
pub fn double_sha256(data: &[u8]) -> Vec<u8> {
    merkle::double_sha256(data).to_vec()
}

/// The 80 bytes of a block header.
#[wasm_bindgen(js_name = blockHeader)]
pub fn block_header(
    version: u32,
    previous: &[u8],
    merkle_root: &[u8],
    time: u32,
    target_bits: u32,
    nonce: u32,
) -> Result<Vec<u8>, String> {
    let header = BlockHeader {
        version,
        previous: exactly("a hash", previous)?,
        merkle_root: exactly("a hash", merkle_root)?,
        time,
        target_bits,
        nonce,
    };
    Ok(header.to_bytes().to_vec())
}

fn read_header(bytes: &[u8]) -> Result<BlockHeader, String> {
    Ok(BlockHeader::from_bytes(&exactly("a header", bytes)?))
}

fn read_target(bits: u32) -> Result<Target, String> {
    Target::from_compact(bits).ok_or_else(|| format!("{bits:#x} is not a target"))
}

/// Whether the hash of a header is small enough for its own target.
#[wasm_bindgen(js_name = blockIsSolved)]
pub fn block_is_solved(header: &[u8]) -> Result<bool, String> {
    let header = read_header(header)?;
    let target = Target::from_compact(header.target_bits);
    Ok(target.is_some_and(|target| target.is_met_by(&header.hash())))
}

/// Tries `count` numbers, starting with the one in the header. Returns the first one whose hash
/// starts with this many zero bits, whatever target the header has.
#[wasm_bindgen(js_name = blockSearch)]
pub fn block_search(header: &[u8], zero_bits: u32, count: u32) -> Result<Option<u32>, String> {
    let target = Target::with_zero_bits(zero_bits.min(255));
    Ok(blockchain::search(&read_header(header)?, &target, count))
}

/// The target as a number with 32 bytes, the highest first.
#[wasm_bindgen(js_name = blockTarget)]
pub fn block_target(bits: u32) -> Result<Vec<u8>, String> {
    Ok(read_target(bits)?.to_bytes().to_vec())
}

/// The short form of the target for hashes that start with this many zero bits.
#[wasm_bindgen(js_name = blockTargetBits)]
pub fn block_target_bits(zero_bits: u32) -> Result<u32, String> {
    if zero_bits > 255 {
        return Err("a hash has 256 bits".into());
    }
    Ok(Target::with_zero_bits(zero_bits).to_compact())
}

/// How many tries a block with this target takes on average.
#[wasm_bindgen(js_name = blockWork)]
pub fn block_work(bits: u32) -> Result<f64, String> {
    Ok(read_target(bits)?.work() as f64)
}

/// The difficulty of a target. The first Bitcoin block has 1.
#[wasm_bindgen(js_name = blockDifficulty)]
pub fn block_difficulty(bits: u32) -> Result<f64, String> {
    Ok(read_target(bits)?.difficulty())
}

fn read_hashes(bytes: &[u8]) -> Result<Vec<Hash>, String> {
    let (hashes, rest) = bytes.as_chunks::<32>();
    if !rest.is_empty() {
        return Err("a hash has 32 bytes".into());
    }
    Ok(hashes.to_vec())
}

/// All rows of a Merkle tree, from the entries to the root, as one list of hashes.
#[wasm_bindgen(js_name = merkleRows)]
pub fn merkle_rows(entries: &[u8]) -> Result<Vec<u8>, String> {
    let mut row = read_hashes(entries)?;
    let mut out = row.as_flattened().to_vec();
    while row.len() > 1 {
        row = merkle::row_above(&row);
        out.extend(row.as_flattened());
    }
    Ok(out)
}

/// The other half of each pair, from an entry up to the root.
#[wasm_bindgen(js_name = merkleProof)]
pub fn merkle_proof(entries: &[u8], index: usize) -> Result<Vec<u8>, String> {
    let proof = merkle::prove(&read_hashes(entries)?, index);
    let proof = proof.ok_or_else(|| format!("there is no entry {index}"))?;
    Ok(proof.as_flattened().to_vec())
}

/// Whether a proof leads from an entry to the root.
#[wasm_bindgen(js_name = merkleVerify)]
pub fn merkle_verify(
    root: &[u8],
    entry: &[u8],
    index: usize,
    proof: &[u8],
) -> Result<bool, String> {
    let (root, entry) = (exactly("a hash", root)?, exactly("a hash", entry)?);
    Ok(merkle::verify(&root, &entry, index, &read_hashes(proof)?))
}

/// Miners that hear of each other's blocks after a delay.
#[wasm_bindgen]
pub struct ForkRace {
    race: MiningRace,
    miners: usize,
}

#[wasm_bindgen]
impl ForkRace {
    /// Shares of the power, average time between two blocks, delay of the news, and a seed.
    #[wasm_bindgen(constructor)]
    pub fn new(shares: &[f64], interval: f64, delay: f64, seed: u32) -> Result<ForkRace, String> {
        let is_size = |v: &f64| (0.0..1e9).contains(v);
        if shares.is_empty() || !shares.iter().chain([&interval, &delay]).all(is_size) {
            return Err("shares and times must be 0 or more".into());
        }
        if interval == 0.0 {
            return Err("blocks need some time".into());
        }
        Ok(Self {
            race: MiningRace::new(shares, interval, delay, seed.into()),
            miners: shares.len(),
        })
    }

    /// Goes on until a time.
    #[wasm_bindgen(js_name = runUntil)]
    pub fn run_until(&mut self, time: f64) {
        self.race.run_until(time);
    }

    /// Four numbers for each block: miner or −1, time, block before it, and height.
    pub fn blocks(&self) -> Vec<f64> {
        let numbers = |b: &Found| {
            let miner = b.miner.map_or(-1.0, |m| m as f64);
            [miner, b.time, b.parent as f64, b.height as f64]
        };
        self.race.blocks().iter().flat_map(numbers).collect()
    }

    /// The blocks of the valid chain of one miner, from the last one to the first.
    pub fn valid(&self, miner: usize) -> Result<Vec<usize>, String> {
        if miner >= self.miners {
            return Err(format!("no miner {miner}"));
        }
        Ok(self.race.valid(miner))
    }
}

/// Computers that agree on a list with Raft.
#[wasm_bindgen]
pub struct RaftCluster {
    cluster: Cluster,
}

#[wasm_bindgen]
impl RaftCluster {
    /// Computers that all run.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, seed: u32) -> Result<RaftCluster, String> {
        if !(1..=9).contains(&count) {
            return Err(format!("there can be 1 to 9 computers, got {count}"));
        }
        let cluster = Cluster::new(count, seed.into());
        Ok(Self { cluster })
    }

    /// Goes on for some milliseconds.
    pub fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.cluster.step();
        }
    }

    /// Sets how many milliseconds a message takes, and the chance that it gets lost.
    #[wasm_bindgen(js_name = setNetwork)]
    pub fn set_network(&mut self, delay: u16, loss: f64) {
        self.cluster.delay = delay.into();
        self.cluster.loss = loss;
    }

    fn check(&self, id: usize) -> Result<(), String> {
        if id >= self.cluster.nodes().len() {
            return Err(format!("no computer {id}"));
        }
        Ok(())
    }

    /// Stops a computer or starts it again.
    #[wasm_bindgen(js_name = setRunning)]
    pub fn set_running(&mut self, id: usize, is_running: bool) -> Result<(), String> {
        self.check(id)?;
        self.cluster.set_running(id, is_running);
        Ok(())
    }

    /// Cuts the network, so that only computers with the same number reach each other.
    pub fn split(&mut self, sides: &[u32]) -> Result<(), String> {
        if sides.len() != self.cluster.nodes().len() {
            return Err("there must be one number for each computer".into());
        }
        self.cluster.split(sides);
        Ok(())
    }

    /// Gives a value to a computer, and returns whether it took it. Only a running leader does.
    pub fn propose(&mut self, id: usize, value: u32) -> Result<bool, String> {
        self.check(id)?;
        Ok(self.cluster.propose_to(id, value))
    }

    /// Milliseconds since the start.
    #[wasm_bindgen(getter)]
    pub fn now(&self) -> f64 {
        self.cluster.now() as f64
    }

    /// Six numbers for each computer: 1 if it runs, term, role (0 follower, 1 candidate, 2 leader),
    /// number of committed entries, ticks until it acts, and who got its vote or −1.
    pub fn nodes(&self) -> Vec<i32> {
        let numbers = |(id, node): (usize, &Node)| {
            [
                self.cluster.is_running(id).into(),
                node.term() as i32,
                match node.role() {
                    Role::Follower => 0,
                    Role::Candidate => 1,
                    Role::Leader => 2,
                },
                node.committed().len() as i32,
                node.timer() as i32,
                node.voted_for().map_or(-1, |id| id as i32),
            ]
        };
        let nodes = self.cluster.nodes().iter().enumerate();
        nodes.flat_map(numbers).collect()
    }

    /// The log of a computer: term and value of each entry.
    pub fn log(&self, id: usize) -> Result<Vec<u32>, String> {
        self.check(id)?;
        let log = self.cluster.nodes()[id].log();
        Ok(log.iter().flat_map(|e| [e.term as u32, e.value]).collect())
    }

    /// Six numbers for each message on its way: from, to, kind (0 asks for a vote, 1 vote,
    /// 2 heartbeat, 3 new entries, 4 answer), 1 for a yes, part of the way from 0 to 1, and 1 if it
    /// gets lost.
    pub fn messages(&self) -> Vec<f64> {
        let numbers = |travel: &Travel| {
            let message = &travel.message;
            let (kind, yes) = match &message.body {
                Body::RequestVote { .. } => (0.0, true),
                Body::Vote { granted } => (1.0, *granted),
                Body::Append { entries, .. } if entries.is_empty() => (2.0, true),
                Body::Append { .. } => (3.0, true),
                Body::Appended { success, .. } => (4.0, *success),
            };
            let done = (self.cluster.now() - travel.sent) as f64;
            [
                message.from as f64,
                message.to as f64,
                kind,
                yes.into(),
                done / (travel.arrives - travel.sent) as f64,
                travel.is_lost.into(),
            ]
        };
        self.cluster.travels().iter().flat_map(numbers).collect()
    }
}
