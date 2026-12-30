//! Lossless compression: fewer bytes, and all of them come back.
//!
//! There are two kinds of waste in most files. Some bytes are much more common than others, and
//! some parts appear again and again. [`huffman`] takes out the first kind, [`lz77`] the second
//! one, and [`run_length`] only the simplest repetition, a byte many times in a row. ZIP files and
//! PNG images use LZ77 first and then Huffman codes, because what is left after the one still has
//! waste for the other. [`deflate`] writes and reads exactly this format.
//!
//! No method can make every file smaller. There are fewer short files than long ones, so two files
//! would have to become the same one. The methods here make random bytes a bit longer.
//!
//! The decoders take any bytes: damaged data gives an error or a wrong text, but no panic, and
//! never more than 86 bytes for each byte of the input. For [`deflate`], you set the limit. To notice
//! every damage, add a checksum.
//!
//! # Examples
//!
//! ```
//! use algorithms::structures::compression::{huffman, lz77};
//!
//! let text = "She sells sea shells by the sea shore. ".repeat(20);
//! let small = huffman::encode(&lz77::encode(text.as_bytes()));
//! assert!(small.len() < text.len() / 5);
//!
//! let back = lz77::decode(&huffman::decode(&small)?)?;
//! assert_eq!(back, text.as_bytes());
//! # Ok::<(), algorithms::structures::compression::DecodeError>(())
//! ```

pub mod deflate;
pub mod huffman;
mod inflate;
pub mod lz77;
pub mod run_length;

use std::fmt;

/// Why bytes cannot be decoded: the encoder did not write them, or they are damaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The data ends too early.
    TooShort,
    /// The table of a Huffman code makes no sense, or the data has a code that is not in it.
    BadCode,
    /// A copy starts before the first byte.
    BadCopy,
    /// A block or a header is of an unknown kind.
    BadBlock,
    /// There is more data than the caller allows.
    TooLong,
    /// The data does not fit its checksum.
    WrongChecksum,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooShort => "the data ends too early",
            Self::BadCode => "the data has an unknown code",
            Self::BadCopy => "a copy starts before the first byte",
            Self::BadBlock => "the data has an unknown kind of block",
            Self::TooLong => "there is more data than expected",
            Self::WrongChecksum => "the checksum is wrong",
        })
    }
}

impl std::error::Error for DecodeError {}

/// How often each byte appears.
#[must_use]
pub fn count_bytes(bytes: &[u8]) -> [u64; 256] {
    let mut counts = [0; 256];
    for &byte in bytes {
        counts[usize::from(byte)] += 1;
    }
    counts
}

/// The entropy in bits per byte: the average surprise of a byte, −Σ p · log₂ p.
///
/// No code that gives each byte its own bits can use fewer bits on average (Shannon, *A
/// Mathematical Theory of Communication*, 1948). It is 0 if all bytes are the same, and 8 if all 256
/// are equally common.
///
/// # Examples
///
/// ```
/// use algorithms::structures::compression::{count_bytes, entropy};
///
/// // Two letters with the same frequency are like flipping a coin: 1 bit each.
/// assert_eq!(entropy(&count_bytes(b"abababab")), 1.0);
/// ```
#[must_use]
pub fn entropy(counts: &[u64; 256]) -> f64 {
    let total = counts.iter().sum::<u64>() as f64;
    let surprise = |&count: &u64| count as f64 / total * (total / count as f64).log2();
    counts
        .iter()
        .filter(|&&count| count > 0)
        .map(surprise)
        .sum()
}
