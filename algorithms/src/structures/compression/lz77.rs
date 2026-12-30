//! LZ77: "go back 23 bytes and copy 11" instead of writing the same words again.
//!
//! The encoder goes through the text and looks for the longest piece that it has already seen. To
//! find such pieces fast, it keeps a list of all places for each group of four bytes. The decoder
//! only copies, so it is much faster.
//!
//! Ziv and Lempel, *A Universal Algorithm for Sequential Data Compression*, 1977.

use super::DecodeError;

/// How far back a copy may reach.
pub const WINDOW: usize = 1 << 15;
/// A copy takes three bytes and a bit, so a shorter one saves nothing.
const SHORTEST: usize = 4;
/// With this, the length of a copy minus [`SHORTEST`] fits into a byte.
const LONGEST: usize = SHORTEST + 255;
/// How many places the encoder tries before it takes the best one.
const TRIES: usize = 64;

/// A piece of the compressed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    /// One byte as it is.
    Literal(u8),
    /// Go back by `distance` bytes and copy `length` bytes from there. If the length is larger than
    /// the distance, the copy also copies its own beginning. So `ab` becomes `abababab`.
    Copy {
        /// From 1 to [`WINDOW`].
        distance: usize,
        /// From 4 to 259.
        length: usize,
    },
}

/// Cuts a text into tokens. At each place, it takes the longest copy that it finds.
///
/// # Examples
///
/// ```
/// use algorithms::structures::compression::lz77::{Token, tokens};
///
/// let copy = Token::Copy { distance: 3, length: 6 };
/// let [a, b, c] = [b'a', b'b', b'c'].map(Token::Literal);
/// assert_eq!(tokens(b"abcabcabc"), [a, b, c, copy]);
/// ```
#[must_use]
pub fn tokens(bytes: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut places = Places::new(bytes);
    let mut at = 0;
    while at < bytes.len() {
        let step = match places.longest_match(at) {
            Some((distance, length)) => {
                tokens.push(Token::Copy { distance, length });
                length
            }
            None => {
                tokens.push(Token::Literal(bytes[at]));
                1
            }
        };
        for place in at..at + step {
            places.add(place);
        }
        at += step;
    }
    tokens
}

/// All places that the encoder has seen, in one chain for each hash of four bytes.
struct Places<'a> {
    bytes: &'a [u8],
    /// The last place for each hash.
    last: Vec<Option<usize>>,
    /// For each place, the one before it with the same hash. Places that are out of reach give their
    /// room to new ones.
    before: Vec<Option<usize>>,
}

impl<'a> Places<'a> {
    const HASHES: usize = 1 << 12;

    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            last: vec![None; Self::HASHES],
            before: vec![None; bytes.len().min(WINDOW)],
        }
    }

    fn hash(&self, at: usize) -> Option<usize> {
        let number = u32::from_le_bytes(*self.bytes[at..].first_chunk()?);
        Some(number.wrapping_mul(0x9e37_79b1) as usize >> 20)
    }

    fn add(&mut self, at: usize) {
        if let Some(hash) = self.hash(at) {
            self.before[at % WINDOW] = self.last[hash].replace(at);
        }
    }

    /// Distance and length of the longest match for the bytes at a place, the nearest one first.
    fn longest_match(&self, at: usize) -> Option<(usize, usize)> {
        let here = &self.bytes[at..];
        let here = &here[..here.len().min(LONGEST)];
        let first = self.last[self.hash(at)?];
        let mut best = None;
        let mut longest = SHORTEST - 1;
        let earlier = |&place: &usize| self.before[place % WINDOW];
        for place in std::iter::successors(first, earlier).take(TRIES) {
            if at - place > WINDOW {
                break;
            }
            let there = &self.bytes[place..];
            let length = here.iter().zip(there).take_while(|(a, b)| a == b).count();
            if length > longest {
                longest = length;
                best = Some((at - place, length));
            }
            if length == here.len() {
                break;
            }
        }
        best
    }
}

/// Writes the tokens as bytes.
///
/// Every group of eight tokens starts with a byte that has one bit for each of them, the first token
/// in the lowest bit. A 0 stands for a plain byte. A 1 stands for a copy with three bytes: the
/// distance minus 1 (2 bytes, the lowest one first) and the length minus 4.
#[must_use]
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for group in tokens(bytes).chunks(8) {
        let kinds = out.len();
        out.push(0);
        for (i, token) in group.iter().enumerate() {
            match *token {
                Token::Literal(byte) => out.push(byte),
                Token::Copy { distance, length } => {
                    out[kinds] |= 1 << i;
                    out.extend(((distance - 1) as u16).to_le_bytes());
                    out.push((length - SHORTEST) as u8);
                }
            }
        }
    }
    out
}

/// Reads what [`encode`] wrote.
///
/// # Errors
///
/// If the data ends inside of a copy, or if a copy starts before the first byte.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, DecodeError> {
    let mut out = Vec::new();
    let mut data = data.iter().copied();
    while let Some(kinds) = data.next() {
        for i in 0..8 {
            let Some(byte) = data.next() else { break };
            if kinds >> i & 1 == 0 {
                out.push(byte);
                continue;
            }
            let (Some(high), Some(length)) = (data.next(), data.next()) else {
                return Err(DecodeError::TooShort);
            };
            let distance = usize::from(u16::from_le_bytes([byte, high])) + 1;
            let start = out.len().checked_sub(distance);
            let start = start.ok_or(DecodeError::BadCopy)?;
            // One byte after the other, because a copy may need bytes that it has just written.
            for place in start..start + usize::from(length) + SHORTEST {
                out.push(out[place]);
            }
        }
    }
    Ok(out)
}
