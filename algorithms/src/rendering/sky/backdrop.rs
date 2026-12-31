//! Skies to look at, which need many more pixels than skies that give light.

use super::land::Ground;
use crate::rendering::float3::{F3, f3};
use std::sync::Arc;

/// The upper rows of a sky with four bytes per pixel, and the land in front of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Backdrop {
    /// Pixels around the horizon.
    pub width: usize,
    /// Rows from straight up. A quarter of the width reaches the horizon, a half all the way down.
    pub height: usize,
    /// Red, green and blue with 9 bits each from the lowest bit on, and a common exponent in the last
    /// 5 bits. Graphics cards call it RGB9E5.
    pub texels: Arc<Vec<u32>>,
    /// The plain and the hills. Rooms have none.
    pub ground: Option<Ground>,
}

/// Four bytes for a color. No part is off by more than 1/512 of the largest one.
pub(super) fn pack(color: F3) -> u32 {
    const MOST: f32 = 65408.0;
    let part = |v: f32| v.clamp(0.0, MOST);
    let largest = part(color.largest()).max(f32::MIN_POSITIVE);
    let mut exponent = ((largest.to_bits() >> 23) as i32 - 127).max(-16) + 16;
    if (largest / step(exponent)).round() >= 512.0 {
        exponent += 1;
    }
    let bits = |v: f32| (part(v) / step(exponent)).round() as u32;
    bits(color.x) | bits(color.y) << 9 | bits(color.z) << 18 | (exponent as u32) << 27
}

/// Two to the power of `exponent - 24`.
fn step(exponent: i32) -> f32 {
    f32::from_bits(((exponent + 127 - 24) as u32) << 23)
}

pub(super) fn unpack(texel: u32) -> F3 {
    let step = step((texel >> 27) as i32);
    let part = |shift: u32| (texel >> shift & 511) as f32 * step;
    f3(part(0), part(9), part(18))
}

impl Backdrop {
    fn texel(&self, x: usize, y: usize) -> F3 {
        unpack(self.texels[y * self.width + x])
    }

    /// Light at a place of the whole picture, mixed from four pixels.
    pub(super) fn at(&self, [u, v]: [f32; 2]) -> F3 {
        let last = self.height - 1;
        let x = u * self.width as f32 + self.width as f32 - 0.5;
        let y = (v * (self.width / 2) as f32 - 0.5).clamp(0.0, last as f32);
        let (left, top) = (x as usize, y as usize);
        let (a, b) = (x - left as f32, y - top as f32);
        let (left, right) = (left % self.width, (left + 1) % self.width);
        let row = |y: usize| self.texel(left, y).mix(self.texel(right, y), a);
        row(top).mix(row((top + 1).min(last)), b)
    }

    /// For each pixel of a row, whether it and its neighbors differ so much that a larger picture
    /// shows more.
    pub(super) fn borders(&self, y: usize) -> Vec<bool> {
        let rows = [y.saturating_sub(1), y, (y + 1).min(self.height - 1)];
        let columns: Vec<[f32; 2]> = (0..self.width)
            .map(|x| {
                let light = rows.map(|y| self.texel(x, y).brightness());
                let low = light.into_iter().fold(f32::MAX, f32::min);
                [low, light.into_iter().fold(0.0, f32::max)]
            })
            .collect();
        (0..self.width)
            .map(|x| {
                let near = [x + self.width - 1, x, x + 1].map(|x| columns[x % self.width]);
                let low = near.iter().fold(f32::MAX, |low, c| low.min(c[0]));
                let high = near.iter().fold(0.0_f32, |high, c| high.max(c[1]));
                high - low > 0.02 * (high + low)
            })
            .collect()
    }
}
