//! Unpacks DEFLATE data (RFC 1951), which PNG and ZIP files hold, also in its zlib wrapper
//! (RFC 1950).
//!
//! The data is a row of blocks. A block has plain bytes, or Huffman codes that stand for a byte or
//! for "go back 23 bytes and copy 11".

use crate::bytes::damaged;
#[cfg(feature = "image")]
use crate::bytes::take;
use crate::error::ParseError;

/// Codes up to this length need only one look into a table.
const FAST_BITS: u32 = 9;
const LONGEST: usize = 15;

/// Unpacks a zlib stream and tests its checksum. More than `limit` bytes are an error.
#[cfg(feature = "image")]
pub(crate) fn zlib(data: &[u8], limit: usize) -> Result<Vec<u8>, ParseError> {
    let [method, flags] = take(data, 0)?;
    let needs_dictionary = flags & 0x20 != 0;
    if method & 15 != 8 || u16::from_be_bytes([method, flags]) % 31 != 0 || needs_dictionary {
        return Err(damaged("zlib: unknown header"));
    }
    let (bytes, used) = inflate(&data[2..], limit)?;
    if take(data, 2 + used)? != adler32(&bytes).to_be_bytes() {
        return Err(damaged("zlib: wrong checksum"));
    }
    Ok(bytes)
}

/// Two sums: one over the bytes, and one over the first sum so that the order counts too.
#[cfg(feature = "image")]
fn adler32(bytes: &[u8]) -> u32 {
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

/// Unpacks DEFLATE data. Returns the bytes and how much of `data` they needed.
///
/// More than `limit` bytes are an error. Memory is taken only for bytes that really come out.
pub(crate) fn inflate(data: &[u8], limit: usize) -> Result<(Vec<u8>, usize), ParseError> {
    let mut bits = Bits::new(data, 0);
    let mut out = Vec::with_capacity(limit.min(data.len().saturating_mul(4)));
    // Many blocks may use these, so they are made only once.
    let mut fixed = None;
    loop {
        let last = bits.read(1)? == 1;
        match bits.read(2)? {
            0 => copy_plain(&mut bits, &mut out, limit)?,
            1 => {
                if fixed.is_none() {
                    fixed = Some(fixed_codes()?);
                }
                if let Some(codes) = &fixed {
                    unpack_block(&mut bits, codes, &mut out, limit)?;
                }
            }
            2 => {
                let codes = read_codes(&mut bits)?;
                unpack_block(&mut bits, &codes, &mut out, limit)?;
            }
            _ => return Err(damaged("deflate: unknown block type")),
        }
        if last {
            return Ok((out, bits.position()));
        }
    }
}

/// Reads bits, from the lowest one of each byte.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    buffer: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8], at: usize) -> Self {
        Self {
            data,
            at,
            buffer: 0,
            count: 0,
        }
    }

    /// Fills the buffer to at least 56 bits, or with all that is left.
    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.data.get(self.at) else {
                return;
            };
            self.buffer |= u64::from(byte) << self.count;
            self.at += 1;
            self.count += 8;
        }
    }

    fn skip(&mut self, count: u32) -> Result<(), ParseError> {
        if count > self.count {
            return Err(ParseError::Eof);
        }
        self.buffer >>= count;
        self.count -= count;
        Ok(())
    }

    /// Reads up to 16 bits.
    fn read(&mut self, count: u32) -> Result<usize, ParseError> {
        if self.count < count {
            self.fill();
        }
        let value = self.buffer & ((1 << count) - 1);
        self.skip(count)?;
        Ok(value as usize)
    }

    /// The place of the first byte that is not used yet.
    fn position(&self) -> usize {
        self.at - (self.count / 8) as usize
    }
}

/// Huffman codes. The lengths of the codes are enough to know them.
struct Codes {
    /// For the next bits: the symbol times 16 plus its length, or 0 for a longer code.
    fast: [u16; 1 << FAST_BITS],
    counts: [u16; LONGEST + 1],
    /// All symbols in the order of their codes.
    sorted: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Result<Self, ParseError> {
        let mut counts = [0_u16; LONGEST + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;

        // The first code and the first place in `sorted` for each length.
        let (mut codes, mut places) = ([0_u32; LONGEST + 1], [0_usize; LONGEST + 1]);
        for length in 1..=LONGEST {
            let before = counts[length - 1];
            codes[length] = (codes[length - 1] + u32::from(before)) << 1;
            places[length] = places[length - 1] + usize::from(before);
            if codes[length] + u32::from(counts[length]) > 1 << length {
                return Err(damaged("deflate: too many short codes"));
            }
        }

        let mut fast = [0; 1 << FAST_BITS];
        let mut sorted = vec![0; counts.iter().map(|&n| usize::from(n)).sum()];
        for (symbol, &length) in (0_u16..).zip(lengths) {
            if length == 0 {
                continue;
            }
            let code = codes[usize::from(length)];
            codes[usize::from(length)] += 1;
            sorted[places[usize::from(length)]] = symbol;
            places[usize::from(length)] += 1;
            if u32::from(length) <= FAST_BITS {
                // The file has the highest bit of a code first.
                let first = code.reverse_bits() >> (32 - u32::from(length));
                for entry in (first as usize..fast.len()).step_by(1 << length) {
                    fast[entry] = (symbol << 4) | u16::from(length);
                }
            }
        }
        Ok(Self {
            fast,
            counts,
            sorted,
        })
    }

    fn read(&self, bits: &mut Bits<'_>) -> Result<usize, ParseError> {
        if bits.count < LONGEST as u32 {
            bits.fill();
        }
        let entry = self.fast[bits.buffer as usize % self.fast.len()];
        if entry != 0 {
            bits.skip(u32::from(entry & 15))?;
            return Ok(usize::from(entry >> 4));
        }
        // Follow the code bit by bit, and count the codes before it.
        let (mut code, mut first, mut before) = (0, 0, 0);
        for length in 1..=LONGEST {
            code |= (bits.buffer >> (length - 1)) as usize & 1;
            let count = usize::from(self.counts[length]);
            if code < first + count {
                bits.skip(length as u32)?;
                return Ok(usize::from(self.sorted[before + code - first]));
            }
            before += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(damaged("deflate: unknown code"))
    }
}

/// The codes of block type 1, for bytes and lengths and for distances.
fn fixed_codes() -> Result<(Codes, Codes), ParseError> {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Ok((Codes::new(&lengths)?, Codes::new(&[5; 30])?))
}

/// Reads the codes at the start of a block of type 2. Their lengths are Huffman codes as well.
fn read_codes(bits: &mut Bits<'_>) -> Result<(Codes, Codes), ParseError> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let symbols = bits.read(5)? + 257;
    let distances = bits.read(5)? + 1;
    if symbols > 286 || distances > 30 {
        return Err(damaged("deflate: too many codes"));
    }
    let mut lengths = [0; 19];
    let count = bits.read(4)? + 4;
    for &i in &ORDER[..count] {
        lengths[i] = bits.read(3)? as u8;
    }
    let codes = Codes::new(&lengths)?;

    let mut lengths = Vec::with_capacity(symbols + distances);
    while lengths.len() < symbols + distances {
        let (length, repeat) = match codes.read(bits)? {
            16 => match lengths.last() {
                Some(&before) => (before, bits.read(2)? + 3),
                None => return Err(damaged("deflate: nothing to repeat")),
            },
            17 => (0, bits.read(3)? + 3),
            18 => (0, bits.read(7)? + 11),
            length => (length as u8, 1),
        };
        lengths.resize(lengths.len() + repeat, length);
    }
    if lengths.len() > symbols + distances {
        return Err(damaged("deflate: too many code lengths"));
    }
    let (symbols, distances) = lengths.split_at(symbols);
    Ok((Codes::new(symbols)?, Codes::new(distances)?))
}

fn too_long() -> ParseError {
    damaged("deflate: more data than expected")
}

/// Block type 0: a length, the length again with all bits flipped, and the bytes.
fn copy_plain(bits: &mut Bits<'_>, out: &mut Vec<u8>, limit: usize) -> Result<(), ParseError> {
    bits.skip(bits.count % 8)?;
    let length = bits.read(16)?;
    if bits.read(16)? != length ^ 0xffff {
        return Err(damaged("deflate: wrong length of a plain block"));
    }
    let start = bits.position();
    let bytes = bits.data.get(start..start + length);
    let bytes = bytes.ok_or(ParseError::Eof)?;
    if length > limit - out.len() {
        return Err(too_long());
    }
    out.extend_from_slice(bytes);
    *bits = Bits::new(bits.data, start + length);
    Ok(())
}

/// The shortest length for each symbol from 257 on, and how many bits get added to it.
const LENGTHS: [(u16, u8); 28] = steps(3, 8, 4);
/// The same for the distances.
const DISTANCES: [(u16, u8); 30] = steps(1, 4, 2);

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

fn unpack_block(
    bits: &mut Bits<'_>,
    (codes, distances): &(Codes, Codes),
    out: &mut Vec<u8>,
    limit: usize,
) -> Result<(), ParseError> {
    loop {
        let symbol = codes.read(bits)?;
        if symbol < 256 {
            if out.len() == limit {
                return Err(too_long());
            }
            out.push(symbol as u8);
            continue;
        }
        let length = match symbol {
            256 => return Ok(()),
            285 => 258,
            _ => {
                let step = LENGTHS.get(symbol - 257);
                let &(base, extra) = step.ok_or_else(|| damaged("deflate: unknown length"))?;
                usize::from(base) + bits.read(extra.into())?
            }
        };
        let (base, extra) = DISTANCES[distances.read(bits)?];
        let distance = usize::from(base) + bits.read(extra.into())?;
        if distance > out.len() {
            return Err(damaged("deflate: copy from before the start"));
        }
        if length > limit - out.len() {
            return Err(too_long());
        }
        // A copy may read bytes that it has just written, so it goes in pieces.
        let start = out.len() - distance;
        let end = out.len() + length;
        while out.len() < end {
            let piece = (out.len() - start).min(end - out.len());
            out.extend_from_within(start..start + piece);
        }
    }
}
