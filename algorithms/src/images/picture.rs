//! A picture made by code, to try filters and compression on.
//!
//! It has what makes images hard: a soft sky, sharp edges in strong colors, thin lines, and the
//! fine texture of grass and water. There is no file to load, and every size works.

use super::jpeg::to_ycbcr;

/// A lighthouse at sunset, as red, green and blue from 0 to 255, row by row from the top.
///
/// Each pixel is the average of 3 × 3 points, so edges are smooth.
///
/// # Examples
///
/// ```
/// let pixels = algorithms::images::picture::lighthouse(64, 48);
/// assert_eq!(pixels.len(), 64 * 48 * 3);
/// ```
#[must_use]
pub fn lighthouse(width: usize, height: usize) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(3 * width * height);
    let scale = 1.0 / height as f32;
    for row in 0..height {
        for column in 0..width {
            let mut sum = [0.0_f32; 3];
            for k in 0..9 {
                let (a, b) = ((k % 3) as f32, (k / 3) as f32);
                let x = (column as f32 + (a + 0.5) / 3.0 - 0.5 * width as f32) * scale;
                let y = (row as f32 + (b + 0.5) / 3.0) * scale;
                let color = color_at(x, y);
                sum = [0, 1, 2].map(|i| sum[i] + color[i]);
            }
            pixels.extend(sum.map(|c| (c / 9.0 * 255.0 + 0.5) as u8));
        }
    }
    pixels
}

/// The brightness of each pixel of a color image, from 0 to 255.
#[must_use]
pub fn brightness(rgb: &[u8]) -> Vec<f32> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .map(|&rgb| to_ycbcr(rgb)[0])
        .collect()
}

type Color = [f32; 3];

const HORIZON: f32 = 0.6;
const SUN: [f32; 2] = [0.33, 0.47];

fn blend(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// 0 below `from`, 1 above `to`, and a soft step in between.
fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Random numbers from 0 to 1 on a grid, with soft steps between them.
fn noise(x: f32, y: f32) -> f32 {
    let corner = |dx: f32, dy: f32| {
        let (i, k) = ((x.floor() + dx) as i32, (y.floor() + dy) as i32);
        let mut h = (i as u32).wrapping_mul(0x9e37_79b1) ^ (k as u32).wrapping_mul(0x85eb_ca77);
        h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
        ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
    };
    let (u, v) = (step(0.0, 1.0, x - x.floor()), step(0.0, 1.0, y - y.floor()));
    let top = corner(0.0, 0.0) * (1.0 - u) + corner(1.0, 0.0) * u;
    let bottom = corner(0.0, 1.0) * (1.0 - u) + corner(1.0, 1.0) * u;
    top * (1.0 - v) + bottom * v
}

/// The picture at a place. y goes down from 0 to 1, and x is 0 in the middle.
fn color_at(x: f32, y: f32) -> Color {
    let hill = 0.70 + 0.55 * (x + 0.42).powi(2) + 0.012 * noise(30.0 * x, 3.0);
    if let Some(color) = tower(x + 0.4, y) {
        return color;
    }
    if let Some(color) = house(x + 0.08, y) {
        return color;
    }
    if y > hill {
        let blade = noise(130.0 * x + 14.0 * y, 38.0 * y);
        let patch = noise(9.0 * x, 14.0 * y);
        let grass = blend(
            [0.10, 0.23, 0.12],
            [0.42, 0.52, 0.20],
            0.65 * blade + 0.35 * patch,
        );
        return blend(grass, [0.07, 0.12, 0.10], 1.6 * (y - hill));
    }
    if y > HORIZON { sea(x, y) } else { sky(x, y) }
}

fn sky(x: f32, y: f32) -> Color {
    let up = y / HORIZON;
    let mut color = blend([0.16, 0.24, 0.47], [0.86, 0.50, 0.46], step(0.05, 0.8, up));
    color = blend(color, [0.99, 0.76, 0.45], step(0.6, 1.05, up));
    let from_sun = (x - SUN[0]).hypot(y - SUN[1]);
    color = blend(color, [1.0, 0.9, 0.62], 0.75 * (-from_sun * 7.0).exp());
    // Two flat clouds.
    for (cx, cy, size) in [(-0.02, 0.2, 0.3), (0.5, 0.3, 0.24)] {
        let wave = 0.02 * noise(14.0 * x, 5.0) + 0.012 * noise(40.0 * x, 9.0);
        let inside = 1.0 - ((x - cx) / size).powi(2) - ((y - cy + wave) / 0.028).powi(2);
        color = blend(color, [0.98, 0.74, 0.66], 0.8 * step(0.0, 0.5, inside));
    }
    if from_sun < 0.062 {
        return [1.0, 0.95, 0.76];
    }
    // Two birds, as thin lines.
    for (bx, by) in [(0.12, 0.33), (0.2, 0.29)] {
        let side = (x - bx).abs();
        let wing = by - 0.45 * side + 11.0 * side * side;
        if side < 0.032 && (y - wing).abs() < 0.0028 {
            return [0.14, 0.13, 0.2];
        }
    }
    color
}

fn sea(x: f32, y: f32) -> Color {
    // Waves look smaller when they are far away.
    let near = y - HORIZON + 0.02;
    let wave = noise(5.0 * x / near.sqrt(), 3.2 / near);
    let water = blend([0.10, 0.28, 0.40], [0.50, 0.44, 0.52], wave);
    let path = (-((x - SUN[0]) / (0.05 + 0.35 * near)).powi(2)).exp();
    blend(water, [1.0, 0.84, 0.58], path * step(0.35, 0.65, wave))
}

/// The lighthouse around x = 0, or nothing if this place is next to it.
fn tower(x: f32, y: f32) -> Option<Color> {
    let side = x.abs();
    // The sun is on the right, so the left side of the round tower is dark.
    let round = |half: f32| 0.55 + 0.45 * step(-1.0, 0.9, x / half);
    let shaded = |c: Color, half: f32| Some(c.map(|v| v * round(half)));
    if y > 0.105 && y < 0.17 && side < 0.045 * ((y - 0.105) / 0.065) {
        return shaded([0.80, 0.16, 0.12], 0.045);
    }
    if (0.17..0.235).contains(&y) && side < 0.034 {
        let bar = (side % 0.0227 - 0.011).abs() < 0.0022;
        return Some(if bar {
            [0.2, 0.2, 0.24]
        } else {
            [1.0, 0.94, 0.6]
        });
    }
    if (0.235..0.25).contains(&y) && side < 0.066 {
        return Some([0.2, 0.2, 0.24]);
    }
    if (0.25..0.74).contains(&y) {
        let half = 0.044 + 0.052 * (y - 0.25) / 0.49;
        if side < half {
            if side < 0.011 && ((0.38..0.415).contains(&y) || (0.54..0.575).contains(&y)) {
                return Some([0.16, 0.17, 0.24]);
            }
            let red = ((y - 0.25) / 0.098) as i32 % 2 == 0;
            let paint = if red {
                [0.80, 0.16, 0.12]
            } else {
                [0.97, 0.95, 0.91]
            };
            return shaded(paint, half);
        }
    }
    None
}

/// A small house around x = 0.
fn house(x: f32, y: f32) -> Option<Color> {
    let side = x.abs();
    if (0.615..0.69).contains(&y) && side < 0.135 - 0.9 * (0.69 - y) {
        // Rows of tiles.
        let row = ((y - 0.615) / 0.0125) as i32;
        let shift = 0.5 * (row % 2) as f32;
        let line = (y - 0.615) % 0.0125 < 0.0028 || (x / 0.022 + shift + 20.0).fract() < 0.12;
        return Some(if line {
            [0.27, 0.16, 0.17]
        } else {
            [0.50, 0.29, 0.26]
        });
    }
    if (0.69..0.80).contains(&y) && side < 0.115 {
        let window = |cx: f32| (x - cx).abs() < 0.021 && (0.71..0.752).contains(&y);
        if window(-0.066) || window(0.066) {
            let frame = (side - 0.066).abs() < 0.0022 || (y - 0.731).abs() < 0.0022;
            return Some(if frame {
                [0.35, 0.25, 0.22]
            } else {
                [1.0, 0.83, 0.42]
            });
        }
        if side < 0.02 && y > 0.722 {
            return Some([0.16, 0.33, 0.45]);
        }
        return Some([0.93, 0.89, 0.82].map(|v| v * (0.82 + 0.18 * step(-0.115, 0.115, x))));
    }
    None
}
