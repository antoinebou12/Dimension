//! Contact patches between any two convex shapes.
//!
//! GJK and EPA give one point and the normal. That is enough for a ball, but a cylinder that stands
//! on one point falls over. So each shape also names the part of its surface that looks along the
//! normal, its [`Side`]: a flat face, an edge or a point. If one of the two is a face, the other one
//! is clipped against it, and what is left is the patch.

use crate::gjk::convex_contact;
use crate::vec3::{any_perpendicular, col, cross, dot, len, mul_add, neg, normalize_or, sub, V3};
use crate::{Capsule, Cylinder, Manifold, Obb, PlacedPolyhedron, Sphere, Support, TaperedCapsule};

/// How closely the contact normal must follow the normal of a face to rest on it (cosine).
const FLAT: f32 = 0.995;
/// The same for the side of a round shape and for the face that gets clipped. Points that are too
/// far away are dropped later, so this can be generous.
const LEANING: f32 = 0.9;

/// The part of a surface that looks in one direction: a polygon, two ends of an edge or a point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    /// Corners, counter-clockwise from outside if there are three or more.
    pub points: Vec<[f32; 3]>,
    /// Outward normal of a flat face.
    pub normal: Option<[f32; 3]>,
}

impl Side {
    fn point(p: V3) -> Self {
        Self {
            points: vec![p],
            normal: None,
        }
    }

    fn edge(p: V3, q: V3) -> Self {
        Self {
            points: vec![p, q],
            normal: None,
        }
    }

    pub(crate) fn face(points: Vec<V3>, normal: V3) -> Self {
        Self {
            points,
            normal: Some(normal),
        }
    }
}

/// A convex shape that can say what part of its surface looks in a direction.
pub trait Patch: Support {
    /// The face, edge or point of the surface that is farthest along the unit vector `dir`.
    fn side(&self, dir: [f32; 3]) -> Side;
}

impl<T: Support + ?Sized> Support for &T {
    fn support(&self, dir: V3) -> V3 {
        (**self).support(dir)
    }
    fn margin(&self) -> f32 {
        (**self).margin()
    }
}

impl<T: Patch + ?Sized> Patch for &T {
    fn side(&self, dir: V3) -> Side {
        (**self).side(dir)
    }
}

impl Patch for Sphere {
    fn side(&self, dir: V3) -> Side {
        Side::point(mul_add(self.center, dir, self.radius))
    }
}

impl Patch for Capsule {
    fn side(&self, dir: V3) -> Side {
        let along = dot(normalize_or(sub(self.b, self.a), dir), dir);
        let at = |p: V3| mul_add(p, dir, self.radius);
        if along.abs() < 1.0 - LEANING {
            Side::edge(at(self.a), at(self.b))
        } else {
            Side::point(at(self.support(dir)))
        }
    }
}

impl Patch for TaperedCapsule {
    fn side(&self, dir: V3) -> Side {
        let axis = sub(self.b, self.a);
        let length = len(axis);
        let at = |p: V3, r: f32| mul_add(p, dir, r);
        let lean = (self.radius_a - self.radius_b) / length.max(1e-9);
        if length > 1e-9 && (dot(axis, dir) / length - lean).abs() < 1.0 - LEANING {
            return Side::edge(at(self.a, self.radius_a), at(self.b, self.radius_b));
        }
        Side::point(at(self.support(dir), self.margin()))
    }
}

impl Patch for Cylinder {
    fn side(&self, dir: V3) -> Side {
        let axis = normalize_or(sub(self.b, self.a), [0.0, 1.0, 0.0]);
        let along = dot(axis, dir);
        if along.abs() > LEANING {
            let (center, radius, out) = if along > 0.0 {
                (self.b, self.radius_b, axis)
            } else {
                (self.a, self.radius_a, neg(axis))
            };
            if radius > 0.0 {
                // The first corner is the lowest one, so that a cylinder that tips over turns
                // about the right place.
                let flat = mul_add(dir, out, -dot(dir, out));
                let u = normalize_or(flat, any_perpendicular(out));
                let v = cross(out, u);
                let corner = |k: usize| {
                    let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    mul_add(mul_add(center, u, radius * cos), v, radius * sin)
                };
                return Side::face((0..8).map(corner).collect(), out);
            }
        }
        let out = normalize_or(mul_add(dir, axis, -along), any_perpendicular(axis));
        let (p, q) = (
            mul_add(self.a, out, self.radius_a),
            mul_add(self.b, out, self.radius_b),
        );
        let slope = normalize_or(sub(q, p), axis);
        if dot(slope, dir).abs() < 1.0 - LEANING {
            Side::edge(p, q)
        } else if dot(p, dir) > dot(q, dir) {
            Side::point(p)
        } else {
            Side::point(q)
        }
    }
}

impl Patch for Obb {
    fn side(&self, dir: V3) -> Side {
        let axes = [0, 1, 2].map(|i| col(&self.rotation, i));
        let k = (0..3)
            .max_by(|&i, &j| dot(axes[i], dir).abs().total_cmp(&dot(axes[j], dir).abs()))
            .expect("a box has three axes");
        let sign = if dot(axes[k], dir) < 0.0 { -1.0 } else { 1.0 };
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let h = self.half_extents;
        let middle = mul_add(self.center, axes[k], sign * h[k]);
        let corner = |[a, b]: [f32; 2]| {
            let p = mul_add(middle, axes[i], a * h[i]);
            mul_add(p, axes[j], sign * b * h[j])
        };
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(corner);
        Side::face(corners.to_vec(), axes[k].map(|c| c * sign))
    }
}

impl Patch for PlacedPolyhedron {
    fn side(&self, dir: V3) -> Side {
        let local = std::array::from_fn(|i| dot(col(&self.rotation, i), dir));
        let face = self
            .solid
            .faces()
            .max_by(|a, b| dot(a.plane.normal, local).total_cmp(&dot(b.plane.normal, local)))
            .expect("a solid has faces");
        let corners = face.corners.iter();
        let world = |v: &u32| self.to_world(self.solid.vertices()[*v as usize]);
        let normal = sub(self.to_world(face.plane.normal), self.center);
        Side::face(corners.map(world).collect(), normal)
    }
}

/// Cuts off everything beyond the sides of the polygon `face` (Sutherland–Hodgman).
///
/// `points` may be a polygon, an edge or a single point.
pub(crate) fn clip(points: &mut Vec<V3>, face: &[V3], normal: V3) {
    let mut out = Vec::with_capacity(points.len() + face.len());
    for k in 0..face.len() {
        let (from, to) = (face[k], face[(k + 1) % face.len()]);
        let outward = cross(sub(to, from), normal);
        let slack = 1e-4 * dot(outward, outward);
        let beyond = |p: V3| dot(sub(p, from), outward) - slack;
        out.clear();
        let sides = match points.len() {
            0 => return,
            // An edge has two ends but only one line between them.
            n @ (1 | 2) => n - 1,
            n => n,
        };
        for i in 0..points.len() {
            let p = points[i];
            let dp = beyond(p);
            if dp <= 0.0 {
                out.push(p);
            }
            if i < sides {
                let q = points[(i + 1) % points.len()];
                let dq = beyond(q);
                if dp * dq < 0.0 {
                    out.push(mul_add(p, sub(q, p), dp / (dp - dq)));
                }
            }
        }
        std::mem::swap(points, &mut out);
    }
}

/// Where `side` rests on a face: the patch as seen from the face, with its normal.
pub(crate) fn rest_on_face(face: &[V3], normal: V3, side: Side, margin: f32) -> Option<Manifold> {
    let mut points = side.points;
    clip(&mut points, face, normal);
    let hits: Vec<(V3, f32)> = points
        .into_iter()
        .map(|p| (p, dot(sub(p, face[0]), normal)))
        .filter(|(_, gap)| *gap <= margin)
        .map(|(p, gap)| (mul_add(p, normal, -gap), gap))
        .collect();
    Manifold::reduce(normal, &hits)
}

/// Two ends of the stretch where two edges that point the same way lie on each other.
fn edges(a: &[V3], b: &[V3], normal: V3, margin: f32) -> Option<Manifold> {
    let (da, db) = (sub(a[1], a[0]), sub(b[1], b[0]));
    let (la, lb) = (len(da), len(db));
    if la < 1e-9 || lb < 1e-9 || dot(da, db).abs() < FLAT * la * lb {
        return None;
    }
    let place = |p: V3| dot(sub(p, a[0]), da) / (la * la);
    let (s, t) = (place(b[0]), place(b[1]));
    let (from, to) = (s.min(t).max(0.0), s.max(t).min(1.0));
    if to <= from {
        return None;
    }
    let hits = [from, to].map(|x| {
        let p = mul_add(a[0], da, x);
        let q = mul_add(b[0], db, (x - s) / (t - s));
        (p, dot(sub(q, p), normal))
    });
    let hits: Vec<(V3, f32)> = hits.into_iter().filter(|(_, gap)| *gap <= margin).collect();
    Manifold::reduce(normal, &hits)
}

/// Contact between any two convex shapes with up to four points, or `None` if they are over
/// `margin` apart. The normal points from A toward B.
///
/// # Examples
///
/// ```
/// use collision::{patch_contact, Cylinder, Obb};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let table = Obb::new([0.0, -0.5, 0.0], [2.0, 0.5, 2.0], id);
/// let can = Cylinder::new([0.0, -0.01, 0.0], [0.0, 1.0, 0.0], 0.3, 0.3);
/// let m = patch_contact(&can, &table, 0.0).unwrap();
/// assert_eq!(m.points().len(), 4);
/// assert!((m.depth() - 0.01).abs() < 1e-4);
/// ```
#[must_use]
pub fn patch_contact(a: &impl Patch, b: &impl Patch, margin: f32) -> Option<Manifold> {
    let single = convex_contact(a, b, margin)?;
    let (toward_b, toward_a) = (single.normal, neg(single.normal));
    let (side_a, side_b) = (a.side(toward_b), b.side(toward_a));
    let fit_a = side_a.normal.map_or(0.0, |n| dot(n, toward_b));
    let fit_b = side_b.normal.map_or(0.0, |n| dot(n, toward_a));
    let patch = if side_a.points.len() < 2 || side_b.points.len() < 2 {
        None
    } else if let (Some(n), true) = (side_a.normal, fit_a > FLAT && fit_a >= fit_b - 1e-3) {
        rest_on_face(&side_a.points, n, side_b, margin)
    } else if let (Some(n), true) = (side_b.normal, fit_b > FLAT) {
        rest_on_face(&side_b.points, n, side_a, margin).map(Manifold::flipped)
    } else if side_a.points.len() == 2 && side_b.points.len() == 2 {
        edges(&side_a.points, &side_b.points, toward_b, margin)
    } else {
        None
    };
    Some(patch.filter(|p| p.points().len() > 1).unwrap_or(single))
}
