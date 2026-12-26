//! Run-length encoding: "9 times white" instead of nine white pixels.
//!
//! It is the simplest compression, and it is good for drawings with large areas in one color. A run
//! alone would double the size of a text, where nearly every run has the length 1. So this format
//! also has blocks of plain bytes. It is known as `PackBits`, and TIFF images can use it.

use super::DecodeError;

/// The most bytes in one block.
const LONGEST: usize = 128;

/// Writes the bytes as blocks. The first byte n of a block tells what it is:
///
/// | n | Meaning |
/// |---|---|
/// | 0 to 127 | n + 1 plain bytes follow |
/// | 128 | nothing |
/// | 129 to 255 | the next byte appears 257 − n times |
///
/// # Examples
///
/// ```
/// use algorithms::structures::compression::run_length::{decode, encode};
///
/// let row = b"wwwwwwwwwb";
/// assert_eq!(encode(row), [248, b'w', 0, b'b']);
/// assert_eq!(decode(&encode(row)).unwrap(), row);
/// ```
#[must_use]
pub fn encode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some(&byte) = rest.first() {
        let run = rest.iter().take(LONGEST).take_while(|&&b| b == byte);
        let run = run.count();
        let length = if run >= 3 {
            out.extend([(257 - run) as u8, byte]);
            run
        } else {
            // Plain bytes up to the next run. A run of two saves nothing.
            let near = &rest[..rest.len().min(LONGEST + 2)];
            let run = near.windows(3).position(|w| w[0] == w[1] && w[1] == w[2]);
            let length = run.unwrap_or(near.len()).min(LONGEST);
            out.push((length - 1) as u8);
            out.extend_from_slice(&rest[..length]);
            length
        };
        rest = &rest[length..];
    }
    out
}

/// Reads what [`encode`] wrote.
///
/// # Errors
///
/// If the data ends inside of a block.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, DecodeError> {
    let mut out = Vec::new();
    let mut rest = data;
    while let [n, after @ ..] = rest {
        let n = usize::from(*n);
        rest = match n {
            0..=127 => {
                let (plain, after) = after.split_at_checked(n + 1).ok_or(DecodeError::TooShort)?;
                out.extend_from_slice(plain);
                after
            }
            128 => after,
            _ => {
                let (&byte, after) = after.split_first().ok_or(DecodeError::TooShort)?;
                out.resize(out.len() + 257 - n, byte);
                after
            }
        };
    }
    Ok(out)
}
