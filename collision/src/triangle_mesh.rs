//! Triangle meshes with dents and holes, as ground, walls and buildings.
//!
//! A mesh is not convex, so each triangle near a shape is tested on its own. That alone would make
//! a ball that rolls over a flat floor stumble: at the edge between two triangles, the closest
//! point can lie on the edge, and the normal points sideways. So the mesh knows which edges are
//! real. An edge is *active* if the surface bends outward there or ends. At all other edges, only
//! the flat side of the triangle counts.

use crate::gjk::convex_contact;
use crate::patch::{rest_on_face, Patch, Side};
use crate::ray::ray_triangle;
use crate::vec3::{add, col, cross, dot, len, len_sq, mul_add, neg, normalize_or, scale, sub, V3};
use crate::{sweep, Aabb, BvhTree, CastHit, Manifold, Motion, Obb, Support};
use std::collections::HashMap;
use std::sync::Arc;

/// Surfaces that bend by less than this count as flat (cosine of 5°).
pub(crate) const FLAT: f32 = 0.9962;

/// Triangles with a search tree and the edges that can be touched. Meant for fixed bodies.
///
/// The outside is where the corners of a triangle run counter-clockwise. Shapes only collide with
/// the outside, so they can leave a mesh they are stuck in.
///
/// # Examples
///
/// ```
/// use collision::TriangleMesh;
/// let corners = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]];
/// let mesh = TriangleMesh::new(corners.to_vec(), vec![[0, 1, 2]]).unwrap();
/// let (t, triangle) = mesh.ray_intersect(&[0.2, 3.0, 0.2], &[0.0, -1.0, 0.0]).unwrap();
/// assert!((t - 3.0).abs() < 1e-6 && triangle == 0);
/// ```
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "Plain", into = "Plain"))]
pub struct TriangleMesh {
    positions: Vec<V3>,
    triangles: Vec<[u32; 3]>,
    normals: Vec<V3>,
    /// Bit `k` is set if the edge from corner `k` to the next one is active.
    active: Vec<u8>,
    tree: BvhTree<u32>,
}

impl PartialEq for TriangleMesh {
    fn eq(&self, other: &Self) -> bool {
        self.positions == other.positions && self.triangles == other.triangles
    }
}

/// The part of a mesh that cannot be computed again.
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
struct Plain {
    positions: Vec<V3>,
    triangles: Vec<[u32; 3]>,
}

#[cfg(feature = "serde")]
impl From<TriangleMesh> for Plain {
    fn from(mesh: TriangleMesh) -> Self {
        Self {
            positions: mesh.positions,
            triangles: mesh.triangles,
        }
    }
}

#[cfg(feature = "serde")]
impl TryFrom<Plain> for TriangleMesh {
    type Error = &'static str;
    fn try_from(plain: Plain) -> Result<Self, Self::Error> {
        Self::new(plain.positions, plain.triangles).ok_or("a mesh needs triangles with an area")
    }
}

impl TriangleMesh {
    /// Builds a mesh. Triangles without an area are left out.
    ///
    /// Returns `None` if nothing is left, or if an index has no corner.
    #[must_use]
    pub fn new(positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>) -> Option<Self> {
        if (triangles.iter().flatten()).any(|&v| v as usize >= positions.len())
            || positions.iter().flatten().any(|c| !c.is_finite())
        {
            return None;
        }
        let corners = |t: &[u32; 3]| t.map(|v| positions[v as usize]);
        let area = |t: &[u32; 3]| {
            let [a, b, c] = corners(t);
            cross(sub(b, a), sub(c, a))
        };
        let triangles: Vec<[u32; 3]> = triangles
            .into_iter()
            .filter(|t| len_sq(area(t)) > 1e-20)
            .collect();
        if triangles.is_empty() {
            return None;
        }
        let normals: Vec<V3> = triangles
            .iter()
            .map(|t| normalize_or(area(t), [0.0, 1.0, 0.0]))
            .collect();
        let active = active_edges(&positions, &triangles, &normals);
        let boxes: Vec<(u32, Aabb)> = triangles
            .iter()
            .enumerate()
            .map(|(i, t)| (i as u32, around(&corners(t))))
            .collect();
        Some(Self {
            tree: BvhTree::build(&boxes),
            positions,
            triangles,
            normals,
            active,
        })
    }

    /// Corners of the triangles.
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }

    /// Indices of the corners of each triangle.
    #[must_use]
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// Outward normal of each triangle.
    #[must_use]
    pub fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }

    /// Whether the edge from corner `k` of a triangle to its next corner can be touched.
    #[must_use]
    pub fn is_active(&self, triangle: usize, k: usize) -> bool {
        self.active[triangle] >> k & 1 == 1
    }

    /// Smallest axis-aligned box around the mesh.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        self.tree.bounds().expect("a mesh has triangles")
    }

    /// Radius of a ball around the origin that contains the mesh.
    #[must_use]
    pub fn radius(&self) -> f32 {
        let corners = self.positions.iter().map(|p| len_sq(*p));
        corners.fold(0.0, f32::max).sqrt()
    }

    fn corners(&self, triangle: u32) -> [V3; 3] {
        self.triangles[triangle as usize].map(|v| self.positions[v as usize])
    }

    /// First triangle that a ray hits from outside, with the distance along the ray.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<(f32, usize)> {
        let hit = |i: u32| {
            if dot(self.normals[i as usize], *dir) >= 0.0 {
                return None;
            }
            let [a, b, c] = self.corners(i);
            ray_triangle(origin, dir, &a, &b, &c)
        };
        let (i, t) = self.tree.closest_hit(origin, dir, f32::INFINITY, hit)?;
        Some((t, i as usize))
    }

    /// Distance from `p` to the surface, negative behind it, and the direction away from it.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        let (mut best, mut found) = (f32::INFINITY, (p, 0_usize));
        let nodes = self.tree.nodes();
        let mut i = 0;
        while i < nodes.len() {
            let node = &nodes[i];
            if gap_sq(p, &node.bounds) > best {
                i = node.skip as usize;
                continue;
            }
            let items = &self.tree.items()[node.first as usize..(node.first + node.count) as usize];
            for (t, bounds) in items {
                if gap_sq(p, bounds) > best {
                    continue;
                }
                let q = closest_on_triangle(p, &self.corners(*t));
                let distance = len_sq(sub(p, q));
                // Two triangles can share the closest point. The one that faces it knows the side.
                let faces = |t: usize| dot(self.normals[t], sub(p, q)).abs();
                let tie = distance <= best * (1.0 + 1e-5) && faces(*t as usize) > faces(found.1);
                if distance < best * (1.0 - 1e-5) || tie {
                    best = distance.min(best);
                    found = (q, *t as usize);
                }
            }
            i += 1;
        }
        let normal = self.normals[found.1];
        let away = sub(p, found.0);
        let side = if dot(away, normal) < 0.0 { -1.0 } else { 1.0 };
        let direction = normalize_or(scale(away, side), normal);
        (side * best.sqrt(), direction)
    }
}

/// Which edges bend outward or have nothing on the other side.
fn active_edges(positions: &[V3], triangles: &[[u32; 3]], normals: &[V3]) -> Vec<u8> {
    let mut users: HashMap<(u32, u32), Vec<(usize, usize)>> = HashMap::new();
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            users.entry((a.min(b), a.max(b))).or_default().push((i, k));
        }
    }
    let mut active = vec![0_u8; triangles.len()];
    for sides in users.values() {
        let bends = match sides[..] {
            [(i, _), (j, k)] => {
                // The corner of the other triangle lies behind this one if the edge sticks out.
                let opposite = positions[triangles[j][(k + 2) % 3] as usize];
                let on_edge = positions[triangles[j][k] as usize];
                let behind = dot(normals[i], sub(opposite, on_edge)) < 0.0;
                behind && dot(normals[i], normals[j]) < FLAT
            }
            _ => true,
        };
        if bends {
            for &(i, k) in sides {
                active[i] |= 1 << k;
            }
        }
    }
    active
}

fn around(points: &[V3]) -> Aabb {
    let mut b = Aabb::new(points[0], points[0]);
    for p in points {
        for k in 0..3 {
            b.min[k] = b.min[k].min(p[k]);
            b.max[k] = b.max[k].max(p[k]);
        }
    }
    b
}

fn gap_sq(p: V3, b: &Aabb) -> f32 {
    let gap = |k: usize| (b.min[k] - p[k]).max(p[k] - b.max[k]).max(0.0);
    len_sq([0, 1, 2].map(gap))
}

/// Shares of the corners in the point of a triangle that is closest to `p`.
fn shares(p: V3, [a, b, c]: &[V3; 3]) -> [f32; 3] {
    let (ab, ac) = (sub(*b, *a), sub(*c, *a));
    let from = |corner: &V3| {
        let d = sub(p, *corner);
        (dot(ab, d), dot(ac, d))
    };
    let ((d1, d2), (d3, d4), (d5, d6)) = (from(a), from(b), from(c));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return [1.0 - t, t, 0.0];
    }
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return [1.0 - t, 0.0, t];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - t, t];
    }
    let sum = va + vb + vc;
    [va / sum, vb / sum, vc / sum]
}

fn closest_on_triangle(p: V3, corners: &[V3; 3]) -> V3 {
    let s = shares(p, corners);
    let part = |i: usize| scale(corners[i], s[i]);
    add(add(part(0), part(1)), part(2))
}

/// One triangle as a flat convex shape.
pub(crate) struct Triangle {
    pub corners: [V3; 3],
    pub normal: V3,
    /// Bit `k` is set if the edge from corner `k` to the next one can be touched.
    pub active: u8,
}

impl Support for Triangle {
    fn support(&self, dir: V3) -> V3 {
        let best = |a: V3, b: V3| if dot(b, dir) > dot(a, dir) { b } else { a };
        best(best(self.corners[0], self.corners[1]), self.corners[2])
    }
}

impl Patch for Triangle {
    fn side(&self, _dir: V3) -> Side {
        Side::face(self.corners.to_vec(), self.normal)
    }
}

/// A [`TriangleMesh`] at a place in the world. Copies share the mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedMesh {
    /// The mesh in its own coordinates.
    pub mesh: Arc<TriangleMesh>,
    /// Where its origin is.
    pub center: [f32; 3],
    /// Rotation matrix, column by column.
    pub rotation: [f32; 9],
}

impl PlacedMesh {
    /// Places a mesh with a rotation quaternion `[w, x, y, z]`.
    #[must_use]
    pub fn new(mesh: Arc<TriangleMesh>, center: [f32; 3], q: [f32; 4]) -> Self {
        Self {
            mesh,
            center,
            rotation: Obb::from_quat(center, [0.0; 3], q).rotation,
        }
    }

    fn turn(&self, v: V3) -> V3 {
        let [x, y, z] = [0, 1, 2].map(|i| scale(col(&self.rotation, i), v[i]));
        add(add(x, y), z)
    }

    fn turn_back(&self, v: V3) -> V3 {
        std::array::from_fn(|i| dot(col(&self.rotation, i), v))
    }

    /// Transforms a point of the mesh into the world.
    #[must_use]
    pub fn to_world(&self, p: [f32; 3]) -> [f32; 3] {
        add(self.center, self.turn(p))
    }

    /// Transforms a point of the world into the coordinates of the mesh.
    #[must_use]
    pub fn to_local(&self, p: [f32; 3]) -> [f32; 3] {
        self.turn_back(sub(p, self.center))
    }

    /// An axis-aligned box around the mesh.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let b = self.mesh.aabb();
        turned_box(&b, |p| self.to_world(p))
    }

    /// Distance from `p` to the surface, negative behind it, and the direction away from it.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        let (distance, n) = self.mesh.closest(self.to_local(p));
        (distance, self.turn(n))
    }

    /// Distance along `dir` at which a ray hits the outside, and the normal there.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<(f32, [f32; 3])> {
        let (origin, dir) = (self.to_local(*origin), self.turn_back(*dir));
        let (t, triangle) = self.mesh.ray_intersect(&origin, &dir)?;
        Some((t, self.turn(self.mesh.normals[triangle])))
    }

    fn triangle(&self, i: u32) -> Triangle {
        Triangle {
            corners: self.mesh.corners(i).map(|p| self.to_world(p)),
            normal: self.turn(self.mesh.normals[i as usize]),
            active: self.mesh.active[i as usize],
        }
    }

    fn near(&self, bounds: &Aabb, mut visit: impl FnMut(Triangle)) {
        let local = turned_box(bounds, |p| self.to_local(p));
        let tree = &self.mesh.tree;
        tree.for_each_overlap(&local, |i| visit(self.triangle(i)));
    }

    /// Calls `found` with the contacts between `shape` and the mesh, one manifold per direction.
    ///
    /// `bounds` must contain the shape. The normals point from the shape into the mesh.
    pub fn contacts(
        &self,
        shape: &impl Patch,
        bounds: &Aabb,
        margin: f32,
        found: &mut dyn FnMut(&Manifold),
    ) {
        touch_all(shape, bounds, margin, found, |b, visit| self.near(b, visit));
    }

    /// Whether `shape` touches a triangle from either side.
    #[must_use]
    pub fn overlaps(&self, shape: &impl Support, bounds: &Aabb) -> bool {
        let mut hit = false;
        self.near(bounds, |t| {
            hit = hit || convex_contact(shape, &t, 0.0).is_some();
        });
        hit
    }

    /// Moves `shape` by `motion` and returns where it first touches the outside of the mesh.
    #[must_use]
    pub fn cast(&self, shape: &impl Support, bounds: &Aabb, motion: [f32; 3]) -> Option<CastHit> {
        self.sweep(shape, bounds, &Motion::slide(motion))
    }

    /// Like [`cast`](Self::cast), for a shape that may also turn.
    #[must_use]
    pub fn sweep(&self, shape: &impl Support, bounds: &Aabb, motion: &Motion) -> Option<CastHit> {
        sweep_all(shape, bounds, motion, |b, visit| self.near(b, visit))
    }
}

/// Contacts of a shape with the triangles that `near` visits in a box, one manifold per direction.
pub(crate) fn touch_all(
    shape: &impl Patch,
    bounds: &Aabb,
    margin: f32,
    found: &mut dyn FnMut(&Manifold),
    near: impl Fn(&Aabb, &mut dyn FnMut(Triangle)),
) {
    let wide = Aabb::new(
        bounds.min.map(|c| c - margin),
        bounds.max.map(|c| c + margin),
    );
    let middle = scale(add(bounds.min, bounds.max), 0.5);
    let mut all: Vec<Manifold> = Vec::new();
    near(&wide, &mut |t| all.extend(touch(shape, middle, &t, margin)));
    // The triangles of a flat floor push in the same direction, so they count as one.
    all.sort_by(|a, b| b.depth().total_cmp(&a.depth()));
    let mut points = Vec::new();
    while let Some(first) = all.first().copied() {
        points.clear();
        all.retain(|m| {
            let same = dot(m.normal, first.normal) > 0.9995;
            if same {
                points.extend(m.points().iter().map(|p| (p.on_a, p.separation)));
            }
            !same
        });
        if let Some(m) = Manifold::reduce(first.normal, &points) {
            found(&m);
        }
    }
}

/// Where a shape first touches the outside of one of the triangles that `near` visits in a box.
pub(crate) fn sweep_all(
    shape: &impl Support,
    bounds: &Aabb,
    motion: &Motion,
    near: impl Fn(&Aabb, &mut dyn FnMut(Triangle)),
) -> Option<CastHit> {
    let turns = motion.turn != [0.0; 3];
    let start = if turns {
        // A ball around the pivot holds the shape at every angle.
        let far = [bounds.min, bounds.max].map(|p| sub(p, motion.center).map(f32::abs));
        let r = len([0, 1, 2].map(|k| far[0][k].max(far[1][k])));
        Aabb::new(motion.center.map(|c| c - r), motion.center.map(|c| c + r))
    } else {
        *bounds
    };
    let (low, high) = (add(start.min, motion.slide), add(start.max, motion.slide));
    let mut best: Option<CastHit> = None;
    near(&around(&[start.min, start.max, low, high]), &mut |t| {
        if !turns && dot(t.normal, motion.slide) >= 0.0 {
            return;
        }
        let hit = sweep(shape, motion, &t).filter(|h| dot(h.normal, t.normal) > -1e-3);
        if let Some(hit) = hit {
            let sooner = |b: &CastHit| (hit.fraction, -hit.depth) < (b.fraction, -b.depth);
            if best.as_ref().is_none_or(sooner) {
                best = Some(hit);
            }
        }
    });
    best
}

pub(crate) fn turned_box(b: &Aabb, place: impl Fn(V3) -> V3) -> Aabb {
    let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { b.max[k] } else { b.min[k] });
    let corners: [V3; 8] = std::array::from_fn(|i| place(corner(i)));
    around(&corners)
}

/// Contact of a shape with one triangle, with the normal into the triangle.
fn touch(shape: &impl Patch, middle: V3, t: &Triangle, margin: f32) -> Option<Manifold> {
    let into = neg(t.normal);
    let from_plane = |p: V3| dot(sub(p, t.corners[0]), t.normal);
    let lowest = from_plane(shape.support(into)) - shape.margin();
    if lowest > margin || from_plane(middle) < 0.0 {
        return None;
    }
    let single = convex_contact(shape, t, margin)?;
    // Below the triangle, the shortest way out may be sideways or down, which is never right.
    let sideways = dot(single.normal, into) < FLAT;
    if sideways && lowest > -shape.margin() - 1e-3 && dot(single.normal, into) > -1e-3 {
        let s = shares(single.points()[0].on_b, &t.corners);
        let touched = |k: usize| s[(k + 2) % 3] < 1e-3 && t.active >> k & 1 == 1;
        if (0..3).any(touched) {
            return Some(single);
        }
    }
    rest_on_face(&t.corners, t.normal, shape.side(into), margin)
        .map(Manifold::flipped)
        .or_else(|| {
            // A face that is larger than the triangle leaves nothing after clipping, or a round
            // side may miss it although the closest point is inside.
            let on = single.points()[0].on_b;
            let inside = shares(on, &t.corners).iter().all(|s| *s > 1e-3);
            inside.then(|| {
                let p = mul_add(shape.support(into), into, shape.margin());
                Manifold::single(into, p, from_plane(p))
            })
        })
}
