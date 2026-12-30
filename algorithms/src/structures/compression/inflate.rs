//! The way back from DEFLATE.

use super::DecodeError;
use super::deflate::{DISTANCES, LENGTHS, LONGEST, ORDER, fixed_lengths};

/// Codes up to this length need only one look into a table.
const FAST_BITS: u32 = 9;

/// Unpacks DEFLATE data. Returns the bytes and how much of `data` they needed.
///
/// More than `limit` bytes are an error. Memory is taken only for bytes that really come out.
pub(super) fn inflate(data: &[u8], limit: usize) -> Result<(Vec<u8>, usize), DecodeError> {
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
            _ => return Err(DecodeError::BadBlock),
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

    fn skip(&mut self, count: u32) -> Result<(), DecodeError> {
        if count > self.count {
            return Err(DecodeError::TooShort);
        }
        self.buffer >>= count;
        self.count -= count;
        Ok(())
    }

    /// Reads up to 16 bits.
    fn read(&mut self, count: u32) -> Result<usize, DecodeError> {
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
    fn new(lengths: &[u8]) -> Result<Self, DecodeError> {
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
                return Err(DecodeError::BadCode);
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

    fn read(&self, bits: &mut Bits<'_>) -> Result<usize, DecodeError> {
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
        Err(DecodeError::BadCode)
    }
}

/// The codes of block type 1, for bytes and lengths and for distances.
fn fixed_codes() -> Result<(Codes, Codes), DecodeError> {
    Ok((Codes::new(&fixed_lengths())?, Codes::new(&[5; 30])?))
}

/// Reads the codes at the start of a block of type 2. Their lengths are Huffman codes as well.
fn read_codes(bits: &mut Bits<'_>) -> Result<(Codes, Codes), DecodeError> {
    let symbols = bits.read(5)? + 257;
    let distances = bits.read(5)? + 1;
    if symbols > 286 || distances > 30 {
        return Err(DecodeError::BadCode);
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
                None => return Err(DecodeError::BadCode),
            },
            17 => (0, bits.read(3)? + 3),
            18 => (0, bits.read(7)? + 11),
            length => (length as u8, 1),
        };
        lengths.resize(lengths.len() + repeat, length);
    }
    if lengths.len() > symbols + distances {
        return Err(DecodeError::BadCode);
    }
    let (symbols, distances) = lengths.split_at(symbols);
    Ok((Codes::new(symbols)?, Codes::new(distances)?))
}

/// Block type 0: a length, the length again with all bits flipped, and the bytes.
fn copy_plain(bits: &mut Bits<'_>, out: &mut Vec<u8>, limit: usize) -> Result<(), DecodeError> {
    bits.skip(bits.count % 8)?;
    let length = bits.read(16)?;
    if bits.read(16)? != length ^ 0xffff {
        return Err(DecodeError::BadBlock);
    }
    let start = bits.position();
    let bytes = bits.data.get(start..start + length);
    let bytes = bytes.ok_or(DecodeError::TooShort)?;
    if length > limit - out.len() {
        return Err(DecodeError::TooLong);
    }
    out.extend_from_slice(bytes);
    *bits = Bits::new(bits.data, start + length);
    Ok(())
}

fn unpack_block(
    bits: &mut Bits<'_>,
    (codes, distances): &(Codes, Codes),
    out: &mut Vec<u8>,
    limit: usize,
) -> Result<(), DecodeError> {
    loop {
        let symbol = codes.read(bits)?;
        if symbol < 256 {
            if out.len() == limit {
                return Err(DecodeError::TooLong);
            }
            out.push(symbol as u8);
            continue;
        }
        let length = match symbol {
            256 => return Ok(()),
            285 => 258,
            _ => {
                let step = LENGTHS.get(symbol - 257);
                let &(base, extra) = step.ok_or(DecodeError::BadCode)?;
                usize::from(base) + bits.read(extra.into())?
            }
        };
        let (base, extra) = DISTANCES[distances.read(bits)?];
        let distance = usize::from(base) + bits.read(extra.into())?;
        if distance > out.len() {
            return Err(DecodeError::BadCopy);
        }
        if length > limit - out.len() {
            return Err(DecodeError::TooLong);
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
