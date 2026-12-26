//! The edge detector of Canny: from a photo to thin lines.
//!
//! An edge is a place where the brightness changes fast. The detector smooths the image, measures
//! the change, keeps only the crest of each slope, and then decides with two thresholds. Strong
//! edges stay, and weak ones stay only if they continue a strong one. Every step costs a constant
//! number of operations per pixel.
//!
//! Canny, *A Computational Approach to Edge Detection*, 1986.

use super::filters::{SOBEL, filter, filter_twice, gaussian_line, rows};

/// How fast the brightness changes at each pixel, as amounts to the right and down.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    /// Change to the right.
    pub right: Vec<f32>,
    /// Change down.
    pub down: Vec<f32>,
}

impl Gradient {
    /// Measures the change with the kernels of Sobel, as brightness per pixel.
    ///
    /// # Panics
    ///
    /// If the image has an incomplete row.
    #[must_use]
    pub fn new(image: &[f32], width: usize) -> Self {
        // The kernels add up 8 differences between neighbors.
        let [right, down] = SOBEL.map(|kernel| filter(image, width, &kernel.map(|w| w / 8.0)));
        Self { right, down }
    }

    /// The size of the change, in the direction where it is largest.
    #[must_use]
    pub fn strength(&self) -> Vec<f32> {
        let pairs = self.right.iter().zip(&self.down);
        pairs.map(|(r, d)| r.hypot(*d)).collect()
    }
}

/// Keeps a pixel only if it is stronger than both neighbors across the edge.
///
/// A blurred edge is several pixels wide, and this leaves its middle. The neighbors are the ones in
/// the direction of the change, rounded to one of eight directions.
///
/// # Panics
///
/// If the gradient does not fit to the strength, or if the image has an incomplete row.
#[must_use]
pub fn thin_lines(gradient: &Gradient, strength: &[f32], width: usize) -> Vec<f32> {
    let height = rows(strength, width);
    let at = |x: usize, y: usize, dx: isize, dy: isize| {
        let (x, y) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
        (x < width && y < height).then(|| strength[y * width + x])
    };
    let mut out = vec![0.0; strength.len()];
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            let (right, down) = (gradient.right[i], gradient.down[i]);
            // A direction is diagonal if one part is at least tan 22.5° of the other one.
            let limit = 0.414_213_57 * right.abs().max(down.abs());
            let part = |v: f32| {
                if v.abs() > limit {
                    v.signum() as isize
                } else {
                    0
                }
            };
            let (dx, dy) = (part(right), part(down));
            let ahead = at(x, y, dx, dy).unwrap_or(0.0);
            let behind = at(x, y, -dx, -dy).unwrap_or(0.0);
            // If two neighbors are equally strong, only the one ahead stays.
            if strength[i] > ahead && strength[i] >= behind {
                out[i] = strength[i];
            }
        }
    }
    out
}

/// What the two thresholds say about a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edge {
    /// Weaker than both thresholds.
    #[default]
    None,
    /// Between the thresholds, and far from any strong pixel.
    Weak,
    /// Between the thresholds, but connected to a strong pixel.
    Linked,
    /// Above the high threshold.
    Strong,
}

impl Edge {
    /// Whether the pixel is part of the result.
    #[must_use]
    pub fn is_edge(self) -> bool {
        matches!(self, Self::Linked | Self::Strong)
    }
}

/// Decides with two thresholds, so that lines have fewer holes and noise makes fewer dots.
///
/// The search starts at the strong pixels and walks to all neighbors above the low threshold, also
/// diagonally.
///
/// # Panics
///
/// If the image has an incomplete row.
#[must_use]
pub fn link_edges(strength: &[f32], width: usize, low: f32, high: f32) -> Vec<Edge> {
    let height = rows(strength, width);
    let mut out: Vec<_> = strength
        .iter()
        .map(|&s| match s {
            s if s > 0.0 && s >= high => Edge::Strong,
            s if s > 0.0 && s >= low => Edge::Weak,
            _ => Edge::None,
        })
        .collect();
    let mut open: Vec<_> = (0..out.len()).filter(|&i| out[i] == Edge::Strong).collect();
    while let Some(i) = open.pop() {
        let (x, y) = (i % width, i / width);
        for ny in y.saturating_sub(1)..(y + 2).min(height) {
            for nx in x.saturating_sub(1)..(x + 2).min(width) {
                let neighbor = ny * width + nx;
                if out[neighbor] == Edge::Weak {
                    out[neighbor] = Edge::Linked;
                    open.push(neighbor);
                }
            }
        }
    }
    out
}

/// All steps of the detector on a grayscale image.
///
/// `sigma` is the width of the blur in pixels. `low` and `high` are changes of brightness per pixel.
///
/// # Panics
///
/// If the image has an incomplete row.
///
/// # Examples
///
/// ```
/// use algorithms::images::edges::find_edges;
///
/// // The left half is black and the right half is white.
/// let image: Vec<f32> = (0..64).map(|i| if i % 8 < 4 { 0.0 } else { 255.0 }).collect();
/// let edges = find_edges(&image, 8, 1.0, 10.0, 20.0);
/// // One pixel of each row is on the edge.
/// assert!(edges.chunks(8).all(|row| row.iter().filter(|e| e.is_edge()).count() == 1));
/// ```
#[must_use]
pub fn find_edges(image: &[f32], width: usize, sigma: f32, low: f32, high: f32) -> Vec<Edge> {
    let smooth = filter_twice(image, width, &gaussian_line(sigma));
    let gradient = Gradient::new(&smooth, width);
    let thin = thin_lines(&gradient, &gradient.strength(), width);
    link_edges(&thin, width, low, high)
}
