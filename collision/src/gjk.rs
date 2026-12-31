//! GJK distance and EPA penetration for any pair of convex shapes.
//!
//! Both algorithms look at the Minkowski difference `A − B`, the set of all `a − b`. The shapes
//! overlap exactly when it contains the origin, and otherwise its distance to the origin is the
//! distance between the shapes. Neither algorithm builds that set. They only ask each shape for
//! its farthest point in a direction, which is the one thing a [`Support`] shape must provide.
//!
//! - **GJK** (Gilbert–Johnson–Keerthi) walks a simplex of up to four points toward the origin.
//! - **EPA** (Expanding Polytope Algorithm) starts from the simplex that encloses the origin and
//!   grows it until it finds the face of `A − B` closest to the origin: the shortest way out.
//!
//! Round shapes are split into a sharp *core* plus a *margin*: a sphere is a point with a radius,
//! a capsule is a segment with a radius. GJK runs on the cores, so a shallow overlap still has
//! the cores apart and never needs EPA.

use crate::vec3::{
    any_perpendicular, cross, dot, len, len_sq, mul_add, neg, normalize_or, scale, sub, V3,
};
use crate::{Aabb, Capsule, Manifold, Obb, Sphere};

const MAX_GJK_ITERATIONS: usize = 32;
const MAX_EPA_ITERATIONS: usize = 48;

/// A convex shape described by its farthest point in any direction.
pub trait Support {
    /// Farthest point of the shape's core along `dir` (which need not be unit length).
    fn support(&self, dir: [f32; 3]) -> [f32; 3];

    /// Radius of the rounded skin around the core. Zero for sharp shapes.
    fn margin(&self) -> f32 {
        0.0
    }
}

impl Support for Sphere {
    fn support(&self, _dir: V3) -> V3 {
        self.center
    }
    fn margin(&self) -> f32 {
        self.radius
    }
}

impl Support for Capsule {
    fn support(&self, dir: V3) -> V3 {
        if dot(dir, sub(self.b, self.a)) > 0.0 {
            self.b
        } else {
            self.a
        }
    }
    fn margin(&self) -> f32 {
        self.radius
    }
}

impl Support for Obb {
    fn support(&self, dir: V3) -> V3 {
        let local = self.to_local(mul_add(self.center, dir, 1.0));
        self.to_world(std::array::from_fn(|i| {
            self.half_extents[i].copysign(local[i])
        }))
    }
}

impl Support for Aabb {
    fn support(&self, dir: V3) -> V3 {
        std::array::from_fn(|i| {
            if dir[i] > 0.0 {
                self.max[i]
            } else {
                self.min[i]
            }
        })
    }
}

/// Convex hull of a set of points, optionally rounded by a radius.
///
/// The points do not have to be hull vertices; interior points are only a waste of time.
///
/// # Examples
///
/// ```
/// use collision::{gjk_distance, ConvexHull, Sphere};
/// let tetra = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// let hull = ConvexHull::new(&tetra);
/// let ball = Sphere::new([3.0, 0.0, 0.0], 0.5);
/// assert!((gjk_distance(&hull, &ball).distance - 1.5).abs() < 1e-5);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct ConvexHull<'a> {
    /// Points whose hull is the shape's core. Must not be empty.
    pub points: &'a [[f32; 3]],
    /// Radius of the rounded skin.
    pub radius: f32,
}

impl<'a> ConvexHull<'a> {
    /// Creates a sharp hull.
    ///
    /// # Panics
    ///
    /// Panics if `points` is empty.
    #[must_use]
    pub fn new(points: &'a [[f32; 3]]) -> Self {
        assert!(!points.is_empty(), "a convex hull needs at least one point");
        Self {
            points,
            radius: 0.0,
        }
    }
}

impl Support for ConvexHull<'_> {
    fn support(&self, dir: V3) -> V3 {
        let mut best = self.points[0];
        let mut best_d = dot(best, dir);
        for &p in &self.points[1..] {
            let d = dot(p, dir);
            if d > best_d {
                best = p;
                best_d = d;
            }
        }
        best
    }
    fn margin(&self) -> f32 {
        self.radius
    }
}

/// A vertex of the Minkowski difference and the two shape points it came from.
#[derive(Clone, Copy, Debug, Default)]
struct Vertex {
    w: V3,
    a: V3,
    b: V3,
}

fn minkowski(a: &impl Support, b: &impl Support, dir: V3) -> Vertex {
    let pa = a.support(dir);
    let pb = b.support(neg(dir));
    Vertex {
        w: sub(pa, pb),
        a: pa,
        b: pb,
    }
}

/// Up to four vertices, with the weights of the point closest to the origin.
#[derive(Clone, Copy, Debug, Default)]
struct Simplex {
    v: [Vertex; 4],
    weight: [f32; 4],
    n: usize,
}

impl Simplex {
    fn set(&mut self, parts: &[(Vertex, f32)]) {
        self.n = 0;
        for &(v, w) in parts {
            if w > 0.0 {
                self.v[self.n] = v;
                self.weight[self.n] = w;
                self.n += 1;
            }
        }
    }

    fn blend(&self, f: impl Fn(&Vertex) -> V3) -> V3 {
        (0..self.n).fold([0.0; 3], |s, i| mul_add(s, f(&self.v[i]), self.weight[i]))
    }

    fn closest(&self) -> V3 {
        self.blend(|v| v.w)
    }

    /// Drops every vertex that does not support the point closest to the origin.
    /// Returns `true` if the simplex is a tetrahedron that encloses the origin.
    ///
    /// With `apart`, the origin is known to be outside. The sides of a sliver are rounding noise,
    /// so then every face is tried.
    fn reduce(&mut self, apart: bool) -> bool {
        let v = self.v;
        match self.n {
            1 => self.weight[0] = 1.0,
            2 => self.set(&closest_segment(v[0], v[1])),
            3 => self.set(&closest_triangle(v[0], v[1], v[2])),
            _ => {
                let mut best: Option<(f32, Simplex)> = None;
                for [i, j, k, opposite] in [[0, 1, 2, 3], [0, 3, 1, 2], [0, 2, 3, 1], [1, 3, 2, 0]]
                {
                    let n = cross(sub(v[j].w, v[i].w), sub(v[k].w, v[i].w));
                    let side_origin = -dot(v[i].w, n);
                    let side_inner = dot(sub(v[opposite].w, v[i].w), n);
                    // A flat tetrahedron has no inside, so treat every face as visible.
                    let flat = side_inner.abs() < 1e-9;
                    if !apart && !flat && side_origin * side_inner >= 0.0 {
                        continue;
                    }
                    let mut face = Simplex::default();
                    face.set(&closest_triangle(v[i], v[j], v[k]));
                    let d = len_sq(face.closest());
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, face));
                    }
                }
                match best {
                    Some((_, face)) => *self = face,
                    None => return true,
                }
            }
        }
        false
    }
}

/// Weights of the point of segment `a`–`b` closest to the origin.
fn closest_segment(a: Vertex, b: Vertex) -> [(Vertex, f32); 2] {
    let ab = sub(b.w, a.w);
    let denom = len_sq(ab);
    let t = if denom > 0.0 {
        (-dot(a.w, ab) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    [(a, 1.0 - t), (b, t)]
}

/// Weights of the point of triangle `abc` closest to the origin, by Voronoi region.
fn closest_triangle(a: Vertex, b: Vertex, c: Vertex) -> [(Vertex, f32); 3] {
    let ab = sub(b.w, a.w);
    let ac = sub(c.w, a.w);
    let (d1, d2) = (-dot(ab, a.w), -dot(ac, a.w));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [(a, 1.0), (b, 0.0), (c, 0.0)];
    }
    let (d3, d4) = (-dot(ab, b.w), -dot(ac, b.w));
    if d3 >= 0.0 && d4 <= d3 {
        return [(a, 0.0), (b, 1.0), (c, 0.0)];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return [(a, 1.0 - t), (b, t), (c, 0.0)];
    }
    let (d5, d6) = (-dot(ab, c.w), -dot(ac, c.w));
    if d6 >= 0.0 && d5 <= d6 {
        return [(a, 0.0), (b, 0.0), (c, 1.0)];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return [(a, 1.0 - t), (b, 0.0), (c, t)];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [(a, 0.0), (b, 1.0 - t), (c, t)];
    }
    let inv = 1.0 / (va + vb + vc);
    let (v, w) = (vb * inv, vc * inv);
    [(a, 1.0 - v - w), (b, v), (c, w)]
}

/// Result of [`gjk_distance`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GjkResult {
    /// Distance between the surfaces; zero when the shapes overlap.
    pub distance: f32,
    /// Closest point on A. Meaningless when the shapes overlap.
    pub on_a: [f32; 3],
    /// Closest point on B. Meaningless when the shapes overlap.
    pub on_b: [f32; 3],
    /// Number of support evaluations used.
    pub iterations: usize,
}

struct GjkRun {
    simplex: Simplex,
    /// Point of the core difference closest to the origin, or `None` if it contains the origin.
    closest: Option<V3>,
    iterations: usize,
}

/// GJK main loop on the shape cores. `observe` sees every simplex, for visualization.
fn run_gjk(a: &impl Support, b: &impl Support, mut observe: impl FnMut(&Simplex)) -> GjkRun {
    let mut s = Simplex::default();
    s.v[0] = minkowski(a, b, [1.0, 0.0, 0.0]);
    s.weight[0] = 1.0;
    s.n = 1;
    observe(&s);
    let mut v = s.closest();
    let mut iterations = 1;
    while iterations < MAX_GJK_ITERATIONS {
        let dist_sq = len_sq(v);
        let scale_sq = (0..s.n).map(|i| len_sq(s.v[i].w)).fold(0.0, f32::max);
        if dist_sq <= 1e-10 * scale_sq.max(1e-6) {
            return GjkRun {
                simplex: s,
                closest: None,
                iterations,
            };
        }
        let p = minkowski(a, b, neg(v));
        iterations += 1;
        // `v · w` bounds the true distance from below, so this gap measures the remaining error.
        let repeated = (0..s.n).any(|i| s.v[i].w == p.w);
        if repeated || dist_sq - dot(v, p.w) <= 1e-6 * dist_sq {
            break;
        }
        let before = s;
        s.v[s.n] = p;
        s.n += 1;
        // A plane across `v` separates the shapes if even the farthest point is in front of it.
        if s.reduce(dot(v, p.w) > 0.0) {
            observe(&s);
            return GjkRun {
                simplex: s,
                closest: None,
                iterations,
            };
        }
        let next = s.closest();
        if len_sq(next) >= dist_sq {
            s = before; // no progress left at this precision
            break;
        }
        v = next;
        observe(&s);
    }
    GjkRun {
        simplex: s,
        closest: Some(v),
        iterations,
    }
}

/// Distance and closest points between two convex shapes.
///
/// # Examples
///
/// ```
/// use collision::{gjk_distance, Capsule, Obb};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let cube = Obb::new([0.0; 3], [1.0; 3], id);
/// let pill = Capsule::new([3.0, -1.0, 0.0], [3.0, 1.0, 0.0], 0.5);
/// let r = gjk_distance(&cube, &pill);
/// assert!((r.distance - 1.5).abs() < 1e-5);
/// assert!((r.on_a[0] - 1.0).abs() < 1e-5);
/// ```
#[must_use]
pub fn gjk_distance(a: &impl Support, b: &impl Support) -> GjkResult {
    let run = run_gjk(a, b, |_| {});
    let on_a = run.simplex.blend(|v| v.a);
    let on_b = run.simplex.blend(|v| v.b);
    let Some(v) = run.closest else {
        return GjkResult {
            distance: 0.0,
            on_a,
            on_b,
            iterations: run.iterations,
        };
    };
    let core = len(v);
    let n = scale(v, -1.0 / core);
    GjkResult {
        distance: (core - a.margin() - b.margin()).max(0.0),
        on_a: mul_add(on_a, n, a.margin()),
        on_b: mul_add(on_b, n, -b.margin()),
        iterations: run.iterations,
    }
}

/// Runs GJK and returns the simplex after every iteration, as points of `A − B`.
///
/// Meant for teaching and debugging; [`gjk_distance`] is the one to use for queries.
#[must_use]
pub fn gjk_trace(a: &impl Support, b: &impl Support) -> Vec<Vec<[f32; 3]>> {
    let mut steps = Vec::new();
    run_gjk(a, b, |s| steps.push((0..s.n).map(|i| s.v[i].w).collect()));
    steps
}

/// Single-point contact between two convex shapes, or `None` if they are over `margin` apart.
///
/// The normal points from A toward B. Uses GJK while the cores are apart and EPA once they
/// overlap. For boxes, prefer [`obb_obb`](crate::obb_obb()): it is faster and finds the full
/// contact patch.
///
/// # Examples
///
/// ```
/// use collision::{convex_contact, Obb, Sphere};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let cube = Obb::new([0.0; 3], [1.0; 3], id);
/// let m = convex_contact(&cube, &Sphere::new([1.4, 0.0, 0.0], 0.5), 0.0).unwrap();
/// assert!((m.depth() - 0.1).abs() < 1e-5);
/// assert!(m.normal[0] > 0.999);
/// ```
#[must_use]
pub fn convex_contact(a: &impl Support, b: &impl Support, margin: f32) -> Option<Manifold> {
    let run = run_gjk(a, b, |_| {});
    let radii = a.margin() + b.margin();
    if let Some(v) = run.closest {
        let core = len(v);
        let separation = core - radii;
        if separation > margin {
            return None;
        }
        let n = scale(v, -1.0 / core);
        let on_a = mul_add(run.simplex.blend(|x| x.a), n, a.margin());
        return Some(Manifold::single(n, on_a, separation));
    }
    let (n, depth, on_a) = epa(a, b, &run.simplex, |_, _, _| {})?;
    Some(Manifold::single(
        n,
        mul_add(on_a, n, a.margin()),
        -depth - radii,
    ))
}

/// The polytope at one iteration of EPA, inside `A − B`.
#[derive(Clone, Debug, PartialEq)]
pub struct EpaStep {
    /// Corners of each triangle.
    pub faces: Vec<[[f32; 3]; 3]>,
    /// The face closest to the origin, which is pushed outward next.
    pub closest: usize,
    /// Distance of that face from the origin. It grows toward the penetration depth.
    pub distance: f32,
}

/// Runs GJK and then EPA, and returns the polytope at every iteration of EPA.
///
/// Empty when the cores of the shapes are apart, since EPA is not needed then. Meant for teaching
/// and debugging; use [`convex_contact`] for contacts.
///
/// # Examples
///
/// ```
/// use collision::{gjk::epa_trace, Obb};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let cube = |x| Obb::new([x, 0.0, 0.0], [1.0; 3], id);
/// let steps = epa_trace(&cube(0.0), &cube(1.75));
/// assert!((steps.last().unwrap().distance - 0.25).abs() < 1e-4);
/// ```
#[must_use]
pub fn epa_trace(a: &impl Support, b: &impl Support) -> Vec<EpaStep> {
    let run = run_gjk(a, b, |_| {});
    let mut steps = Vec::new();
    if run.closest.is_none() {
        let _ = epa(a, b, &run.simplex, |verts, faces, closest| {
            steps.push(EpaStep {
                faces: faces.iter().map(|f| f.idx.map(|i| verts[i].w)).collect(),
                closest,
                distance: faces[closest].dist,
            });
        });
    }
    steps
}

struct Face {
    idx: [usize; 3],
    normal: V3,
    dist: f32,
}

/// Penetration of two overlapping cores: `(normal A→B, depth, deepest point on A)`.
///
/// `observe` sees the corners, the faces and the closest face of every iteration.
fn epa(
    a: &impl Support,
    b: &impl Support,
    s: &Simplex,
    mut observe: impl FnMut(&[Vertex], &[Face], usize),
) -> Option<(V3, f32, V3)> {
    let mut verts: Vec<Vertex> = s.v[..s.n].to_vec();
    inflate(a, b, &mut verts);
    if verts.len() < 4 {
        // The difference is flat (or thinner), so any perpendicular direction is a way out.
        let w = |i: usize| verts[i].w;
        let n = match verts.len() {
            3 => normalize_or(cross(sub(w(1), w(0)), sub(w(2), w(0))), [0.0, 1.0, 0.0]),
            2 => any_perpendicular(normalize_or(sub(w(1), w(0)), [0.0, 1.0, 0.0])),
            _ => [0.0, 1.0, 0.0],
        };
        return Some((n, 0.0, verts[0].a));
    }
    let make = |verts: &[Vertex], idx: [usize; 3]| {
        let [i, j, k] = idx.map(|i| verts[i].w);
        let n = cross(sub(j, i), sub(k, i));
        let l = len(n);
        (l > 1e-12).then(|| {
            let normal = scale(n, 1.0 / l);
            Face {
                idx,
                normal,
                dist: dot(normal, i),
            }
        })
    };
    // Orient the first four faces outward.
    let inner = dot(
        cross(sub(verts[1].w, verts[0].w), sub(verts[2].w, verts[0].w)),
        sub(verts[3].w, verts[0].w),
    );
    if inner > 0.0 {
        verts.swap(1, 2);
    }
    let mut faces: Vec<Face> = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]
        .into_iter()
        .filter_map(|idx| make(&verts, idx))
        .collect();
    let mut horizon: Vec<[usize; 2]> = Vec::new();
    for _ in 0..MAX_EPA_ITERATIONS {
        let (best, face) = faces
            .iter()
            .enumerate()
            .min_by(|x, y| x.1.dist.total_cmp(&y.1.dist))?;
        observe(&verts, &faces, best);
        let p = minkowski(a, b, face.normal);
        let reach = dot(p.w, face.normal);
        if reach - face.dist <= 1e-4 * reach.abs().max(1e-2) {
            return Some(epa_result(&verts, &faces[best]));
        }
        // Remove every face that sees the new point; their boundary is the horizon.
        horizon.clear();
        let new = verts.len();
        verts.push(p);
        faces.retain(|f| {
            let visible = dot(f.normal, p.w) - f.dist > 1e-7;
            if visible {
                for e in 0..3 {
                    let edge = [f.idx[e], f.idx[(e + 1) % 3]];
                    if let Some(k) = horizon.iter().position(|h| *h == [edge[1], edge[0]]) {
                        horizon.swap_remove(k);
                    } else {
                        horizon.push(edge);
                    }
                }
            }
            !visible
        });
        if horizon.is_empty() {
            break;
        }
        faces.extend(
            horizon
                .iter()
                .filter_map(|&[i, j]| make(&verts, [i, j, new])),
        );
    }
    let best = faces.iter().min_by(|x, y| x.dist.total_cmp(&y.dist))?;
    Some(epa_result(&verts, best))
}

fn epa_result(verts: &[Vertex], face: &Face) -> (V3, f32, V3) {
    // Project the origin on the face, then map the same weights back to shape A.
    let shift = scale(face.normal, face.dist);
    let v = face.idx.map(|i| Vertex {
        w: sub(verts[i].w, shift),
        ..verts[i]
    });
    let mut s = Simplex::default();
    s.set(&closest_triangle(v[0], v[1], v[2]));
    (face.normal, face.dist.max(0.0), s.blend(|v| v.a))
}

/// Adds support points until `verts` is a proper tetrahedron, if the shapes allow it.
fn inflate(a: &impl Support, b: &impl Support, verts: &mut Vec<Vertex>) {
    const AXES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    const MIN: f32 = 1e-5;
    if verts.len() == 1 {
        let far = AXES
            .iter()
            .flat_map(|&d| [d, neg(d)])
            .map(|d| minkowski(a, b, d))
            .find(|p| len(sub(p.w, verts[0].w)) > MIN);
        verts.extend(far);
    }
    if verts.len() == 2 {
        let line = normalize_or(sub(verts[1].w, verts[0].w), AXES[0]);
        let u = any_perpendicular(line);
        let v = cross(line, u);
        let far = [u, v, neg(u), neg(v)]
            .into_iter()
            .map(|d| minkowski(a, b, d))
            .find(|p| len(cross(sub(p.w, verts[0].w), line)) > MIN);
        verts.extend(far);
    }
    if verts.len() == 3 {
        let n = normalize_or(
            cross(sub(verts[1].w, verts[0].w), sub(verts[2].w, verts[0].w)),
            AXES[1],
        );
        let far = [n, neg(n)]
            .into_iter()
            .map(|d| minkowski(a, b, d))
            .find(|p| dot(sub(p.w, verts[0].w), n).abs() > MIN);
        verts.extend(far);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{capsule_obb, obb_obb, sphere_obb};

    /// Column-major rotation from an arbitrary (non-unit) quaternion.
    fn rot(q: [f32; 4]) -> [f32; 9] {
        let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
        Obb::from_quat([0.0; 3], [1.0; 3], q.map(|x| x / l)).rotation
    }

    fn samples() -> impl Iterator<Item = (f32, V3, [f32; 9])> {
        (0..200).map(|k| {
            let t = k as f32 * 0.61;
            let dir = normalize_or([t.sin(), (1.3 * t).cos(), (0.7 * t).sin()], UP);
            let q = [1.0, (0.9 * t).sin(), (1.1 * t).cos(), (0.5 * t).sin()];
            (t, dir, rot(q))
        })
    }
    const UP: V3 = [0.0, 1.0, 0.0];

    #[test]
    fn matches_the_exact_sphere_box_contact() {
        for (t, dir, r) in samples() {
            let cube = Obb::new([0.2, -0.1, 0.3], [1.0, 0.7, 0.5], r);
            let ball = Sphere::new(scale(dir, 1.3 + 0.4 * (2.3 * t).sin()), 0.6);
            let exact = sphere_obb(&ball, &cube, 10.0).unwrap();
            let gjk = convex_contact(&ball, &cube, 10.0).unwrap();
            assert!(
                (exact.depth() - gjk.depth()).abs() < 2e-3,
                "t={t}: exact {} gjk {}",
                exact.depth(),
                gjk.depth()
            );
        }
    }

    #[test]
    fn matches_sat_depth_for_overlapping_boxes() {
        let mut checked = 0;
        for (t, dir, r) in samples() {
            let a = Obb::new([0.0; 3], [1.0, 0.7, 0.5], rot([1.0, 0.3, 0.1, 0.2]));
            let b = Obb::new(scale(dir, 0.9), [0.5, 0.6, 0.8], r);
            let Some(sat) = obb_obb(&a, &b, 0.0) else {
                continue;
            };
            let exact = -crate::obb_sat_axes(&a, &b)
                .iter()
                .flatten()
                .map(|x| x.separation)
                .fold(f32::NEG_INFINITY, f32::max);
            let epa = convex_contact(&a, &b, 0.0).expect("GJK must agree that they overlap");
            assert!(
                (exact - epa.depth()).abs() < 3e-3,
                "t={t}: sat {exact} (manifold {}) epa {}",
                sat.depth(),
                epa.depth()
            );
            checked += 1;
        }
        assert!(checked > 100, "only {checked} overlapping cases");
    }

    #[test]
    fn matches_the_capsule_box_contact_when_shallow() {
        let mut checked = 0;
        for (t, dir, r) in samples() {
            let b = Obb::new([0.0; 3], [1.0, 0.7, 0.5], r);
            let c = Capsule::new(
                scale(dir, 1.5),
                mul_add(scale(dir, 1.5), [0.3, 1.0, -0.4], 1.0),
                0.4,
            );
            let exact = capsule_obb(&c, &b, 10.0).unwrap();
            let gjk = gjk_distance(&c, &b);
            if gjk.distance > 0.0 {
                let gap = -exact.depth();
                assert!(
                    (gap - gjk.distance).abs() < 5e-3,
                    "t={t}: {gap} vs {}",
                    gjk.distance
                );
                checked += 1;
            }
        }
        assert!(checked > 50);
    }

    #[test]
    fn identical_shapes_and_touching_shapes_do_not_break() {
        let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let cube = Obb::new([0.0; 3], [1.0; 3], id);
        let m = convex_contact(&cube, &cube, 0.0).unwrap();
        assert!((m.depth() - 2.0).abs() < 1e-3, "{}", m.depth());
        let ball = Sphere::new([1.0; 3], 0.5);
        let m = convex_contact(&ball, &ball, 0.0).unwrap();
        assert!((m.depth() - 1.0).abs() < 1e-5);
        assert!((len(m.normal) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn trace_ends_with_the_origin_enclosed_or_a_closest_feature() {
        let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let a = Obb::new([0.0; 3], [1.0; 3], id);
        let far = Obb::new([5.0, 0.3, 0.0], [1.0; 3], id);
        let near = Obb::new([0.5, 0.4, 0.3], [1.0; 3], id);
        assert!(gjk_trace(&a, &far).last().unwrap().len() < 4);
        assert_eq!(gjk_trace(&a, &near).last().unwrap().len(), 4);
    }
}
