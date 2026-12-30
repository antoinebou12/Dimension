//! PNG pictures (W3C Recommendation, third edition).
//!
//! The file is a row of chunks. The `IDAT` chunks together hold one zlib stream with the rows of
//! the image. Each row starts with the number of a filter, which has replaced the bytes by their
//! difference to the neighbors, so that they pack better.

use super::{check_size, ImageData};
use crate::bytes::{damaged, take};
use crate::error::ParseError;
use algorithms::networks::packets::crc32;
use algorithms::structures::compression::deflate;

const START: &[u8] = b"\x89PNG\r\n\x1a\n";

const GRAY: u8 = 0;
const RGB: u8 = 2;
const PALETTE: u8 = 3;
const GRAY_ALPHA: u8 = 4;
const RGBA: u8 = 6;

/// zlib can make data 1032 times smaller, but not more.
const BEST_RATIO: usize = 1032;

/// The seven images inside of an interlaced one: first column and row, and the steps to the next.
const PASSES: [[usize; 4]; 7] = [
    [0, 0, 8, 8],
    [4, 0, 8, 8],
    [0, 4, 4, 8],
    [2, 0, 4, 4],
    [0, 2, 2, 4],
    [1, 0, 2, 2],
    [0, 1, 1, 2],
];

pub(super) fn decode(file: &[u8]) -> Result<ImageData, ParseError> {
    if !file.starts_with(START) {
        return Err(damaged("png: this is not a PNG file"));
    }
    let mut at = 8;
    let (kind, data) = read_chunk(file, &mut at)?;
    if kind != *b"IHDR" {
        return Err(damaged("png: the header is missing"));
    }
    let mut format = Format::new(data)?;
    let mut packed = Vec::new();
    loop {
        let (kind, data) = read_chunk(file, &mut at)?;
        match &kind {
            b"IEND" => break,
            b"IDAT" => packed.extend_from_slice(data),
            b"PLTE" => format.set_palette(data)?,
            b"tRNS" => format.set_transparency(data)?,
            // A small first letter marks a chunk that a decoder may leave out.
            _ if kind[0].is_ascii_lowercase() => {}
            _ => return Err(ParseError::Unsupported("png: unknown chunk".to_string())),
        }
    }
    format.unpack(&packed)
}

/// Writes a picture. Without transparent pixels, the file has no alpha channel.
pub(super) fn encode(image: &ImageData) -> Vec<u8> {
    let (width, height) = (image.width, image.height);
    assert!(width > 0 && image.data.len() == 4 * width * height);
    let opaque = image
        .data
        .iter()
        .skip(3)
        .step_by(4)
        .all(|&alpha| alpha == 255);
    let step = if opaque { 3 } else { 4 };

    let mut rows = Vec::with_capacity((step * width + 1) * height);
    let mut above = vec![0; step * width];
    for row in image.data.chunks_exact(4 * width) {
        let pixels = row
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| &pixel[..step]);
        let row: Vec<u8> = pixels.copied().collect();
        let filtered = |filter: u8| -> Vec<u8> {
            let byte = |i: usize| {
                let (left, corner) = if i < step {
                    (0, 0)
                } else {
                    (row[i - step], above[i - step])
                };
                row[i].wrapping_sub(match filter {
                    0 => 0,
                    1 => left,
                    2 => above[i],
                    3 => left.midpoint(above[i]),
                    _ => paeth(left, above[i], corner),
                })
            };
            std::iter::once(filter)
                .chain((0..row.len()).map(byte))
                .collect()
        };
        // Small differences, up or down, are a good sign that the row packs well.
        let cost = |row: &Vec<u8>| -> u32 {
            row[1..]
                .iter()
                .map(|&byte| u32::from((byte as i8).unsigned_abs()))
                .sum()
        };
        rows.extend((0..5).map(filtered).min_by_key(cost).unwrap_or_default());
        above = row;
    }

    let mut header = [width as u32, height as u32].map(u32::to_be_bytes).concat();
    header.extend([8, if opaque { RGB } else { RGBA }, 0, 0, 0]);
    let mut file = START.to_vec();
    write_chunk(&mut file, *b"IHDR", &header);
    write_chunk(&mut file, *b"IDAT", &deflate::encode_zlib(&rows));
    write_chunk(&mut file, *b"IEND", &[]);
    file
}

fn write_chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    file.extend((data.len() as u32).to_be_bytes());
    let start = file.len();
    file.extend(kind);
    file.extend(data);
    file.extend(crc32(&file[start..]).to_be_bytes());
}

/// Reads the next chunk. The checksum counts only for chunks that every image needs.
fn read_chunk<'a>(file: &'a [u8], at: &mut usize) -> Result<([u8; 4], &'a [u8]), ParseError> {
    let length = u32::from_be_bytes(take(file, *at)?) as usize;
    let start = *at + 4;
    let end = start.checked_add(4).and_then(|v| v.checked_add(length));
    let bytes = end.and_then(|end| file.get(start..end));
    let bytes = bytes.ok_or(ParseError::Eof)?;
    let sum = u32::from_be_bytes(take(file, start + bytes.len())?);
    if bytes[0].is_ascii_uppercase() && crc32(bytes) != sum {
        return Err(damaged("png: a chunk has a wrong checksum"));
    }
    *at = start + bytes.len() + 4;
    Ok((take(bytes, 0)?, &bytes[4..]))
}

/// How the pixels are stored.
struct Format {
    width: usize,
    height: usize,
    /// Bits for each sample.
    depth: usize,
    color: u8,
    interlaced: bool,
    palette: [[u8; 4]; 256],
    /// One color that is transparent, in images without an alpha channel.
    hidden: Option<[u16; 3]>,
}

impl Format {
    fn new(header: &[u8]) -> Result<Self, ParseError> {
        let [depth, color, compression, filter, interlace] = take(header, 8)?;
        let width = u32::from_be_bytes(take(header, 0)?) as usize;
        let height = u32::from_be_bytes(take(header, 4)?) as usize;
        let known = match color {
            GRAY => matches!(depth, 1 | 2 | 4 | 8 | 16),
            PALETTE => matches!(depth, 1 | 2 | 4 | 8),
            RGB | GRAY_ALPHA | RGBA => matches!(depth, 8 | 16),
            _ => false,
        };
        if !known || compression != 0 || filter != 0 || interlace > 1 {
            return Err(damaged("png: unknown pixel format"));
        }
        check_size(width, height)?;
        Ok(Self {
            width,
            height,
            depth: depth.into(),
            color,
            interlaced: interlace == 1,
            palette: [[0, 0, 0, 255]; 256],
            hidden: None,
        })
    }

    fn set_palette(&mut self, data: &[u8]) -> Result<(), ParseError> {
        let (colors, rest) = data.as_chunks::<3>();
        if !rest.is_empty() || colors.len() > 256 {
            return Err(damaged("png: wrong size of the palette"));
        }
        for (entry, color) in self.palette.iter_mut().zip(colors) {
            entry[..3].copy_from_slice(color);
        }
        Ok(())
    }

    fn set_transparency(&mut self, data: &[u8]) -> Result<(), ParseError> {
        let sample = |i: usize| take(data, 2 * i).map(u16::from_be_bytes);
        match self.color {
            GRAY => self.hidden = Some([sample(0)?; 3]),
            RGB => self.hidden = Some([sample(0)?, sample(1)?, sample(2)?]),
            PALETTE => {
                for (entry, &alpha) in self.palette.iter_mut().zip(data) {
                    entry[3] = alpha;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn channels(&self) -> usize {
        match self.color {
            RGB => 3,
            GRAY_ALPHA => 2,
            RGBA => 4,
            _ => 1,
        }
    }

    fn row_bytes(&self, width: usize) -> usize {
        (width * self.channels() * self.depth).div_ceil(8)
    }

    /// Unpacks the rows, undoes the filters and turns the samples into colors.
    fn unpack(&self, packed: &[u8]) -> Result<ImageData, ParseError> {
        let passes = if self.interlaced {
            &PASSES[..]
        } else {
            &[[0, 0, 1, 1]]
        };
        // Column, row, steps, and the size of each pass that has pixels.
        let passes: Vec<_> = passes
            .iter()
            .map(|&[x, y, right, down]| {
                let width = self.width.saturating_sub(x).div_ceil(right);
                let height = self.height.saturating_sub(y).div_ceil(down);
                (x, y, right, down, width, height)
            })
            .filter(|&(.., width, height)| width > 0 && height > 0)
            .collect();
        let size = passes
            .iter()
            .map(|&(.., width, height)| (self.row_bytes(width) + 1) * height)
            .sum::<usize>();
        if size / BEST_RATIO > packed.len() {
            return Err(damaged("png: too little data for this size"));
        }
        let mut raw = deflate::decode_zlib(packed, size)?;
        if raw.len() != size {
            return Err(ParseError::Eof);
        }

        let mut data = vec![0; 4 * self.width * self.height];
        let mut rest = &mut raw[..];
        for (x, y, right, down, width, height) in passes {
            let length = self.row_bytes(width) + 1;
            let (pass, after) = rest.split_at_mut(length * height);
            rest = after;
            self.undo_filters(pass, length)?;
            for (i, row) in pass.chunks_exact(length).enumerate() {
                let start = 4 * ((y + i * down) * self.width + x);
                let pixels = data[start..].chunks_mut(4 * right);
                for (k, pixel) in pixels.take(width).enumerate() {
                    pixel[..4].copy_from_slice(&self.color_at(&row[1..], k));
                }
            }
        }
        Ok(ImageData {
            width: self.width,
            height: self.height,
            data,
        })
    }

    fn undo_filters(&self, rows: &mut [u8], length: usize) -> Result<(), ParseError> {
        // The distance to the same byte of the pixel to the left.
        let step = (self.channels() * self.depth).div_ceil(8);
        let nothing = vec![0; length];
        let mut above = &nothing[1..];
        for row in rows.chunks_exact_mut(length) {
            let (filter, row) = row.split_at_mut(1);
            match filter[0] {
                0 => {}
                1 => {
                    for i in step..row.len() {
                        row[i] = row[i].wrapping_add(row[i - step]);
                    }
                }
                2 => {
                    for (value, up) in row.iter_mut().zip(above) {
                        *value = value.wrapping_add(*up);
                    }
                }
                3 => {
                    for i in 0..row.len() {
                        let left = if i < step { 0 } else { row[i - step] };
                        let average = (u16::from(left) + u16::from(above[i])) / 2;
                        row[i] = row[i].wrapping_add(average as u8);
                    }
                }
                4 => {
                    for i in 0..row.len() {
                        let (left, corner) = if i < step {
                            (0, 0)
                        } else {
                            (row[i - step], above[i - step])
                        };
                        row[i] = row[i].wrapping_add(paeth(left, above[i], corner));
                    }
                }
                _ => return Err(damaged("png: unknown filter")),
            }
            above = row;
        }
        Ok(())
    }

    fn sample(&self, row: &[u8], i: usize) -> u16 {
        match self.depth {
            8 => row[i].into(),
            16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
            depth => {
                let shift = 8 - depth - i * depth % 8;
                (u16::from(row[i * depth / 8]) >> shift) & ((1 << depth) - 1)
            }
        }
    }

    fn color_at(&self, row: &[u8], x: usize) -> [u8; 4] {
        let sample = |channel| self.sample(row, x * self.channels() + channel);
        let to_byte = |value: u16| match self.depth {
            8 => value as u8,
            16 => (value >> 8) as u8,
            depth => (value * 255 / ((1 << depth) - 1)) as u8,
        };
        let color = match self.color {
            PALETTE => return self.palette[usize::from(sample(0))],
            GRAY | GRAY_ALPHA => [sample(0); 3],
            _ => [sample(0), sample(1), sample(2)],
        };
        let alpha = match self.color {
            GRAY_ALPHA => to_byte(sample(1)),
            RGBA => to_byte(sample(3)),
            _ if self.hidden == Some(color) => 0,
            _ => 255,
        };
        let [r, g, b] = color.map(to_byte);
        [r, g, b, alpha]
    }
}

/// The neighbor that is closest to left + above - corner.
fn paeth(left: u8, above: u8, corner: u8) -> u8 {
    let [a, b, c] = [left, above, corner].map(i32::from);
    let guess = a + b - c;
    let [a, b, c] = [a, b, c].map(|value| (guess - value).abs());
    if a <= b && a <= c {
        left
    } else if b <= c {
        above
    } else {
        corner
    }
}
