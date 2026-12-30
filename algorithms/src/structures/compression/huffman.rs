//! Huffman codes: few bits for common bytes, many bits for rare ones.
//!
//! The codes come from a tree. Take the two rarest bytes and join them, so that they count as one
//! from now on. Repeat until one tree is left. The way from the top to a byte is its code: 0 for
//! left, 1 for right. No code is the beginning of another one, so the bits need no separators.
//!
//! Huffman, *A Method for the Construction of Minimum-Redundancy Codes*, 1952.

use super::{DecodeError, count_bytes};

/// Two parts of the tree that become one.
///
/// The first parts are single bytes, from 0 to 255. Part 256 is the first join, 257 the second one,
/// and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Join {
    /// The two rarest parts that were left.
    pub parts: [usize; 2],
    /// How often the bytes in both parts appear together.
    pub count: u64,
}

/// Builds the tree from the bottom to the top. The last join is the root.
///
/// There is no need for a heap: the counts of the joins never go down. So the rarest part is always
/// either the next one from the sorted bytes or the oldest join that is left.
#[must_use]
pub fn joins(counts: &[u64]) -> Vec<Join> {
    let mut bytes: Vec<usize> = (0..counts.len()).filter(|&byte| counts[byte] > 0).collect();
    bytes.sort_by_key(|&byte| counts[byte]);
    let mut bytes = bytes.into_iter().peekable();
    let mut joins: Vec<Join> = Vec::new();
    let mut used = 0;
    loop {
        let mut rarest = || {
            let join = joins.get(used).map(|join| join.count);
            // For equal counts, the byte goes first. That keeps the longest code short.
            if let Some(byte) = bytes.next_if(|&b| join.is_none_or(|join| counts[b] <= join)) {
                return Some((byte, counts[byte]));
            }
            let count = join?;
            used += 1;
            Some((counts.len() - 1 + used, count))
        };
        let (Some(a), Some(b)) = (rarest(), rarest()) else {
            return joins;
        };
        joins.push(Join {
            parts: [a.0, b.0],
            count: a.1 + b.1,
        });
    }
}

/// Number of bits for each byte, or 0 if it does not appear.
///
/// # Examples
///
/// ```
/// use algorithms::structures::compression::{count_bytes, huffman::code_lengths};
///
/// let lengths = code_lengths(&count_bytes(b"aaaabbc"));
/// assert_eq!([b'a', b'b', b'c'].map(|x| lengths[usize::from(x)]), [1, 2, 2]);
/// ```
#[must_use]
pub fn code_lengths(counts: &[u64; 256]) -> [u8; 256] {
    let mut lengths = [0; 256];
    lengths.copy_from_slice(&symbol_lengths(counts));
    lengths
}

/// Like [`code_lengths`], for any number of symbols.
pub(super) fn symbol_lengths(counts: &[u64]) -> Vec<u8> {
    let mut lengths = vec![0; counts.len()];
    let joins = joins(counts);
    if joins.is_empty() {
        // A single byte has no way to go, but it needs a code to be counted.
        if let Some(only) = counts.iter().position(|&count| count > 0) {
            lengths[only] = 1;
        }
        return lengths;
    }
    let mut depths = vec![0; joins.len()];
    for (i, join) in joins.iter().enumerate().rev() {
        for part in join.parts {
            match part.checked_sub(counts.len()) {
                Some(join) => depths[join] = depths[i] + 1,
                None => lengths[part] = depths[i] + 1,
            }
        }
    }
    lengths
}

/// The codes for given lengths, in the lowest bits of each number.
///
/// The lengths alone fix the codes ("canonical" codes), so that nobody has to store the tree:
/// shorter codes come first, and codes with the same length are sorted by byte. Each code is the
/// one before plus 1, with zeros added at the end when the length grows.
#[must_use]
pub fn canonical_codes(lengths: &[u8; 256]) -> [u64; 256] {
    let mut codes = [0; 256];
    codes.copy_from_slice(&symbol_codes(lengths));
    codes
}

/// Like [`canonical_codes`], for any number of symbols.
pub(super) fn symbol_codes(lengths: &[u8]) -> Vec<u64> {
    let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&i| lengths[i] > 0).collect();
    symbols.sort_by_key(|&symbol| lengths[symbol]);
    let mut codes = vec![0; lengths.len()];
    let (mut next, mut before) = (0_u64, 0);
    for symbol in symbols {
        next <<= lengths[symbol] - before;
        before = lengths[symbol];
        codes[symbol] = next;
        next += 1;
    }
    codes
}

/// The bytes that have a code, in the order of their codes.
fn sorted_bytes(lengths: &[u8; 256]) -> Vec<u8> {
    let mut bytes: Vec<u8> = (0..=255).collect();
    bytes.retain(|&byte| lengths[usize::from(byte)] > 0);
    bytes.sort_by_key(|&byte| lengths[usize::from(byte)]);
    bytes
}

/// No code gets longer than this: for a code of n bits, the text needs at least as many bytes as the
/// Fibonacci number n + 2, and a text has fewer than 2³² bytes.
const LONGEST: usize = 48;

/// Writes the bytes with the best code for them.
///
/// The result has the number of bytes (4 bytes), the number of different bytes minus 1, a pair of
/// byte and code length for each of them, and then the codes. Nothing stays nothing.
///
/// # Panics
///
/// If there are 2³² bytes or more.
#[must_use]
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let count = u32::try_from(bytes.len()).expect("too many bytes for one text");
    let lengths = code_lengths(&count_bytes(bytes));
    let codes = canonical_codes(&lengths);
    let table = sorted_bytes(&lengths);

    let mut out = count.to_le_bytes().to_vec();
    out.push((table.len() - 1) as u8);
    for byte in table {
        out.extend([byte, lengths[usize::from(byte)]]);
    }
    // Bits wait here until there are eight of them. The newest one is the lowest.
    let (mut bits, mut waiting) = (0_u64, 0);
    for &byte in bytes {
        let byte = usize::from(byte);
        bits = bits << lengths[byte] | codes[byte];
        waiting += lengths[byte];
        while waiting >= 8 {
            waiting -= 8;
            out.push((bits >> waiting) as u8);
        }
    }
    if waiting > 0 {
        out.push((bits << (8 - waiting)) as u8);
    }
    out
}

/// Reads what [`encode`] wrote.
///
/// # Errors
///
/// If the data ends too early, or if its table or one of its codes makes no sense.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, DecodeError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let (count, rest) = data.split_first_chunk().ok_or(DecodeError::TooShort)?;
    let count = u32::from_le_bytes(*count) as usize;
    let (&more, rest) = rest.split_first().ok_or(DecodeError::TooShort)?;
    let (table, codes) = rest
        .split_at_checked(2 * (usize::from(more) + 1))
        .ok_or(DecodeError::TooShort)?;
    let decoder = Decoder::new(table.as_chunks().0)?;
    // Each byte has one bit at least. So a wrong count cannot ask for a lot of memory.
    if count > 8 * codes.len() {
        return Err(DecodeError::TooShort);
    }
    let mut bits = codes
        .iter()
        .flat_map(|byte| (0..8).rev().map(move |i| byte >> i & 1));
    (0..count).map(|_| decoder.next(&mut bits)).collect()
}

struct Decoder {
    /// The number of codes with each length.
    counts: [u64; LONGEST + 1],
    /// The bytes in the order of their codes.
    bytes: Vec<u8>,
}

impl Decoder {
    /// Takes pairs of byte and code length, sorted by code.
    fn new(table: &[[u8; 2]]) -> Result<Self, DecodeError> {
        let mut counts = [0; LONGEST + 1];
        for &[_, length] in table {
            if !(1..=LONGEST).contains(&usize::from(length)) {
                return Err(DecodeError::BadCode);
            }
            counts[usize::from(length)] += 1;
        }
        // A code of n bits takes 1/2ⁿ of all possible bits. Together, they must take all of them,
        // unless there is only one code.
        let taken: u64 = (1..=LONGEST).map(|n| counts[n] << (LONGEST - n)).sum();
        let complete = taken == 1 << LONGEST || table.len() == 1;
        if !complete || !table.is_sorted_by_key(|pair| pair[1]) {
            return Err(DecodeError::BadCode);
        }
        let bytes = table.iter().map(|pair| pair[0]).collect();
        Ok(Self { counts, bytes })
    }

    /// Reads one code. All codes of one length follow each other, so it only has to know how many
    /// there are of each length.
    fn next(&self, bits: &mut impl Iterator<Item = u8>) -> Result<u8, DecodeError> {
        let (mut code, mut first, mut shorter) = (0, 0, 0);
        for &count in &self.counts[1..] {
            code = 2 * code + u64::from(bits.next().ok_or(DecodeError::TooShort)?);
            first *= 2;
            if code < first + count {
                return Ok(self.bytes[(shorter + code - first) as usize]);
            }
            first += count;
            shorter += count;
        }
        Err(DecodeError::BadCode)
    }
}
