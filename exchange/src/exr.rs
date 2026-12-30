//! `OpenEXR` pictures for light that is brighter than white: three channels with 16-bit floats.
//!
//! *OpenEXR File Layout*, openexr.com, with the ZIP compression for blocks of 16 lines.

use crate::deflate::zlib;

const LINES: usize = 16;

/// Writes linear RGB, row by row from the top. The largest number that a pixel can have is 65504.
///
/// # Panics
///
/// If `rgb` does not have 3 numbers for each pixel, or if there are no pixels.
pub fn encode_exr(width: u32, height: u32, rgb: &[f32]) -> Vec<u8> {
    let (columns, rows) = (width as usize, height as usize);
    assert!(columns * rows > 0, "a picture needs pixels");
    assert_eq!(rgb.len(), 3 * columns * rows, "3 numbers for each pixel");

    let mut out = vec![0x76, 0x2f, 0x31, 0x01, 2, 0, 0, 0];
    let mut channels = Vec::new();
    for name in ["B", "G", "R"] {
        channels.extend(name.as_bytes());
        // Half floats, linear, and one sample for each pixel.
        channels.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
    }
    channels.push(0);
    let window = [0, 0, width - 1, height - 1].map(u32::to_le_bytes).concat();
    attribute(&mut out, "channels", "chlist", &channels);
    attribute(&mut out, "compression", "compression", &[3]);
    attribute(&mut out, "dataWindow", "box2i", &window);
    attribute(&mut out, "displayWindow", "box2i", &window);
    attribute(&mut out, "lineOrder", "lineOrder", &[0]);
    attribute(&mut out, "pixelAspectRatio", "float", &1_f32.to_le_bytes());
    attribute(&mut out, "screenWindowCenter", "v2f", &[0; 8]);
    attribute(&mut out, "screenWindowWidth", "float", &1_f32.to_le_bytes());
    out.push(0);

    let blocks: Vec<Vec<u8>> = rgb
        .chunks(3 * columns * LINES)
        .map(|block| {
            let mut plain = Vec::with_capacity(2 * block.len());
            for line in block.chunks_exact(3 * columns) {
                for channel in [2, 1, 0] {
                    let values = line.iter().skip(channel).step_by(3);
                    plain.extend(values.flat_map(|&x| half(x).to_le_bytes()));
                }
            }
            let packed = zlib(&predict(&plain));
            if packed.len() < plain.len() {
                packed
            } else {
                plain
            }
        })
        .collect();
    let mut offset = (out.len() + 8 * blocks.len()) as u64;
    for block in &blocks {
        out.extend(offset.to_le_bytes());
        offset += 8 + block.len() as u64;
    }
    for (i, block) in blocks.iter().enumerate() {
        out.extend(((i * LINES) as u32).to_le_bytes());
        out.extend((block.len() as u32).to_le_bytes());
        out.extend(block);
    }
    out
}

fn attribute(out: &mut Vec<u8>, name: &str, kind: &str, value: &[u8]) {
    for text in [name, kind] {
        out.extend(text.as_bytes());
        out.push(0);
    }
    out.extend((value.len() as u32).to_le_bytes());
    out.extend(value);
}

/// Puts the low bytes first and the high ones last, and stores differences. That repeats more often.
fn predict(bytes: &[u8]) -> Vec<u8> {
    let sorted = bytes.iter().step_by(2);
    let sorted = sorted.chain(bytes.iter().skip(1).step_by(2));
    let mut before = None;
    let difference = |&byte: &u8| {
        let last: Option<u8> = before.replace(byte);
        last.map_or(byte, |last| byte.wrapping_sub(last).wrapping_add(128))
    };
    sorted.map(difference).collect()
}

/// The closest 16-bit float.
fn half(x: f32) -> u16 {
    let sign = if x.is_sign_negative() { 0x8000 } else { 0 };
    let size = x.abs().min(65504.0);
    // Below 2⁻¹⁴, all numbers are multiples of 2⁻²⁴.
    if size < 6.103_515_6e-5 {
        return sign | (size * 16_777_216.0).round() as u16;
    }
    let bits = size.to_bits() - (112 << 23);
    sign | ((bits + (1 << 12)) >> 13) as u16
}
