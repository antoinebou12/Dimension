//! ZIP archives.
//!
//! PKWARE, *.ZIP File Format Specification*, 6.3.10.

use crate::ExchangeError;
use crate::deflate::{crc32, deflate};

/// Midnight on January 1, 1980, the first date of ZIP. So the same files give the same bytes.
const DATE: [u8; 4] = [0, 0, 0x21, 0];

/// An archive with compressed files.
pub fn zip(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, ExchangeError> {
    write(files, None)
}

/// An archive with plain files whose data starts at multiples of `align` bytes, as USDZ needs it.
pub fn zip_aligned(files: &[(String, Vec<u8>)], align: u16) -> Result<Vec<u8>, ExchangeError> {
    write(files, Some(usize::from(align.max(1))))
}

fn write(files: &[(String, Vec<u8>)], align: Option<usize>) -> Result<Vec<u8>, ExchangeError> {
    let too_large = |_| ExchangeError::TooLarge("ZIP");
    let count = u16::try_from(files.len()).map_err(too_large)?;
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, plain) in files {
        let packed = align.is_none().then(|| deflate(plain));
        let packed = packed.filter(|packed| packed.len() < plain.len());
        let method = if packed.is_some() { 8 } else { 0 };
        let data = packed.as_ref().unwrap_or(plain);

        let mut padding = 0;
        if let Some(align) = align {
            padding = (out.len() + 30 + name.len()).next_multiple_of(align);
            padding -= out.len() + 30 + name.len();
            // The padding is an extra field, and its header needs 4 bytes.
            while (1..4).contains(&padding) {
                padding += align;
            }
        }

        // Needed version, UTF-8 names, method, date, sum and sizes.
        let mut facts = vec![20, 0, 0, 8, method, 0];
        facts.extend(DATE);
        facts.extend(crc32(&[plain]).to_le_bytes());
        for size in [data.len(), plain.len()] {
            facts.extend(u32::try_from(size).map_err(too_large)?.to_le_bytes());
        }
        facts.extend(u16::try_from(name.len()).map_err(too_large)?.to_le_bytes());

        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&facts);
        directory.extend([0; 12]);
        directory.extend(u32::try_from(out.len()).map_err(too_large)?.to_le_bytes());
        directory.extend(name.as_bytes());

        out.extend(b"PK\x03\x04");
        out.extend(facts);
        out.extend((padding as u16).to_le_bytes());
        out.extend(name.as_bytes());
        if padding > 0 {
            out.extend(0x1986_u16.to_le_bytes());
            out.extend((padding as u16 - 4).to_le_bytes());
            out.resize(out.len() + padding - 4, 0);
        }
        out.extend_from_slice(data);
    }
    let start = u32::try_from(out.len()).map_err(too_large)?;
    let size = u32::try_from(directory.len()).map_err(too_large)?;
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    Ok(out)
}
