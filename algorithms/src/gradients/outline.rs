//! From a picture back to the corners of a shape, although pixels jump at an edge.
//!
//! A program that draws a triangle asks for each pixel whether its middle is inside. If a corner
//! moves a little, almost no answer changes, so the slope of the picture is zero. There are two
//! ways out. A soft edge lets every pixel feel how far away the edge is, but the picture gets
//! blurred. The other way keeps the picture sharp: if an edge moves, the pixels change by the area
//! that it sweeps, and this area is a sum over points on the edge.
//!
//! Places are in pixels, `x` to the right and `y` down, and pixel 0 reaches from 0 to 1. The shape
//! has the brightness 1 and the ground 0. If the edges of a shape cross each other, the parts with
//! the wrong turn count as negative.
//!
//! Sources:
//! - T.-M. Li and others, "Differentiable Monte Carlo Ray Tracing through Edge Sampling", 2018,
//!   section 3.1, for the sum over points on the edges.
//! - S. Liu and others, "Soft Rasterizer", 2019, section 3.2, for soft edges. The paper squares
//!   the distance to the edge, and this version does not.

use super::tape::{Tape, Var};
use crate::more_statistic::Pcg32;
use crate::optimization::descent::Adam;

/// A point in the picture, in pixels.
pub type Point = [f64; 2];

/// Twice the area, positive if the corners go around clockwise on the screen.
fn turn(shape: &[Point]) -> f64 {
    let next = shape.iter().cycle().skip(1);
    let pairs = shape.iter().zip(next);
    pairs.map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum()
}

/// The ends of each edge, from a corner to the next one.
fn edges(corners: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..corners).map(move |i| (i, (i + 1) % corners))
}

/// Whether a point is inside of the shape: a ray to the right crosses an odd number of edges.
#[must_use]
pub fn inside(shape: &[Point], [x, y]: Point) -> bool {
    let crossed = edges(shape.len()).filter(|&(i, k)| {
        let (a, b) = (shape[i], shape[k]);
        (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])
    });
    crossed.count() % 2 == 1
}

/// The middle of each pixel, row by row from the top.
fn middles(side: usize) -> impl Iterator<Item = Point> {
    (0..side * side).map(move |i| [(i % side) as f64 + 0.5, (i / side) as f64 + 0.5])
}

/// The picture with hard pixels: 1 if the middle of the pixel is inside, and 0 if not.
#[must_use]
pub fn hard(shape: &[Point], side: usize) -> Vec<f64> {
    middles(side)
        .map(|middle| f64::from(u8::from(inside(shape, middle))))
        .collect()
}

/// Cuts off everything where one coordinate is below (or above) a limit.
fn cut(shape: &[Point], axis: usize, limit: f64, keep_above: bool, out: &mut Vec<Point>) {
    out.clear();
    let stays = |p: Point| (p[axis] >= limit) == keep_above;
    for (i, k) in edges(shape.len()) {
        let (a, b) = (shape[i], shape[k]);
        if stays(a) {
            out.push(a);
        }
        if stays(a) != stays(b) {
            let part = (limit - a[axis]) / (b[axis] - a[axis]);
            let mut corner = [0, 1].map(|c| a[c] + part * (b[c] - a[c]));
            corner[axis] = limit;
            out.push(corner);
        }
    }
}

/// The picture with exact pixels: how much of each pixel the shape covers.
///
/// The shape is cut at the four sides of the pixel (Sutherland and Hodgman), and the rest has a
/// simple formula for its area.
///
/// # Examples
/// ```
/// use algorithms::gradients::outline::coverage;
///
/// // A square that reaches from the middle of one pixel to the middle of the next.
/// let picture = coverage(&[[0.5, 0.0], [1.5, 0.0], [1.5, 1.0], [0.5, 1.0]], 2);
/// assert_eq!(picture, [0.5, 0.5, 0.0, 0.0]);
/// ```
#[must_use]
pub fn coverage(shape: &[Point], side: usize) -> Vec<f64> {
    let mut picture = vec![0.0; side * side];
    let half_sign = if turn(shape) < 0.0 { -0.5 } else { 0.5 };
    let [mut a, mut b, mut row] = [const { Vec::new() }; 3];
    for y in 0..side {
        cut(shape, 1, y as f64, true, &mut a);
        cut(&a, 1, y as f64 + 1.0, false, &mut row);
        for x in 0..side {
            if row.is_empty() {
                break;
            }
            cut(&row, 0, x as f64, true, &mut a);
            cut(&a, 0, x as f64 + 1.0, false, &mut b);
            picture[y * side + x] = half_sign * turn(&b);
        }
    }
    picture
}

/// The picture with soft edges, on a tape.
///
/// A pixel goes from 0 to 1 while the edge moves across it, along an S-shaped curve. `blur` is the
/// distance in pixels where it has 73%.
#[must_use]
pub fn soft<'t>(shape: &[[Var<'t>; 2]], side: usize, blur: f64) -> Vec<Var<'t>> {
    let plain: Vec<Point> = shape.iter().map(|p| p.map(|v| v.value)).collect();
    middles(side)
        .map(|middle| {
            // Which edge is nearest, and where on it? This choice needs no slope: next to a place
            // where two edges are equally near, both give the same distance.
            let nearest = edges(shape.len())
                .map(|(i, k)| {
                    let (a, b) = (plain[i], plain[k]);
                    let along = [b[0] - a[0], b[1] - a[1]];
                    let long = along[0] * along[0] + along[1] * along[1];
                    let way = (middle[0] - a[0]) * along[0] + (middle[1] - a[1]) * along[1];
                    let part = (way / long.max(1e-12)).clamp(0.0, 1.0);
                    let off = [0, 1].map(|c| a[c] + part * along[c] - middle[c]);
                    (off[0] * off[0] + off[1] * off[1], i, k, part)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let (_, i, k, part) = nearest.expect("a shape has corners");
            // The nearest point stays nearest when a corner moves a little, so `part` can stay a
            // plain number: the distance does not change if this point slides along the edge.
            let off: [Var; 2] = std::array::from_fn(|c| {
                shape[i][c] * (1.0 - part) + shape[k][c] * part - middle[c]
            });
            let distance = (off[0].square() + off[1].square() + 1e-12).sqrt();
            let sign = if inside(&plain, middle) { 0.5 } else { -0.5 };
            (distance * (sign / blur)).tanh() * 0.5 + 0.5
        })
        .collect()
}

/// Sum of the squares of the difference between two pictures.
#[must_use]
pub fn difference(picture: &[f64], target: &[f64]) -> f64 {
    let pixels = picture.iter().zip(target);
    pixels.map(|(a, b)| (a - b) * (a - b)).sum()
}

/// A point on an edge that says where the edge should go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    /// Its place.
    pub place: Point,
    /// The direction out of the shape, with length 1.
    pub out: Point,
    /// How much the difference grows if the edge moves out here, for each pixel of its length.
    pub slope: f64,
}

/// The slope of the [`difference`] of the sharp picture, from points on the edges.
///
/// If a piece of an edge moves out by a bit, it covers a small area more, and the pixel there gets
/// brighter by just this area. So the slope is a sum over the edges, and `probes` random points on
/// each edge are enough to estimate it. Without `random`, the points are evenly placed.
///
/// Returns the slope for each corner, and the points.
#[must_use]
pub fn edge_slope(
    shape: &[Point],
    picture: &[f64],
    target: &[f64],
    side: usize,
    probes: usize,
    mut random: Option<&mut Pcg32>,
) -> (Vec<Point>, Vec<Probe>) {
    let mut slopes = vec![[0.0; 2]; shape.len()];
    let mut points = Vec::with_capacity(probes * shape.len());
    let sign = if turn(shape) < 0.0 { -1.0 } else { 1.0 };
    for (i, k) in edges(shape.len()) {
        let (a, b) = (shape[i], shape[k]);
        let along = [b[0] - a[0], b[1] - a[1]];
        let length = along[0].hypot(along[1]);
        if length < 1e-9 {
            continue;
        }
        let out = [sign * along[1] / length, -sign * along[0] / length];
        for number in 0..probes {
            // One random point in each of `probes` equal parts of the edge.
            let place = random.as_mut().map_or(0.5, |r| r.unit());
            let part = (number as f64 + place) / probes as f64;
            let place = [0, 1].map(|c| a[c] + part * along[c]);
            let [column, row] = place.map(f64::floor);
            let size = side as f64;
            if !(0.0..size).contains(&column) || !(0.0..size).contains(&row) {
                continue;
            }
            let pixel = row as usize * side + column as usize;
            let slope = 2.0 * (picture[pixel] - target[pixel]);
            points.push(Probe { place, out, slope });
            // The point moves with both corners, more with the one that is closer.
            let weight = slope * length / probes as f64;
            for c in 0..2 {
                slopes[i][c] += weight * out[c] * (1.0 - part);
                slopes[k][c] += weight * out[c] * part;
            }
        }
    }
    (slopes, points)
}

/// The difference and its slope for each corner, with soft edges.
#[must_use]
pub fn soft_slope(shape: &[Point], target: &[f64], side: usize, blur: f64) -> (f64, Vec<Point>) {
    let tape = Tape::new();
    let corners: Vec<[Var; 2]> = shape.iter().map(|p| tape.inputs(*p)).collect();
    let picture = soft(&corners, side, blur);
    let squares = picture
        .iter()
        .zip(target)
        .map(|(pixel, goal)| (*pixel - *goal).square());
    let Some(off) = squares.reduce(|a, b| a + b) else {
        return (0.0, vec![[0.0; 2]; shape.len()]);
    };
    let slopes = tape.backward(off);
    let of_corner = |corner: &[Var; 2]| corner.map(|v| slopes.of(v));
    (off.value, corners.iter().map(of_corner).collect())
}

/// How the corners find out where to go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Hard pixels. Their slope is zero.
    Hard,
    /// Soft edges, with this blur in pixels.
    Soft(f64),
    /// Sharp pixels, and this number of random points on each edge.
    Edges(usize),
}

/// Moves the corners of a shape until its picture looks like the target.
#[derive(Debug, Clone)]
pub struct ShapeFit {
    /// The corners now.
    pub shape: Vec<Point>,
    side: usize,
    target: Vec<f64>,
    descent: Adam,
    random: Pcg32,
}

impl ShapeFit {
    /// Starts with a shape. `target` has `side` × `side` pixels.
    ///
    /// # Panics
    ///
    /// If the target does not have this size, or the shape has fewer than three corners.
    #[must_use]
    pub fn new(start: Vec<Point>, target: Vec<f64>, side: usize) -> Self {
        assert_eq!(target.len(), side * side, "the target must be a square");
        assert!(start.len() >= 3, "a shape has at least three corners");
        Self {
            descent: Adam::new(2 * start.len()),
            shape: start,
            side,
            target,
            random: Pcg32::new(5),
        }
    }

    /// The slope of the difference for each corner.
    pub fn slope(&mut self, method: Method) -> Vec<Point> {
        match method {
            Method::Hard => vec![[0.0; 2]; self.shape.len()],
            Method::Soft(blur) => soft_slope(&self.shape, &self.target, self.side, blur).1,
            Method::Edges(probes) => {
                let picture = coverage(&self.shape, self.side);
                let random = Some(&mut self.random);
                let (shape, target) = (&self.shape, &self.target);
                edge_slope(shape, &picture, target, self.side, probes, random).0
            }
        }
    }

    /// One step downhill, by about `rate` pixels for each corner. Corners stay near the picture.
    pub fn step(&mut self, method: Method, rate: f64) {
        let slope = self.slope(method);
        let corners = self.shape.as_flattened_mut();
        self.descent.step(corners, slope.as_flattened(), rate);
        let size = self.side as f64;
        for number in corners {
            *number = number.clamp(-0.5 * size, 1.5 * size);
        }
    }

    /// The difference between the sharp picture of the shape and the target.
    #[must_use]
    pub fn off(&self) -> f64 {
        difference(&coverage(&self.shape, self.side), &self.target)
    }
}
