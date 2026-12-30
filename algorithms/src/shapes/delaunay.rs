//! Delaunay triangles between points in the plane, and the Voronoi cells that belong to them.
//!
//! The circle through the three corners of a Delaunay triangle has no other point inside. This
//! rule avoids thin triangles, and it says which points are neighbors. The points go in one after
//! the other (Bowyer and Watson, 1981). The triangles whose circle contains the new point have to
//! go. They leave a hole with one piece of border, and the new point connects to all its corners.
//!
//! The way to the new point starts at the last one, so points that are close to each other should
//! follow each other. [`good_order`] sees to that, and then a point costs about the same however
//! many there are. All answers about sides and circles come from [`predicates`](super::predicates),
//! so equal points, points on one line and points on one circle need no special care.
//!
//! Sources:
//! - A. Bowyer, "Computing Dirichlet tessellations", and D. F. Watson, "Computing the
//!   n-dimensional Delaunay tessellation", both 1981.
//! - J. R. Shewchuk, "Lecture Notes on Delaunay Mesh Generation", 2012, sections 2.5 to 2.6 for
//!   flips and angles, 3.3 to 3.4 for inserting inside and outside, 5.4 to 5.5 for the order.
//! - N. Amenta, S. Choi and G. Rote, "Incremental constructions con BRIO", 2003, for the order.
//! - S. P. Lloyd, "Least squares quantization in PCM", 1982, for [`even_out`].

use super::predicates::{in_circle, turn};
use crate::statistic::random::Pcg32;
use crate::structures::morton::hilbert_encode;

/// The third corner of each triangle outside of the hull. It is infinitely far away.
///
/// With these triangles, every side has a triangle on both sides, and a point outside goes in
/// like all others. Shewchuk calls them ghost triangles.
const FAR: u32 = u32::MAX;

/// A coordinate is not finite, or so large or small that the products of four of them do not fit
/// into an `f64`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutOfRange(pub f64);

impl std::fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "a coordinate must be 0 or between 1e-60 and 1e60: {}",
            self.0
        )
    }
}

impl std::error::Error for OutOfRange {}

/// Triangles between points, with the neighbors of each one.
///
/// A triangle is three sides in a row, counterclockwise. Side `s` starts at the point `starts[s]`
/// and ends where the next side of the same triangle starts.
#[derive(Debug, Clone, Default)]
pub struct Triangulation {
    points: Vec<[f64; 2]>,
    /// For each point, the first one at the same place. Only that one gets triangles.
    same: Vec<u32>,
    starts: Vec<u32>,
    /// The same side, seen from the triangle on the other side of it.
    twins: Vec<u32>,
    /// All points so far in their order along the line, as long as they are on one.
    line: Vec<u32>,
    /// The triangles around the last point.
    fan: Vec<u32>,
    /// The sides around the hole, and the ones to look at next. They are here to use them again.
    border: Vec<u32>,
    open: Vec<u32>,
    /// Sides that may break the rule. Only for [`flip_next`](Self::flip_next).
    doubtful: Vec<u32>,
}

/// The next side of the same triangle.
#[inline]
const fn next(side: u32) -> u32 {
    if side % 3 == 2 { side - 2 } else { side + 1 }
}

/// The side before it in the same triangle.
#[inline]
const fn last(side: u32) -> u32 {
    if side.is_multiple_of(3) {
        side + 2
    } else {
        side - 1
    }
}

impl Triangulation {
    /// The Delaunay triangulation of all points.
    ///
    /// It takes about n · log n steps to sort the points, and then about the same time for each one.
    ///
    /// # Errors
    ///
    /// If a coordinate is not finite, or too large or small to compute without rounding.
    ///
    /// # Panics
    ///
    /// If there are more than a billion points.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::delaunay::Triangulation;
    ///
    /// let points = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0], [2.0, 1.0]];
    /// let triangulation = Triangulation::new(&points)?;
    /// // The point in the middle is connected to the four others.
    /// assert_eq!(triangulation.triangles().count(), 4);
    /// assert!(triangulation.triangles().all(|corners| corners.contains(&4)));
    /// # Ok::<(), algorithms::shapes::delaunay::OutOfRange>(())
    /// ```
    pub fn new(points: &[[f64; 2]]) -> Result<Self, OutOfRange> {
        let mut out = Self::with_points(points)?;
        for i in good_order(points) {
            out.connect(i, true);
        }
        Ok(out)
    }

    /// Triangles without the rule: from left to right, each point connects to all that it sees.
    ///
    /// The result has many thin triangles. [`flip_next`](Self::flip_next) repairs them.
    ///
    /// # Errors
    ///
    /// Like [`new`](Self::new).
    pub fn from_left_to_right(points: &[[f64; 2]]) -> Result<Self, OutOfRange> {
        let mut out = Self::with_points(points)?;
        let mut order: Vec<u32> = (0..points.len() as u32).collect();
        order.sort_unstable_by(|&a, &b| compare(points[a as usize], points[b as usize]));
        let mut before = None;
        for i in order {
            match before {
                Some(first) if out.at(first) == out.at(i) => out.same[i as usize] = first,
                _ => {
                    out.connect(i, false);
                    before = Some(i);
                }
            }
        }
        out.doubtful = (0..out.starts.len() as u32).rev().collect();
        Ok(out)
    }

    fn with_points(points: &[[f64; 2]]) -> Result<Self, OutOfRange> {
        assert!(points.len() < 1 << 30, "too many points");
        points.iter().try_for_each(|&point| check(point))?;
        Ok(Self {
            points: points.to_vec(),
            same: (0..points.len() as u32).collect(),
            starts: Vec::with_capacity(6 * points.len()),
            twins: Vec::with_capacity(6 * points.len()),
            ..Self::default()
        })
    }

    /// Adds one point, and returns the number of the first point at this place. This is a new
    /// number if nothing was there before.
    ///
    /// # Errors
    ///
    /// Like [`new`](Self::new).
    pub fn insert(&mut self, point: [f64; 2]) -> Result<usize, OutOfRange> {
        check(point)?;
        let i = self.points.len() as u32;
        self.points.push(point);
        self.same.push(i);
        self.connect(i, true);
        Ok(self.same[i as usize] as usize)
    }

    /// All points, also the ones without a triangle of their own.
    #[must_use]
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// The three corners of each triangle, counterclockwise. Empty if all points are on one line.
    pub fn triangles(&self) -> impl Iterator<Item = [usize; 3]> {
        let all = self.starts.as_chunks::<3>().0.iter();
        all.filter(|corners| !corners.contains(&FAR))
            .map(|corners| corners.map(|i| i as usize))
    }

    /// The points on the border of all triangles, counterclockwise. Points on a straight piece of
    /// the border belong to it.
    #[must_use]
    pub fn hull(&self) -> Vec<usize> {
        let Some(first) = self.starts.iter().position(|&i| i == FAR) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut side = first as u32;
        loop {
            // Around the point far away, from one triangle outside to the next.
            out.push(self.starts[last(side) as usize] as usize);
            side = next(self.twins[side as usize]);
            if side == first as u32 {
                return out;
            }
        }
    }

    /// The triangles on the way to a place, from the last point on. A place that is inside of the
    /// hull is in the last one.
    #[must_use]
    pub fn way_to(&self, place: [f64; 2]) -> Vec<[usize; 3]> {
        let mut way = Vec::new();
        self.walk(place, |triangle| {
            let corners = self.corners(triangle);
            if !corners.contains(&FAR) {
                way.push(corners.map(|i| i as usize));
            }
        });
        way
    }

    /// The triangles with a circle that contains this place. They go if a point is added there.
    #[must_use]
    pub fn around(&self, place: [f64; 2]) -> Vec<[usize; 3]> {
        let inside = |&[a, b, c]: &[usize; 3]| {
            in_circle(self.points[a], self.points[b], self.points[c], place) > 0.0
        };
        self.triangles().filter(inside).collect()
    }

    /// The smallest angle of all triangles in radians, or `None` if there is no triangle.
    #[must_use]
    pub fn smallest_angle(&self) -> Option<f64> {
        let angles = |t: [usize; 3]| angles(t.map(|i| self.points[i]));
        let all = self.triangles().flat_map(angles);
        all.min_by(f64::total_cmp)
    }

    fn corners(&self, triangle: u32) -> [u32; 3] {
        [0, 1, 2].map(|k| self.starts[(3 * triangle + k) as usize])
    }

    fn at(&self, i: u32) -> [f64; 2] {
        self.points[i as usize]
    }

    /// Connects a point to the triangles, or without `rule` only to the ones outside.
    fn connect(&mut self, i: u32, rule: bool) {
        let point = self.at(i);
        if self.starts.is_empty() {
            self.connect_first(i, rule);
            return;
        }
        let start = if rule {
            self.walk(point, |_| ())
        } else {
            // The points come from left to right, so the last one sees the new one. Only the rest
            // of a line at the start can be in the way.
            let mut near = self
                .fan
                .iter()
                .copied()
                .chain(0..self.starts.len() as u32 / 3);
            let seen = near.find(|&triangle| self.goes(triangle, point, rule));
            seen.expect("a point outside sees a side")
        };
        if let Some(&first) = self
            .corners(start)
            .iter()
            .find(|&&c| c != FAR && self.at(c) == point)
        {
            self.same[i as usize] = first;
            return;
        }

        self.dig(start, point, rule);
        self.fill(i);
    }

    /// Waits until there are three points that are not on one line.
    fn connect_first(&mut self, i: u32, rule: bool) {
        let point = self.at(i);
        let place = match self.line.binary_search_by(|&j| compare(self.at(j), point)) {
            Ok(place) => return self.same[i as usize] = self.line[place],
            Err(place) => place,
        };
        let side = match *self.line {
            [a, b, ..] => turn(self.at(a), self.at(b), point),
            _ => 0.0,
        };
        if side == 0.0 {
            return self.line.insert(place, i);
        }
        let line = std::mem::take(&mut self.line);
        let [a, b] = if side > 0.0 {
            [line[0], line[1]]
        } else {
            [line[1], line[0]]
        };
        // One triangle, and one outside of each of its sides.
        self.starts = vec![a, b, i, b, a, FAR, i, b, FAR, a, i, FAR];
        self.twins = vec![3, 6, 9, 0, 11, 7, 1, 5, 10, 2, 8, 4];
        self.fan = vec![0, 1, 2, 3];
        for &other in &line[2..] {
            self.connect(other, rule);
        }
    }

    /// Walks through the triangles towards a place: always across a side that has the place on
    /// its other side. Ends in the triangle with the place, or outside.
    ///
    /// This never goes around in circles if all triangles follow the rule.
    fn walk(&self, place: [f64; 2], mut visit: impl FnMut(u32)) -> u32 {
        let Some(&fan) = self.fan.last() else {
            return 0;
        };
        // From a triangle outside, first go in.
        let far = (3 * fan..3 * fan + 3).find(|&side| self.starts[side as usize] == FAR);
        let mut triangle = far.map_or(fan, |side| self.twins[next(side) as usize] / 3);
        loop {
            visit(triangle);
            let [a, b, c] = self.corners(triangle);
            if a == FAR || b == FAR || c == FAR {
                return triangle;
            }
            let [a, b, c] = [a, b, c].map(|i| self.at(i));
            let side = if turn(a, b, place) < 0.0 {
                0
            } else if turn(b, c, place) < 0.0 {
                1
            } else if turn(c, a, place) < 0.0 {
                2
            } else {
                return triangle;
            };
            triangle = self.twins[(3 * triangle + side) as usize] / 3;
        }
    }

    /// Whether a triangle has to go when this point comes.
    fn goes(&self, triangle: u32, point: [f64; 2], rule: bool) -> bool {
        let corners = self.corners(triangle);
        let Some(far) = corners.iter().position(|&i| i == FAR) else {
            let [a, b, c] = corners.map(|i| self.at(i));
            return rule && in_circle(a, b, c, point) > 0.0;
        };
        // The circle through a point far away is a straight line. Everything outside of the hull
        // is in it, and the side itself without its ends.
        let [a, b] = [1, 2].map(|k| self.at(corners[(far + k) % 3]));
        let side = turn(a, b, point);
        side > 0.0 || (side == 0.0 && between(a, b, point))
    }

    /// Finds the triangles that go, from the first one on, and collects the border of the hole.
    ///
    /// The hole has no point inside, so the search never meets a triangle twice, and the border
    /// comes in the right order.
    fn dig(&mut self, first: u32, point: [f64; 2], rule: bool) {
        self.fan.clear();
        self.border.clear();
        self.fan.push(first);
        self.open.extend([3 * first + 2, 3 * first + 1, 3 * first]);
        while let Some(side) = self.open.pop() {
            let beyond = self.twins[side as usize];
            if self.goes(beyond / 3, point, rule) {
                self.fan.push(beyond / 3);
                self.open.extend([last(beyond), next(beyond)]);
            } else {
                self.border.push(beyond);
            }
        }
    }

    /// Connects each side of the border to the new point.
    ///
    /// There are always two more new triangles than old ones, so the old places are used again.
    fn fill(&mut self, i: u32) {
        let count = self.starts.len() as u32 / 3;
        self.fan.extend([count, count + 1]);
        self.starts.resize(self.starts.len() + 6, 0);
        self.twins.resize(self.twins.len() + 6, 0);
        debug_assert_eq!(self.fan.len(), self.border.len());
        let mut before = 3 * self.fan[self.fan.len() - 1] + 1;
        for (&triangle, &beyond) in self.fan.iter().zip(&self.border) {
            let side = 3 * triangle;
            let (from, to) = (
                self.starts[next(beyond) as usize],
                self.starts[beyond as usize],
            );
            for (k, start) in [from, to, i].into_iter().enumerate() {
                self.starts[side as usize + k] = start;
            }
            self.twins[side as usize] = beyond;
            self.twins[beyond as usize] = side;
            self.twins[side as usize + 2] = before;
            self.twins[before as usize] = side + 2;
            before = side + 1;
        }
    }

    /// Looks for a side that breaks the rule, and turns it: its two triangles are a shape with
    /// four corners, and the side goes through the other two of them now.
    ///
    /// Returns the four corners, with the new side between the first and the third. `None` means
    /// that all triangles are Delaunay triangles (Lawson, 1977). Each flip makes the smallest of
    /// the six angles larger.
    pub fn flip_next(&mut self) -> Option<[usize; 4]> {
        while let Some(side) = self.doubtful.pop() {
            let twin = self.twins[side as usize];
            let [a, b, c] = [side, next(side), last(side)].map(|s| self.starts[s as usize]);
            let d = self.starts[last(twin) as usize];
            if [a, b, c, d].contains(&FAR)
                || in_circle(self.at(a), self.at(b), self.at(c), self.at(d)) <= 0.0
            {
                continue;
            }
            // The triangles abc and bad become dbc and cad. Two sides move to the other triangle.
            let (from_c, from_d) = (last(side), last(twin));
            self.starts[side as usize] = d;
            self.starts[twin as usize] = c;
            self.pair(side, self.twins[from_d as usize]);
            self.pair(twin, self.twins[from_c as usize]);
            self.pair(from_c, from_d);
            self.doubtful.extend([side, next(side), twin, next(twin)]);
            return Some([c, a, d, b].map(|i| i as usize));
        }
        None
    }

    fn pair(&mut self, side: u32, twin: u32) {
        self.twins[side as usize] = twin;
        self.twins[twin as usize] = side;
    }

    /// The Voronoi cell of each point: the part of a rectangle that is nearer to it than to all
    /// others, as a polygon.
    ///
    /// Only the neighbors in the triangulation can touch a cell, so only they cut it. If the cells
    /// of two points have a side in common, the two points are neighbors.
    #[must_use]
    pub fn cells(&self, low: [f64; 2], high: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
        let mut out = vec![Vec::new(); self.points.len()];
        let mut cut = Vec::new();
        let mut trim = |cell: &mut Vec<[f64; 2]>, own: u32, other: u32| {
            if cell.is_empty() {
                *cell = vec![low, [high[0], low[1]], high, [low[0], high[1]]];
            }
            nearer(cell, &mut cut, self.at(own), self.at(other));
        };
        for (side, &start) in self.starts.iter().enumerate() {
            let end = self.starts[next(side as u32) as usize];
            if start != FAR && end != FAR {
                trim(&mut out[start as usize], start, end);
            }
        }
        if self.starts.is_empty() {
            if let [only] = *self.line {
                trim(&mut out[only as usize], only, only);
            }
            for pair in self.line.windows(2) {
                trim(&mut out[pair[0] as usize], pair[0], pair[1]);
                trim(&mut out[pair[1] as usize], pair[1], pair[0]);
            }
        }
        for (i, &first) in self.same.iter().enumerate() {
            if first != i as u32 {
                out[i] = out[first as usize].clone();
            }
        }
        out
    }
}

/// Keeps the part of a convex polygon that is nearer to `own` than to `other`.
fn nearer(cell: &mut Vec<[f64; 2]>, cut: &mut Vec<[f64; 2]>, own: [f64; 2], other: [f64; 2]) {
    let normal = [other[0] - own[0], other[1] - own[1]];
    let middle = [0.5 * (other[0] + own[0]), 0.5 * (other[1] + own[1])];
    let beyond = |p: [f64; 2]| normal[0] * (p[0] - middle[0]) + normal[1] * (p[1] - middle[1]);
    cut.clear();
    let Some(&end) = cell.last() else { return };
    let mut from = (end, beyond(end));
    for to in cell.iter().map(|&p| (p, beyond(p))) {
        if (from.1 <= 0.0) != (to.1 <= 0.0) {
            let t = from.1 / (from.1 - to.1);
            cut.push([0, 1].map(|k| from.0[k] + t * (to.0[k] - from.0[k])));
        }
        if to.1 <= 0.0 {
            cut.push(to.0);
        }
        from = to;
    }
    std::mem::swap(cell, cut);
}

/// One step of Lloyd's method: every point moves to the middle of its Voronoi cell.
///
/// After some steps, the points are spread evenly, and most cells away from the border of the
/// rectangle have six sides.
///
/// # Errors
///
/// Like [`Triangulation::new`].
pub fn even_out(
    points: &[[f64; 2]],
    low: [f64; 2],
    high: [f64; 2],
) -> Result<Vec<[f64; 2]>, OutOfRange> {
    let cells = Triangulation::new(points)?.cells(low, high);
    let pairs = cells.iter().zip(points);
    Ok(pairs
        .map(|(cell, &point)| area_and_middle(cell).map_or(point, |(_, middle)| middle))
        .collect())
}

/// The area of a polygon and the point where it would balance on a needle. `None` if it is flat.
#[must_use]
pub fn area_and_middle(polygon: &[[f64; 2]]) -> Option<(f64, [f64; 2])> {
    let &origin = polygon.first()?;
    let mut twice = 0.0;
    let mut sum = [0.0; 2];
    for pair in polygon.windows(2) {
        // One triangle for each side, from the first corner on.
        let [a, b] = [pair[0], pair[1]].map(|p| [p[0] - origin[0], p[1] - origin[1]]);
        let area = a[0] * b[1] - a[1] * b[0];
        twice += area;
        sum = [0, 1].map(|k| sum[k] + area * (a[k] + b[k]) / 3.0);
    }
    (twice > 0.0).then(|| (0.5 * twice, [0, 1].map(|k| origin[k] + sum[k] / twice)))
}

/// The middle and the radius of the circle through three points. It is infinitely large if they
/// are on one line.
#[must_use]
pub fn circle([a, b, c]: [[f64; 2]; 3]) -> ([f64; 2], f64) {
    let [bx, by] = [b[0] - a[0], b[1] - a[1]];
    let [cx, cy] = [c[0] - a[0], c[1] - a[1]];
    let twice = 2.0 * (bx * cy - by * cx);
    let [b2, c2] = [bx * bx + by * by, cx * cx + cy * cy];
    let to = [(cy * b2 - by * c2) / twice, (bx * c2 - cx * b2) / twice];
    ([a[0] + to[0], a[1] + to[1]], to[0].hypot(to[1]))
}

/// The volume between a triangle whose corners lie on the bowl z = x² + y², and the bowl below it.
///
/// The Delaunay triangles have the smallest sum of all ways to connect the points, because each flip
/// pushes the sheet of triangles down.
#[must_use]
pub fn above_bowl([a, b, c]: [[f64; 2]; 3]) -> f64 {
    let [[ux, uy], [vx, vy], [wx, wy]] =
        [(a, b), (a, c), (b, c)].map(|(p, q)| [q[0] - p[0], q[1] - p[1]]);
    let area = 0.5 * (ux * vy - uy * vx).abs();
    area / 12.0 * (ux * ux + uy * uy + vx * vx + vy * vy + wx * wx + wy * wy)
}

/// The three angles of a triangle in radians.
#[must_use]
pub fn angles(corners: [[f64; 2]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| {
        let [a, b, c] = [0, 1, 2].map(|k| corners[(i + k) % 3]);
        let [bx, by, cx, cy] = [b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]];
        (bx * cy - by * cx).abs().atan2(bx * cx + by * cy)
    })
}

/// Whether a point on the line through `a` and `b` is between them.
fn between(a: [f64; 2], b: [f64; 2], point: [f64; 2]) -> bool {
    let axis = usize::from(a[0] == b[0]);
    let [low, high] = [a[axis].min(b[axis]), a[axis].max(b[axis])];
    low < point[axis] && point[axis] < high
}

/// From left to right, and from bottom to top if they are above each other.
fn compare(a: [f64; 2], b: [f64; 2]) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
}

fn check(point: [f64; 2]) -> Result<(), OutOfRange> {
    let fine = |x: f64| x == 0.0 || (1e-60..=1e60).contains(&x.abs());
    match point.into_iter().find(|&x| !fine(x)) {
        Some(x) => Err(OutOfRange(x)),
        None => Ok(()),
    }
}

/// A good order for the points, as their numbers: each one is close to the last, and still many
/// first points are far apart.
///
/// Half of the points, chosen at random, come in the last round, half of the rest in the round
/// before, and so on (Amenta, Choi and Rote, 2003). Each round follows a Hilbert curve, forwards
/// and backwards in turn. Without the random rounds, there are points where each new one replaces
/// a large part of all triangles, such as a row next to a column.
#[must_use]
pub fn good_order(points: &[[f64; 2]]) -> Vec<u32> {
    const BITS: u32 = 16;
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for point in points {
        for k in 0..2 {
            low[k] = low[k].min(point[k]);
            high[k] = high[k].max(point[k]);
        }
    }
    let scale = f64::from((1_u32 << BITS) - 1) / (high[0] - low[0]).max(high[1] - low[1]);
    let mut random = Pcg32::new(1);
    let rounds = points.len().max(1).ilog2();
    let place = |(p, i): (&[f64; 2], u32)| {
        let [x, y] = [0, 1].map(|k| ((p[k] - low[k]) * scale) as u32);
        let along = hilbert_encode(x, y, BITS);
        // Heads in a row when tossing a coin.
        let earlier = random.next_u32().trailing_ones().min(rounds);
        let backwards = earlier % 2 == 1;
        (
            rounds - earlier,
            if backwards { u64::MAX - along } else { along },
            i,
        )
    };
    let mut order: Vec<_> = points.iter().zip(0..).map(place).collect();
    order.sort_unstable();
    order.into_iter().map(|(_, _, i)| i).collect()
}
