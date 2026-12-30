//! PNG pictures with 8 bits per channel.
//!
//! W3C, *Portable Network Graphics (PNG) Specification*, third edition.

use crate::deflate::{crc32, unzlib, zlib};
use crate::error::{ExchangeError, file};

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
    let size = if opaque { 3 } else { 4 };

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

    let mut out = START.to_vec();
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([8, if opaque { 2 } else { 6 }, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib(&filtered));
    chunk(&mut out, b"IEND", &[]);
    out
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
