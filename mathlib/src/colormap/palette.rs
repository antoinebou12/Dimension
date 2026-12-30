//! Height-to-color palettes for heightmaps (e.g. elevation: blue → cyan → yellow).

use super::types::{Rgb, Rgba};

/// Elevation-like palette: blue (low) → cyan (mid) → yellow (high).
/// `h` must be in [0, 1]; result is clamped.
#[inline]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn height_to_rgb(h: f64) -> Rgb {
    let h = h.clamp(0.0, 1.0);
    let r = if h < 0.5 {
        0
    } else {
        (255.0 * 2.0 * (h - 0.5)).round() as u8
    };
    let g = if h < 0.5 {
        (255.0 * 2.0 * h).round() as u8
    } else {
        255
    };
    let b = if h < 0.5 {
        255
    } else {
        (255.0 * 2.0 * (1.0 - h)).round() as u8
    };
    [r, g, b]
}

/// Same as [`height_to_rgb`] with alpha = 255.
#[inline]
pub fn height_to_rgba(h: f64) -> Rgba {
    let [r, g, b] = height_to_rgb(h);
    [r, g, b, 255]
}

/// Heights and colors of [`height_to_land`].
const LAND: [(f64, Rgb); 8] = [
    (0.0, [29, 77, 124]),
    (0.36, [74, 144, 191]),
    (0.41, [220, 201, 143]),
    (0.47, [127, 168, 87]),
    (0.6, [74, 122, 69]),
    (0.72, [140, 130, 121]),
    (0.84, [185, 180, 174]),
    (0.92, [255, 255, 255]),
];

/// The colors of a map: water, sand from 0.41, grass, forest, rock from 0.72, and snow from 0.92 on.
/// Heights outside of [0, 1] count as 0 or 1.
///
/// # Examples
///
/// ```
/// use mathlib::colormap::height_to_land;
///
/// let [red, _, blue] = height_to_land(0.2);
/// assert!(blue > red);
/// assert_eq!(height_to_land(1.0), [255, 255, 255]);
/// ```
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn height_to_land(h: f64) -> Rgb {
    let h = h.clamp(0.0, 1.0);
    let Some(next) = LAND.iter().position(|&(end, _)| h < end) else {
        return LAND[LAND.len() - 1].1;
    };
    let ((low, from), (high, to)) = (LAND[next - 1], LAND[next]);
    let t = (h - low) / (high - low);
    std::array::from_fn(|c| (f64::from(from[c]) * (1.0 - t) + f64::from(to[c]) * t).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_to_rgb_zero() {
        let rgb = height_to_rgb(0.0);
        assert_eq!(rgb, [0, 0, 255]);
    }

    #[test]
    fn height_to_rgb_one() {
        let rgb = height_to_rgb(1.0);
        assert_eq!(rgb, [255, 255, 0]);
    }

    #[test]
    fn height_to_rgb_mid() {
        let rgb = height_to_rgb(0.5);
        assert_eq!(rgb[1], 255);
    }

    #[test]
    fn height_to_rgba_has_alpha_255() {
        assert_eq!(height_to_rgba(0.5)[3], 255);
    }
}
