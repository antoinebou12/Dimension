//! B-spline curves and surfaces, with weights (NURBS).
//!
//! A few control points pull on a smooth curve. Each point has a hat function that says how strong it
//! pulls at a place of the curve, and the hats always add up to 1. A hat covers only a few pieces of
//! the curve, so moving one point changes the shape nearby and leaves the rest alone. A surface does
//! the same in two directions with a net of points: its hats are products of two hats of curves.
//!
//! One point of a curve costs O(p²) for the degree p, no matter how many control points there are.
//! The formulas follow Piegl and Tiller, *The NURBS Book* (1997): the hats are algorithm A2.2, new
//! knots are algorithm A5.1 by Boehm (1980), and round shapes come from chapters 7 and 8.

use std::error::Error;
use std::f64::consts::FRAC_1_SQRT_2;
use std::fmt;

/// The highest degree. Drawing programs rarely use more than 3 or 5.
pub const MOST: usize = 7;

/// Room for the values of all hats that are not zero at one place.
pub type Values = [f64; MOST + 1];

/// A control point: x, y, z and its weight.
pub type Point = [f64; 4];

/// Why a curve or a surface is not possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplineError {
    /// The degree is 0 or higher than [`MOST`].
    Degree,
    /// There are fewer points than the degree plus 1, or their number does not fit the knots.
    Count,
    /// The knots go down somewhere, are not finite, or too many of them are equal.
    Knots,
    /// A coordinate is not finite, or a weight is not positive.
    Point,
}

impl fmt::Display for SplineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Degree => "the degree must be from 1 to 7",
            Self::Count => "the number of points does not fit the degree and the knots",
            Self::Knots => "the knots must not go down, and only a few may be equal",
            Self::Point => "coordinates must be finite and weights positive",
        })
    }
}

impl Error for SplineError {}

/// The hat functions of a B-spline, one for each control point.
///
/// The knots are the places where one piece of the curve ends and the next one begins. A hat of
/// degree p covers p + 1 gaps between knots.
#[derive(Debug, Clone, PartialEq)]
pub struct Basis {
    degree: usize,
    knots: Vec<f64>,
}

impl Basis {
    /// Hats for any knots. There is one hat for every knot, except for the last `degree` + 1 of them.
    ///
    /// # Errors
    ///
    /// Knots must not go down. Inside, at most `degree` of them may be equal, because with more the
    /// curve would tear.
    pub fn new(degree: usize, knots: Vec<f64>) -> Result<Self, SplineError> {
        if !(1..=MOST).contains(&degree) {
            return Err(SplineError::Degree);
        }
        if knots.len() < 2 * (degree + 1) {
            return Err(SplineError::Count);
        }
        let count = knots.len() - degree - 1;
        let sorted = knots.windows(2).all(|pair| pair[0] <= pair[1]);
        let finite = knots.iter().all(|knot| knot.is_finite());
        let whole = (1..count).all(|i| knots[i] < knots[i + degree]);
        if !(sorted && finite && whole && knots[degree] < knots[count]) {
            return Err(SplineError::Knots);
        }
        Ok(Self { degree, knots })
    }

    /// Hats for a curve from the first to the last point: the knots at both ends count `degree` + 1
    /// times, and the others have equal distances. With `degree` + 1 points this is a Bézier curve.
    ///
    /// # Errors
    ///
    /// There must be more points than the degree.
    pub fn clamped(points: usize, degree: usize) -> Result<Self, SplineError> {
        let pieces = pieces(points, degree)?;
        let knot = |i: usize| (i.clamp(degree, points) - degree) as f64 / pieces as f64;
        Self::new(degree, (0..=points + degree).map(knot).collect())
    }

    /// Hats with equal distances between all knots. They all have the same shape, but the curve
    /// does not reach the first and the last point.
    ///
    /// # Errors
    ///
    /// There must be more points than the degree.
    pub fn even(points: usize, degree: usize) -> Result<Self, SplineError> {
        let pieces = pieces(points, degree)?;
        let knot = |i: usize| (i as f64 - degree as f64) / pieces as f64;
        Self::new(degree, (0..=points + degree).map(knot).collect())
    }

    /// Hats like [`clamped`](Self::clamped), but the knot in the middle counts `degree` times. There
    /// the curve goes through a control point, the one with the number `points` / 2, and may have a
    /// corner.
    ///
    /// With too few points for that, the hats are those of [`clamped`](Self::clamped).
    ///
    /// # Errors
    ///
    /// There must be more points than the degree.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::b_spline::{Basis, Curve};
    ///
    /// let points = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 5.0], [4.0, 0.0], [5.0, 0.0], [6.0, 0.0]];
    /// let points = points.map(|[x, y]| [x, y, 0.0, 1.0]).to_vec();
    /// let curve = Curve::new(Basis::with_corner(7, 3)?, points)?;
    /// assert_eq!(curve.at(0.5), [3.0, 5.0, 0.0]);
    /// # Ok::<(), algorithms::shapes::b_spline::SplineError>(())
    /// ```
    pub fn with_corner(points: usize, degree: usize) -> Result<Self, SplineError> {
        let mut basis = Self::clamped(points, degree)?;
        // The control point in the middle has the hat that starts `degree` knots before the corner.
        let first = points / 2 + 1;
        if !(degree + 1..points).contains(&first) || first + degree > points {
            return Ok(basis);
        }
        for (i, knot) in basis.knots.iter_mut().enumerate() {
            let place = if i < first {
                i.max(degree) - degree
            } else if i < first + degree {
                first - degree
            } else {
                i.min(points) + 1 - 2 * degree
            };
            *knot = place as f64;
        }
        let end = basis.knots[points];
        basis.knots.iter_mut().for_each(|knot| *knot /= end);
        Self::new(degree, basis.knots)
    }

    /// The degree of the polynomials between two knots.
    #[must_use]
    pub fn degree(&self) -> usize {
        self.degree
    }

    /// All knots.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// The number of hats, which is the number of control points.
    #[must_use]
    pub fn count(&self) -> usize {
        self.knots.len() - self.degree - 1
    }

    /// Where the curve begins and ends.
    #[must_use]
    pub fn domain(&self) -> [f64; 2] {
        [self.knots[self.degree], self.knots[self.count()]]
    }

    /// The part of the curve that a control point can move.
    ///
    /// # Panics
    ///
    /// Panics if there is no such point.
    #[must_use]
    pub fn reach(&self, point: usize) -> [f64; 2] {
        let [start, end] = self.domain();
        [
            self.knots[point].max(start),
            self.knots[point + self.degree + 1].min(end),
        ]
    }

    /// The gap between knots that holds the place `t` inside of the domain. It always has a width,
    /// because equal knots are skipped together. The last gap also holds the end of the curve.
    fn gap(&self, t: f64) -> usize {
        let inside = &self.knots[self.degree..self.count()];
        let end = self.knots[self.count()];
        self.degree + inside.partition_point(|&knot| knot <= t && knot < end) - 1
    }

    /// The hats that are not zero at `t`. Returns the number of the first one, and there are
    /// `degree` + 1 of them.
    #[must_use]
    pub fn values(&self, t: f64) -> (usize, Values) {
        let t = self.inside(t);
        let gap = self.gap(t);
        (gap - self.degree, self.raise(gap, t, self.degree))
    }

    /// Like [`Basis::values`], and how fast each hat changes.
    #[must_use]
    pub fn slopes(&self, t: f64) -> (usize, Values, Values) {
        let t = self.inside(t);
        let (p, gap) = (self.degree, self.gap(t));
        let lower = self.raise(gap, t, p - 1);
        let mut slopes = [0.0; MOST + 1];
        // The slope of a hat is the difference of two hats that are one degree lower.
        for k in 0..p {
            let i = gap - p + 1 + k;
            let part = p as f64 * lower[k] / (self.knots[i + p] - self.knots[i]);
            slopes[k] -= part;
            slopes[k + 1] += part;
        }
        (gap - p, self.raise(gap, t, p), slopes)
    }

    /// Places outside of the curve count as the nearest end.
    fn inside(&self, t: f64) -> f64 {
        let [start, end] = self.domain();
        t.clamp(start, end)
    }

    /// Starts with one box in the gap, and makes the hats one degree higher in each round. Every hat
    /// shares its value between two hats of the next degree, so that the sum stays 1.
    fn raise(&self, gap: usize, t: f64, degree: usize) -> Values {
        let mut values = [0.0; MOST + 1];
        values[0] = 1.0;
        for p in 1..=degree {
            let mut carried = 0.0;
            for k in 0..p {
                let (left, right) = (self.knots[gap + 1 + k - p], self.knots[gap + 1 + k]);
                let part = values[k] / (right - left);
                values[k] = carried + (right - t) * part;
                carried = (t - left) * part;
            }
            values[p] = carried;
        }
        values
    }
}

fn pieces(points: usize, degree: usize) -> Result<usize, SplineError> {
    if !(1..=MOST).contains(&degree) {
        return Err(SplineError::Degree);
    }
    if points <= degree {
        return Err(SplineError::Count);
    }
    Ok(points - degree)
}

/// Multiplies the position by the weight, so that sums work.
fn lift([x, y, z, w]: Point) -> Point {
    [x * w, y * w, z * w, w]
}

/// The opposite of [`lift`].
fn drop([x, y, z, w]: Point) -> Point {
    [x / w, y / w, z / w, w]
}

fn add(sum: &mut Point, point: Point, times: f64) {
    for (s, p) in sum.iter_mut().zip(point) {
        *s += times * p;
    }
}

fn check(points: &[Point]) -> Result<(), SplineError> {
    let good = |p: &Point| p.iter().all(|x| x.is_finite()) && p[3] > 0.0;
    if points.iter().all(good) {
        Ok(())
    } else {
        Err(SplineError::Point)
    }
}

/// How fast a point moves, from a lifted point and its slope (the quotient rule).
fn slope(at: Point, change: Point) -> [f64; 3] {
    [0, 1, 2].map(|i| (change[i] - at[i] / at[3] * change[3]) / at[3])
}

/// A curve in space.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    basis: Basis,
    points: Vec<Point>,
}

impl Curve {
    /// A curve from its hats and control points.
    ///
    /// # Errors
    ///
    /// There must be one point for each hat. Weights must be positive.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::b_spline::{Basis, Curve};
    ///
    /// let points = vec![[0.0, 0.0, 0.0, 1.0], [1.0, 2.0, 0.0, 1.0], [3.0, 2.0, 0.0, 1.0], [4.0, 0.0, 0.0, 1.0]];
    /// let curve = Curve::new(Basis::clamped(4, 2)?, points)?;
    /// assert_eq!(curve.at(0.0), [0.0, 0.0, 0.0]);
    /// assert_eq!(curve.at(0.5), [2.0, 2.0, 0.0]);
    /// # Ok::<(), algorithms::shapes::b_spline::SplineError>(())
    /// ```
    pub fn new(basis: Basis, points: Vec<Point>) -> Result<Self, SplineError> {
        if points.len() != basis.count() {
            return Err(SplineError::Count);
        }
        check(&points)?;
        Ok(Self { basis, points })
    }

    /// A circle with the radius 1 around the z axis, from nine points on a square.
    ///
    /// No curve without weights is an exact circle. Here the corners of the square weigh 1/√2.
    #[must_use]
    pub fn circle() -> Self {
        Self::ring(FRAC_1_SQRT_2)
    }

    /// Like [`Curve::circle`], with any positive weight for the corners. Only 1/√2 makes it round.
    ///
    /// # Panics
    ///
    /// Panics if the weight is not positive.
    #[must_use]
    pub fn ring(corner: f64) -> Self {
        assert!(corner > 0.0 && corner.is_finite());
        let points = SQUARE.iter().enumerate().map(|(i, &[x, y])| {
            let weight = if i % 2 == 1 { corner } else { 1.0 };
            [x, y, 0.0, weight]
        });
        Self {
            basis: Basis {
                degree: 2,
                knots: QUARTERS.to_vec(),
            },
            points: points.collect(),
        }
    }

    /// The hats.
    #[must_use]
    pub fn basis(&self) -> &Basis {
        &self.basis
    }

    /// The control points.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The place on the curve at `t`.
    #[must_use]
    pub fn at(&self, t: f64) -> [f64; 3] {
        let (first, values) = self.basis.values(t);
        let [x, y, z, _] = drop(self.sum(first, &values));
        [x, y, z]
    }

    /// How fast and in which direction the place moves when `t` grows.
    #[must_use]
    pub fn slope(&self, t: f64) -> [f64; 3] {
        let (first, values, slopes) = self.basis.slopes(t);
        slope(self.sum(first, &values), self.sum(first, &slopes))
    }

    fn sum(&self, first: usize, values: &Values) -> Point {
        let mut sum = [0.0; 4];
        for (&point, &value) in self.points[first..=first + self.basis.degree]
            .iter()
            .zip(values)
        {
            add(&mut sum, lift(point), value);
        }
        sum
    }

    /// Adds a knot at `t` and one control point, without any change of the curve.
    ///
    /// The new points cut the corners of the old ones, so they are closer to the curve.
    ///
    /// # Errors
    ///
    /// Fails if `t` is outside of the curve, or if there are as many knots as the degree already.
    pub fn insert(&mut self, t: f64) -> Result<(), SplineError> {
        let [start, end] = self.basis.domain();
        if !(start..=end).contains(&t) {
            return Err(SplineError::Knots);
        }
        let p = self.basis.degree;
        let after = self.basis.knots.partition_point(|&knot| knot <= t);
        let mut knots = self.basis.knots.clone();
        knots.insert(after, t);
        let basis = Basis::new(p, knots)?;

        let old = &self.basis.knots;
        let points = (0..=self.points.len()).map(|i| {
            if i + p < after {
                return self.points[i];
            }
            if i >= after || i == self.points.len() {
                return self.points[i - 1];
            }
            let part = (t - old[i]) / (old[i + p] - old[i]);
            let mut mixed = [0.0; 4];
            add(&mut mixed, lift(self.points[i]), part);
            add(&mut mixed, lift(self.points[i - 1]), 1.0 - part);
            drop(mixed)
        });
        self.points = points.collect();
        self.basis = basis;
        Ok(())
    }
}

const SQUARE: [[f64; 2]; 9] = [
    [1.0, 0.0],
    [1.0, 1.0],
    [0.0, 1.0],
    [-1.0, 1.0],
    [-1.0, 0.0],
    [-1.0, -1.0],
    [0.0, -1.0],
    [1.0, -1.0],
    [1.0, 0.0],
];

/// Two equal knots between the quarters of a circle: each quarter is a curve of its own.
const QUARTERS: [f64; 12] = [
    0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
];

/// A surface in space, over a net of control points.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    basis: [Basis; 2],
    points: Vec<Point>,
}

/// A place on a surface and the directions along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// The place itself.
    pub at: [f64; 3],
    /// How the place moves when `u` grows, and when `v` grows.
    pub along: [[f64; 3]; 2],
}

impl Spot {
    /// The direction away from the surface, with the length 1. It is zero where the surface has no
    /// clear direction, such as at the pole of a ball.
    #[must_use]
    pub fn normal(&self) -> [f64; 3] {
        let [a, b] = self.along;
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        if length > 1e-12 {
            n.map(|x| x / length)
        } else {
            [0.0; 3]
        }
    }
}

impl Surface {
    /// A surface from the hats for `u` and `v`, and a net of points. The points come row by row: all
    /// points along `u` for the first hat of `v`, then the next row.
    ///
    /// # Errors
    ///
    /// The number of points must be the product of both numbers of hats. Weights must be positive.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::shapes::b_spline::{Basis, Surface};
    ///
    /// // A net of 4 × 4 points, flat apart from one point in the middle.
    /// let mut net: Vec<_> = (0..16).map(|i| [(i % 4) as f64, 0.0, (i / 4) as f64, 1.0]).collect();
    /// net[5][1] = 1.0;
    /// let surface = Surface::new([Basis::clamped(4, 3)?, Basis::clamped(4, 3)?], net)?;
    /// // The point pulls with 3/8 in each direction, so the surface goes up by 9/64 of its height.
    /// assert_eq!(surface.at(0.5, 0.5)[1], 9.0 / 64.0);
    /// # Ok::<(), algorithms::shapes::b_spline::SplineError>(())
    /// ```
    pub fn new(basis: [Basis; 2], points: Vec<Point>) -> Result<Self, SplineError> {
        if points.len() != basis[0].count() * basis[1].count() {
            return Err(SplineError::Count);
        }
        check(&points)?;
        Ok(Self { basis, points })
    }

    /// Turns a curve around the y axis. `u` goes along the curve and `v` around the axis, in the
    /// direction from z to x.
    ///
    /// The `corner` weight is 1/√2 for a round shape, see [`Curve::ring`].
    ///
    /// # Panics
    ///
    /// Panics if the weight is not positive.
    #[must_use]
    pub fn revolve(profile: &Curve, corner: f64) -> Self {
        let ring = Curve::ring(corner);
        let mut points = Vec::with_capacity(ring.points.len() * profile.points.len());
        for &[a, b, _, turn] in &ring.points {
            for &[x, y, z, w] in &profile.points {
                // The corner of the square around the circle that this point runs on.
                points.push([x * a + z * b, y, z * a - x * b, w * turn]);
            }
        }
        Self {
            basis: [profile.basis.clone(), ring.basis],
            points,
        }
    }

    /// The hats for `u` and `v`.
    #[must_use]
    pub fn basis(&self) -> &[Basis; 2] {
        &self.basis
    }

    /// The control points, row by row.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Moves a control point, and changes its weight.
    ///
    /// # Errors
    ///
    /// Fails if the coordinates are not finite, the weight is not positive or there is no such point.
    pub fn set_point(&mut self, index: usize, point: Point) -> Result<(), SplineError> {
        check(&[point])?;
        *self.points.get_mut(index).ok_or(SplineError::Count)? = point;
        Ok(())
    }

    /// The place on the surface at `u` and `v`.
    #[must_use]
    pub fn at(&self, u: f64, v: f64) -> [f64; 3] {
        let ((i, a), (j, b)) = (self.basis[0].values(u), self.basis[1].values(v));
        let [x, y, z, _] = drop(self.sum([i, j], &a, &b));
        [x, y, z]
    }

    /// The place on the surface, and the directions along it.
    #[must_use]
    pub fn spot(&self, u: f64, v: f64) -> Spot {
        let (i, a, da) = self.basis[0].slopes(u);
        let (j, b, db) = self.basis[1].slopes(v);
        let at = self.sum([i, j], &a, &b);
        let [x, y, z, _] = drop(at);
        Spot {
            at: [x, y, z],
            along: [
                slope(at, self.sum([i, j], &da, &b)),
                slope(at, self.sum([i, j], &a, &db)),
            ],
        }
    }

    /// How strong a control point pulls at a place, from 0 to 1. For all points together this is 1.
    ///
    /// # Panics
    ///
    /// Panics if there is no such point.
    #[must_use]
    pub fn pull(&self, index: usize, u: f64, v: f64) -> f64 {
        let columns = self.basis[0].count();
        let ((i, a), (j, b)) = (self.basis[0].values(u), self.basis[1].values(v));
        let value = |first: usize, values: &Values, k: usize| match k.checked_sub(first) {
            Some(at) if at <= MOST => values[at],
            _ => 0.0,
        };
        let share = value(i, &a, index % columns) * value(j, &b, index / columns);
        share * self.points[index][3] / self.sum([i, j], &a, &b)[3]
    }

    fn sum(&self, [i, j]: [usize; 2], a: &Values, b: &Values) -> Point {
        let columns = self.basis[0].count();
        let mut sum = [0.0; 4];
        for (row, &b) in (j..=j + self.basis[1].degree).zip(b) {
            let start = row * columns + i;
            for (&point, &a) in self.points[start..=start + self.basis[0].degree]
                .iter()
                .zip(a)
            {
                add(&mut sum, lift(point), a * b);
            }
        }
        sum
    }
}
