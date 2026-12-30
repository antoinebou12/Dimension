//! TAR archives (POSIX.1 ustar and pax, and the GNU way of long names).
//!
//! Each file has a header of 512 bytes, and its data is filled up to a multiple of 512. A name that
//! is too long for the header comes before it, as the data of an entry of its own.

use crate::bytes::{damaged, take};
use crate::error::ParseError;

const BLOCK: usize = 512;

/// A file in the archive.
pub(super) struct Entry<'a> {
    pub(super) name: String,
    pub(super) size: usize,
    pub(super) is_dir: bool,
    /// The bytes, or nothing if the archive has left out the empty parts of the file.
    data: Option<&'a [u8]>,
}

impl Entry<'_> {
    pub(super) fn read(&self) -> Result<Vec<u8>, ParseError> {
        let what = "tar: a file with gaps (GNU sparse)";
        let data = self.data;
        let data = data.ok_or_else(|| ParseError::Unsupported(what.to_string()))?;
        Ok(data.to_vec())
    }
}

/// What the entries before a file say about it.
#[derive(Default)]
struct Notes {
    name: Option<String>,
    size: Option<usize>,
}

pub(super) fn entries(archive: &[u8]) -> Result<Vec<Entry<'_>>, ParseError> {
    let mut entries = Vec::new();
    let mut notes = Notes::default();
    let mut at = 0;
    // The end is an empty block, or just the end of the data.
    while at < archive.len() {
        let header: [u8; BLOCK] = take(archive, at)?;
        if header == [0; BLOCK] {
            break;
        }
        check_sum(&header)?;
        at += BLOCK;
        let kind = header[156];
        let is_note = matches!(kind, b'L' | b'K' | b'x' | b'g');
        let mut size = number(&header[124..136])?;
        if let (Some(real), false) = (notes.size, is_note) {
            size = real;
        }
        if kind == b'S' {
            // The list of the gaps may go on in more blocks.
            let mut more = header[482] != 0;
            while more {
                more = take::<BLOCK>(archive, at)?[504] != 0;
                at += BLOCK;
            }
        }
        let end = at.checked_add(size);
        let data = end.and_then(|end| archive.get(at..end));
        let data = data.ok_or(ParseError::Eof)?;
        at += size.next_multiple_of(BLOCK);
        match kind {
            b'L' => notes.name = Some(text(data)),
            b'x' => notes.read_pax(data)?,
            _ if is_note => {}
            _ => {
                let has_gaps = kind == b'S';
                entries.push(Entry {
                    name: notes.name.take().unwrap_or_else(|| name(&header)),
                    size: if has_gaps {
                        number(&header[483..495])?
                    } else {
                        size
                    },
                    is_dir: kind == b'5',
                    data: (!has_gaps).then_some(data),
                });
                notes = Notes::default();
            }
        }
    }
    if notes.name.is_some() || notes.size.is_some() {
        return Err(ParseError::Eof);
    }
    Ok(entries)
}

/// The header has the sum of its bytes, with spaces in place of the sum itself.
fn check_sum(header: &[u8; BLOCK]) -> Result<(), ParseError> {
    let others = || header[..148].iter().chain(&header[156..]);
    let sum = others().map(|&b| i64::from(b)).sum::<i64>() + 8 * 32;
    // Some old programs took bytes above 127 as negative numbers.
    let signed = others().map(|&b| i64::from(b as i8)).sum::<i64>() + 8 * 32;
    let expected = number(&header[148..156])? as i64;
    if expected != sum && expected != signed {
        return Err(damaged("tar: a header has a wrong checksum"));
    }
    Ok(())
}

/// Reads a number in octal digits, or in plain bytes if the first bit is set.
fn number(field: &[u8]) -> Result<usize, ParseError> {
    if field[0] & 0x80 != 0 {
        let value = u64::from_be_bytes(take(field, field.len() - 8)?);
        return usize::try_from(value).map_err(|_| ParseError::Eof);
    }
    let digits = text(field);
    let digits = digits.trim();
    if digits.is_empty() {
        return Ok(0);
    }
    usize::from_str_radix(digits, 8).map_err(|_| damaged("tar: a header has a wrong number"))
}

/// The text before the first zero.
fn text(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0);
    String::from_utf8_lossy(&field[..end.unwrap_or(field.len())]).into_owned()
}

/// The name in the header. The ustar format has a second field for the folders before it.
fn name(header: &[u8; BLOCK]) -> String {
    let name = text(&header[..100]);
    let folders = text(&header[345..500]);
    if header[257..].starts_with(b"ustar\x0000") && !folders.is_empty() {
        format!("{folders}/{name}")
    } else {
        name
    }
}

impl Notes {
    /// Reads lines like `22 path=models/a.obj`. The number is the length of the line.
    fn read_pax(&mut self, mut data: &[u8]) -> Result<(), ParseError> {
        let wrong = || damaged("tar: a pax line is damaged");
        while !data.is_empty() {
            let space = data.iter().position(|&b| b == b' ').ok_or_else(wrong)?;
            let length = text(&data[..space]).parse::<usize>();
            let length = length.map_err(|_| wrong())?;
            let line = data.get(space + 1..length).ok_or_else(wrong)?;
            let line = line.strip_suffix(b"\n").ok_or_else(wrong)?;
            if let Some(name) = line.strip_prefix(b"path=") {
                self.name = Some(String::from_utf8_lossy(name).into_owned());
            } else if let Some(size) = line.strip_prefix(b"size=") {
                self.size = Some(text(size).parse().map_err(|_| wrong())?);
            }
            data = &data[length..];
        }
        Ok(())
    }
}
