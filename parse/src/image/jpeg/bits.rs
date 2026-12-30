//! Bits and Huffman codes of the image data.

use crate::bytes::damaged;
use crate::error::ParseError;

/// Finds the next marker. Returns it and the place after it.
///
/// A marker is the byte 255 and another one that is neither 0 nor 255.
pub(super) fn next_marker(file: &[u8], start: usize) -> Result<(u8, usize), ParseError> {
    let rest = file.get(start..).unwrap_or_default();
    let is_marker = |pair: &[u8]| pair[0] == 0xff && !matches!(pair[1], 0 | 0xff);
    let place = rest.windows(2).position(is_marker);
    let at = start + place.ok_or(ParseError::Eof)?;
    Ok((file[at + 1], at + 2))
}

/// Reads bits, from the highest one of each byte. It never goes over a marker.
pub(super) struct Bits<'a> {
    file: &'a [u8],
    at: usize,
    /// The next bits, from the highest one on.
    buffer: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    pub(super) fn new(file: &'a [u8], at: usize) -> Self {
        Self {
            file,
            at,
            buffer: 0,
            count: 0,
        }
    }

    /// A place that is not after the next marker.
    pub(super) fn position(&self) -> usize {
        self.at
    }

    /// Goes to the next restart marker, which must have this number.
    pub(super) fn restart(&mut self, number: u8) -> Result<(), ParseError> {
        let (marker, at) = next_marker(self.file, self.at)?;
        if marker != 0xd0 + number {
            return Err(damaged("jpeg: a restart marker is missing"));
        }
        *self = Self::new(self.file, at);
        Ok(())
    }

    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(&byte) = self.file.get(self.at) else {
                return;
            };
            if byte == 0xff {
                // A zero after the byte 255 says that it is only data.
                if self.file.get(self.at + 1) != Some(&0) {
                    return;
                }
                self.at += 1;
            }
            self.at += 1;
            self.buffer |= u64::from(byte) << (56 - self.count);
            self.count += 8;
        }
    }

    fn skip(&mut self, count: u32) -> Result<(), ParseError> {
        if count > self.count {
            return Err(ParseError::Eof);
        }
        self.buffer <<= count;
        self.count -= count;
        Ok(())
    }

    /// Reads up to 15 bits.
    pub(super) fn read(&mut self, count: u8) -> Result<i32, ParseError> {
        let count = u32::from(count);
        if self.count < count {
            self.fill();
        }
        // Two shifts, because one by 64 is not allowed.
        let value = (self.buffer >> 1) >> (63 - count);
        self.skip(count)?;
        Ok(value as i32)
    }

    /// Reads a number with a sign. Numbers that start with a 0 are negative.
    pub(super) fn number(&mut self, size: u8) -> Result<i32, ParseError> {
        let value = self.read(size)?;
        if size > 0 && value < 1 << (size - 1) {
            Ok(value + 1 - (1 << size))
        } else {
            Ok(value)
        }
    }

    pub(super) fn symbol(&mut self, codes: &Codes) -> Result<u8, ParseError> {
        if self.count < 16 {
            self.fill();
        }
        let [symbol, length] = codes.fast[(self.buffer >> (64 - FAST_BITS)) as usize];
        if length > 0 {
            self.skip(length.into())?;
            return Ok(symbol);
        }
        // Follow the code bit by bit, and count the codes before it.
        let (mut code, mut first, mut before) = (0, 0, 0);
        for (length, &count) in (1..).zip(&codes.counts) {
            code = (code << 1) | (self.buffer >> (64 - length)) as usize & 1;
            let count = usize::from(count);
            if code < first + count {
                self.skip(length)?;
                return Ok(codes.symbols[before + code - first]);
            }
            before += count;
            first = (first + count) << 1;
        }
        Err(damaged("jpeg: unknown code"))
    }
}

/// Codes up to this length need only one look into a table.
const FAST_BITS: u32 = 9;

/// A Huffman table: how many codes have 1 to 16 bits, and their symbols.
pub(super) struct Codes {
    /// For the next bits: the symbol and the length of its code, or 0 for a longer code.
    fast: [[u8; 2]; 1 << FAST_BITS],
    counts: [u8; 16],
    symbols: Vec<u8>,
}

impl Codes {
    /// There must be as many symbols as the counts say.
    pub(super) fn new(counts: &[u8; 16], symbols: &[u8]) -> Result<Self, ParseError> {
        let mut fast = [[0; 2]; 1 << FAST_BITS];
        let mut rest = symbols.iter();
        let mut code = 0;
        for (length, &count) in (1_u8..).zip(counts) {
            for &symbol in rest.by_ref().take(count.into()) {
                if code >> length != 0 {
                    return Err(damaged("jpeg: too many short codes"));
                }
                if u32::from(length) <= FAST_BITS {
                    let shift = FAST_BITS - u32::from(length);
                    fast[code << shift..(code + 1) << shift].fill([symbol, length]);
                }
                code += 1;
            }
            code <<= 1;
        }
        Ok(Self {
            fast,
            counts: *counts,
            symbols: symbols.to_vec(),
        })
    }
}
