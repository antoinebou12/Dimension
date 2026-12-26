//! SHA-256: a fingerprint of 32 bytes for any data.
//!
//! The same data always gives the same fingerprint, and nobody knows a way to find two different
//! inputs with the same one, or an input for a given one. The data is cut into blocks of 64 bytes.
//! Each block stirs a state of eight 32-bit words in 64 rounds of additions, rotations and
//! bit choices, so the time grows with the length and the memory stays the same.
//!
//! This version is made to be read. Use an audited library to protect real data.
//!
//! National Institute of Standards and Technology, *Secure Hash Standard*, FIPS 180-4, 2015.

/// The eight words before the first block: the first 32 bits after the point of the square roots
/// of the first 8 prime numbers. Constants with such a simple rule cannot hide a trap.
pub const START: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// One number for each round, so that no two rounds are the same: the first 32 bits after the
/// point of the cube roots of the first 64 prime numbers.
pub const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Stretches a block to 64 words, one for each round.
///
/// The first 16 are the block itself. Each later word mixes four words before it, so that every bit
/// of the block reaches many rounds.
#[inline]
#[must_use]
pub fn message_schedule(block: &[u8; 64]) -> [u32; 64] {
    let mut words = [0; 64];
    let (chunks, _) = block.as_chunks::<4>();
    for (word, chunk) in words.iter_mut().zip(chunks) {
        *word = u32::from_be_bytes(*chunk);
    }
    for t in 16..64 {
        let (x, y) = (words[t - 15], words[t - 2]);
        let near_start = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let near_end = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        words[t] = words[t - 16]
            .wrapping_add(near_start)
            .wrapping_add(words[t - 7])
            .wrapping_add(near_end);
    }
    words
}

/// One round. Six of the eight words only move to the next place, and two are new.
#[inline]
#[must_use]
pub const fn round([a, b, c, d, e, f, g, h]: [u32; 8], word: u32, constant: u32) -> [u32; 8] {
    // Each bit of e chooses between the bits of f and g.
    let choice = (e & f) ^ (!e & g);
    let turned_e = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
    // Each bit is the one that at least two of the three words have.
    let majority = (a & b) ^ (a & c) ^ (b & c);
    let turned_a = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);

    let first = h
        .wrapping_add(turned_e)
        .wrapping_add(choice)
        .wrapping_add(constant)
        .wrapping_add(word);
    let second = turned_a.wrapping_add(majority);
    [
        first.wrapping_add(second),
        a,
        b,
        c,
        d.wrapping_add(first),
        e,
        f,
        g,
    ]
}

/// Stirs one block into the state.
///
/// At the end, the old state is added to the new one. Without that step, all rounds could be undone
/// for a known block.
#[inline]
pub fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let words = message_schedule(block);
    let mut mixed = *state;
    for (word, constant) in words.into_iter().zip(ROUND_CONSTANTS) {
        mixed = round(mixed, word, constant);
    }
    for (old, new) in state.iter_mut().zip(mixed) {
        *old = old.wrapping_add(new);
    }
}

/// Takes data in pieces of any size and gives its fingerprint at the end.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::sha256::{Sha256, digest};
///
/// let mut hash = Sha256::new();
/// hash.update(b"a");
/// hash.update(b"bc");
/// assert_eq!(hash.finalize(), digest(b"abc"));
/// ```
#[derive(Debug, Clone)]
pub struct Sha256 {
    state: [u32; 8],
    /// Bytes that do not fill a block yet.
    rest: [u8; 64],
    /// Bytes so far. The lowest six bits say how many of them are in `rest`.
    length: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// Starts without data.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: START,
            rest: [0; 64],
            length: 0,
        }
    }

    /// Adds more data.
    pub fn update(&mut self, mut data: &[u8]) {
        let filled = (self.length % 64) as usize;
        self.length += data.len() as u64;
        if filled > 0 {
            let count = data.len().min(64 - filled);
            let (first, others) = data.split_at(count);
            self.rest[filled..filled + count].copy_from_slice(first);
            if filled + count < 64 {
                return;
            }
            compress(&mut self.state, &self.rest);
            data = others;
        }
        let (blocks, rest) = data.as_chunks::<64>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        self.rest[..rest.len()].copy_from_slice(rest);
    }

    /// Adds the padding and returns the 32 bytes of the fingerprint.
    #[must_use]
    pub fn finalize(mut self) -> [u8; 32] {
        let (bytes, count) = padding(self.length);
        self.update(&bytes[..count]);
        let mut out = [0; 32];
        let (chunks, _) = out.as_chunks_mut::<4>();
        for (chunk, word) in chunks.iter_mut().zip(self.state) {
            *chunk = word.to_be_bytes();
        }
        out
    }
}

/// What comes after `length` bytes of data to fill the last block: a single 1 bit, zeros, and the
/// length in bits. Only the first part of the array is used, and the second value is its size.
///
/// The length is there so that one message is never the start of the padded form of another one.
#[must_use]
pub fn padding(length: u64) -> ([u8; 72], usize) {
    let mut bytes = [0; 72];
    bytes[0] = 0x80;
    let filled = (length % 64) as usize;
    // The 1 bit and the length need nine bytes. If they do not fit, there is one more block.
    let count = if filled < 56 { 64 } else { 128 } - filled;
    bytes[count - 8..count].copy_from_slice(&(8 * length).to_be_bytes());
    (bytes, count)
}

/// The SHA-256 fingerprint of some bytes.
///
/// # Examples
///
/// ```
/// use algorithms::distributed::sha256::{digest, hex};
///
/// let fingerprint = hex(&digest(b"abc"));
/// assert!(fingerprint.starts_with("ba7816bf8f01cfea"));
/// ```
#[must_use]
pub fn digest(data: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(data);
    hash.finalize()
}

/// Two hexadecimal digits for each byte.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let digit = |value: u8| char::from(DIGITS[usize::from(value)]);
    bytes
        .iter()
        .flat_map(|byte| [digit(byte >> 4), digit(byte & 15)])
        .collect()
}
