//! Points in a square from −1 to 1, spread out in different ways.

use crate::statistic::random::Pcg32;
use std::f64::consts::{PI, TAU};

fn place(random: &mut Pcg32) -> [f64; 2] {
    [0, 1].map(|_| 2.0 * random.unit() - 1.0)
}

/// Points anywhere. Some of them are very close to each other, and some places stay empty.
#[must_use]
pub fn anywhere(count: usize, random: &mut Pcg32) -> Vec<[f64; 2]> {
    (0..count).map(|_| place(random)).collect()
}

/// Points at random that keep a distance to each other. This takes O(n²) steps.
///
/// Each point is the one of twelve that is farthest from all points so far, which D. P. Mitchell
/// calls the best candidate in *Spectrally Optimal Sampling for Distribution Ray Tracing*, 1991.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::scatter::{anywhere, far_apart};
/// use algorithms::statistic::Pcg32;
///
/// let closest = |points: &[[f64; 2]]| {
///     let pairs = (1..points.len()).flat_map(|i| (0..i).map(move |k| (points[i], points[k])));
///     pairs.map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).fold(f64::INFINITY, f64::min)
/// };
/// let random = &mut Pcg32::new(1);
/// assert!(closest(&far_apart(100, random)) > 5.0 * closest(&anywhere(100, random)));
/// ```
#[must_use]
pub fn far_apart(count: usize, random: &mut Pcg32) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = Vec::with_capacity(count);
    for _ in 0..count {
        let room = |p: &[f64; 2]| {
            let far = |q: &[f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
            points.iter().map(far).fold(f64::INFINITY, f64::min)
        };
        let tries = [(); 12].map(|()| place(random));
        let best = tries.iter().max_by(|a, b| room(a).total_cmp(&room(b)));
        points.extend(best.copied());
    }
    points
}

/// Three round heaps that get denser toward their middles.
#[must_use]
pub fn heaps(count: usize, random: &mut Pcg32) -> Vec<[f64; 2]> {
    const MIDDLES: [[f64; 2]; 3] = [[-0.6, -0.45], [0.55, -0.55], [0.1, 0.5]];
    let point = |i: usize| {
        let [a, b] = place(random);
        let far = 0.4 * a.abs();
        let (y, x) = (PI * b).sin_cos();
        let [middle_x, middle_y] = MIDDLES[i % 3];
        [middle_x + far * x, middle_y + far * y]
    };
    (0..count).map(point).collect()
}

/// A square grid, row by row from below. The last rows are missing if `count` is no square number.
#[must_use]
pub fn grid(count: usize) -> Vec<[f64; 2]> {
    let side = (count as f64).sqrt().ceil().max(2.0) as usize;
    let at = |i: usize| 2.0 * i as f64 / (side - 1) as f64 - 1.0;
    (0..count).map(|i| [at(i % side), at(i / side)]).collect()
}

/// Points on a circle with the radius 1, with the same distance between all neighbors.
#[must_use]
pub fn circle(count: usize) -> Vec<[f64; 2]> {
    let point = |i: usize| {
        let (y, x) = (TAU * i as f64 / count as f64).sin_cos();
        [x, y]
    };
    (0..count).map(point).collect()
}
