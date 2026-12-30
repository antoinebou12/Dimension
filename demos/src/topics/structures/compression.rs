//! Lossless compression: the Huffman tree, the copies of LZ77, and a comparison of the coders.

use super::unknown;
use algorithms::statistic::Pcg32;
use algorithms::structures::compression::{
    self, DecodeError, deflate, huffman, lz77, lz77::Token, run_length,
};
use wasm_bindgen::prelude::*;

/// The steps that build a Huffman tree. Three numbers for each: the two parts that become one, and
/// how often their bytes appear. Part 256 is the result of the first step.
#[wasm_bindgen(js_name = huffmanJoins)]
pub fn huffman_joins(bytes: &[u8]) -> Vec<u32> {
    let joins = huffman::joins(&compression::count_bytes(bytes));
    let numbers = |join: huffman::Join| {
        let [a, b] = join.parts;
        [a as u32, b as u32, join.count as u32]
    };
    joins.into_iter().flat_map(numbers).collect()
}

/// Four numbers for each different byte: the byte, how often it appears, the length of its code, and
/// the code.
#[wasm_bindgen(js_name = huffmanCodes)]
pub fn huffman_codes(bytes: &[u8]) -> Vec<f64> {
    let counts = compression::count_bytes(bytes);
    let lengths = huffman::code_lengths(&counts);
    let codes = huffman::canonical_codes(&lengths);
    (0..256)
        .filter(|&byte| counts[byte] > 0)
        .flat_map(|byte| {
            let (count, code) = (counts[byte] as f64, codes[byte] as f64);
            [byte as f64, count, f64::from(lengths[byte]), code]
        })
        .collect()
}

/// The entropy of the bytes, in bits per byte.
#[wasm_bindgen(js_name = byteEntropy)]
pub fn byte_entropy(bytes: &[u8]) -> f64 {
    compression::entropy(&compression::count_bytes(bytes))
}

/// The tokens of LZ77, with three numbers for each: where it starts in the text, how far it goes
/// back (0 for a plain byte), and its length.
#[wasm_bindgen(js_name = lzTokens)]
pub fn lz_tokens(bytes: &[u8]) -> Vec<u32> {
    let mut start = 0;
    let numbers = |token| {
        let (distance, length) = match token {
            Token::Literal(_) => (0, 1),
            Token::Copy { distance, length } => (distance as u32, length as u32),
        };
        start += length;
        [start - length, distance, length]
    };
    lz77::tokens(bytes).into_iter().flat_map(numbers).collect()
}

/// The most bytes that a damaged file may turn into.
const MOST: usize = 1 << 20;

/// Makes the bytes smaller with `runs`, `huffman`, `lz77`, `both`, which is LZ77 and then Huffman, or
/// `deflate` with a checksum.
#[wasm_bindgen(js_name = compressBytes)]
pub fn compress_bytes(coder: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(match coder {
        "runs" => run_length::encode(bytes),
        "huffman" => huffman::encode(bytes),
        "lz77" => lz77::encode(bytes),
        "both" => huffman::encode(&lz77::encode(bytes)),
        "deflate" => deflate::encode_zlib(bytes),
        _ => return unknown("coder", coder),
    })
}

/// The way back from `compressBytes`.
#[wasm_bindgen(js_name = decompressBytes)]
pub fn decompress_bytes(coder: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    match coder {
        "runs" => run_length::decode(data),
        "huffman" => huffman::decode(data),
        "lz77" => lz77::decode(data),
        "both" => huffman::decode(data).and_then(|data| lz77::decode(&data)),
        "deflate" => deflate::decode_zlib(data, MOST),
        _ => return unknown("coder", coder),
    }
    .map_err(|error: DecodeError| error.to_string())
}

/// Something to compress: a `picture` with 64 × 64 gray pixels, a `tile` of 64 random
/// bytes that repeats, `coins` with only two different bytes, or `random` bytes.
#[wasm_bindgen(js_name = compressionSample)]
pub fn compression_sample(kind: &str) -> Result<Vec<u8>, String> {
    let mut random = Pcg32::new(1);
    let mut noise = |count| -> Vec<u8> { (0..count).map(|_| random.next_u32() as u8).collect() };
    Ok(match kind {
        "picture" => (0..4096).map(|i| pixel(i % 64, i / 64)).collect(),
        "tile" => noise(64).repeat(64),
        "coins" => noise(4096).iter().map(|byte| b'A' + byte % 2).collect(),
        "random" => noise(4096),
        _ => return unknown("sample", kind),
    })
}

/// A sun over two hills, in four shades of gray.
fn pixel(x: i32, y: i32) -> u8 {
    let hill = |left: i32, top: i32, width: i32| y >= top + (x - left).pow(2) / width;
    if hill(46, 38, 24) {
        60
    } else if hill(14, 44, 40) {
        110
    } else if (x - 18).pow(2) + (y - 16).pow(2) < 81 {
        250
    } else {
        190
    }
}
