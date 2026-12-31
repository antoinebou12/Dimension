//! PNG pictures with 8 bits per channel.
//!
//! W3C, *Portable Network Graphics (PNG) Specification*, third edition, also for moving pictures.

use crate::deflate::{crc32, unzlib, zlib};
use crate::error::{ExchangeError, file};
use std::io::{self, Write};

const START: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// Larger pictures are refused, so that a small file cannot ask for a lot of memory.
const MOST_PIXELS: usize = 1 << 26;

/// Writes RGBA as a PNG file. Pictures without transparency are stored without the alpha channel.
///
/// # Panics
///
/// If `rgba` does not have 4 bytes for each pixel, or if there are no pixels.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let (columns, rows) = (width as usize, height as usize);
    assert!(columns * rows > 0, "a picture needs pixels");
    assert_eq!(rgba.len(), 4 * columns * rows, "4 bytes for each pixel");
    let opaque = rgba.iter().skip(3).step_by(4).all(|&alpha| alpha == 255);
    let mut out = START.to_vec();
    chunk(&mut out, b"IHDR", &header(width, height, !opaque));
    chunk(&mut out, b"IDAT", &zlib(&filter(columns, rgba, !opaque)));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn header(width: u32, height: u32, alpha: bool) -> Vec<u8> {
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([8, if alpha { 6 } else { 2 }, 0, 0, 0]);
    header
}

/// The rows as differences that compress well, each after the number of its filter.
fn filter(columns: usize, rgba: &[u8], alpha: bool) -> Vec<u8> {
    let rows = rgba.len() / (4 * columns);
    let size = if alpha { 4 } else { 3 };
    let mut filtered = Vec::with_capacity(rows * (1 + size * columns));
    let mut above = vec![0; size * columns];
    let mut candidate = vec![0; size * columns];
    let mut best = vec![0; size * columns];
    for row in rgba.chunks_exact(4 * columns) {
        let pixels = row
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| &pixel[..size]);
        let line: Vec<u8> = pixels.copied().collect();
        // The usual guess: the filter with the smallest differences compresses best.
        let (mut kind, mut smallest) = (0, u32::MAX);
        for filter in 0..5 {
            let mut sum = 0;
            for (i, out) in candidate.iter_mut().enumerate() {
                let left = if i < size { 0 } else { line[i - size] };
                let corner = if i < size { 0 } else { above[i - size] };
                *out = line[i].wrapping_sub(guess(filter, left, above[i], corner));
                sum += u32::from(out.cast_signed().unsigned_abs());
            }
            if sum < smallest {
                (kind, smallest) = (filter, sum);
                std::mem::swap(&mut best, &mut candidate);
            }
        }
        filtered.push(kind);
        filtered.extend_from_slice(&best);
        above = line;
    }
    filtered
}

/// A moving picture that starts over at its end. Browsers show it like any other PNG file.
///
/// The frames go out one by one, so that a long film needs no memory.
pub struct AnimatedPng<W: Write> {
    out: W,
    size: [u32; 2],
    alpha: bool,
    /// Milliseconds times ten.
    delay: u16,
    left: u32,
    /// Chunks that belong to frames so far.
    number: u32,
}

impl<W: Write> AnimatedPng<W> {
    /// Starts a film with exactly this many frames.
    pub fn new(mut out: W, size: [u32; 2], alpha: bool, frames: u32, fps: f32) -> io::Result<Self> {
        let mut bytes = START.to_vec();
        chunk(&mut bytes, b"IHDR", &header(size[0], size[1], alpha));
        let control = [frames.to_be_bytes(), 0_u32.to_be_bytes()].concat();
        chunk(&mut bytes, b"acTL", &control);
        out.write_all(&bytes)?;
        Ok(Self {
            out,
            size,
            alpha,
            delay: (10_000.0 / fps).round().clamp(1.0, 65_535.0) as u16,
            left: frames,
            number: 0,
        })
    }

    /// Adds a frame as RGBA. The last one also ends the file.
    ///
    /// # Panics
    ///
    /// If `rgba` does not have 4 bytes for each pixel, or if there are too many frames.
    pub fn add(&mut self, rgba: &[u8]) -> io::Result<()> {
        let [width, height] = self.size;
        let pixels = width as usize * height as usize;
        assert_eq!(rgba.len(), 4 * pixels, "4 bytes for each pixel");
        assert!(self.left > 0, "more frames than promised");
        let mut control = Vec::new();
        for value in [self.number, width, height, 0, 0] {
            control.extend(value.to_be_bytes());
        }
        control.extend([self.delay.to_be_bytes(), 10_000_u16.to_be_bytes()].concat());
        // Each frame replaces all of the one before.
        control.extend([0, 0]);
        let data = zlib(&filter(width as usize, rgba, self.alpha));
        let mut bytes = Vec::new();
        chunk(&mut bytes, b"fcTL", &control);
        if self.number == 0 {
            chunk(&mut bytes, b"IDAT", &data);
            self.number = 1;
        } else {
            let body = [&(self.number + 1).to_be_bytes()[..], &data].concat();
            chunk(&mut bytes, b"fdAT", &body);
            self.number += 2;
        }
        self.left -= 1;
        if self.left == 0 {
            chunk(&mut bytes, b"IEND", &[]);
        }
        self.out.write_all(&bytes)?;
        if self.left == 0 {
            self.out.flush()?;
        }
        Ok(())
    }
}

/// Reads RGB and RGBA pictures with 8 bits per channel, such as those of [`encode_png`]. Returns
/// width, height and RGBA.
pub fn decode_png(data: &[u8]) -> Result<(u32, u32, Vec<u8>), ExchangeError> {
    let Some(mut rest) = data.strip_prefix(&START) else {
        return file("this is not a PNG picture");
    };
    let mut header = None;
    let mut compressed = Vec::new();
    loop {
        let parts = rest.split_first_chunk().and_then(|(length, after)| {
            let (name, after) = after.split_first_chunk::<4>()?;
            let (body, after) = after.split_at_checked(u32::from_be_bytes(*length) as usize)?;
            let (sum, after) = after.split_first_chunk()?;
            Some((name, body, u32::from_be_bytes(*sum), after))
        });
        let Some((name, body, sum, after)) = parts else {
            return file("the PNG picture ends too early");
        };
        if crc32(&[name, body]) != sum {
            return file("the PNG picture is damaged");
        }
        rest = after;
        match name {
            b"IHDR" => header = body.first_chunk::<13>().copied(),
            b"IDAT" => compressed.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
    }
    let Some([a, b, c, d, e, f, g, h, 8, color @ (2 | 6), 0, 0, 0]) = header else {
        return file("only RGB and RGBA pictures with 8 bits are known");
    };
    let width = u32::from_be_bytes([a, b, c, d]);
    let height = u32::from_be_bytes([e, f, g, h]);
    let (columns, rows) = (width as usize, height as usize);
    let pixels = columns.checked_mul(rows);
    if pixels.is_none_or(|n| n == 0 || n > MOST_PIXELS) {
        return file(format!("a picture with {width} × {height} pixels"));
    }
    let size = if color == 2 { 3 } else { 4 };
    let stride = 1 + size * columns;
    let mut bytes = unzlib(&compressed, stride * rows)?;
    if bytes.len() != stride * rows {
        return file("the PNG picture ends too early");
    }
    let mut above = vec![0; stride - 1];
    let mut rgba = Vec::with_capacity(4 * columns * rows);
    for line in bytes.chunks_exact_mut(stride) {
        let [kind, line @ ..] = line else { continue };
        if *kind > 4 {
            return file("the PNG picture has an unknown filter");
        }
        for i in 0..line.len() {
            let left = if i < size { 0 } else { line[i - size] };
            let corner = if i < size { 0 } else { above[i - size] };
            line[i] = line[i].wrapping_add(guess(*kind, left, above[i], corner));
        }
        above.copy_from_slice(line);
        for pixel in line.chunks_exact(size) {
            rgba.extend_from_slice(&pixel[..3]);
            rgba.push(if size == 4 { pixel[3] } else { 255 });
        }
    }
    Ok((width, height, rgba))
}

/// What a filter expects for a byte. The file stores the difference.
fn guess(filter: u8, left: u8, above: u8, corner: u8) -> u8 {
    match filter {
        0 => 0,
        1 => left,
        2 => above,
        3 => left.midpoint(above),
        _ => {
            let [a, b, c] = [left, above, corner].map(i32::from);
            let [far_a, far_b, far_c] = [b - c, a - c, a + b - 2 * c].map(i32::abs);
            if far_a <= far_b && far_a <= far_c {
                left
            } else if far_b <= far_c {
                above
            } else {
                corner
            }
        }
    }
}

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], body: &[u8]) {
    out.extend((body.len() as u32).to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(body);
    out.extend(crc32(&[name, body]).to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_of_a_film_is_a_picture() {
        let frames = [[10, 20, 30, 255], [200, 0, 5, 255], [1, 2, 3, 255]].map(|c| c.repeat(6));
        let mut film = AnimatedPng::new(Vec::new(), [3, 2], false, 3, 25.0).unwrap();
        for frame in &frames {
            film.add(frame).unwrap();
        }
        let mut rest = &film.out[START.len()..];
        let (mut number, mut pictures) = (0_u32, Vec::new());
        while !rest.is_empty() {
            let word = |at: usize| u32::from_be_bytes(rest[at..at + 4].try_into().unwrap());
            let end = 8 + word(0) as usize;
            let data = match &rest[4..8] {
                b"IDAT" => Some(&rest[8..end]),
                b"fdAT" => Some(&rest[12..end]),
                _ => None,
            };
            if matches!(&rest[4..8], b"fcTL" | b"fdAT") {
                assert_eq!(word(8), number, "the numbers have no gaps");
                number += 1;
            }
            if let Some(data) = data {
                let mut file = START.to_vec();
                chunk(&mut file, b"IHDR", &header(3, 2, false));
                chunk(&mut file, b"IDAT", data);
                chunk(&mut file, b"IEND", &[]);
                pictures.push(decode_png(&file).unwrap().2);
            }
            rest = &rest[end + 4..];
        }
        assert_eq!(pictures, frames);
    }
}
