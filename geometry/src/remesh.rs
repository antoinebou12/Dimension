//! Isotropic remeshing: Botsch–Kobbelt style split/collapse/flip/smooth.
//!
//! Botsch and Kobbelt, *A Remeshing Approach to Multiresolution Modeling*, 2004.

use crate::vec3::{
    add, area_normal, closest_on_segment, closest_on_triangle, distance, dot, length, lerp,
    normalize, scale, sub,
};
use crate::{GeometryError, HalfEdgeMesh, TriMesh};
use collision::{Aabb, BvhTree};

/// Cosine of the angle from which an edge counts as sharp (45°).
const SHARP: f32 = 0.707;

/// Performs isotropic remeshing for a target mean edge length.
///
/// Each iteration splits long edges, collapses short edges, flips edges for valence, and relaxes
/// the vertices along the surface. Borders and sharp edges stay in place. 5 to 10 iterations are
/// usually enough, however long the edges are: rounds that only cut very long ones do not count.
///
/// # Examples
///
/// ```
/// use geometry::{remesh_isotropic, TriMesh};
/// let cube = TriMesh::cuboid([1.0; 3]);
/// let even = remesh_isotropic(&cube, 0.25, 6)?;
/// assert!(even.num_triangles() > 500);
/// assert!((even.volume() - 8.0).abs() < 0.01);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
///
/// # Errors
/// Returns `GeometryError::EmptyInput` if the mesh has no triangles,
/// `GeometryError::NonManifold` if it is not a proper surface, and
/// `GeometryError::InvalidParameter` if the length is not above zero.
pub fn remesh_isotropic(
    mesh: &TriMesh,
    target_edge_length: f32,
    iterations: usize,
) -> Result<TriMesh, GeometryError> {
    let mut remesher = Remesher::new(mesh, target_edge_length)?;
    if iterations > 0 {
        let extra = remesher.halvings().saturating_sub(1);
        (0..extra + iterations).for_each(|_| remesher.round());
    }
    Ok(remesher.mesh())
}

/// Isotropic remeshing one pass at a time. [`remesh_isotropic`] runs all four in turn.
#[derive(Clone, Debug)]
pub struct Remesher {
    mesh: HalfEdgeMesh,
    target: f32,
    original: Original,
}

/// How far a vertex may move.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Freedom {
    /// Anywhere along the surface.
    Surface,
    /// Only along the sharp edge or border through it. Holds the two neighbors on it.
    Crease([usize; 2]),
    /// Not at all: sharp edges meet or end here.
    Corner,
}

impl Freedom {
    const fn rank(self) -> u8 {
        match self {
            Self::Surface => 0,
            Self::Crease(_) => 1,
            Self::Corner => 2,
        }
    }
}

impl Remesher {
    /// Starts with a mesh and the edge length to reach.
    ///
    /// # Errors
    /// The same as for [`remesh_isotropic`].
    pub fn new(mesh: &TriMesh, target_edge_length: f32) -> Result<Self, GeometryError> {
        if !(target_edge_length > 0.0 && target_edge_length.is_finite()) {
            return Err(GeometryError::InvalidParameter(format!(
                "edge length must be above zero, got {target_edge_length}"
            )));
        }
        let mesh = HalfEdgeMesh::from_tri_mesh(mesh)?;
        let original = Original::new(&mesh);
        Ok(Self {
            mesh,
            target: target_edge_length,
            original,
        })
    }

    /// The current mesh.
    #[must_use]
    pub fn mesh(&self) -> TriMesh {
        self.mesh.to_tri_mesh()
    }

    /// All four passes, one time.
    pub fn round(&mut self) {
        self.split_long_edges();
        self.collapse_short_edges();
        self.flip_edges();
        self.relax();
    }

    /// How often the longest edge must be split in half until it is short enough.
    #[must_use]
    pub fn halvings(&self) -> usize {
        let longest = (0..self.mesh.num_half_edges())
            .map(|h| self.length(h))
            .fold(0.0, f32::max);
        let ratio = longest / (4.0 / 3.0 * self.target);
        ratio.log2().ceil().clamp(0.0, 32.0) as usize
    }

    /// Splits edges longer than 4/3 of the target in the middle, each one once. Returns how many
    /// it split.
    ///
    /// Half of a very long edge is still too long, but the other passes should repair the thin
    /// triangles around it before the next split. Otherwise each of them becomes many tiny ones.
    pub fn split_long_edges(&mut self) -> usize {
        let limit = 4.0 / 3.0 * self.target;
        let mut long: Vec<(f32, [usize; 2])> = (0..self.mesh.num_half_edges())
            .filter(|&h| self.mesh.half_edges[h].twin.is_none_or(|t| h < t))
            .map(|h| (self.length(h), [self.mesh.origin(h), self.mesh.target(h)]))
            .filter(|(l, _)| *l > limit)
            .collect();
        // The longest first, because that gives the better triangles.
        long.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut count = 0;
        for (_, [a, b]) in long {
            // Splits move other edges to new ids, so look this one up by its ends.
            let edge = self.mesh.outgoing(a).find(|&h| self.mesh.target(h) == b);
            let edge = edge.or_else(|| self.mesh.outgoing(b).find(|&h| self.mesh.target(h) == a));
            count += usize::from(edge.is_some_and(|h| self.mesh.edge_split(h).is_ok()));
        }
        count
    }

    /// Collapses edges shorter than 4/5 of the target, unless that would make another edge too
    /// long, turn a triangle over or remove a sharp edge. Returns how many it collapsed.
    pub fn collapse_short_edges(&mut self) -> usize {
        let limit = 4.0 / 5.0 * self.target;
        let mut count = 0;
        let mut h = 0;
        while h < self.mesh.num_half_edges() {
            if self.length(h) < limit && self.collapse(h) {
                count += 1; // Another edge has this id now, so look at it again.
            } else {
                h += 1;
            }
        }
        count
    }

    /// Flips edges where that brings the vertices closer to six neighbors (four on a border).
    /// Returns how many it flipped.
    pub fn flip_edges(&mut self) -> usize {
        let mesh = &self.mesh;
        let mut degree: Vec<i32> = (0..mesh.num_vertices())
            .map(|v| mesh.vertex_neighbors(v).count() as i32)
            .collect();
        let ideal: Vec<i32> = (0..mesh.num_vertices())
            .map(|v| if mesh.is_boundary(v) { 4 } else { 6 })
            .collect();
        let mut count = 0;
        for h in 0..self.mesh.num_half_edges() {
            let mesh = &self.mesh;
            let Some(t) = mesh.half_edges[h]
                .twin
                .filter(|&t| h < t && !self.is_sharp(h))
            else {
                continue;
            };
            let ends = [mesh.origin(h), mesh.origin(t)];
            let tips = [mesh.origin(mesh.previous(h)), mesh.origin(mesh.previous(t))];
            let off = |v: usize, change: i32| (degree[v] + change - ideal[v]).pow(2);
            let now: i32 = ends.iter().chain(&tips).map(|&v| off(v, 0)).sum();
            let then: i32 = ends.iter().map(|&v| off(v, -1)).sum::<i32>()
                + tips.iter().map(|&v| off(v, 1)).sum::<i32>();
            if then >= now || !self.flip_keeps_the_shape(ends, tips) {
                continue;
            }
            if self.mesh.edge_flip(h).is_ok() {
                ends.iter().for_each(|&v| degree[v] -= 1);
                tips.iter().for_each(|&v| degree[v] += 1);
                count += 1;
            }
        }
        count
    }

    /// Moves each vertex toward the middle of its neighbors, but only along the surface, and then
    /// back onto the original one.
    pub fn relax(&mut self) {
        let mesh = &self.mesh;
        let at = |v: usize| mesh.vertices[v].position;
        let moved: Vec<_> = (0..mesh.num_vertices())
            .map(|v| {
                let p = at(v);
                match self.freedom(v) {
                    Freedom::Corner => p,
                    Freedom::Crease([a, b]) => {
                        let along = normalize(sub(at(b), at(a)));
                        let step = dot(sub(lerp(at(a), at(b), 0.5), p), along);
                        self.original.closest_on_crease(add(p, scale(along, step)))
                    }
                    Freedom::Surface => {
                        let (mut sum, mut count, mut normal) = ([0.0; 3], 0.0, [0.0; 3]);
                        for h in mesh.outgoing(v) {
                            sum = add(sum, at(mesh.target(h)));
                            count += 1.0;
                            normal = add(normal, area_normal(mesh.face_positions(h / 3)));
                        }
                        let normal = normalize(normal);
                        let step = sub(scale(sum, 1.0 / count), p);
                        let flat = sub(step, scale(normal, dot(step, normal)));
                        self.original.closest(add(p, flat), self.target)
                    }
                }
            })
            .collect();
        for (v, position) in moved.into_iter().enumerate() {
            let old = std::mem::replace(&mut self.mesh.vertices[v].position, position);
            let turned = self.mesh.outgoing(v).any(|h| {
                let new = self.mesh.face_positions(h / 3);
                let before = new.map(|q| if q == position { old } else { q });
                dot(area_normal(new), area_normal(before)) <= 0.0
            });
            if turned {
                self.mesh.vertices[v].position = old;
            }
        }
    }

    fn length(&self, h: usize) -> f32 {
        let [a, b] = [self.mesh.origin(h), self.mesh.target(h)];
        distance(
            self.mesh.vertices[a].position,
            self.mesh.vertices[b].position,
        )
    }

    fn is_sharp(&self, h: usize) -> bool {
        is_sharp(&self.mesh, h)
    }

    fn freedom(&self, v: usize) -> Freedom {
        let mesh = &self.mesh;
        let mut ends = [usize::MAX; 2];
        let mut count = 0;
        let last = mesh.previous(mesh.vertices[v].half_edge);
        let border = mesh.half_edges[last]
            .twin
            .is_none()
            .then(|| mesh.origin(last));
        let sharp = mesh
            .outgoing(v)
            .filter(|&h| self.is_sharp(h))
            .map(|h| mesh.target(h));
        for end in sharp.chain(border) {
            if count < 2 {
                ends[count] = end;
            }
            count += 1;
        }
        match count {
            0 => Freedom::Surface,
            2 => {
                // A crease that turns a corner itself must keep that corner.
                let p = mesh.vertices[v].position;
                let [u, w] = ends.map(|e| normalize(sub(mesh.vertices[e].position, p)));
                if dot(u, w) < -SHARP {
                    Freedom::Crease(ends)
                } else {
                    Freedom::Corner
                }
            }
            _ => Freedom::Corner,
        }
    }

    fn collapse(&mut self, h: usize) -> bool {
        let mesh = &self.mesh;
        let (a, b) = (mesh.origin(h), mesh.target(h));
        let (free_a, free_b) = (self.freedom(a), self.freedom(b));
        let [p, q] = [a, b].map(|v| mesh.vertices[v].position);
        // The vertex that is less free decides where the result is.
        let place = match (free_a.rank(), free_b.rank()) {
            (2, 2) => return false,
            (0, 0) => lerp(p, q, 0.5),
            (x, y) => {
                if x.min(y) == 1 && !self.is_sharp(h) {
                    return false; // It would pull a crease away from its place.
                }
                if x >= y {
                    p
                } else {
                    q
                }
            }
        };
        let limit = 4.0 / 3.0 * self.target;
        for v in [a, b] {
            // An edge that is far too long still waits for more splits, so it may grow a little.
            // Without that, the thin triangles along it could not go away.
            let old = mesh.vertices[v].position;
            if mesh.vertex_neighbors(v).any(|n| {
                let end = mesh.vertices[n].position;
                let before = distance(end, old);
                let allowed = if before > 2.0 * limit {
                    1.1 * before
                } else {
                    limit
                };
                distance(end, place) > allowed
            }) {
                return false;
            }
            for e in mesh.outgoing(v) {
                let corners = mesh.face_vertices(e / 3);
                if corners.contains(&a) && corners.contains(&b) {
                    continue;
                }
                let old = mesh.face_positions(e / 3);
                let mut new = old;
                for k in 0..3 {
                    if corners[k] == v {
                        new[k] = place;
                    }
                }
                let (before, after) = (normalize(area_normal(old)), normalize(area_normal(new)));
                if dot(before, after) < SHARP {
                    return false;
                }
            }
        }
        match self.mesh.edge_collapse(h) {
            Ok(v) => {
                self.mesh.vertices[v].position = place;
                true
            }
            Err(_) => false,
        }
    }

    /// `true` if flipping turns no triangle over and does not bend the surface.
    fn flip_keeps_the_shape(&self, [a, b]: [usize; 2], [c, d]: [usize; 2]) -> bool {
        let at = |v: usize| self.mesh.vertices[v].position;
        let [a, b, c, d] = [a, b, c, d].map(at);
        let old = normalize(add(area_normal([a, b, c]), area_normal([b, a, d])));
        [[d, c, a], [c, d, b]].iter().all(|t| {
            let new = area_normal(*t);
            let longest = [(0, 1), (1, 2), (2, 0)]
                .iter()
                .map(|&(i, j): &(usize, usize)| distance(t[i], t[j]))
                .fold(0.0, f32::max);
            dot(new, old) > 0.9 * length(new) && length(new) > 0.05 * longest * longest
        })
    }
}

/// `true` on a border and where two triangles meet at more than 45°.
fn is_sharp(mesh: &HalfEdgeMesh, h: usize) -> bool {
    mesh.half_edges[h].twin.is_none_or(|t| {
        let [m, n] = [h, t].map(|e| area_normal(mesh.face_positions(e / 3)));
        dot(m, n) < SHARP * length(m) * length(n)
    })
}

/// The surface at the start, to put vertices back onto it.
#[derive(Clone, Debug)]
struct Original {
    triangles: Vec<[[f32; 3]; 3]>,
    tree: BvhTree<u32>,
    creases: Vec<[[f32; 3]; 2]>,
}

impl Original {
    fn new(mesh: &HalfEdgeMesh) -> Self {
        let triangles: Vec<_> = (0..mesh.num_faces())
            .map(|f| mesh.face_positions(f))
            .collect();
        let items: Vec<_> = triangles
            .iter()
            .enumerate()
            .map(|(i, t)| (i as u32, crate::mesh::triangle_bounds(t)))
            .collect();
        let creases = (0..mesh.num_half_edges())
            .filter(|&h| mesh.half_edges[h].twin.is_none_or(|t| h < t) && is_sharp(mesh, h))
            .map(|h| [mesh.origin(h), mesh.target(h)].map(|v| mesh.vertices[v].position))
            .collect();
        Self {
            triangles,
            tree: BvhTree::build(&items),
            creases,
        }
    }

    /// Closest point of the surface. `guess` is about how far away it is.
    fn closest(&self, p: [f32; 3], guess: f32) -> [f32; 3] {
        let mut reach = guess;
        loop {
            let query = Aabb::new(p, p).expand(reach);
            let mut best = (f32::INFINITY, p);
            self.tree.for_each_overlap(&query, |i| {
                let q = closest_on_triangle(p, self.triangles[i as usize]);
                let d = distance(p, q);
                if d < best.0 {
                    best = (d, q);
                }
            });
            // A hit outside of the searched ball could hide a closer one.
            if best.0 <= reach {
                return best.1;
            }
            reach *= 2.0;
            if !reach.is_finite() {
                return p;
            }
        }
    }

    fn closest_on_crease(&self, p: [f32; 3]) -> [f32; 3] {
        self.creases
            .iter()
            .map(|&[a, b]| closest_on_segment(p, a, b))
            .min_by(|a, b| distance(p, *a).total_cmp(&distance(p, *b)))
            .unwrap_or(p)
    }
}
