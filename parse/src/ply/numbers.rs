//! The numbers after the header of a PLY file, as text or as plain bytes.

use super::header::{Encoding, Number};
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use std::str::SplitAsciiWhitespace;

/// Reads one number after the other. All kinds fit into an `f64` without rounding.
pub(super) struct Numbers<'a> {
    data: &'a [u8],
    at: usize,
    encoding: Encoding,
    /// The words of the current line that are not read yet.
    words: SplitAsciiWhitespace<'a>,
}

impl<'a> Numbers<'a> {
    pub(super) fn new(data: &'a [u8], encoding: Encoding) -> Self {
        Self {
            data,
            at: 0,
            encoding,
            words: "".split_ascii_whitespace(),
        }
    }

    /// Goes to the next row of a table. In a text, a row is a line that is not empty.
    pub(super) fn next_row(&mut self) -> Result<(), ParseError> {
        if self.encoding != Encoding::Text {
            return Ok(());
        }
        loop {
            let rest = &self.data[self.at..];
            let line = rest.split_inclusive(|&b| b == b'\n').next();
            let line = line.ok_or(ParseError::Eof)?;
            self.at += line.len();
            let line = std::str::from_utf8(line);
            let line = line.map_err(|_| damaged("ply: a line is not text"))?;
            if !line.trim().is_empty() {
                self.words = line.split_ascii_whitespace();
                return Ok(());
            }
        }
    }

    pub(super) fn next(&mut self, kind: Number) -> Result<f64, ParseError> {
        if self.encoding == Encoding::Text {
            let word = self.words.next();
            let word = word.ok_or_else(|| damaged("ply: a line has too few numbers"))?;
            // Rounding twice could give another number than rounding once.
            let value = match kind {
                Number::F32 => word.parse::<f32>().ok().map(f64::from),
                Number::F64 => word.parse().ok(),
                _ => word.parse::<i64>().ok().map(|v| v as f64),
            };
            return value.ok_or_else(|| damaged(format!("ply: '{word}' is not a number")));
        }
        Ok(match kind {
            Number::I8 => i8::from_le_bytes(self.bytes()?).into(),
            Number::U8 => u8::from_le_bytes(self.bytes()?).into(),
            Number::I16 => i16::from_le_bytes(self.bytes()?).into(),
            Number::U16 => u16::from_le_bytes(self.bytes()?).into(),
            Number::I32 => i32::from_le_bytes(self.bytes()?).into(),
            Number::U32 => u32::from_le_bytes(self.bytes()?).into(),
            Number::F32 => f32::from_le_bytes(self.bytes()?).into(),
            Number::F64 => f64::from_le_bytes(self.bytes()?),
        })
    }

    /// The next bytes, with the lowest one first.
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], ParseError> {
        let mut bytes = take(self.data, self.at)?;
        self.at += N;
        if self.encoding == Encoding::BigEndian {
            bytes.reverse();
        }
        Ok(bytes)
    }
}
