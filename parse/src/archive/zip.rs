//! ZIP files (APPNOTE 6.3 of PKWARE).
//!
//! The list of all files, the central directory, is at the end. A small record behind it says where
//! it starts. Archives with very large files have a second record with 64-bit numbers.

use crate::bytes::{damaged, take};
use crate::error::ParseError;
use algorithms::networks::packets::crc32;
use algorithms::structures::compression::deflate;

/// One packed file may grow to 1 GiB.
const MOST_BYTES: usize = 1 << 30;

/// The second half of the character set of old archives, code page 437.
const OLD_LETTERS: &str = "\
    ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐\
    └┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// A file in the list of the archive.
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) size: usize,
    packed: usize,
    method: u16,
    flags: u16,
    sum: u32,
    /// Where the file starts, with a short header of its own.
    start: usize,
}

fn u16_at(data: &[u8], at: usize) -> Result<usize, ParseError> {
    take(data, at).map(|b| u16::from_le_bytes(b).into())
}

fn u32_at(data: &[u8], at: usize) -> Result<usize, ParseError> {
    take(data, at).map(|b| u32::from_le_bytes(b) as usize)
}

/// A number that does not fit into the memory cannot be the size of anything here.
fn u64_at(data: &[u8], at: usize) -> Result<usize, ParseError> {
    usize::try_from(u64::from_le_bytes(take(data, at)?)).map_err(|_| ParseError::Eof)
}

/// Reads the list of all files.
pub(super) fn entries(file: &[u8]) -> Result<Vec<Entry>, ParseError> {
    let (count, mut at, shift) = find_list(file)?;
    let mut entries = Vec::new();
    for _ in 0..count {
        if take(file, at)? != *b"PK\x01\x02" {
            return Err(damaged("zip: the list of files is damaged"));
        }
        let name = at + 46;
        let extra = name + u16_at(file, at + 28)?;
        let comment = extra + u16_at(file, at + 30)?;
        let end = comment + u16_at(file, at + 32)?;
        let mut entry = Entry {
            name: String::new(),
            size: u32_at(file, at + 24)?,
            packed: u32_at(file, at + 20)?,
            method: u16::from_le_bytes(take(file, at + 10)?),
            flags: u16::from_le_bytes(take(file, at + 8)?),
            sum: u32::from_le_bytes(take(file, at + 16)?),
            start: u32_at(file, at + 42)?,
        };
        let name = file.get(name..extra).ok_or(ParseError::Eof)?;
        entry.name = read_name(name);
        entry.read_extra(name, file.get(extra..comment).ok_or(ParseError::Eof)?)?;
        entry.start = entry.start.checked_add(shift).ok_or(ParseError::Eof)?;
        entries.push(entry);
        at = end;
    }
    Ok(entries)
}

/// Returns the number of files, where their list starts, and how many bytes were put in front of
/// the archive. Programs that unpack themselves do that.
fn find_list(file: &[u8]) -> Result<(usize, usize, usize), ParseError> {
    // A comment of up to 65535 bytes may follow the record of 22 bytes.
    let last = file.len().checked_sub(22).ok_or(ParseError::Eof)?;
    let record = (last.saturating_sub(65535)..=last).rev().find(|&at| {
        file[at..].starts_with(b"PK\x05\x06")
            && u16_at(file, at + 20).is_ok_and(|comment| comment <= last - at)
    });
    let mut record = record.ok_or_else(|| damaged("zip: this is not a ZIP archive"))?;
    let mut list = (
        u16_at(file, record + 10)?,
        u32_at(file, record + 12)?,
        u32_at(file, record + 16)?,
    );
    let locator = record
        .checked_sub(20)
        .filter(|&at| file[at..].starts_with(b"PK\x06\x07"));
    if let Some(locator) = locator {
        record = u64_at(file, locator + 8)?;
        if take(file, record)? != *b"PK\x06\x06" {
            return Err(damaged("zip: the record with large numbers is missing"));
        }
        list = (
            u64_at(file, record + 32)?,
            u64_at(file, record + 40)?,
            u64_at(file, record + 48)?,
        );
    }
    let (count, size, start) = list;
    if count == 0 || take(file, start).is_ok_and(|sign| sign == *b"PK\x01\x02") {
        return Ok((count, start, 0));
    }
    let real = record.checked_sub(size).ok_or(ParseError::Eof)?;
    let shift = real.checked_sub(start).ok_or(ParseError::Eof)?;
    Ok((count, real, shift))
}

/// Names are UTF-8, or in code page 437 in old archives.
fn read_name(bytes: &[u8]) -> String {
    let old = |&byte: &u8| match byte {
        0..=127 => char::from(byte),
        _ => OLD_LETTERS
            .chars()
            .nth(usize::from(byte) - 128)
            .unwrap_or('?'),
    };
    match std::str::from_utf8(bytes) {
        Ok(name) => name.to_string(),
        Err(_) => bytes.iter().map(old).collect(),
    }
}

impl Entry {
    /// Reads the extra fields: large numbers, and a name in UTF-8 beside one in an old code page.
    fn read_extra(&mut self, name: &[u8], mut data: &[u8]) -> Result<(), ParseError> {
        while data.len() >= 4 {
            let end = 4 + u16_at(data, 2)?;
            let field = data.get(4..end).ok_or(ParseError::Eof)?;
            match u16_at(data, 0)? {
                1 => {
                    // Only the numbers that did not fit into 32 bits are here.
                    let mut at = 0;
                    for value in [&mut self.size, &mut self.packed, &mut self.start] {
                        if *value == u32::MAX as usize {
                            *value = u64_at(field, at)?;
                            at += 8;
                        }
                    }
                }
                0x7075 if take(field, 1).ok() == Some(crc32(name).to_le_bytes()) => {
                    self.name = String::from_utf8_lossy(&field[5..]).into_owned();
                }
                _ => {}
            }
            data = &data[end..];
        }
        Ok(())
    }

    pub(super) fn is_dir(&self) -> bool {
        self.name.ends_with(['/', '\\'])
    }

    /// Unpacks the file and tests its checksum.
    pub(super) fn unpack(&self, file: &[u8]) -> Result<Vec<u8>, ParseError> {
        if self.flags & 1 != 0 {
            let what = "zip: the file is encrypted";
            return Err(ParseError::Unsupported(what.to_string()));
        }
        if take(file, self.start)? != *b"PK\x03\x04" {
            return Err(damaged("zip: the file is not where the list says"));
        }
        let start =
            self.start + 30 + u16_at(file, self.start + 26)? + u16_at(file, self.start + 28)?;
        let end = start.checked_add(self.packed);
        let packed = end.and_then(|end| file.get(start..end));
        let packed = packed.ok_or(ParseError::Eof)?;
        let data = match self.method {
            0 => packed.to_vec(),
            8 if self.size > MOST_BYTES => {
                let what = "zip: the file is larger than 1 GiB";
                return Err(ParseError::Unsupported(what.to_string()));
            }
            8 => deflate::decode(packed, self.size)?.0,
            method => {
                let what = format!("zip: compression method {method}");
                return Err(ParseError::Unsupported(what));
            }
        };
        if data.len() != self.size || crc32(&data) != self.sum {
            return Err(damaged("zip: the file has a wrong checksum"));
        }
        Ok(data)
    }
}
