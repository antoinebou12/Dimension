//! DEFLATE, the format inside ZIP files, PNG pictures and most web pages on their way to you.
//!
//! First [`lz77`] replaces repeated pieces by copies. Then all that is left gets [`huffman`] codes:
//! one set for the bytes and the lengths of the copies, and a second one for their distances. A set
//! has only about 30 codes for all lengths. A code stands for a range, for example 19 to 22, and a
//! few plain bits after it say which one it is.
//!
//! The data is a row of blocks, so the codes can change with the data. Each block has its own codes,
//! the fixed ones from the standard, or plain bytes, whatever is shortest.
//!
//! Deutsch, *DEFLATE Compressed Data Format Specification*, RFC 1951, 1996.

use super::inflate::inflate;
use super::lz77::{self, Token};
use super::{DecodeError, huffman};

/// The longest code for a byte, a length or a distance.
pub(super) const LONGEST: usize = 15;
/// The longest code for the length of a code.
const LONGEST_INNER: usize = 7;
/// Tokens in a block. New codes for the next block cost about 80 bytes.
const BLOCK: usize = 1 << 14;
/// The symbol after the last byte of a block. The lengths of copies come after it.
const END: usize = 256;
/// The longest copy, which has a symbol for itself.
const LONGEST_COPY: usize = 258;

/// The lengths of the inner codes come in this order, because the last ones are often not needed.
pub(super) const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The shortest length for each symbol from 257 on, and how many bits get added to it.
pub(super) const LENGTHS: [(u16, u8); 28] = steps(3, 8, 4);
/// The same for the distances.
pub(super) const DISTANCES: [(u16, u8); 30] = steps(1, 4, 2);

/// Counts up: `plain` steps without extra bits, then one bit more for each `group` of steps.
const fn steps<const N: usize>(first: u16, plain: usize, group: usize) -> [(u16, u8); N] {
    let mut table = [(first, 0); N];
    let mut i = 1;
    while i < N {
        let (base, bits) = table[i - 1];
        let more = if i < plain {
            0
        } else {
            (i - plain) / group + 1
        };
        table[i] = (base + (1 << bits), more as u8);
        i += 1;
    }
    table
}

/// Code lengths of the blocks that do not bring their own codes. All distances have 5 bits there.
pub(super) fn fixed_lengths() -> [u8; 288] {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    lengths
}

/// Packs bytes.
///
/// # Examples
///
/// ```
/// use algorithms::structures::compression::deflate;
///
/// let text = "She sells sea shells by the sea shore. ".repeat(20);
/// let small = deflate::encode(text.as_bytes());
/// assert!(small.len() < 60);
/// assert_eq!(deflate::decode(&small, text.len())?.0, text.as_bytes());
/// # Ok::<(), algorithms::structures::compression::DecodeError>(())
/// ```
#[must_use]
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    let tokens = lz77::tokens(bytes);
    let mut out = Bits::default();
    let mut rest = bytes;
    let mut blocks = tokens.chunks(BLOCK).peekable();
    loop {
        let block = blocks.next().unwrap_or_default();
        let length = |token: &Token| match token {
            Token::Literal(_) => 1,
            Token::Copy { length, .. } => *length,
        };
        let (plain, after) = rest.split_at(block.iter().map(length).sum());
        rest = after;
        let last = blocks.peek().is_none();
        out.write(usize::from(last), 1);
        write_block(&mut out, block, plain);
        if last {
            out.align();
            return out.bytes;
        }
    }
}

/// Unpacks what [`encode`] or any other program wrote. Returns the bytes, and how much of `data` they
/// needed.
///
/// A few bytes can stand for a very long text, so say how much you expect at most.
///
/// # Errors
///
/// If the data is damaged, or if there is more than `limit` bytes in it.
pub fn decode(data: &[u8], limit: usize) -> Result<(Vec<u8>, usize), DecodeError> {
    inflate(data, limit)
}

/// Packs bytes in the zlib format, which PNG uses: two bytes in front, and a checksum at the end.
#[must_use]
pub fn encode_zlib(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x9c];
    out.extend(encode(bytes));
    out.extend(adler32(bytes).to_be_bytes());
    out
}

/// Unpacks what [`encode_zlib`] wrote, and tests the checksum.
///
/// # Errors
///
/// If the data is damaged, or if there is more than `limit` bytes in it.
pub fn decode_zlib(data: &[u8], limit: usize) -> Result<Vec<u8>, DecodeError> {
    let (&[method, flags], rest) = data.split_first_chunk().ok_or(DecodeError::TooShort)?;
    let needs_dictionary = flags & 0x20 != 0;
    if method & 15 != 8 || u16::from_be_bytes([method, flags]) % 31 != 0 || needs_dictionary {
        return Err(DecodeError::BadBlock);
    }
    let (bytes, used) = inflate(rest, limit)?;
    match rest[used..].first_chunk() {
        None => Err(DecodeError::TooShort),
        Some(&sum) if u32::from_be_bytes(sum) == adler32(&bytes) => Ok(bytes),
        Some(_) => Err(DecodeError::WrongChecksum),
    }
}

/// Two sums: one over the bytes, and one over the first sum so that the order counts too.
#[must_use]
pub fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    // So many bytes fit into 32 bits before the remainder is needed.
    for part in bytes.chunks(5552) {
        for &byte in part {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// Collects bits, from the lowest one of each byte.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    buffer: u64,
    count: u8,
}

impl Bits {
    /// Appends up to 16 bits.
    fn write(&mut self, value: usize, count: u8) {
        self.buffer |= (value as u64) << self.count;
        self.count += count;
        while self.count >= 8 {
            self.bytes.push(self.buffer as u8);
            self.buffer >>= 8;
            self.count -= 8;
        }
    }

    /// Fills up the last byte with zeros.
    fn align(&mut self) {
        if self.count > 0 {
            self.write(0, 8 - self.count);
        }
    }
}

/// A set of codes: the bits and their number, for each symbol.
struct Codes(Vec<(usize, u8)>);

impl Codes {
    fn new(lengths: &[u8]) -> Self {
        let codes = huffman::symbol_codes(lengths).into_iter().zip(lengths);
        // The file has the highest bit of a code first.
        let turn = |(code, &length): (u64, &u8)| {
            let turned = code.reverse_bits().checked_shr(64 - u32::from(length));
            (turned.unwrap_or(0) as usize, length)
        };
        Self(codes.map(turn).collect())
    }

    fn write(&self, out: &mut Bits, symbol: usize) {
        let (code, length) = self.0[symbol];
        out.write(code, length);
    }
}

/// One symbol of a block, and the plain bits after it.
struct Part {
    symbol: usize,
    distance: bool,
    rest: usize,
    bits: u8,
}

impl Part {
    fn new(symbol: usize) -> Self {
        Self {
            symbol,
            distance: false,
            rest: 0,
            bits: 0,
        }
    }

    /// Finds the range of a table that has the value.
    fn range(table: &[(u16, u8)], value: usize) -> Self {
        let symbol = table.partition_point(|&(first, _)| usize::from(first) <= value) - 1;
        let (first, bits) = table[symbol];
        Self {
            rest: value - usize::from(first),
            bits,
            ..Self::new(symbol)
        }
    }
}

fn parts(tokens: &[Token]) -> Vec<Part> {
    let mut parts = Vec::with_capacity(tokens.len() + 1);
    let mut tokens = tokens.iter().peekable();
    while let Some(&token) = tokens.next() {
        match token {
            Token::Literal(byte) => parts.push(Part::new(byte.into())),
            Token::Copy {
                distance,
                length: mut left,
            } => {
                // Copies from the same distance are one long copy, cut in other places than here.
                while let Some(Token::Copy { length, .. }) = tokens.next_if(
                    |next| matches!(next, Token::Copy { distance: d, .. } if *d == distance),
                ) {
                    left += length;
                }
                while left > 0 {
                    // A copy has at least 3 bytes, so that much must stay for the last one.
                    let length = match left {
                        ..=LONGEST_COPY => left,
                        _ => LONGEST_COPY.min(left - 3),
                    };
                    left -= length;
                    let mut part = match length {
                        LONGEST_COPY => Part::new(LENGTHS.len()),
                        _ => Part::range(&LENGTHS, length),
                    };
                    part.symbol += END + 1;
                    parts.push(part);
                    parts.push(Part {
                        distance: true,
                        ..Part::range(&DISTANCES, distance)
                    });
                }
            }
        }
    }
    parts.push(Part::new(END));
    parts
}

/// Writes the type of the block and its data, in the shortest way.
fn write_block(out: &mut Bits, tokens: &[Token], plain: &[u8]) {
    let parts = parts(tokens);
    let mut counts = (
        vec![0_u64; END + 2 + LENGTHS.len()],
        vec![0_u64; DISTANCES.len()],
    );
    for part in &parts {
        let counts = if part.distance {
            &mut counts.1
        } else {
            &mut counts.0
        };
        counts[part.symbol] += 1;
    }
    let size = |lengths: &[u8], distances: &[u8]| -> usize {
        let bits = |part: &Part| {
            let codes = if part.distance { distances } else { lengths };
            usize::from(codes[part.symbol] + part.bits)
        };
        parts.iter().map(bits).sum()
    };

    let fixed = (fixed_lengths().to_vec(), vec![5; DISTANCES.len()]);
    let own = (
        limited_lengths(counts.0, LONGEST),
        limited_lengths(counts.1, LONGEST),
    );
    let table = Table::new(&own.0, &own.1);
    let fixed_size = size(&fixed.0, &fixed.1);
    let own_size = table.size() + size(&own.0, &own.1);

    let (lengths, distances) =
        if plain.len() < 1 << 16 && 8 * plain.len() + 39 < fixed_size.min(own_size) {
            out.write(0, 2);
            out.align();
            out.write(plain.len(), 16);
            out.write(!plain.len() & 0xffff, 16);
            out.bytes.extend_from_slice(plain);
            return;
        } else if fixed_size <= own_size {
            out.write(1, 2);
            fixed
        } else {
            out.write(2, 2);
            table.write(out);
            own
        };
    let (codes, distances) = (Codes::new(&lengths), Codes::new(&distances));
    for part in parts {
        let codes = if part.distance { &distances } else { &codes };
        codes.write(out, part.symbol);
        out.write(part.rest, part.bits);
    }
}

/// The best code lengths, or nearly the best ones if a code would be longer than the limit.
fn limited_lengths(mut counts: Vec<u64>, limit: usize) -> Vec<u8> {
    loop {
        let lengths = huffman::symbol_lengths(&counts);
        if lengths.iter().all(|&length| usize::from(length) <= limit) {
            return lengths;
        }
        // Rare symbols count more now, so their codes get shorter.
        for count in counts.iter_mut().filter(|count| **count > 0) {
            *count = *count / 2 + 1;
        }
    }
}

/// The code lengths of a block, which are packed with Huffman codes themselves.
struct Table {
    /// How many code lengths there are for the two sets, and how many for the inner codes.
    sizes: [usize; 3],
    /// Symbol, the plain bits after it, and their number. Symbols from 16 on repeat a length.
    runs: Vec<(usize, usize, u8)>,
    inner: Vec<u8>,
}

impl Table {
    fn new(lengths: &[u8], distances: &[u8]) -> Self {
        let used = |lengths: &[u8]| {
            lengths
                .iter()
                .rposition(|&length| length > 0)
                .map_or(0, |i| i + 1)
        };
        let sizes = [used(lengths), used(distances).max(1)];
        let all = [&lengths[..sizes[0]], &distances[..sizes[1]]].concat();

        let mut runs = Vec::new();
        for run in all.chunk_by(|a, b| a == b) {
            let (length, mut left) = (usize::from(run[0]), run.len());
            if length > 0 {
                runs.push((length, 0, 0));
                left -= 1;
            }
            while left > 0 {
                let (symbol, shortest, longest, bits) = match (length, left) {
                    (_, ..3) => (length, 1, 1, 0),
                    (1.., _) => (16, 3, 6, 2),
                    (0, ..11) => (17, 3, 10, 3),
                    (0, _) => (18, 11, 138, 7),
                };
                let part = left.min(longest);
                runs.push((symbol, part - shortest, bits));
                left -= part;
            }
        }

        let mut counts = vec![0; ORDER.len()];
        for run in &runs {
            counts[run.0] += 1;
        }
        let inner = limited_lengths(counts, LONGEST_INNER);
        let needed = ORDER.iter().rposition(|&symbol| inner[symbol] > 0);
        let needed = needed.map_or(4, |i| (i + 1).max(4));
        Self {
            sizes: [sizes[0], sizes[1], needed],
            runs,
            inner,
        }
    }

    /// Its size in bits.
    fn size(&self) -> usize {
        let run = |&(symbol, _, bits): &(usize, usize, u8)| usize::from(self.inner[symbol] + bits);
        14 + 3 * self.sizes[2] + self.runs.iter().map(run).sum::<usize>()
    }

    fn write(&self, out: &mut Bits) {
        let [lengths, distances, inner] = self.sizes;
        out.write(lengths - 257, 5);
        out.write(distances - 1, 5);
        out.write(inner - 4, 4);
        for &symbol in &ORDER[..inner] {
            out.write(self.inner[symbol].into(), 3);
        }
        let codes = Codes::new(&self.inner);
        for &(symbol, rest, bits) in &self.runs {
            codes.write(out, symbol);
            out.write(rest, bits);
        }
    }
}
