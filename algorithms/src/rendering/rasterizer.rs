//! Triangles to pixels, the way graphics cards do it.
//!
//! Each side of a triangle cuts the picture into two halves. A pixel belongs to the triangle if it
//! is on the inner side of all three. An edge function gives that side as a sign, and it changes by
//! a constant from pixel to pixel, so a step costs three additions. Whole numbers make the test
//! exact: neighbors never leave a gap and never share a pixel.
//!
//! Pineda, *A Parallel Algorithm for Polygon Rasterization*, 1988.

use std::ops::Range;

/// Corners snap to this fraction of a pixel, as on most graphics cards.
pub const STEPS_PER_PIXEL: i64 = 256;

/// Coordinates beyond this many pixels are not supported, which leaves room for exact products.
const FARTHEST: f32 = 1e6;

/// One side of a triangle: `a x + b y + c` is positive on the inner side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Edge {
    a: i64,
    b: i64,
    c: i64,
    /// The rule for points exactly on the side: only a top or a left side keeps them.
    keeps_line: bool,
}

/// A triangle in the picture, ready to be tested against points.
///
/// Positions are in steps of 1 / [`STEPS_PER_PIXEL`] pixels. x goes to the right and y goes down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Triangle {
    /// Edge `i` is opposite to corner `i`.
    edges: [Edge; 3],
    /// Twice the area, which is also the sum of the three edge functions at every point.
    area: i64,
    low: [i64; 2],
    high: [i64; 2],
}

impl Triangle {
    /// Prepares the triangle with these corners, in pixels. The order of the corners does not
    /// matter. Gives nothing if the triangle has no area or is too far away.
    #[must_use]
    pub fn new(corners: [[f32; 2]; 3]) -> Option<Self> {
        let close = |v: &f32| v.abs() <= FARTHEST;
        if !corners.iter().flatten().all(close) {
            return None;
        }
        let p = corners.map(|c| c.map(|v| (v * STEPS_PER_PIXEL as f32).round() as i64));
        let doubled =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if doubled == 0 {
            return None;
        }
        // A triangle that runs the other way around has all signs flipped.
        let sign = doubled.signum();
        let edges = [0, 1, 2].map(|i| {
            let (from, to) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            let a = sign * (from[1] - to[1]);
            let b = sign * (to[0] - from[0]);
            Edge {
                a,
                b,
                c: -(a * from[0] + b * from[1]),
                keeps_line: a > 0 || (a == 0 && b > 0),
            }
        });
        let bounds = |pick: fn(i64, i64) -> i64| {
            [0, 1].map(|axis| p.iter().map(|c| c[axis]).reduce(pick).unwrap_or(0))
        };
        Some(Self {
            edges,
            area: doubled * sign,
            low: bounds(i64::min),
            high: bounds(i64::max),
        })
    }

    /// The three edge functions at a point. Edge `i` is opposite to corner `i`.
    #[inline]
    #[must_use]
    pub fn edge_values(&self, x: i64, y: i64) -> [i64; 3] {
        self.edges.map(|e| e.a * x + e.b * y + e.c)
    }

    /// Whether a point with these edge functions belongs to the triangle.
    ///
    /// Points on a side belong to the triangle only if it is a left side, or a flat side at the
    /// top. The neighbor has the same side as its right or bottom one, so exactly one of them gets
    /// the point.
    #[inline]
    #[must_use]
    pub fn owns(&self, values: [i64; 3]) -> bool {
        values
            .iter()
            .zip(&self.edges)
            .all(|(&value, edge)| value > 0 || (value == 0 && edge.keeps_line))
    }

    /// The barycentric coordinates: how much of each corner is in a point. Their sum is 1.
    #[inline]
    #[must_use]
    pub fn weights(&self, values: [i64; 3]) -> [f32; 3] {
        values.map(|v| (v as f64 / self.area as f64) as f32)
    }

    /// Columns and rows of the pixels that the triangle can touch, in a picture of this size.
    #[must_use]
    pub fn pixels(&self, width: usize, height: usize) -> [Range<usize>; 2] {
        let range = |axis: usize, size: usize| {
            let first = self.low[axis].div_euclid(STEPS_PER_PIXEL).max(0) as usize;
            let last = self.high[axis].div_euclid(STEPS_PER_PIXEL) + 1;
            first..(last.max(0) as usize).min(size)
        };
        [range(0, width), range(1, height)]
    }

    /// How much the edge functions change over some steps to the right or down.
    #[inline]
    fn slopes(&self) -> ([i64; 3], [i64; 3]) {
        (self.edges.map(|e| e.a), self.edges.map(|e| e.b))
    }
}

/// How many points of each pixel decide about its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Samples {
    /// Only the center. Edges look like stairs.
    #[default]
    One,
    /// Four points, no two of them in the same row or column.
    Four,
    /// Eight points, no two of them in the same row or column.
    Eight,
}

impl Samples {
    /// The points as distances from the center of the pixel, in steps of 1/16 pixel.
    ///
    /// These are the standard patterns of Direct3D 11, which most graphics cards use.
    #[must_use]
    pub const fn points(self) -> &'static [[i64; 2]] {
        match self {
            Self::One => &[[0, 0]],
            Self::Four => &[[-2, -6], [6, -2], [-6, 2], [2, 6]],
            Self::Eight => &[
                [1, -3],
                [-1, 3],
                [5, 1],
                [-3, -5],
                [-5, 5],
                [-7, -1],
                [3, 7],
                [7, -7],
            ],
        }
    }
}

/// A corner after the projection: the place in the picture, the depth, and the distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Pixels from the left edge.
    pub x: f32,
    /// Pixels from the upper edge.
    pub y: f32,
    /// The number for the z-buffer. Smaller is closer. It must be linear in the picture, like the
    /// third coordinate after a projection matrix and the division by `w`.
    pub depth: f32,
    /// The distance along the view direction, by which the projection has divided. It must be
    /// positive. The same number at all corners turns the perspective correction off.
    pub w: f32,
}

/// A picture with a z-buffer.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: usize,
    height: usize,
    samples: Samples,
    /// Color and depth of each sample. The samples of one pixel are next to each other.
    colors: Vec<[f32; 3]>,
    depths: Vec<f32>,
}

impl Canvas {
    /// A picture in one color, where everything is infinitely far away.
    #[must_use]
    pub fn new(width: usize, height: usize, samples: Samples, background: [f32; 3]) -> Self {
        let count = width * height * samples.points().len();
        Self {
            width,
            height,
            samples,
            colors: vec![background; count],
            depths: vec![f32::INFINITY; count],
        }
    }

    /// Paints everything in one color and forgets all depths.
    pub fn clear(&mut self, background: [f32; 3]) {
        self.colors.fill(background);
        self.depths.fill(f32::INFINITY);
    }

    /// Draws a triangle where nothing closer was drawn before.
    ///
    /// `shade` gets the barycentric coordinates of a pixel, corrected for perspective. Mix the
    /// values of the corners with them, for example texture coordinates, and return a color. It
    /// runs once per pixel, also if the pixel has several samples.
    ///
    /// Cut off what is behind the eye first: a triangle with a corner where `w` is not positive is
    /// left out.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::rasterizer::{Canvas, Corner, Samples};
    ///
    /// let corner = |x, y| Corner { x, y, depth: 0.5, w: 1.0 };
    /// let mut canvas = Canvas::new(4, 4, Samples::One, [0.0; 3]);
    /// canvas.draw([corner(0.0, 0.0), corner(4.0, 0.0), corner(0.0, 4.0)], |_| [1.0; 3]);
    /// let row = |y| (0..4).map(|x| canvas.color(x, y)[0]).collect::<Vec<_>>();
    /// // The long side goes through pixel centers. It is a right side, so they stay empty.
    /// assert_eq!(row(0), [1.0, 1.0, 1.0, 0.0]);
    /// assert_eq!(row(3), [0.0; 4]);
    /// ```
    pub fn draw(&mut self, corners: [Corner; 3], mut shade: impl FnMut([f32; 3]) -> [f32; 3]) {
        if !corners.iter().all(|c| c.w > 0.0) {
            return;
        }
        let Some(triangle) = Triangle::new(corners.map(|c| [c.x, c.y])) else {
            return;
        };
        let [columns, rows] = triangle.pixels(self.width, self.height);
        let (right, down) = triangle.slopes();
        let depth = corners.map(|c| c.depth);
        let nearness = corners.map(|c| 1.0 / c.w);
        let points = self.samples.points();
        // The edge functions change by the same amount for each sample of every pixel.
        let mut shifts = [[0; 3]; 8];
        for (shift, [x, y]) in shifts.iter_mut().zip(points) {
            *shift = [0, 1, 2].map(|i| (right[i] * x + down[i] * y) * (STEPS_PER_PIXEL / 16));
        }

        for y in rows {
            let middle = |v: usize| v as i64 * STEPS_PER_PIXEL + STEPS_PER_PIXEL / 2;
            let mut center = triangle.edge_values(middle(columns.start), middle(y));
            for x in columns.clone() {
                let first = (y * self.width + x) * points.len();
                let mut color = None;
                for (k, shift) in shifts[..points.len()].iter().enumerate() {
                    let values = [0, 1, 2].map(|i| center[i] + shift[i]);
                    if !triangle.owns(values) {
                        continue;
                    }
                    let z = mix(triangle.weights(values), depth);
                    if z < self.depths[first + k] {
                        self.depths[first + k] = z;
                        self.colors[first + k] = *color.get_or_insert_with(|| {
                            shade(with_perspective(triangle.weights(center), nearness))
                        });
                    }
                }
                center = [0, 1, 2].map(|i| center[i] + right[i] * STEPS_PER_PIXEL);
            }
        }
    }

    /// The color of a pixel, which is the average over its samples.
    #[must_use]
    pub fn color(&self, x: usize, y: usize) -> [f32; 3] {
        let count = self.samples.points().len();
        let samples = &self.colors[(y * self.width + x) * count..][..count];
        [0, 1, 2].map(|k| samples.iter().map(|c| c[k]).sum::<f32>() / count as f32)
    }

    /// The depth of the closest sample of a pixel, or infinity if nothing is there.
    #[must_use]
    pub fn depth(&self, x: usize, y: usize) -> f32 {
        let count = self.samples.points().len();
        let samples = &self.depths[(y * self.width + x) * count..][..count];
        samples.iter().copied().fold(f32::INFINITY, f32::min)
    }
}

/// The average of three values with weights.
#[inline]
#[must_use]
pub fn mix(weights: [f32; 3], values: [f32; 3]) -> f32 {
    weights[0] * values[0] + weights[1] * values[1] + weights[2] * values[2]
}

/// Barycentric coordinates on the surface, from the ones in the picture and `1 / w` of the corners.
///
/// Equal steps in the picture are not equal steps on a surface that goes away from the eye. But
/// values divided by `w` are linear in the picture. So divide, mix, and multiply by `w` again.
#[inline]
#[must_use]
pub fn with_perspective(weights: [f32; 3], nearness: [f32; 3]) -> [f32; 3] {
    let w = 1.0 / mix(weights, nearness);
    [0, 1, 2].map(|i| weights[i] * nearness[i] * w)
}
