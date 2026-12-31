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
    /// The clouds. Rooms and closed skies have none.
    pub cover: Option<Cover>,
}

/// The clouds in a sky, for renderers that draw their borders and lumps for each pixel of the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    /// Share of the light behind them that is left, from 0 to 255 for each texel of the sky.
    pub left: Arc<Vec<u8>>,
    /// The light without clouds, in rows as long as those of [`Ground::ridges`]. The first row is the
    /// horizon and the last one is straight up. Between them, the root of the height of a unit
    /// direction grows evenly.
    pub clear: Arc<Vec<[f32; 4]>>,
    /// Height of the middle of the clouds in kilometers.
    pub height: f32,
    /// Kilometers after which their small lumps repeat, and how much light and shadow is on these.
    pub lumps: [f32; 2],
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

/// Whether two colors differ in one of their parts, also if they are equally bright.
pub(super) fn differ(a: F3, b: F3, part: f32) -> bool {
    (a.max(b) - a.min(b)).largest() > part * (a + b).largest()
}

impl Backdrop {
    fn texel(&self, x: usize, y: usize) -> F3 {
        unpack(self.texels[y * self.width + x])
    }

    /// Red, green and blue of each texel.
    pub fn colors(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.texels.iter().map(|texel| unpack(*texel).into())
    }

    /// The four texels around a place of the whole picture, and the shares of the right and the lower
    /// ones.
    fn around(&self, [u, v]: [f32; 2]) -> ([usize; 4], [f32; 2]) {
        let last = self.height - 1;
        let x = u * self.width as f32 + self.width as f32 - 0.5;
        let y = (v * (self.width / 2) as f32 - 0.5).clamp(0.0, last as f32);
        let (left, top) = (x as usize, y as usize);
        let (a, b) = (x - left as f32, y - top as f32);
        let (left, right) = (left % self.width, (left + 1) % self.width);
        let (top, low) = (top * self.width, (top + 1).min(last) * self.width);
        ([top + left, top + right, low + left, low + right], [a, b])
    }

    /// Light at a place of the whole picture, mixed from four pixels.
    pub(super) fn at(&self, place: [f32; 2]) -> F3 {
        let (texels, [a, b]) = self.around(place);
        let [p, q, r, s] = texels.map(|index| unpack(self.texels[index]));
        p.mix(q, a).mix(r.mix(s, a), b)
    }

    /// Share of the light behind the clouds that is left at a place.
    pub(super) fn left_at(&self, place: [f32; 2]) -> f32 {
        let Some(cover) = &self.cover else { return 1.0 };
        let (texels, [a, b]) = self.around(place);
        let [p, q, r, s] = texels.map(|index| f32::from(cover.left[index]) / 255.0);
        let (top, low) = (p + (q - p) * a, r + (s - r) * a);
        top + (low - top) * b
    }

    /// For each pixel of a row, whether it and its neighbors differ so much that a larger picture
    /// shows more.
    pub(super) fn borders(&self, y: usize) -> Vec<bool> {
        let rows = [y.saturating_sub(1), y, (y + 1).min(self.height - 1)];
        let columns: Vec<[F3; 2]> = (0..self.width)
            .map(|x| {
                let [a, b, c] = rows.map(|y| self.texel(x, y));
                [a.min(b).min(c), a.max(b).max(c)]
            })
            .collect();
        (0..self.width)
            .map(|x| {
                let [a, b, c] = [x + self.width - 1, x, x + 1].map(|x| columns[x % self.width]);
                differ(a[0].min(b[0]).min(c[0]), a[1].max(b[1]).max(c[1]), 0.02)
            })
            .collect()
    }
}
