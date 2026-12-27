//! The shape of a surface from photos under different lights, without any guess.
//!
//! The camera stays where it is, and only the light moves. A matte surface looks as bright as the
//! cosine between its normal and the light, times its own brightness. So each photo gives one
//! linear equation for three unknown numbers in each pixel, and three photos are enough. With more
//! photos, the numbers that fit best come from least squares. This needs no descent and no start:
//! the answer has a formula.
//!
//! Sources:
//! - R. Woodham, "Photometric Method for Determining Surface Orientation from Multiple Images",
//!   1980, for the equations.
//! - B. Horn and M. Brooks, "The Variational Approach to Shape from Shading", 1986, for the
//!   heights that fit best to given slopes.

use crate::fields::diffusion::{ConjugateGradient, POISSON, Plate};
use crate::linear::solve_in_place;

/// A photo of the surface under one distant light.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// The direction to the light, times its strength. `z` points to the camera, `x` to the right
    /// and `y` up.
    pub light: [f64; 3],
    /// Brightness of each pixel, row by row from the top.
    pub pixels: Vec<f64>,
}

/// What the photos tell about one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The direction in which the surface looks, with length 1.
    pub normal: [f64; 3],
    /// How much of the light the surface sends back.
    pub brightness: f64,
}

/// Takes a photo of patches: brightness times light times cosine. Shadows are 0.
#[must_use]
pub fn photograph(patches: &[Patch], light: [f64; 3]) -> Photo {
    let shine = |patch: &Patch| {
        let lit: f64 = patch.normal.iter().zip(light).map(|(n, l)| n * l).sum();
        patch.brightness * lit.max(0.0)
    };
    Photo {
        light,
        pixels: patches.iter().map(shine).collect(),
    }
}

/// Finds normal and brightness of each pixel from three or more photos.
///
/// A pixel that is not brighter than `dark` lies in a shadow, and there the equation is wrong. So
/// this photo does not count for this pixel. If fewer than three photos are left, or if their
/// lights lie in one plane, the result is `None`.
///
/// # Panics
///
/// If the photos do not all have the same size.
///
/// # Examples
/// ```
/// use algorithms::gradients::photometric::{Patch, find_patches, photograph};
///
/// let truth = [Patch { normal: [0.6, 0.0, 0.8], brightness: 0.5 }];
/// let lights = [[0.0, 0.0, 1.0], [0.8, 0.0, 0.6], [0.0, 0.6, 0.8]];
/// let photos = lights.map(|light| photograph(&truth, light));
/// let found = find_patches(&photos, 0.01)[0].unwrap();
/// assert!((found.normal[0] - 0.6).abs() < 1e-12 && (found.brightness - 0.5).abs() < 1e-12);
/// ```
#[must_use]
pub fn find_patches(photos: &[Photo], dark: f64) -> Vec<Option<Patch>> {
    let size = photos.first().map_or(0, |photo| photo.pixels.len());
    assert!(
        photos.iter().all(|photo| photo.pixels.len() == size),
        "all photos need the same size"
    );
    (0..size)
        .map(|pixel| {
            // Each photo says: light · g = pixel, where g is the normal times the brightness.
            // Least squares turns all of them into three equations.
            let (mut matrix, mut g) = ([0.0; 9], [0.0; 3]);
            let lit = photos.iter().filter(|photo| photo.pixels[pixel] > dark);
            let mut count = 0;
            for Photo { light, pixels } in lit {
                for i in 0..3 {
                    g[i] += light[i] * pixels[pixel];
                    for j in 0..3 {
                        matrix[3 * i + j] += light[i] * light[j];
                    }
                }
                count += 1;
            }
            if count < 3 || solve_in_place(&mut matrix, &mut g).is_err() {
                return None;
            }
            let brightness = g.iter().map(|v| v * v).sum::<f64>().sqrt();
            (brightness > 1e-9).then(|| Patch {
                normal: g.map(|v| v / brightness),
                brightness,
            })
        })
        .collect()
}

/// Heights whose slopes fit best to the normals, with a mean of 0.
///
/// Each pair of neighbors asks for a difference in height. They cannot all get what they want if
/// there is noise, so the sum of the squares of what is left becomes as small as possible. This
/// leads to a Poisson equation. A pixel without a normal counts as flat.
#[must_use]
pub fn heights(patches: &[Option<Patch>], width: usize) -> Vec<f64> {
    // How much the surface rises from one pixel to the next, to the right and up.
    let slope = |i: usize| match patches[i] {
        Some(Patch { normal: n, .. }) => {
            let front = n[2].max(0.05); // A wall seen from the side would be infinitely high.
            [-n[0] / front, -n[1] / front]
        }
        None => [0.0; 2],
    };
    let mut source = vec![0.0; patches.len()];
    let mut want = |low: usize, high: usize, rise: f64| {
        source[low] -= rise;
        source[high] += rise;
    };
    for i in 0..patches.len() {
        if i % width + 1 < width {
            want(i, i + 1, 0.5 * (slope(i)[0] + slope(i + 1)[0]));
        }
        if i + width < patches.len() {
            want(i + width, i, 0.5 * (slope(i)[1] + slope(i + width)[1]));
        }
    }
    let mut heights = vec![0.0; patches.len()];
    let plate = Plate::new(width, patches.len() / width.max(1));
    ConjugateGradient::default().solve(&plate, POISSON, &mut heights, &source, 1e-6, 2000);
    let mean = heights.iter().sum::<f64>() / heights.len().max(1) as f64;
    heights.iter_mut().for_each(|h| *h -= mean);
    heights
}

/// The normal of each pixel of a height field, and one brightness for each.
///
/// # Panics
///
/// If there is not one brightness for each height.
#[must_use]
pub fn patches_of(heights: &[f64], brightness: &[f64], width: usize) -> Vec<Patch> {
    assert_eq!(heights.len(), brightness.len(), "one brightness per pixel");
    let at = |x: usize, y: usize| heights[y * width + x];
    let rows = heights.len() / width.max(1);
    (0..heights.len())
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let (left, right) = (x.saturating_sub(1), (x + 1).min(width - 1));
            let (above, below) = (y.saturating_sub(1), (y + 1).min(rows - 1));
            let along = (at(right, y) - at(left, y)) / (right - left).max(1) as f64;
            let up = (at(x, above) - at(x, below)) / (below - above).max(1) as f64;
            let length = (along * along + up * up + 1.0).sqrt();
            Patch {
                normal: [-along / length, -up / length, 1.0 / length],
                brightness: brightness[i],
            }
        })
        .collect()
}
