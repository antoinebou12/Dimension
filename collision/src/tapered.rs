//! Solids of revolution: cylinders and capsules whose two ends may have different radii.
//!
//! Both are round about the line from `a` to `b`, so every question about them is answered in the
//! plane of a point and that line, with the height along the line and the distance from it.

use crate::vec3::{
    add, any_perpendicular, cross, dot, len, mul_add, neg, normalize_or, scale, sub, V3,
};
use crate::{Aabb, HalfSpace, Manifold, Support};

/// Part of the smallest size of a cylinder that its edges are rounded by.
///
/// Resting contacts overlap a little. With rounded edges the cores inside stay apart, so GJK finds
/// an exact normal and the slower and less exact EPA is only needed for deep overlaps.
const ROUNDING: f32 = 0.05;

/// Volume, center and inertia of a solid of revolution with density 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoundMass {
    /// Volume in m³.
    pub volume: f32,
    /// Distance of the center of mass from end `a`, along the axis.
    pub center: f32,
    /// Moment of inertia about the axis.
    pub along: f32,
    /// Moment of inertia about any line through the center of mass across the axis.
    pub across: f32,
}

/// The part between two heights, with its squared radius at each height.
type Piece<'a> = (f32, f32, &'a dyn Fn(f64) -> f64);

impl RoundMass {
    /// Adds up slices between the given heights. The squared radius is exact if it is a polynomial of
    /// degree 2, as for cones and balls, because three Gauss points are exact up to degree 5.
    fn of(pieces: &[Piece]) -> Self {
        use std::f64::consts::PI;
        let (mut volume, mut first, mut along, mut second) = (0.0, 0.0, 0.0, 0.0);
        for &(from, to, radius_sq) in pieces {
            let (from, to) = (f64::from(from), f64::from(to));
            let (middle, half) = (0.5 * (from + to), 0.5 * (to - from));
            let far = 0.6_f64.sqrt();
            for (place, weight) in [(-far, 5.0 / 9.0), (0.0, 8.0 / 9.0), (far, 5.0 / 9.0)] {
                let y = middle + half * place;
                let r2 = radius_sq(y).max(0.0);
                let slice = weight * half * PI * r2;
                volume += slice;
                first += slice * y;
                along += slice * 0.5 * r2;
                second += slice * (0.25 * r2 + y * y);
            }
        }
        if volume <= 0.0 {
            return Self::default();
        }
        let center = first / volume;
        Self {
            volume: volume as f32,
            center: center as f32,
            along: along as f32,
            across: (second - volume * center * center) as f32,
        }
    }
}

/// Height along the axis `a`–`b`, distance from it, and the unit vectors in both directions.
fn plane_of(p: V3, a: V3, axis: V3) -> (f32, f32, V3) {
    let d = sub(p, a);
    let y = dot(d, axis);
    let out = mul_add(d, axis, -y);
    let r = len(out);
    let radial = if r > 1e-9 {
        scale(out, 1.0 / r)
    } else {
        any_perpendicular(axis)
    };
    (y, r, radial)
}

/// Direction from the axis toward `dir`.
fn radial(dir: V3, axis: V3) -> V3 {
    let out = mul_add(dir, axis, -dot(dir, axis));
    if dot(out, out) > 1e-12 * dot(dir, dir) {
        normalize_or(out, [0.0; 3])
    } else {
        any_perpendicular(axis)
    }
}

/// Cylinder between two discs. Different radii make a cut cone, and a radius of 0 a sharp one.
///
/// # Examples
///
/// ```
/// use collision::Cylinder;
/// let can = Cylinder::new([0.0; 3], [0.0, 2.0, 0.0], 0.5, 0.5);
/// assert!((can.distance([1.5, 1.0, 0.0]) - 1.0).abs() < 1e-6);
/// assert_eq!(can.ray_intersect(&[3.0, 1.0, 0.0], &[-1.0, 0.0, 0.0]), Some(2.5));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    /// Center of the first disc.
    pub a: [f32; 3],
    /// Center of the second disc.
    pub b: [f32; 3],
    /// Radius of the first disc.
    pub radius_a: f32,
    /// Radius of the second disc.
    pub radius_b: f32,
}

impl Cylinder {
    /// Creates a cylinder from the centers and radii of its two discs.
    #[must_use]
    pub const fn new(a: [f32; 3], b: [f32; 3], radius_a: f32, radius_b: f32) -> Self {
        Self {
            a,
            b,
            radius_a,
            radius_b,
        }
    }

    fn axis(&self) -> (V3, f32) {
        let d = sub(self.b, self.a);
        (normalize_or(d, [0.0, 1.0, 0.0]), len(d))
    }

    /// Outward direction of the side in the plane of the axis: away from it, and along it.
    fn slope(&self, length: f32) -> [f32; 2] {
        let fall = self.radius_a - self.radius_b;
        let size = length.hypot(fall).max(1e-12);
        [length / size, fall / size]
    }

    /// Volume, center and inertia for density 1.
    #[must_use]
    pub fn mass(&self) -> RoundMass {
        let (_, length) = self.axis();
        let (ra, rb) = (f64::from(self.radius_a), f64::from(self.radius_b));
        let radius = |y: f64| ra + (rb - ra) * y / f64::from(length);
        RoundMass::of(&[(0.0, length, &|y| radius(y).powi(2))])
    }

    /// Smallest axis-aligned box around the cylinder.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let (u, _) = self.axis();
        let wide = u.map(|c| (1.0 - c * c).max(0.0).sqrt());
        let low = |k: usize| {
            (self.a[k] - wide[k] * self.radius_a).min(self.b[k] - wide[k] * self.radius_b)
        };
        let high = |k: usize| {
            (self.a[k] + wide[k] * self.radius_a).max(self.b[k] + wide[k] * self.radius_b)
        };
        Aabb::new([0, 1, 2].map(low), [0, 1, 2].map(high))
    }

    /// Distance from `p` to the surface, negative inside, and the outward normal there.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        let (axis, length) = self.axis();
        let (y, r, out) = plane_of(p, self.a, axis);
        let [away, along] = self.slope(length);
        let side = (r - self.radius_a) * away + y * along;
        let world = |n: [f32; 2]| add(scale(out, n[0]), scale(axis, n[1]));
        let flat = [
            (-y, [0.0, -1.0]),
            (y - length, [0.0, 1.0]),
            (side, [away, along]),
        ];
        let (depth, normal) = flat
            .into_iter()
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there are three sides");
        if depth <= 0.0 {
            return (depth, world(normal));
        }
        let corners = [
            [0.0, 0.0],
            [self.radius_a, 0.0],
            [self.radius_b, length],
            [0.0, length],
        ];
        let mut best = (f32::INFINITY, normal);
        for k in 0..3 {
            let (from, to) = (corners[k], corners[k + 1]);
            let d = [to[0] - from[0], to[1] - from[1]];
            let size = d[0] * d[0] + d[1] * d[1];
            let t = ((r - from[0]) * d[0] + (y - from[1]) * d[1]) / size.max(1e-12);
            let t = t.clamp(0.0, 1.0);
            let gap = [r - from[0] - t * d[0], y - from[1] - t * d[1]];
            let distance = gap[0].hypot(gap[1]);
            if distance < best.0 {
                let n = if distance > 1e-9 {
                    gap.map(|c| c / distance)
                } else {
                    normal
                };
                best = (distance, n);
            }
        }
        (best.0, world(best.1))
    }

    /// Signed distance from `p` to the surface.
    #[must_use]
    pub fn distance(&self, p: [f32; 3]) -> f32 {
        self.closest(p).0
    }

    /// Distance along `dir` at which a ray enters the cylinder.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<f32> {
        let (axis, length) = self.axis();
        let from = sub(*origin, self.a);
        let (y, dy) = (dot(from, axis), dot(*dir, axis));
        let (mut enter, mut leave) = (0.0_f32, f32::INFINITY);
        if dy == 0.0 {
            if y < 0.0 || y > length {
                return None;
            }
        } else {
            let (t0, t1) = (-y / dy, (length - y) / dy);
            enter = enter.max(t0.min(t1));
            leave = leave.min(t0.max(t1));
        }
        if enter > leave {
            return None;
        }
        // Inside of the endless cone: |o + t d|² ≤ (r + k (y + t dy))².
        let (o, d) = (mul_add(from, axis, -y), mul_add(*dir, axis, -dy));
        let k = (self.radius_b - self.radius_a) / length.max(1e-12);
        let (r, dr) = (self.radius_a + k * y, k * dy);
        let (qa, qb, qc) = (dot(d, d) - dr * dr, dot(o, d) - r * dr, dot(o, o) - r * r);
        let inside = |t: f32| qa * t * t + 2.0 * qb * t + qc <= 1e-6 * r.abs().max(1e-3);
        if inside(enter) {
            return Some(enter);
        }
        let roots = if qa.abs() < 1e-12 {
            [-qc / (2.0 * qb), f32::INFINITY]
        } else {
            let root = (qb * qb - qa * qc).max(0.0);
            if root == 0.0 && qb * qb < qa * qc {
                return None;
            }
            let root = root.sqrt();
            [(-qb - root) / qa, (-qb + root) / qa]
        };
        let hits = roots.into_iter().filter(|t| *t >= enter && *t <= leave);
        hits.min_by(f32::total_cmp)
    }

    /// Radius that the edges are rounded by for contacts.
    fn rounding(&self, length: f32) -> f32 {
        ROUNDING * self.radius_a.min(self.radius_b).min(0.5 * length)
    }

    /// Points where the cylinder may rest on something that it meets in the direction `dir`.
    fn rests(&self, dir: V3) -> [V3; 8] {
        let (axis, _) = self.axis();
        let out = radial(dir, axis);
        let side = cross(axis, out);
        let mut points = [[0.0; 3]; 8];
        for (i, (center, r)) in [(self.a, self.radius_a), (self.b, self.radius_b)]
            .into_iter()
            .enumerate()
        {
            let around = [out, side, neg(out), neg(side)];
            for (k, d) in around.into_iter().enumerate() {
                points[4 * i + k] = mul_add(center, d, r);
            }
        }
        points
    }
}

impl Support for Cylinder {
    fn support(&self, dir: V3) -> V3 {
        let (axis, length) = self.axis();
        let m = self.rounding(length);
        let k = (self.radius_b - self.radius_a) / length.max(1e-12);
        let inset = m * (1.0 + k * k).sqrt();
        let radius = |y: f32| (self.radius_a + k * y - inset).max(0.0);
        let out = radial(dir, axis);
        let end = |y: f32| mul_add(mul_add(self.a, axis, y), out, radius(y));
        let (p, q) = (end(m), end(length - m));
        if dot(p, dir) > dot(q, dir) {
            p
        } else {
            q
        }
    }

    fn margin(&self) -> f32 {
        self.rounding(self.axis().1)
    }
}

/// Capsule with a ball of its own size at each end: the convex hull of two balls.
///
/// # Examples
///
/// ```
/// use collision::TaperedCapsule;
/// let thigh = TaperedCapsule::new([0.0; 3], [0.0, 1.0, 0.0], 0.2, 0.1);
/// assert!((thigh.distance([0.0, 2.0, 0.0]) - 0.9).abs() < 1e-6);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaperedCapsule {
    /// Center of the first ball.
    pub a: [f32; 3],
    /// Center of the second ball.
    pub b: [f32; 3],
    /// Radius of the first ball.
    pub radius_a: f32,
    /// Radius of the second ball.
    pub radius_b: f32,
}

impl TaperedCapsule {
    /// Creates a capsule from the centers and radii of its two balls.
    ///
    /// If one ball contains the other one, only the larger one remains.
    #[must_use]
    pub fn new(a: [f32; 3], b: [f32; 3], radius_a: f32, radius_b: f32) -> Self {
        let length = len(sub(b, a));
        let (mut a, mut b, mut radius_a, mut radius_b) = (a, b, radius_a, radius_b);
        if radius_a - radius_b >= length {
            (b, radius_b) = (a, radius_a);
        } else if radius_b - radius_a >= length {
            (a, radius_a) = (b, radius_b);
        }
        Self {
            a,
            b,
            radius_a,
            radius_b,
        }
    }

    fn axis(&self) -> (V3, f32) {
        let d = sub(self.b, self.a);
        (normalize_or(d, [0.0, 1.0, 0.0]), len(d))
    }

    /// Outward direction of the side: away from the axis, and along it.
    fn slope(&self, length: f32) -> [f32; 2] {
        if length <= 1e-9 {
            return [1.0, 0.0];
        }
        let along = ((self.radius_a - self.radius_b) / length).clamp(-1.0, 1.0);
        [(1.0 - along * along).sqrt(), along]
    }

    /// Volume, center and inertia for density 1.
    #[must_use]
    pub fn mass(&self) -> RoundMass {
        let (_, length) = self.axis();
        let [away, along] = self.slope(length);
        let (from, to) = (self.radius_a * along, length + self.radius_b * along);
        let (ra, rb, end) = (
            f64::from(self.radius_a),
            f64::from(self.radius_b),
            f64::from(length),
        );
        let (wide_a, wide_b) = (ra * f64::from(away), rb * f64::from(away));
        let (y0, y1) = (f64::from(from), f64::from(to));
        let side = |y: f64| {
            let t = if y1 > y0 { (y - y0) / (y1 - y0) } else { 0.0 };
            (wide_a + (wide_b - wide_a) * t).powi(2)
        };
        RoundMass::of(&[
            (-self.radius_a, from, &|y| ra * ra - y * y),
            (from, to, &side),
            (to, length + self.radius_b, &|y| rb * rb - (y - end).powi(2)),
        ])
    }

    /// Smallest axis-aligned box around the capsule.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let low = |k: usize| (self.a[k] - self.radius_a).min(self.b[k] - self.radius_b);
        let high = |k: usize| (self.a[k] + self.radius_a).max(self.b[k] + self.radius_b);
        Aabb::new([0, 1, 2].map(low), [0, 1, 2].map(high))
    }

    /// Distance from `p` to the surface, negative inside, and the outward normal there.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        let (axis, length) = self.axis();
        let (y, r, out) = plane_of(p, self.a, axis);
        let [away, along] = self.slope(length);
        // Position along the side: before its start only ball A counts, after its end only ball B.
        let place = y * away - r * along;
        if place > 0.0 && place < length * away {
            let normal = add(scale(out, away), scale(axis, along));
            return (r * away + y * along - self.radius_a, normal);
        }
        let (center, radius) = if place <= 0.0 {
            (self.a, self.radius_a)
        } else {
            (self.b, self.radius_b)
        };
        let d = sub(p, center);
        (len(d) - radius, normalize_or(d, out))
    }

    /// Signed distance from `p` to the surface.
    #[must_use]
    pub fn distance(&self, p: [f32; 3]) -> f32 {
        self.closest(p).0
    }

    /// Distance along `dir` at which a ray enters the capsule.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<f32> {
        // The solid lies behind the plane at its closest point, so jumping to that plane never
        // goes too far, and like Newton's method it needs only a few jumps.
        let close = 1e-5 * self.radius_a.max(self.radius_b).max(1e-3);
        let mut t = 0.0;
        for _ in 0..64 {
            let (gap, normal) = self.closest(mul_add(*origin, *dir, t));
            if gap <= close {
                return Some(t);
            }
            let speed = -dot(normal, *dir);
            if speed <= 0.0 {
                return None;
            }
            t += gap / speed;
            if !t.is_finite() {
                return None;
            }
        }
        None
    }
}

impl Support for TaperedCapsule {
    fn support(&self, dir: V3) -> V3 {
        let (n, m) = (normalize_or(dir, [0.0, 1.0, 0.0]), self.margin());
        let p = mul_add(self.a, n, self.radius_a - m);
        let q = mul_add(self.b, n, self.radius_b - m);
        if dot(p, n) > dot(q, n) {
            p
        } else {
            q
        }
    }

    fn margin(&self) -> f32 {
        self.radius_a.min(self.radius_b)
    }
}

/// Contact between a cylinder and everything behind a plane.
#[must_use]
pub fn cylinder_half_space(a: &Cylinder, b: &HalfSpace, margin: f32) -> Option<Manifold> {
    let down = neg(b.normal);
    let mut hits = [([0.0; 3], 0.0); 8];
    let mut count = 0;
    for p in a.rests(down) {
        let gap = b.signed_distance(p);
        if gap <= margin {
            hits[count] = (p, gap);
            count += 1;
        }
    }
    Manifold::reduce(down, &hits[..count])
}

/// Contact between a tapered capsule and everything behind a plane.
#[must_use]
pub fn tapered_capsule_half_space(
    a: &TaperedCapsule,
    b: &HalfSpace,
    margin: f32,
) -> Option<Manifold> {
    let down = neg(b.normal);
    let ends = [(a.a, a.radius_a), (a.b, a.radius_b)];
    let hits = ends.map(|(c, r)| (mul_add(c, down, r), b.signed_distance(c) - r));
    let hits: Vec<(V3, f32)> = hits.into_iter().filter(|(_, gap)| *gap <= margin).collect();
    Manifold::reduce(down, &hits)
}
