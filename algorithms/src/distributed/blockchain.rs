//! A blockchain at its lowest level: linked headers, a puzzle for each, and the rule of most work.
//!
//! Every block contains the hash of the block before it. So nobody can change an old block without
//! changing all blocks after it. That alone would be easy, and for this reason each hash also has
//! to be a small number. Nobody knows a better way to get one than to try, so a chain shows how much
//! work went into it, and the one with the most work counts. Finding a block takes many tries, and
//! checking it takes one.
//!
//! The formats are the ones of Bitcoin. This is an explanation of the data structure, and not a
//! node: there are no transactions, signatures or connections.
//!
//! Nakamoto, *Bitcoin: A Peer-to-Peer Electronic Cash System*, 2008.

use super::merkle::{Hash, double_sha256};
use super::sha256::{Sha256, digest};
use std::collections::HashMap;
use std::fmt;

/// The largest number that a hash may be, with 256 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    // The order of the fields makes the comparison right.
    high: u128,
    low: u128,
}

/// The target of the first Bitcoin block, which has the difficulty 1.
pub const EASIEST_BITCOIN_TARGET: Target = Target {
    high: 0xffff << 80,
    low: 0,
};

impl Target {
    /// Hashes that start with this many zero bits when they are written as a number.
    ///
    /// # Panics
    ///
    /// If `count` is more than 255.
    #[must_use]
    pub const fn with_zero_bits(count: u32) -> Self {
        assert!(count < 256, "no hash would be small enough");
        if count < 128 {
            Self {
                high: u128::MAX >> count,
                low: u128::MAX,
            }
        } else {
            Self {
                high: 0,
                low: u128::MAX >> (count - 128),
            }
        }
    }

    /// Reads the short form in a block header: one byte for the number of bytes, and the three
    /// highest bytes of the number, like 1.23 · 10⁴⁵ with base 256.
    ///
    /// Returns `None` if the number is zero, negative or too large.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::distributed::blockchain::{EASIEST_BITCOIN_TARGET, Target};
    ///
    /// // 0x00ffff, followed by more bytes until there are 0x1d = 29 of them.
    /// let target = Target::from_compact(0x1d00_ffff).unwrap();
    /// assert_eq!(target, EASIEST_BITCOIN_TARGET);
    /// assert_eq!(target.to_compact(), 0x1d00_ffff);
    /// ```
    #[must_use]
    pub const fn from_compact(bits: u32) -> Option<Self> {
        let size = bits >> 24;
        let digits = (bits & 0x7f_ffff) as u128;
        let is_negative = bits & 0x80_0000 != 0;
        if is_negative {
            return None;
        }
        let new = if size <= 3 {
            Self {
                high: 0,
                low: digits >> (8 * (3 - size)),
            }
        } else {
            let shift = 8 * (size - 3);
            let is_too_large = shift >= 256 || (shift > 232 && digits >> (256 - shift) != 0);
            if is_too_large {
                return None;
            }
            Self {
                high: if shift < 128 {
                    digits >> (128 - shift)
                } else {
                    digits << (shift - 128)
                },
                low: if shift < 128 { digits << shift } else { 0 },
            }
        };
        if new.high == 0 && new.low == 0 {
            return None;
        }
        Some(new)
    }

    /// Writes the short form. It rounds down to three bytes.
    #[must_use]
    pub fn to_compact(self) -> u32 {
        let bytes = self.to_bytes();
        let skipped = bytes.iter().take_while(|&&byte| byte == 0).count();
        let digit = |i: usize| u32::from(bytes.get(skipped + i).copied().unwrap_or(0));
        let digits = digit(0) << 16 | digit(1) << 8 | digit(2);
        let size = (32 - skipped) as u32;
        // The highest bit is the sign, so a number that needs it gets one more byte.
        if digits & 0x80_0000 != 0 {
            (size + 1) << 24 | digits >> 8
        } else {
            size << 24 | digits
        }
    }

    /// The 32 bytes of the number, with the highest first.
    #[must_use]
    pub fn to_bytes(self) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[..16].copy_from_slice(&self.high.to_be_bytes());
        bytes[16..].copy_from_slice(&self.low.to_be_bytes());
        bytes
    }

    /// Whether a hash is small enough. The last byte of a hash is the highest of the number, which
    /// is why Bitcoin hashes are always shown back to front.
    #[inline]
    #[must_use]
    pub fn is_met_by(&self, hash: &Hash) -> bool {
        let (halves, _) = hash.as_chunks::<16>();
        let number = Self {
            high: u128::from_le_bytes(halves[1]),
            low: u128::from_le_bytes(halves[0]),
        };
        number <= *self
    }

    /// How many tries it takes on average: 2²⁵⁶ / (target + 1), rounded down.
    ///
    /// The largest `u128` stands for everything above it, which no computer will ever reach.
    #[must_use]
    pub const fn work(&self) -> u128 {
        let (low, carry) = self.low.overflowing_add(1);
        let (high, carry) = self.high.overflowing_add(carry as u128);
        if carry {
            return 1;
        }
        // Long division as on paper, one bit after the other. The number is a 1 and 256 zeros.
        let mut rest = Self { high: 0, low: 1 };
        let mut result: u128 = 0;
        let mut step = 0;
        while step < 256 {
            if result >> 127 == 1 {
                return u128::MAX;
            }
            let carry = rest.high >> 127 == 1;
            rest.high = rest.high << 1 | rest.low >> 127;
            rest.low <<= 1;
            result <<= 1;
            if carry || rest.high > high || (rest.high == high && rest.low >= low) {
                let (difference, borrow) = rest.low.overflowing_sub(low);
                rest.low = difference;
                rest.high = rest.high.wrapping_sub(high).wrapping_sub(borrow as u128);
                result |= 1;
            }
            step += 1;
        }
        result
    }

    /// How many times harder this is than [`EASIEST_BITCOIN_TARGET`].
    #[must_use]
    pub fn difficulty(&self) -> f64 {
        let size = |t: &Self| t.high as f64 * 2.0_f64.powi(128) + t.low as f64;
        size(&EASIEST_BITCOIN_TARGET) / size(self)
    }
}

/// The 80 bytes that hold a chain together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockHeader {
    /// Which rules the block follows.
    pub version: u32,
    /// Hash of the header before this one.
    pub previous: Hash,
    /// Root of the [Merkle tree](super::merkle) of everything in the block.
    pub merkle_root: Hash,
    /// Seconds since the start of 1970.
    pub time: u32,
    /// The target in its short form, see [`Target::from_compact`].
    pub target_bits: u32,
    /// A number without a meaning. Miners change it until the hash is small enough.
    pub nonce: u32,
}

impl BlockHeader {
    /// Reads a header. Numbers start with their lowest byte.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; 80]) -> Self {
        let number = |at: usize| u32::from_le_bytes(std::array::from_fn(|i| bytes[at + i]));
        Self {
            version: number(0),
            previous: std::array::from_fn(|i| bytes[4 + i]),
            merkle_root: std::array::from_fn(|i| bytes[36 + i]),
            time: number(68),
            target_bits: number(72),
            nonce: number(76),
        }
    }

    /// The bytes that are hashed.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 80] {
        let mut bytes = [0; 80];
        bytes[..4].copy_from_slice(&self.version.to_le_bytes());
        bytes[4..36].copy_from_slice(&self.previous);
        bytes[36..68].copy_from_slice(&self.merkle_root);
        bytes[68..72].copy_from_slice(&self.time.to_le_bytes());
        bytes[72..76].copy_from_slice(&self.target_bits.to_le_bytes());
        bytes[76..].copy_from_slice(&self.nonce.to_le_bytes());
        bytes
    }

    /// The name of the block: SHA-256 of SHA-256 of its bytes.
    #[must_use]
    pub fn hash(&self) -> Hash {
        double_sha256(&self.to_bytes())
    }
}

/// Tries up to `count` numbers, starting with `header.nonce`, and returns the first one that makes
/// the hash small enough. The target comes from the header.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::blockchain::{BlockHeader, Target, mine};
///
/// let target = Target::with_zero_bits(8);
/// let mut header = BlockHeader {
///     version: 1,
///     previous: [0; 32],
///     merkle_root: [7; 32],
///     time: 0,
///     target_bits: target.to_compact(),
///     nonce: 0,
/// };
/// header.nonce = mine(&header, 100_000).expect("a hash of 256 is small enough");
/// assert!(target.is_met_by(&header.hash()));
/// ```
#[must_use]
pub fn mine(header: &BlockHeader, count: u32) -> Option<u32> {
    search(header, &Target::from_compact(header.target_bits)?, count)
}

/// Like [`mine`], but with any target. With an easier one, it also finds the near misses.
///
/// The number is in the last 16 bytes. So the first 64 bytes, which are a whole block of SHA-256, are
/// only hashed once. That saves a third of the work.
#[must_use]
pub fn search(header: &BlockHeader, target: &Target, count: u32) -> Option<u32> {
    let bytes = header.to_bytes();
    let mut start = Sha256::new();
    start.update(&bytes[..64]);
    let mut end: [u8; 16] = std::array::from_fn(|i| bytes[64 + i]);
    for step in 0..count {
        let nonce = header.nonce.checked_add(step)?;
        end[12..].copy_from_slice(&nonce.to_le_bytes());
        let mut hash = start.clone();
        hash.update(&end);
        if target.is_met_by(&digest(&hash.finalize())) {
            return Some(nonce);
        }
    }
    None
}

/// Why a header does not belong to a chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockError {
    /// The block before it is not known.
    UnknownParent,
    /// The chain has this block already.
    Known,
    /// The short form of the target is not a valid number.
    WrongTarget,
    /// The hash is larger than the target, so nobody did the work.
    NotEnoughWork,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownParent => "the block before this one is not known",
            Self::Known => "this block is already in the chain",
            Self::WrongTarget => "the target is not a valid number",
            Self::NotEnoughWork => "the hash is larger than the target",
        })
    }
}

impl std::error::Error for BlockError {}

/// A block with its place in a [`Chain`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// The header that was added.
    pub header: BlockHeader,
    /// Its hash.
    pub hash: Hash,
    /// Number of the block before it, or `None` for the first one.
    pub parent: Option<usize>,
    /// How many blocks come before it.
    pub height: u64,
    /// Work of this block and all blocks before it.
    pub total_work: u128,
}

/// All known blocks. They form a tree, and the branch with the most work is the valid chain.
///
/// A real node also computes from the times of older blocks which target a header must have. Here,
/// every valid target is fine, and an easier one simply counts less.
#[derive(Debug, Clone)]
pub struct Chain {
    blocks: Vec<Block>,
    places: HashMap<Hash, usize>,
    tip: usize,
}

impl Chain {
    /// A chain with only one block. Everybody has to agree on it before.
    ///
    /// # Errors
    ///
    /// [`BlockError`] if the header does not meet its own target.
    pub fn new(first: BlockHeader) -> Result<Self, BlockError> {
        let mut chain = Self {
            blocks: Vec::new(),
            places: HashMap::new(),
            tip: 0,
        };
        chain.push(first, None)?;
        Ok(chain)
    }

    /// Adds a block after any known block, and returns its number. If its branch now has more work
    /// than the old one, it becomes the valid chain. With equal work, the first one stays.
    ///
    /// # Errors
    ///
    /// [`BlockError`] if the block is wrong, known already, or not connected to the others.
    pub fn add(&mut self, header: BlockHeader) -> Result<usize, BlockError> {
        let parent = self.places.get(&header.previous).copied();
        self.push(header, Some(parent.ok_or(BlockError::UnknownParent)?))
    }

    fn push(&mut self, header: BlockHeader, parent: Option<usize>) -> Result<usize, BlockError> {
        let target = Target::from_compact(header.target_bits).ok_or(BlockError::WrongTarget)?;
        let hash = header.hash();
        if !target.is_met_by(&hash) {
            return Err(BlockError::NotEnoughWork);
        }
        if self.places.contains_key(&hash) {
            return Err(BlockError::Known);
        }
        let (height, work_before) = parent.map_or((0, 0), |p| {
            (self.blocks[p].height + 1, self.blocks[p].total_work)
        });
        let number = self.blocks.len();
        self.blocks.push(Block {
            header,
            hash,
            parent,
            height,
            total_work: work_before.saturating_add(target.work()),
        });
        self.places.insert(hash, number);
        if self.blocks[number].total_work > self.blocks[self.tip].total_work {
            self.tip = number;
        }
        Ok(number)
    }

    /// All blocks in the order in which they came.
    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Number of the last block of the branch with the most work.
    #[must_use]
    pub const fn tip(&self) -> usize {
        self.tip
    }

    /// Numbers of the blocks of the valid chain, from the last one back to the first.
    pub fn valid(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(self.tip), |&number| self.blocks[number].parent)
    }
}
