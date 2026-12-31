//! `OpenEXR` pictures for light that is brighter than white, and for anything else that has a number
//! for each pixel.
//!
//! *OpenEXR File Layout*, openexr.com, with the ZIP compression for blocks of 16 lines.

use crate::deflate::zlib;

const LINES: usize = 16;

/// One number for each pixel, row by row from the top.
#[derive(Clone, Copy, Debug)]
pub struct Layer<'a> {
    /// `R`, `G`, `B` and `A` are the picture, and `Z` is the distance. Others have a group in front,
    /// for example `normal.X`.
    pub name: &'a str,
    pub values: &'a [f32],
    /// Keeps all 32 bits. Without it, numbers have 3 digits and end at 65504.
    pub exact: bool,
}

/// Writes linear RGB, row by row from the top. The largest number that a pixel can have is 65504.
///
/// # Panics
///
/// If `rgb` does not have 3 numbers for each pixel, or if there are no pixels.
pub fn encode_exr(width: u32, height: u32, rgb: &[f32]) -> Vec<u8> {
    let pixels = width as usize * height as usize;
    assert_eq!(rgb.len(), 3 * pixels, "3 numbers for each pixel");
    let part = |k: usize| rgb.iter().skip(k).step_by(3).copied().collect::<Vec<_>>();
    let parts = [part(0), part(1), part(2)];
    let layer = |k: usize, name| Layer {
        name,
        values: &parts[k],
        exact: false,
    };
    encode_exr_layers(
        width,
        height,
        &[layer(0, "R"), layer(1, "G"), layer(2, "B")],
    )
}

/// Writes any number of layers into one picture.
///
/// # Panics
///
/// If a layer does not have a number for each pixel, or if there are no pixels.
pub fn encode_exr_layers(width: u32, height: u32, layers: &[Layer<'_>]) -> Vec<u8> {
    let (columns, rows) = (width as usize, height as usize);
    assert!(columns * rows > 0, "a picture needs pixels");
    let mut layers = layers.to_vec();
    // Readers expect the order of the alphabet.
    layers.sort_by_key(|layer| layer.name);

    let mut out = vec![0x76, 0x2f, 0x31, 0x01, 2, 0, 0, 0];
    let mut channels = Vec::new();
    for layer in &layers {
        assert_eq!(
            layer.values.len(),
            columns * rows,
            "a number for each pixel"
        );
        channels.extend(layer.name.as_bytes());
        // Half or whole floats, linear, and one sample for each pixel.
        let kind = if layer.exact { 2 } else { 1 };
        channels.extend([0, kind, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]);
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

    let blocks: Vec<Vec<u8>> = (0..rows)
        .step_by(LINES)
        .map(|first| {
            let mut plain = Vec::new();
            for y in first..(first + LINES).min(rows) {
                for layer in &layers {
                    let values = &layer.values[y * columns..][..columns];
                    if layer.exact {
                        plain.extend(values.iter().flat_map(|x| x.to_le_bytes()));
                    } else {
                        plain.extend(values.iter().flat_map(|&x| half(x).to_le_bytes()));
                    }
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
