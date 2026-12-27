//! Image filters: each new pixel depends on the old pixels around it.
//!
//! Images are slices of brightness, row by row, with the number of pixels per row as `width`. At
//! the borders, the outermost pixels repeat. A filter with a kernel of k × k weights costs k²
//! multiplications per pixel. Many kernels are a column times a row, and then two passes with 2k
//! multiplications give the same result.

use crate::more_statistic::Pcg32;

/// The number of rows, after a check that all rows are complete.
///
/// # Panics
///
/// If the length of the image is not a multiple of `width`.
pub(super) fn rows(image: &[f32], width: usize) -> usize {
    assert!(
        width > 0 && image.len().is_multiple_of(width),
        "{} pixels are not complete rows of {width}",
        image.len()
    );
    image.len() / width
}

/// `i + shift`, but not beyond the first or the last index.
#[inline]
fn near(i: usize, shift: isize, count: usize) -> usize {
    i.saturating_add_signed(shift).min(count - 1)
}

/// Lays a square kernel over each pixel, multiplies, and adds up.
///
/// `kernel` has an odd number of rows and columns, and its middle belongs to the new pixel. Image
/// libraries call this convolution. Strictly, a convolution turns the kernel upside down first,
/// which makes no difference for symmetric kernels.
///
/// # Panics
///
/// If the kernel is not a square with an odd side, or if the image has an incomplete row.
///
/// # Examples
///
/// ```
/// use algorithms::images::filters::filter;
///
/// // The average of 3 × 3 pixels spreads a single bright pixel.
/// let mut image = [0.0; 25];
/// image[12] = 9.0;
/// let smooth = filter(&image, 5, &[1.0 / 9.0; 9]);
/// assert!((smooth[6] - 1.0).abs() < 1e-6 && smooth[0] == 0.0);
/// ```
#[must_use]
pub fn filter(image: &[f32], width: usize, kernel: &[f32]) -> Vec<f32> {
    let height = rows(image, width);
    let side = kernel.len().isqrt();
    assert!(
        side * side == kernel.len() && side % 2 == 1,
        "a kernel needs an odd square of weights, not {}",
        kernel.len()
    );
    let radius = (side / 2) as isize;
    let mut out = Vec::with_capacity(image.len());
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0.0;
            for (weights, dy) in kernel.chunks_exact(side).zip(-radius..) {
                let row = &image[near(y, dy, height) * width..][..width];
                for (weight, dx) in weights.iter().zip(-radius..) {
                    sum += weight * row[near(x, dx, width)];
                }
            }
            out.push(sum);
        }
    }
    out
}

/// Filters with a kernel that is a column times a row, in two passes.
///
/// `line` is that column and that row. The result is the same as from [`filter`] with all products
/// of two of its weights.
///
/// # Panics
///
/// If `line` has an even length, or if the image has an incomplete row.
#[must_use]
pub fn filter_twice(image: &[f32], width: usize, line: &[f32]) -> Vec<f32> {
    let height = rows(image, width);
    assert!(
        line.len() % 2 == 1,
        "a kernel needs an odd number of weights"
    );
    let radius = (line.len() / 2) as isize;
    let mut across = Vec::with_capacity(image.len());
    for row in image.chunks_exact(width) {
        for x in 0..width {
            let parts = line.iter().zip(-radius..);
            across.push(
                parts
                    .map(|(w, dx)| w * row[near(x, dx, width)])
                    .sum::<f32>(),
            );
        }
    }
    // The second pass adds whole rows, because neighbors in a column are far apart in memory.
    let mut out = vec![0.0; image.len()];
    for (y, sums) in out.chunks_exact_mut(width).enumerate() {
        for (weight, dy) in line.iter().zip(-radius..) {
            let row = &across[near(y, dy, height) * width..][..width];
            for (sum, value) in sums.iter_mut().zip(row) {
                *sum += weight * value;
            }
        }
    }
    out
}

/// All products of two weights: the square kernel that belongs to [`filter_twice`].
#[must_use]
pub fn square_kernel(line: &[f32]) -> Vec<f32> {
    line.iter()
        .flat_map(|a| line.iter().map(move |b| a * b))
        .collect()
}

/// Equal weights for `2 radius + 1` pixels, with the sum 1.
#[must_use]
pub fn box_line(radius: usize) -> Vec<f32> {
    let count = 2 * radius + 1;
    vec![1.0 / count as f32; count]
}

/// Weights from the bell curve, with the sum 1. `sigma` is its width in pixels.
///
/// It ends after three times `sigma`, where only 0.3% of the curve is left. With 0, the image stays
/// as it is.
#[must_use]
pub fn gaussian_line(sigma: f32) -> Vec<f32> {
    let radius = (3.0 * sigma).ceil().max(0.0) as i32;
    let bell = |i: i32| (-0.5 * (i as f32 / sigma.max(1e-6)).powi(2)).exp();
    let line: Vec<_> = (-radius..=radius).map(bell).collect();
    let sum: f32 = line.iter().sum();
    line.iter().map(|w| w / sum).collect()
}

/// The middle one of the pixels in a square, after sorting them by brightness.
///
/// A few wrong pixels are at the ends of the sorted list, so they have no influence at all. And
/// unlike an average, the middle one keeps edges sharp.
///
/// # Panics
///
/// If the image has an incomplete row.
#[must_use]
pub fn median(image: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let height = rows(image, width);
    let reach = radius as isize;
    let mut window = Vec::with_capacity((2 * radius + 1).pow(2));
    let mut out = Vec::with_capacity(image.len());
    for y in 0..height {
        for x in 0..width {
            window.clear();
            for dy in -reach..=reach {
                let row = &image[near(y, dy, height) * width..][..width];
                window.extend((-reach..=reach).map(|dx| row[near(x, dx, width)]));
            }
            // This finds the middle without sorting the rest.
            let middle = window.len() / 2;
            out.push(*window.select_nth_unstable_by(middle, f32::total_cmp).1);
        }
    }
    out
}

/// How fast the brightness changes to the right and down, by the kernels of Sobel.
///
/// Each kernel takes the difference of two neighbors and an average across, so that noise counts
/// less. A step from black to white gives 4 times the height of the step.
#[rustfmt::skip]
pub const SOBEL: [[f32; 9]; 2] = [
    [-1.0, 0.0, 1.0,
     -2.0, 0.0, 2.0,
     -1.0, 0.0, 1.0],
    [-1.0, -2.0, -1.0,
      0.0,  0.0,  0.0,
      1.0,  2.0,  1.0],
];

/// Replaces some pixels by black or white ones, like a broken camera. `share` is from 0 to 1.
pub fn add_salt_and_pepper(image: &mut [f32], share: f64, random: &mut Pcg32) {
    for pixel in image {
        if random.unit() < share {
            *pixel = if random.below(2) == 0 { 0.0 } else { 255.0 };
        }
    }
}
