//! Lines around things, from the pictures that a renderer has anyway: color, distance and normals.
//!
//! A real-time renderer first draws what is at each pixel into a few buffers. A second pass
//! compares each pixel with its neighbors in every buffer, and where the numbers jump, it draws a
//! line. A change of color finds patterns, a jump in the distance finds outlines, and a jump of the
//! normal finds corners. For a photo, there is only the color.
//!
//! The page runs the same formulas as a shader on the graphics card.

/// How to measure the change around a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// Three pixels on each side, and the middle one counts twice.
    Sobel,
    /// The two diagonals of a small square. Only four pixels, and lines are half as wide.
    Roberts,
}

/// What a renderer knows about each pixel, row by row from the top.
///
/// Empty slices are fine for `nearness` and `normals`, for example for a photo.
#[derive(Debug, Clone, Copy)]
pub struct Buffers<'a> {
    /// Pixels per row.
    pub width: usize,
    /// Red, green and blue from 0 to 1, without any light.
    pub color: &'a [[f32; 3]],
    /// One divided by the distance from the plane of the eye, and 0 where nothing is. On a flat
    /// surface, this changes evenly from pixel to pixel. The distance itself does not.
    pub nearness: &'a [f32],
    /// Directions with length 1, and 0 where nothing is.
    pub normals: &'a [[f32; 3]],
}

/// The settings of the lines.
#[derive(Debug, Clone, Copy)]
pub struct Filter {
    /// How to measure the change.
    pub operator: Operator,
    /// From one compared pixel to the next. Lines are twice as wide with [`Operator::Sobel`], and as
    /// wide with [`Operator::Roberts`].
    pub reach: usize,
    /// Changes of color, distance and normal below this are no line. Distances count as a part of
    /// the whole distance.
    pub limits: [f32; 3],
    /// Look for bends in the distance, so that a flat floor is no line, no matter how steep.
    pub bends: bool,
}

type Shift = [isize; 2];

fn length<const N: usize>(v: [f32; N]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// How much the numbers change around a pixel. `at` gives those of a neighbor.
///
/// Across a straight step from one value to another one, the result is the height of the step.
pub fn change<const N: usize>(operator: Operator, at: impl Fn(Shift) -> [f32; N]) -> f32 {
    let (across, down): ([f32; N], [f32; N]) = match operator {
        Operator::Sobel => {
            let side = |a: Shift, b: Shift, c: Shift| {
                let (a, b, c) = (at(a), at(b), at(c));
                std::array::from_fn::<f32, N, _>(|i| 0.25 * (a[i] + 2.0 * b[i] + c[i]))
            };
            let left = side([-1, -1], [-1, 0], [-1, 1]);
            let right = side([1, -1], [1, 0], [1, 1]);
            let above = side([-1, -1], [0, -1], [1, -1]);
            let below = side([-1, 1], [0, 1], [1, 1]);
            (
                std::array::from_fn(|i| right[i] - left[i]),
                std::array::from_fn(|i| below[i] - above[i]),
            )
        }
        Operator::Roberts => {
            let (a, b, c, d) = (at([0, 0]), at([1, 0]), at([0, 1]), at([1, 1]));
            let half = 0.5_f32.sqrt();
            (
                std::array::from_fn(|i| half * (d[i] - a[i])),
                std::array::from_fn(|i| half * (b[i] - c[i])),
            )
        }
    };
    length(across).hypot(length(down))
}

/// How much the numbers bend at a pixel: 0 on an even slope, and the height of the step at a step.
pub fn bend(at: impl Fn(Shift) -> f32) -> f32 {
    let twice = 2.0 * at([0, 0]);
    let across = at([-1, 0]) + at([1, 0]) - twice;
    let down = at([0, -1]) + at([0, 1]) - twice;
    across.hypot(down)
}

/// A soft step: 0 up to `limit`, and 1 from one and a half times that.
#[must_use]
pub fn ink(change: f32, limit: f32) -> f32 {
    let t = ((change - limit) / (0.5 * limit).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Filter {
    /// How much color, distance and normal change at a pixel. A missing buffer has no changes.
    ///
    /// Beyond the borders of the picture, the outermost pixels repeat.
    ///
    /// # Panics
    ///
    /// If a pixel is outside of the picture, or if the buffers have different sizes.
    #[must_use]
    pub fn changes(&self, buffers: &Buffers, x: usize, y: usize) -> [f32; 3] {
        let width = buffers.width;
        let height = buffers.color.len().max(buffers.nearness.len()) / width;
        let near = |i: usize, shift: isize, count: usize| {
            let shift = shift * self.reach as isize;
            i.saturating_add_signed(shift).min(count - 1)
        };
        let index = |[dx, dy]: Shift| near(y, dy, height) * width + near(x, dx, width);
        let color = if buffers.color.is_empty() {
            0.0
        } else {
            change(self.operator, |s| buffers.color[index(s)])
        };
        let normal = if buffers.normals.is_empty() {
            0.0
        } else {
            change(self.operator, |s| buffers.normals[index(s)])
        };
        let distance = if buffers.nearness.is_empty() {
            0.0
        } else {
            let at = |s| buffers.nearness[index(s)];
            let largest = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| [dx, dy]))
                .map(at)
                .fold(1e-6, f32::max);
            let change = if self.bends {
                bend(at)
            } else {
                change(self.operator, |s| [at(s)])
            };
            change / largest
        };
        [color, distance, normal]
    }

    /// How strong the line is that each buffer gives, from 0 to 1, for all pixels.
    ///
    /// # Panics
    ///
    /// If the buffers have different sizes.
    #[must_use]
    pub fn lines(&self, buffers: &Buffers) -> Vec<[f32; 3]> {
        let pixels = buffers.color.len().max(buffers.nearness.len());
        (0..pixels)
            .map(|i| {
                let changes = self.changes(buffers, i % buffers.width, i / buffers.width);
                std::array::from_fn(|k| ink(changes[k], self.limits[k]))
            })
            .collect()
    }
}
