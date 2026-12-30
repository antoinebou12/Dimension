//! DEFLATE, the compression inside of PNG, ZIP and EXR files: copies from LZ77, then Huffman codes.
//!
//! RFC 1951 for the bits, RFC 1950 for the wrapper of zlib.

use crate::error::{ExchangeError, file};
use algorithms::structures::compression::lz77::{Token, tokens};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Each block has codes of its own. Copies do not reach over its start, which keeps the memory low.
const BLOCK: usize = 1 << 17;
const END: usize = 256;
const LENGTHS: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const DISTANCES: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
/// The order in which a block stores the lengths of the codes for lengths.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn length_bits(symbol: usize) -> u32 {
    if symbol == 28 {
        0
    } else {
        (symbol as u32 / 4).saturating_sub(1)
    }
}

fn distance_bits(symbol: usize) -> u32 {
    (symbol as u32 / 2).saturating_sub(1)
}

/// Compresses bytes without any header.
pub fn deflate(bytes: &[u8]) -> Vec<u8> {
    let mut out = BitWriter::default();
    if bytes.is_empty() {
        out.put(0b011, 3);
        out.put(0, 7);
    }
    let mut blocks = bytes.chunks(BLOCK).peekable();
    while let Some(block) = blocks.next() {
        write_block(&mut out, block, blocks.peek().is_none());
    }
    out.finish()
}

/// Compresses bytes with the header and the checksum of zlib.
pub fn zlib(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x9c];
    out.extend(deflate(bytes));
    out.extend(adler32(bytes).to_be_bytes());
    out
}

#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    bits: u64,
    waiting: u32,
}

impl BitWriter {
    /// Writes the lowest `count` bits, the lowest one first.
    fn put(&mut self, bits: u32, count: u32) {
        self.bits |= u64::from(bits) << self.waiting;
        self.waiting += count;
        while self.waiting >= 8 {
            self.out.push(self.bits as u8);
            self.bits >>= 8;
            self.waiting -= 8;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.waiting > 0 {
            self.out.push(self.bits as u8);
        }
        self.out
    }
}

/// Codes with their lengths, ready to be written with the lowest bit first.
struct Codes {
    lengths: Vec<u8>,
    codes: Vec<u32>,
}

impl Codes {
    fn new(counts: &[u32], limit: u8) -> Self {
        let lengths = code_lengths(counts, limit);
        let mut order: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] > 0).collect();
        order.sort_by_key(|&s| lengths[s]);
        let mut codes = vec![0; lengths.len()];
        let (mut next, mut before) = (0_u32, 0);
        for symbol in order {
            let length = lengths[symbol];
            next <<= length - before;
            before = length;
            codes[symbol] = next.reverse_bits() >> (32 - u32::from(length));
            next += 1;
        }
        Self { lengths, codes }
    }

    fn put(&self, out: &mut BitWriter, symbol: usize) {
        out.put(self.codes[symbol], u32::from(self.lengths[symbol]));
    }
}

/// Lengths of Huffman codes with at most `limit` bits. If a code gets longer, the counts are halved,
/// which makes rare symbols less rare, as in bzip2.
fn code_lengths(counts: &[u32], limit: u8) -> Vec<u8> {
    let mut counts = counts.to_vec();
    loop {
        let lengths = huffman(&counts);
        if lengths.iter().all(|&length| length <= limit) {
            return lengths;
        }
        for count in &mut counts {
            *count = count.div_ceil(2);
        }
    }
}

fn huffman(counts: &[u32]) -> Vec<u8> {
    let mut heap: BinaryHeap<_> = (0..counts.len())
        .filter(|&s| counts[s] > 0)
        .map(|s| Reverse((u64::from(counts[s]), s)))
        .collect();
    let mut joins = Vec::new();
    while let Some(Reverse((a, left))) = heap.pop() {
        let Some(Reverse((b, right))) = heap.pop() else {
            break;
        };
        heap.push(Reverse((a + b, counts.len() + joins.len())));
        joins.push([left, right]);
    }
    let mut depths = vec![0_u8; counts.len() + joins.len()];
    for (i, parts) in joins.iter().enumerate().rev() {
        for &part in parts {
            depths[part] = depths[counts.len() + i].saturating_add(1);
        }
    }
    depths.truncate(counts.len());
    depths
}

/// Makes one copy of copies that go on with the same distance, as in flat pictures.
fn joined(tokens: Vec<Token>) -> Vec<Token> {
    let mut joined: Vec<Token> = Vec::with_capacity(tokens.len());
    for token in tokens {
        match (joined.last_mut(), token) {
            (
                Some(Token::Copy {
                    distance: before,
                    length: sum,
                }),
                Token::Copy { distance, length },
            ) if *before == distance => *sum += length,
            _ => joined.push(token),
        }
    }
    joined
}

/// Symbol, extra bits and their number.
fn split(value: usize, starts: &[u16], bits: fn(usize) -> u32) -> (usize, u32, u32) {
    let symbol = starts.partition_point(|&start| usize::from(start) <= value) - 1;
    let extra = value - usize::from(starts[symbol]);
    (symbol, extra as u32, bits(symbol))
}

fn write_block(out: &mut BitWriter, bytes: &[u8], last: bool) {
    let tokens = joined(tokens(bytes));
    // DEFLATE knows copies of 3 to 258 bytes.
    let copies = |mut rest: usize| {
        std::iter::from_fn(move || {
            let part = match rest {
                0 => return None,
                1..=258 => rest,
                259..=260 => 256,
                _ => 258,
            };
            rest -= part;
            Some(part)
        })
    };

    let mut letters = [0_u32; 286];
    // Two distances at least, because some readers do not like an incomplete code.
    let mut distances = [0_u32; 30];
    (distances[0], distances[1]) = (1, 1);
    letters[END] = 1;
    for token in &tokens {
        match *token {
            Token::Literal(byte) => letters[usize::from(byte)] += 1,
            Token::Copy { distance, length } => {
                for length in copies(length) {
                    letters[257 + split(length, &LENGTHS, length_bits).0] += 1;
                    distances[split(distance, &DISTANCES, distance_bits).0] += 1;
                }
            }
        }
    }
    let letters = Codes::new(&letters, 15);
    let distances = Codes::new(&distances, 15);

    out.put(u32::from(last), 1);
    out.put(2, 2);
    write_lengths(out, &letters.lengths, &distances.lengths);
    for token in &tokens {
        match *token {
            Token::Literal(byte) => letters.put(out, usize::from(byte)),
            Token::Copy { distance, length } => {
                for length in copies(length) {
                    let (symbol, extra, bits) = split(length, &LENGTHS, length_bits);
                    letters.put(out, 257 + symbol);
                    out.put(extra, bits);
                    let (symbol, extra, bits) = split(distance, &DISTANCES, distance_bits);
                    distances.put(out, symbol);
                    out.put(extra, bits);
                }
            }
        }
    }
    letters.put(out, END);
}

/// Stores the lengths of all codes, with runs, and compressed by a third code.
fn write_lengths(out: &mut BitWriter, letters: &[u8], distances: &[u8]) {
    let used = |lengths: &[u8], least: usize| {
        let last = lengths.iter().rposition(|&length| length > 0);
        last.map_or(least, |i| (i + 1).max(least))
    };
    let (letter_count, distance_count) = (used(letters, 257), used(distances, 1));
    let all = [&letters[..letter_count], &distances[..distance_count]].concat();

    // Symbol, extra bits and their number.
    let mut runs: Vec<(usize, u32, u32)> = Vec::new();
    let mut rest = &all[..];
    while let Some(&length) = rest.first() {
        let run = rest.iter().take_while(|&&l| l == length).count();
        let taken = if length == 0 && run >= 3 {
            let run = run.min(138);
            runs.push(if run < 11 {
                (17, run as u32 - 3, 3)
            } else {
                (18, run as u32 - 11, 7)
            });
            run
        } else {
            runs.push((usize::from(length), 0, 0));
            let mut taken = 1;
            while length > 0 && run - taken >= 3 {
                let copies = (run - taken).min(6);
                runs.push((16, copies as u32 - 3, 2));
                taken += copies;
            }
            taken
        };
        rest = &rest[taken..];
    }

    let mut counts = [0_u32; 19];
    for &(symbol, ..) in &runs {
        counts[symbol] += 1;
    }
    let codes = Codes::new(&counts, 7);
    let stored = ORDER.iter().rposition(|&s| codes.lengths[s] > 0);
    let stored = stored.map_or(4, |i| (i + 1).max(4));
    out.put(letter_count as u32 - 257, 5);
    out.put(distance_count as u32 - 1, 5);
    out.put(stored as u32 - 4, 4);
    for &symbol in &ORDER[..stored] {
        out.put(u32::from(codes.lengths[symbol]), 3);
    }
    for (symbol, extra, bits) in runs {
        codes.put(out, symbol);
        out.put(extra, bits);
    }
}

/// Reads what [`zlib`] wrote, and checks the sum. More than `most` bytes are an error.
pub fn unzlib(data: &[u8], most: usize) -> Result<Vec<u8>, ExchangeError> {
    let (Some(&[method, flags]), Some(sum)) = (data.first_chunk(), data.last_chunk()) else {
        return file("compressed data ends too early");
    };
    let header = u16::from_be_bytes([method, flags]);
    if method & 15 != 8 || flags & 32 != 0 || !header.is_multiple_of(31) {
        return file("unknown compression");
    }
    let bytes = inflate(&data[2..], most)?;
    if adler32(&bytes) != u32::from_be_bytes(*sum) {
        return file("compressed data is damaged");
    }
    Ok(bytes)
}

struct BitReader<'a> {
    data: &'a [u8],
    at: usize,
}

impl BitReader<'_> {
    fn bit(&mut self) -> Result<u32, ExchangeError> {
        let Some(byte) = self.data.get(self.at / 8) else {
            return file("compressed data ends too early");
        };
        let bit = byte >> (self.at % 8) & 1;
        self.at += 1;
        Ok(u32::from(bit))
    }

    fn bits(&mut self, count: u32) -> Result<u32, ExchangeError> {
        let mut value = 0;
        for i in 0..count {
            value |= self.bit()? << i;
        }
        Ok(value)
    }

    fn symbol(&mut self, code: &Decoder) -> Result<usize, ExchangeError> {
        let (mut value, mut first, mut shorter) = (0, 0, 0);
        for &count in &code.counts[1..] {
            value = 2 * value + self.bit()?;
            first *= 2;
            if value < first + count {
                return Ok(code.symbols[(shorter + value - first) as usize]);
            }
            first += count;
            shorter += count;
        }
        file("unknown code in compressed data")
    }
}

/// How many codes have each length, and the symbols in the order of their codes.
struct Decoder {
    counts: [u32; 16],
    symbols: Vec<usize>,
}

impl Decoder {
    fn new(lengths: &[u8]) -> Result<Self, ExchangeError> {
        let mut counts = [0; 16];
        for &length in lengths.iter().filter(|&&length| length > 0) {
            counts[usize::from(length)] += 1;
        }
        let taken: u32 = (1..16).map(|n| counts[n] << (15 - n)).sum();
        if taken > 1 << 15 {
            return file("impossible codes in compressed data");
        }
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|&s| lengths[s] > 0).collect();
        symbols.sort_by_key(|&s| lengths[s]);
        Ok(Self { counts, symbols })
    }
}

fn inflate(data: &[u8], most: usize) -> Result<Vec<u8>, ExchangeError> {
    let mut bits = BitReader { data, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()? == 1;
        match bits.bits(2)? {
            0 => {
                let start = bits.at.div_ceil(8);
                let rest = data.get(start..).unwrap_or(&[]);
                let Some((&[a, b, c, d], rest)) = rest.split_first_chunk() else {
                    return file("compressed data ends too early");
                };
                let length = u16::from_le_bytes([a, b]);
                let Some(plain) = rest.get(..usize::from(length)) else {
                    return file("compressed data ends too early");
                };
                if length != !u16::from_le_bytes([c, d]) || out.len() + plain.len() > most {
                    return file("compressed data is damaged");
                }
                out.extend_from_slice(plain);
                bits.at = 8 * (start + 4 + plain.len());
            }
            1 => {
                let mut lengths = [8; 288];
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                let codes = [Decoder::new(&lengths)?, Decoder::new(&[5; 30])?];
                read_block(&mut bits, &codes, &mut out, most)?;
            }
            2 => {
                let codes = read_codes(&mut bits)?;
                read_block(&mut bits, &codes, &mut out, most)?;
            }
            _ => return file("unknown block in compressed data"),
        }
        if last {
            return Ok(out);
        }
    }
}

fn read_codes(bits: &mut BitReader) -> Result<[Decoder; 2], ExchangeError> {
    let letters = bits.bits(5)? as usize + 257;
    let distances = bits.bits(5)? as usize + 1;
    let stored = bits.bits(4)? as usize + 4;
    let mut lengths = [0; 19];
    for &symbol in &ORDER[..stored] {
        lengths[symbol] = bits.bits(3)? as u8;
    }
    let code = Decoder::new(&lengths)?;
    let mut all: Vec<u8> = Vec::new();
    while all.len() < letters + distances {
        let (length, times) = match bits.symbol(&code)? {
            16 => {
                let Some(&before) = all.last() else {
                    return file("a run without a start in compressed data");
                };
                (before, 3 + bits.bits(2)?)
            }
            17 => (0, 3 + bits.bits(3)?),
            18 => (0, 11 + bits.bits(7)?),
            length => (length as u8, 1),
        };
        all.resize(all.len() + times as usize, length);
    }
    if all.len() != letters + distances {
        return file("impossible codes in compressed data");
    }
    let (letters, distances) = all.split_at(letters);
    Ok([Decoder::new(letters)?, Decoder::new(distances)?])
}

fn read_block(
    bits: &mut BitReader,
    [letters, distances]: &[Decoder; 2],
    out: &mut Vec<u8>,
    most: usize,
) -> Result<(), ExchangeError> {
    loop {
        let symbol = bits.symbol(letters)?;
        if symbol == END {
            return Ok(());
        }
        if let Ok(byte) = u8::try_from(symbol) {
            out.push(byte);
        } else {
            let Some(&length) = LENGTHS.get(symbol - 257) else {
                return file("impossible copy in compressed data");
            };
            let length = usize::from(length) + bits.bits(length_bits(symbol - 257))? as usize;
            let symbol = bits.symbol(distances)?;
            let Some(&distance) = DISTANCES.get(symbol) else {
                return file("impossible copy in compressed data");
            };
            let distance = usize::from(distance) + bits.bits(distance_bits(symbol))? as usize;
            let Some(start) = out.len().checked_sub(distance) else {
                return file("a copy starts before the first byte of compressed data");
            };
            for place in start..start + length {
                out.push(out[place]);
            }
        }
        if out.len() > most {
            return file("compressed data is larger than it says");
        }
    }
}

/// The checksum of zlib.
fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    // With at most 5552 bytes in between, the sums do not overflow.
    for part in bytes.chunks(5552) {
        for &byte in part {
            a += u32::from(byte);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    b << 16 | a
}

/// The checksum of PNG and ZIP.
pub fn crc32(parts: &[&[u8]]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 == 1 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    let bytes = parts.iter().flat_map(|part| part.iter());
    !bytes.fold(!0, |c: u32, &byte| {
        TABLE[usize::from(c as u8 ^ byte)] ^ (c >> 8)
    })
}
