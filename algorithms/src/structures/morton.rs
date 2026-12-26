//! Space-filling curves: one number for a place in 2D or 3D.
//!
//! A Morton code zips the bits of the coordinates together. Sorting by it keeps neighbors in space
//! close in memory, which makes grids, trees and textures faster. The Hilbert curve never jumps,
//! but it needs a loop over the bits.

use std::ops::RangeInclusive;

/// Moves the bits of `x` apart, with one empty bit after each.
#[inline]
const fn spread_2(x: u32) -> u64 {
    let mut v = x as u64;
    v = (v | (v << 16)) & 0x0000_ffff_0000_ffff;
    v = (v | (v << 8)) & 0x00ff_00ff_00ff_00ff;
    v = (v | (v << 4)) & 0x0f0f_0f0f_0f0f_0f0f;
    v = (v | (v << 2)) & 0x3333_3333_3333_3333;
    (v | (v << 1)) & 0x5555_5555_5555_5555
}

/// Takes every second bit and moves them together again.
#[inline]
const fn gather_2(code: u64) -> u32 {
    let mut v = code & 0x5555_5555_5555_5555;
    v = (v | (v >> 1)) & 0x3333_3333_3333_3333;
    v = (v | (v >> 2)) & 0x0f0f_0f0f_0f0f_0f0f;
    v = (v | (v >> 4)) & 0x00ff_00ff_00ff_00ff;
    v = (v | (v >> 8)) & 0x0000_ffff_0000_ffff;
    (v | (v >> 16)) as u32
}

/// Moves the lowest 21 bits of `x` apart, with two empty bits after each.
#[inline]
const fn spread_3(x: u32) -> u64 {
    let mut v = x as u64 & 0x1f_ffff;
    v = (v | (v << 32)) & 0x001f_0000_0000_ffff;
    v = (v | (v << 16)) & 0x001f_0000_ff00_00ff;
    v = (v | (v << 8)) & 0x100f_00f0_0f00_f00f;
    v = (v | (v << 4)) & 0x10c3_0c30_c30c_30c3;
    (v | (v << 2)) & 0x1249_2492_4924_9249
}

/// Takes every third bit and moves them together again.
#[inline]
const fn gather_3(code: u64) -> u32 {
    let mut v = code & 0x1249_2492_4924_9249;
    v = (v | (v >> 2)) & 0x10c3_0c30_c30c_30c3;
    v = (v | (v >> 4)) & 0x100f_00f0_0f00_f00f;
    v = (v | (v >> 8)) & 0x001f_0000_ff00_00ff;
    v = (v | (v >> 16)) & 0x001f_0000_0000_ffff;
    ((v | (v >> 32)) & 0x1f_ffff) as u32
}

/// Morton code of a place in 2D: bit 0 of `x`, bit 0 of `y`, bit 1 of `x`, and so on.
///
/// # Examples
///
/// ```
/// use algorithms::structures::morton::{decode_2d, encode_2d};
///
/// // From the high bits to the low ones, take one bit of y = 101 and then one of x = 011.
/// assert_eq!(encode_2d(0b011, 0b101), 0b10_01_11);
/// assert_eq!(decode_2d(0b10_01_11), (0b011, 0b101));
/// ```
#[inline]
#[must_use]
pub const fn encode_2d(x: u32, y: u32) -> u64 {
    spread_2(x) | (spread_2(y) << 1)
}

/// The place in 2D that has this Morton code.
#[inline]
#[must_use]
pub const fn decode_2d(code: u64) -> (u32, u32) {
    (gather_2(code), gather_2(code >> 1))
}

/// Morton code of a place in 3D. Only the lowest 21 bits of each coordinate fit.
#[inline]
#[must_use]
pub const fn encode_3d(x: u32, y: u32, z: u32) -> u64 {
    spread_3(x) | (spread_3(y) << 1) | (spread_3(z) << 2)
}

/// The place in 3D that has this Morton code.
#[inline]
#[must_use]
pub const fn decode_3d(code: u64) -> (u32, u32, u32) {
    (gather_3(code), gather_3(code >> 1), gather_3(code >> 2))
}

/// Stretches of Morton codes that cover the rectangle from `min` to `max` and nothing else.
///
/// Both corners belong to the rectangle. A search sorts its points by code once, and then looks at
/// these stretches only. The function goes down the quadtree, and a square that is completely
/// inside becomes one stretch. So the work grows with the edge of the rectangle, not with its area.
///
/// # Examples
///
/// ```
/// use algorithms::structures::morton::covering_ranges;
///
/// // A square of the quadtree is one stretch, and moving it by one cell splits it up.
/// assert_eq!(covering_ranges((2, 2), (3, 3)), [12..=15]);
/// assert_eq!(covering_ranges((1, 1), (2, 2)), [3..=3, 6..=6, 9..=9, 12..=12]);
/// ```
#[must_use]
pub fn covering_ranges(min: (u32, u32), max: (u32, u32)) -> Vec<RangeInclusive<u64>> {
    let mut out = Vec::new();
    if min.0 <= max.0 && min.1 <= max.1 {
        let level = u32::BITS - (max.0 | max.1).leading_zeros();
        cover(0, level, min, max, &mut out);
    }
    out
}

/// Handles the square of 2ˡᵉᵛᵉˡ × 2ˡᵉᵛᵉˡ cells that starts at `code`.
fn cover(
    code: u64,
    level: u32,
    min: (u32, u32),
    max: (u32, u32),
    out: &mut Vec<RangeInclusive<u64>>,
) {
    let (x0, y0) = decode_2d(code);
    let last = ((1_u64 << level) - 1) as u32;
    let (x1, y1) = (x0 + last, y0 + last);
    if x1 < min.0 || x0 > max.0 || y1 < min.1 || y0 > max.1 {
        return;
    }
    if x0 >= min.0 && x1 <= max.0 && y0 >= min.1 && y1 <= max.1 {
        let end = encode_2d(x1, y1);
        match out.last_mut() {
            Some(before) if *before.end() + 1 == code => *before = *before.start()..=end,
            _ => out.push(code..=end),
        }
        return;
    }
    for quarter in 0..4 {
        let start = code | (quarter << (2 * (level - 1)));
        cover(start, level - 1, min, max, out);
    }
}

/// Position of a cell along the Hilbert curve through a square of 2ᵇⁱᵗˢ × 2ᵇⁱᵗˢ cells.
///
/// # Panics
///
/// If `bits` is more than 32, or in debug builds if the cell is outside of the square.
#[must_use]
pub fn hilbert_encode(mut x: u32, mut y: u32, bits: u32) -> u64 {
    assert!(bits <= 32, "a coordinate has 32 bits");
    debug_assert!(u64::from(x | y) >> bits == 0, "outside of the square");
    let mut position = 0;
    for bit in (0..bits).rev() {
        let (right, up) = ((x >> bit) & 1, (y >> bit) & 1);
        position = (position << 2) | u64::from((3 * right) ^ up);
        turn(&mut x, &mut y, right, up, bit);
    }
    position
}

/// The cell at a position of the Hilbert curve through a square of 2ᵇⁱᵗˢ × 2ᵇⁱᵗˢ cells.
///
/// # Panics
///
/// If `bits` is more than 32.
#[must_use]
pub fn hilbert_decode(position: u64, bits: u32) -> (u32, u32) {
    assert!(bits <= 32, "a coordinate has 32 bits");
    let (mut x, mut y) = (0, 0);
    for bit in 0..bits {
        let quarter = (position >> (2 * bit)) as u32;
        let right = (quarter >> 1) & 1;
        let up = (quarter ^ right) & 1;
        turn(&mut x, &mut y, right, up, bit);
        x |= right << bit;
        y |= up << bit;
    }
    (x, y)
}

/// Turns the lowest `bits` bits, so that the end of a quarter touches the start of the next one.
#[inline]
fn turn(x: &mut u32, y: &mut u32, right: u32, up: u32, bits: u32) {
    if up == 0 {
        if right == 1 {
            let mask = (1_u32 << bits) - 1;
            *x ^= mask;
            *y ^= mask;
        }
        std::mem::swap(x, y);
    }
}
