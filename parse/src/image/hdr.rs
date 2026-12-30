//! A pair of JPEG files that takes the place of a `.hdr` file on web pages.

use super::HdrImage;
use crate::error::ParseError;

/// Doublings of the brightness between black and white in the picture with the range.
const RANGE: f32 = 16.0;

pub(super) fn join(picture: &[u8], range: &[u8]) -> Result<HdrImage, ParseError> {
    let (picture, range) = (super::parse_jpeg(picture)?, super::parse_jpeg(range)?);
    let (width, height) = (picture.width, picture.height);
    let linear: [f32; 256] = std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2));
    let steps: [f32; 256] = std::array::from_fn(|i| i as f32 / 255.0);
    let shade = |x: usize, y: usize| steps[usize::from(range.data[4 * (y * range.width + x)])];

    // Where a pixel of the picture lies between two of the range, and how far it is to the second.
    let between = |i: usize, size: usize, small: usize| {
        let place =
            ((i as f32 + 0.5) * small as f32 / size as f32 - 0.5).clamp(0.0, small as f32 - 1.0);
        let first = place as usize;
        (first, (first + 1).min(small - 1), place - first as f32)
    };
    let columns: Vec<_> = (0..width).map(|x| between(x, width, range.width)).collect();
    let mut rgb = Vec::with_capacity(3 * width * height);
    for (y, row) in picture.data.chunks_exact(4 * width).enumerate() {
        let (top, bottom, down) = between(y, height, range.height);
        for (color, &(left, right, across)) in row.as_chunks::<4>().0.iter().zip(&columns) {
            let mix = |y| shade(left, y) * (1.0 - across) + shade(right, y) * across;
            let scale = (RANGE * (mix(top) * (1.0 - down) + mix(bottom) * down)).exp2();
            rgb.extend([0, 1, 2].map(|c| linear[usize::from(color[c])] * scale));
        }
    }
    Ok(HdrImage { width, height, rgb })
}
