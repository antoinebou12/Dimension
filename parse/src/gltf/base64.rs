//! Base64 (RFC 4648): four letters for three bytes.

use crate::bytes::damaged;
use crate::error::ParseError;

pub(super) fn decode(text: &str) -> Result<Vec<u8>, ParseError> {
    let digits = text.trim_end_matches('=').as_bytes();
    let mut bytes = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    for group in digits.chunks(4) {
        // The last group may be short. One letter alone is not even a byte.
        if group.len() == 1 {
            return Err(ParseError::Eof);
        }
        let mut value = 0;
        for i in 0..4 {
            let digit = group.get(i).map_or(Ok(0), |&letter| digit(letter))?;
            value = (value << 6) | u32::from(digit);
        }
        bytes.extend_from_slice(&value.to_be_bytes()[1..group.len()]);
    }
    Ok(bytes)
}

fn digit(letter: u8) -> Result<u8, ParseError> {
    match letter {
        b'A'..=b'Z' => Ok(letter - b'A'),
        b'a'..=b'z' => Ok(letter - b'a' + 26),
        b'0'..=b'9' => Ok(letter - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(damaged("base64: unknown letter")),
    }
}
