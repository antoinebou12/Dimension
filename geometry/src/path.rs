//! Paths: smooth curves through a few points, an even speed along them, and few points for a line
//! that was drawn by hand.
//!
//! # Examples
//!
//! ```
//! use geometry::path::{thin, Curve, Route};
//!
//! // A line with 101 points and one corner needs only three of them.
//! let drawn: Vec<[f32; 3]> = (0..=100)
//!     .map(|k| k as f32 / 50.0)
//!     .map(|t| [t.min(1.0), 0.0, (t - 1.0).max(0.0)])
//!     .collect();
//! let points: Vec<[f32; 3]> = thin(&drawn, 0.01).into_iter().map(|k| drawn[k]).collect();
//! assert_eq!(points, [[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]]);
//!
//! let route = Route::new(&points, Curve::Smooth, false);
//! assert!((2.0..2.3).contains(&route.length()));
//! let halfway = route.at(0.5 * route.length());
//! assert!((halfway[0] - 1.0).abs() < 0.05 && halfway[2].abs() < 0.05);
//! ```

use crate::vec3::{add, dot, length, scale, sub};
use collision::vec3::closest_on_segment;
use mathlib::math::curve::{bspline_curve, hermite_curve, linear_curve};

/// Straight pieces between two points of a curve.
const PIECES: usize = 24;

/// How a path goes from point to point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// With a corner at every point.
    Straight,
    /// Through all points without corners: a Catmull-Rom curve.
    #[default]
    Smooth,
    /// Near the points, and smoother still: a cubic B-spline.
    Loose,
}

/// A curve as many short lines, with the way from the start to each corner.
///
/// So a place on it is found by its distance from the start, and what moves along it has an even
/// speed.
#[derive(Clone, Debug, Default)]
pub struct Route {
    corners: Vec<[f32; 3]>,
    ways: Vec<f32>,
    closed: bool,
}

impl Route {
    /// The curve that belongs to these points. Fewer than three cannot be closed.
    #[must_use]
    pub fn new(points: &[[f32; 3]], curve: Curve, closed: bool) -> Self {
        let n = points.len() as isize;
        let closed = closed && n > 2;
        // Beyond the ends of an open path, the curve goes on straight.
        let at = |i: isize| -> [f32; 3] {
            if closed {
                points[i.rem_euclid(n) as usize]
            } else if i < 0 {
                sub(scale(points[0], 2.0), points[1])
            } else if i >= n {
                sub(scale(points[n as usize - 1], 2.0), points[n as usize - 2])
            } else {
                points[i as usize]
            }
        };
        let mut corners: Vec<[f32; 3]> = points.first().copied().into_iter().collect();
        for i in 0..if closed { n } else { n - 1 } {
            let [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            match curve {
                Curve::Straight => corners.push(p2),
                Curve::Smooth => {
                    let [m1, m2] = tangents([p0, p1, p2, p3]);
                    let along = |k| hermite_curve(p1, p2, m1, m2, k as f32 / PIECES as f32);
                    corners.extend((1..=PIECES).map(along));
                }
                Curve::Loose => {
                    let along = |k| bspline_curve(p0, p1, p2, p3, k as f32 / PIECES as f32);
                    if i == 0 {
                        corners[0] = along(0);
                    }
                    corners.extend((1..=PIECES).map(along));
                }
            }
        }
        let mut way = 0.0;
        let mut last = corners.first().copied();
        let ways = corners
            .iter()
            .map(|p| {
                way += last.replace(*p).map_or(0.0, |last| length(sub(*p, last)));
                way
            })
            .collect();
        Self {
            corners,
            ways,
            closed,
        }
    }

    /// The curve as a line through these points.
    #[must_use]
    pub fn corners(&self) -> &[[f32; 3]] {
        &self.corners
    }

    /// Whether the end is the start.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The way from the start to the end, or once around.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.ways.last().copied().unwrap_or(0.0)
    }

    /// The place at this distance from the start, measured along the path. A closed path goes on
    /// after its end, and an open one stops there.
    #[must_use]
    pub fn at(&self, way: f32) -> [f32; 3] {
        let way = if self.closed {
            way.rem_euclid(self.length().max(1e-6))
        } else {
            way.clamp(0.0, self.length())
        };
        let next = self.ways.partition_point(|w| *w < way).max(1);
        let Some(end) = self.corners.get(next) else {
            return self.corners.last().copied().unwrap_or_default();
        };
        let [from, to] = [self.ways[next - 1], self.ways[next]];
        let share = ((way - from) / (to - from).max(1e-9)).clamp(0.0, 1.0);
        linear_curve(self.corners[next - 1], *end, share)
    }

    /// Where the path goes at this distance from the start, a little rounded at its corners. The
    /// length of the answer has no meaning.
    #[must_use]
    pub fn direction(&self, way: f32) -> [f32; 3] {
        let around = (0.02 * self.length()).clamp(0.01, 0.15);
        let step = sub(self.at(way + around), self.at(way - around));
        if dot(step, step) > 1e-10 {
            step
        } else {
            [1.0, 0.0, 0.0]
        }
    }

    /// The way from the start to the point of the path that is nearest to `p`.
    #[must_use]
    pub fn nearest(&self, p: [f32; 3]) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for (k, ends) in self.corners.windows(2).enumerate() {
            let (near, share) = closest_on_segment(p, ends[0], ends[1]);
            let gap = length(sub(p, near));
            if gap < best.0 {
                best = (
                    gap,
                    self.ways[k] + share * (self.ways[k + 1] - self.ways[k]),
                );
            }
        }
        best.1
    }
}

/// Directions at the middle two of four points. The time between two points is the square root of
/// their distance, so that the curve makes no loops: Yuksel et al., "Parameterization and
/// Applications of Catmull-Rom Curves", 2011.
fn tangents([p0, p1, p2, p3]: [[f32; 3]; 4]) -> [[f32; 3]; 2] {
    let time = |a, b| length(sub(b, a)).sqrt().max(1e-4);
    let [t0, t1, t2] = [time(p0, p1), time(p1, p2), time(p2, p3)];
    let slope = |a, b, t: f32| scale(sub(b, a), 1.0 / t);
    let middle = slope(p1, p2, t1);
    let at = |side, wide| scale(add(sub(side, wide), middle), t1);
    [
        at(slope(p0, p1, t0), slope(p0, p2, t0 + t1)),
        at(slope(p2, p3, t2), slope(p1, p3, t1 + t2)),
    ]
}

/// Leaves out all points that lie within `error` of the line through the others. The answer has
/// the numbers of the points that stay, always with the first and the last one.
///
/// D. Douglas and T. Peucker, "Algorithms for the Reduction of the Number of Points Required to
/// Represent a Digitized Line or its Caricature", 1973.
#[must_use]
pub fn thin(points: &[[f32; 3]], error: f32) -> Vec<usize> {
    if points.len() < 3 {
        return (0..points.len()).collect();
    }
    let last = points.len() - 1;
    let mut kept = vec![false; points.len()];
    (kept[0], kept[last]) = (true, true);
    let mut parts = vec![(0, last)];
    while let Some((a, b)) = parts.pop() {
        let gap = |p| length(sub(p, closest_on_segment(p, points[a], points[b]).0));
        let gaps = (a + 1..b).map(|k| (k, gap(points[k])));
        let farthest = gaps.max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, _)) = farthest.filter(|far| far.1 > error) {
            kept[k] = true;
            parts.extend([(a, k), (k, b)]);
        }
    }
    (0..points.len()).filter(|k| kept[*k]).collect()
}
