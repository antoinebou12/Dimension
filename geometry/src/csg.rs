//! Constructive solid geometry: boolean operations on watertight triangle meshes.
//!
//! [`CsgCut`] works in four steps:
//!
//! 1. A bounding volume hierarchy finds the triangles of both meshes that may cross.
//! 2. Where an edge of one mesh goes through a triangle of the other, there is a new vertex. Two
//!    of them make the line along which two triangles cross.
//! 3. Every crossed triangle is cut along its lines.
//! 4. The lines divide both surfaces into parts. Each part is completely inside or outside of the
//!    other mesh, so one test per part is enough.
//!
//! The operations then only pick parts: the union takes everything outside, the intersection
//! everything inside, and the difference takes A outside of B and B inside of A, turned around.
//!
//! Faces in the same plane have no clear crossing. To avoid them, B is moved by a millionth of the
//! size while cutting, and vertices that end up at almost the same place are joined afterwards.

use crate::{GeometryError, InsideTest, TriMesh};
use collision::BvhTree;
use std::collections::{HashMap, HashSet};

type P3 = [f64; 3];
type P2 = [f64; 2];

/// CSG operation type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsgOp {
    /// A ∪ B: all points in A or B.
    Union,
    /// A ∩ B: points in both A and B.
    Intersection,
    /// A \ B: points in A but not in B.
    Difference,
}

/// Computes the union of two watertight meshes.
///
/// # Examples
///
/// ```
/// use geometry::{csg_union, TriMesh};
/// let a = TriMesh::cuboid([1.0; 3]);
/// let b = a.map_positions(|[x, y, z]| [x + 1.0, y + 0.5, z + 0.5]);
/// let both = csg_union(&a, &b)?;
/// assert!(both.is_closed());
/// assert!((both.volume() - (8.0 + 8.0 - 1.0 * 1.5 * 1.5)).abs() < 1e-3);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
///
/// # Errors
/// The same as for [`CsgCut::new`].
pub fn csg_union(a: &TriMesh, b: &TriMesh) -> Result<TriMesh, GeometryError> {
    Ok(CsgCut::new(a, b)?.result(CsgOp::Union))
}

/// Computes the intersection of two watertight meshes. It has no triangles if they do not overlap.
///
/// # Errors
/// The same as for [`CsgCut::new`].
pub fn csg_intersection(a: &TriMesh, b: &TriMesh) -> Result<TriMesh, GeometryError> {
    Ok(CsgCut::new(a, b)?.result(CsgOp::Intersection))
}

/// Computes the difference A \ B (points in A but not in B).
///
/// # Errors
/// The same as for [`CsgCut::new`].
pub fn csg_difference(a: &TriMesh, b: &TriMesh) -> Result<TriMesh, GeometryError> {
    Ok(CsgCut::new(a, b)?.result(CsgOp::Difference))
}

/// Two meshes, cut along the lines where they cross. One cut gives the results of all operations.
#[derive(Clone, Debug)]
pub struct CsgCut {
    /// Vertices of A, then of B, then those on the lines.
    positions: Vec<[f32; 3]>,
    pieces: Vec<Piece>,
    lines: Vec<[u32; 2]>,
    /// Vertices closer than this are joined in the result.
    tolerance: f32,
}

/// A triangle of A or B, or a part of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Corners, as indices of [`CsgCut::positions`].
    pub corners: [u32; 3],
    /// `true` if it is a part of B.
    pub from_b: bool,
    /// `true` if it is inside of the other mesh.
    pub inside: bool,
}

impl CsgCut {
    /// Cuts two meshes along the lines where they cross.
    ///
    /// Vertices at the same position are joined first, and a mesh that is inside out is turned.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if either mesh has no triangles,
    /// `GeometryError::NonManifold` if one is not closed, and `GeometryError::DegenerateMesh` if
    /// no clean cut was found, for example because a mesh crosses itself.
    pub fn new(a: &TriMesh, b: &TriMesh) -> Result<Self, GeometryError> {
        let [a, b] = [solid(a, "first")?, solid(b, "second")?];
        let size = [&a, &b]
            .iter()
            .flat_map(|m| m.positions.iter().flatten())
            .fold(0.0_f32, |size, v| size.max(v.abs()));
        // Different directions, none of them along an axis, a diagonal or a common angle.
        for direction in [
            [0.53, 0.79, 0.31],
            [-0.71, 0.37, 0.59],
            [0.29, -0.67, -0.83],
        ] {
            let shift = direction.map(|d: f64| 1e-6 * d * f64::from(size));
            if let Some(cut) = Self::with_shift(&a, &b, shift, 1e-5 * size) {
                return Ok(cut);
            }
        }
        Err(GeometryError::DegenerateMesh(
            "the meshes could not be cut cleanly; one of them may cross itself".to_string(),
        ))
    }

    /// All vertices of the cut meshes.
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }

    /// All triangles of both meshes after cutting.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The lines where the two surfaces cross, as pairs of indices of [`Self::positions`].
    #[must_use]
    pub fn lines(&self) -> &[[u32; 2]] {
        &self.lines
    }

    /// Puts together the parts that belong to one operation. The mesh is closed, or empty.
    #[must_use]
    pub fn result(&self, op: CsgOp) -> TriMesh {
        let triangles = self.pieces.iter().filter_map(|piece| {
            let [a, b, c] = piece.corners;
            match op {
                CsgOp::Union => (!piece.inside).then_some([a, b, c]),
                CsgOp::Intersection => piece.inside.then_some([a, b, c]),
                CsgOp::Difference if piece.from_b => piece.inside.then_some([a, c, b]),
                CsgOp::Difference => (!piece.inside).then_some([a, b, c]),
            }
        });
        join_close(&self.positions, triangles, self.tolerance)
    }

    fn with_shift(a: &TriMesh, b: &TriMesh, shift: P3, tolerance: f32) -> Option<Self> {
        let first_b = a.positions.len() as u32;
        let mut exact: Vec<P3> = a.positions.iter().map(|p| p.map(f64::from)).collect();
        exact.extend(b.positions.iter().map(|p| {
            let p = p.map(f64::from);
            [0, 1, 2].map(|k| p[k] + shift[k])
        }));
        let of_b = b.indices.iter().map(|t| t.map(|v| v + first_b));
        let triangles: Vec<[u32; 3]> = a.indices.iter().copied().chain(of_b).collect();
        let count_a = a.indices.len();

        // 1. Pairs that may cross.
        let bounds: Vec<_> = triangles
            .iter()
            .map(|t| {
                let corners = t.map(|v| exact[v as usize].map(|v| v as f32));
                crate::mesh::triangle_bounds(&corners).expand(tolerance)
            })
            .collect();
        let items: Vec<_> = (count_a..triangles.len())
            .map(|t| (t as u32, bounds[t]))
            .collect();
        let tree = BvhTree::build(&items);

        // 2. New vertices, one for each edge that goes through a triangle.
        let mut crossings = Crossings::default();
        let mut lines = Vec::new();
        let mut cuts: HashMap<u32, Cut> = HashMap::new();
        for (ta, bounds) in bounds[..count_a].iter().enumerate() {
            for tb in tree.intersect_aabb(bounds) {
                let ends = crossings.ends(&mut exact, &triangles, ta as u32, tb);
                match ends[..] {
                    [] => {}
                    [p, q] => {
                        lines.push([p.vertex, q.vertex]);
                        for (own, of_a) in [(ta as u32, true), (tb, false)] {
                            let cut = cuts.entry(own).or_default();
                            cut.lines.push([p.vertex, q.vertex]);
                            for end in [p, q] {
                                cut.add(end, end.edge_of_a == of_a);
                            }
                        }
                    }
                    _ => return None, // Rounding gave an impossible crossing.
                }
            }
        }

        // 3. Cut the crossed triangles.
        let mut pieces: Vec<([u32; 3], bool)> = Vec::with_capacity(triangles.len());
        for (t, &whole) in triangles.iter().enumerate() {
            match cuts.get(&(t as u32)) {
                None => pieces.push((whole, t >= count_a)),
                Some(cut) => {
                    let parts = cut.apply(whole, &exact)?;
                    pieces.extend(parts.into_iter().map(|p| (p, t >= count_a)));
                }
            }
        }

        // 4. Inside or outside, once for every part between the lines.
        let inside = classify(&pieces, &lines, &exact, count_a, &triangles);
        let mut positions = a.positions.clone();
        positions.extend(&b.positions);
        positions.extend(exact[positions.len()..].iter().map(|p| p.map(|v| v as f32)));
        Some(Self {
            positions,
            pieces: pieces
                .into_iter()
                .zip(inside)
                .map(|((corners, from_b), inside)| Piece {
                    corners,
                    from_b,
                    inside,
                })
                .collect(),
            lines,
            tolerance,
        })
    }
}

/// Joins equal vertices, checks that the mesh is closed and turns its faces outward.
fn solid(mesh: &TriMesh, name: &str) -> Result<TriMesh, GeometryError> {
    if mesh.indices.is_empty() {
        return Err(GeometryError::EmptyInput);
    }
    let mut mesh = mesh.welded();
    let open = mesh.open_edges();
    if open > 0 || mesh.indices.is_empty() {
        return Err(GeometryError::NonManifold(format!(
            "the {name} mesh is not closed, it has {open} open edges"
        )));
    }
    if mesh.volume() < 0.0 {
        mesh.indices.iter_mut().for_each(|t| t.swap(1, 2));
    }
    Ok(mesh)
}

fn minus(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Six times the signed volume of a tetrahedron.
fn volume6(a: P3, b: P3, c: P3, d: P3) -> f64 {
    dot(cross(minus(b, a), minus(c, a)), minus(d, a))
}

/// End of a line: where an edge goes through a triangle.
#[derive(Clone, Copy, Debug)]
struct End {
    vertex: u32,
    /// The edge, with the smaller index first.
    edge: [u32; 2],
    /// How far along the edge, from 0 to 1.
    along: f64,
    edge_of_a: bool,
}

/// Vertices on the lines, by the edge and the triangle that make them. Both meshes ask for the
/// same names, so they get the same vertex and fit together exactly.
#[derive(Default)]
struct Crossings {
    found: HashMap<([u32; 2], u32), (u32, f64)>,
}

impl Crossings {
    /// Ends of the line where triangle `ta` of A crosses triangle `tb` of B: none or two.
    fn ends(&mut self, exact: &mut Vec<P3>, triangles: &[[u32; 3]], ta: u32, tb: u32) -> Vec<End> {
        let (a, b) = (triangles[ta as usize], triangles[tb as usize]);
        let at = |v: u32| exact[v as usize];
        // Side of each corner to the plane of the other triangle.
        let side = |t: [u32; 3], v: u32| volume6(at(t[0]), at(t[1]), at(t[2]), at(v));
        let (sides_a, sides_b) = (a.map(|v| side(b, v)), b.map(|v| side(a, v)));
        let one_side = |s: [f64; 3]| s.iter().all(|v| *v > 0.0) || s.iter().all(|v| *v <= 0.0);
        if one_side(sides_a) || one_side(sides_b) {
            return Vec::new();
        }
        // On which side edges of A pass edges of B, always worked out in the same order.
        let edges = |t: [u32; 3]| [0, 1, 2].map(|k| [t[k], t[(k + 1) % 3]]);
        let sorted = |[u, v]: [u32; 2]| [u.min(v), u.max(v)];
        let passes = edges(a).map(|ea| {
            edges(b).map(|eb| {
                let ([p, q], [u, v]) = (sorted(ea), sorted(eb));
                let value = volume6(at(p), at(q), at(u), at(v));
                // Turning one of the edges around changes the sign.
                (value > 0.0) != ((ea != [p, q]) != (eb != [u, v]))
            })
        });
        let mut ends = Vec::new();
        for k in 0..3 {
            let next = (k + 1) % 3;
            let row = passes[k];
            if (sides_a[k] > 0.0) != (sides_a[next] > 0.0) && row[0] == row[1] && row[1] == row[2] {
                ends.push((sorted(edges(a)[k]), tb, b, true));
            }
            let column = [passes[0][k], passes[1][k], passes[2][k]];
            if (sides_b[k] > 0.0) != (sides_b[next] > 0.0)
                && column[0] == column[1]
                && column[1] == column[2]
            {
                ends.push((sorted(edges(b)[k]), ta, a, false));
            }
        }
        ends.into_iter()
            .map(|(edge, triangle, corners, edge_of_a)| {
                let (vertex, along) = *self.found.entry((edge, triangle)).or_insert_with(|| {
                    let [p, q] = edge.map(|v| exact[v as usize]);
                    let [x, y, z] = corners.map(|v| exact[v as usize]);
                    let (from, to) = (volume6(x, y, z, p), volume6(x, y, z, q));
                    let along = from / (from - to);
                    exact.push([0, 1, 2].map(|k| p[k] + along * (q[k] - p[k])));
                    (exact.len() as u32 - 1, along)
                });
                End {
                    vertex,
                    edge,
                    along,
                    edge_of_a,
                }
            })
            .collect()
    }
}

/// Everything that crosses one triangle.
#[derive(Default)]
struct Cut {
    on_edges: Vec<End>,
    within: Vec<u32>,
    lines: Vec<[u32; 2]>,
}

impl Cut {
    fn add(&mut self, end: End, own_edge: bool) {
        if own_edge {
            if self.on_edges.iter().all(|e| e.vertex != end.vertex) {
                self.on_edges.push(end);
            }
        } else if !self.within.contains(&end.vertex) {
            self.within.push(end.vertex);
        }
    }

    /// Cuts a triangle into smaller ones so that every line is a side of some of them.
    fn apply(&self, whole: [u32; 3], exact: &[P3]) -> Option<Vec<[u32; 3]>> {
        let [a, b, c] = whole.map(|v| exact[v as usize]);
        let normal = cross(minus(b, a), minus(c, a));
        // Look at the triangle along the axis from which it seems largest.
        let axis = (0..3).max_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))?;
        let (mut u, mut v) = ((axis + 1) % 3, (axis + 2) % 3);
        if normal[axis] < 0.0 {
            std::mem::swap(&mut u, &mut v);
        }
        let mut flat = Flat {
            at: whole
                .into_iter()
                .chain(self.on_edges.iter().map(|e| e.vertex))
                .chain(self.within.iter().copied())
                .map(|i| (i, [exact[i as usize][u], exact[i as usize][v]]))
                .collect(),
            triangles: vec![whole],
            fixed: HashSet::new(),
        };
        for k in 0..3 {
            let (from, to) = (whole[k], whole[(k + 1) % 3]);
            let edge = [from.min(to), from.max(to)];
            let mut on: Vec<&End> = self.on_edges.iter().filter(|e| e.edge == edge).collect();
            on.sort_unstable_by(|p, q| p.along.total_cmp(&q.along));
            if from > to {
                on.reverse();
            }
            let mut start = from;
            for end in on {
                flat.split_side(start, to, end.vertex)?;
                start = end.vertex;
            }
        }
        for &vertex in &self.within {
            flat.insert(vertex)?;
        }
        for &line in &self.lines {
            flat.enforce(line)?;
        }
        flat.improve();
        Some(flat.triangles)
    }
}

/// A flat triangulation that keeps some of its edges.
struct Flat {
    at: HashMap<u32, P2>,
    triangles: Vec<[u32; 3]>,
    fixed: HashSet<[u32; 2]>,
}

impl Flat {
    /// Twice the area, above zero if the corners run counter-clockwise.
    fn area(&self, [a, b, c]: [u32; 3]) -> f64 {
        let [a, b, c] = [self.at[&a], self.at[&b], self.at[&c]];
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }

    /// 1 for a triangle with equal sides, 0 for a line, and less if it is turned over.
    fn quality(&self, t: [u32; 3]) -> f64 {
        let side = |i: usize| {
            let (p, q) = (self.at[&t[i]], self.at[&t[(i + 1) % 3]]);
            (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)
        };
        2.0 * 3.0_f64.sqrt() * self.area(t) / (side(0) + side(1) + side(2)).max(1e-300)
    }

    /// The triangle with the side from `p` to `q`, and its third corner.
    fn beside(&self, p: u32, q: u32) -> Option<(usize, u32)> {
        self.triangles.iter().enumerate().find_map(|(i, t)| {
            (0..3)
                .find(|&k| t[k] == p && t[(k + 1) % 3] == q)
                .map(|k| (i, t[(k + 2) % 3]))
        })
    }

    fn split_side(&mut self, p: u32, q: u32, new: u32) -> Option<()> {
        let (i, tip) = self.beside(p, q)?;
        self.triangles[i] = [p, new, tip];
        self.triangles.push([new, q, tip]);
        Some(())
    }

    fn insert(&mut self, new: u32) -> Option<()> {
        // The triangle that holds the point, or comes closest to it after rounding.
        let depth = |t: &[u32; 3]| {
            let whole = self.area(*t).max(1e-300);
            (0..3)
                .map(|k| self.area([t[k], t[(k + 1) % 3], new]) / whole)
                .fold(f64::INFINITY, f64::min)
        };
        let i = (0..self.triangles.len())
            .max_by(|&i, &j| depth(&self.triangles[i]).total_cmp(&depth(&self.triangles[j])))?;
        let [a, b, c] = self.triangles[i];
        self.triangles[i] = [a, b, new];
        self.triangles.extend([[b, c, new], [c, a, new]]);
        // Only sides opposite to the new point can have become bad, and those behind a flipped one.
        let mut open = vec![[a, b], [b, c], [c, a]];
        while let Some([p, q]) = open.pop() {
            if self.flip_if_better(p, q) {
                open.extend(
                    self.triangles
                        .iter()
                        .filter_map(|t| (0..3).find(|&k| t[k] == new).map(|k| (t, k)))
                        .map(|(t, k)| [t[(k + 1) % 3], t[(k + 2) % 3]])
                        .filter(|side| side.contains(&p) != side.contains(&q)),
                );
            }
        }
        Some(())
    }

    /// Flips the side from `p` to `q` if that makes the worse of its two triangles better.
    fn flip_if_better(&mut self, p: u32, q: u32) -> bool {
        let (Some((_, c)), Some((_, d))) = (self.beside(p, q), self.beside(q, p)) else {
            return false;
        };
        let worse = |one, two| self.quality(one).min(self.quality(two));
        worse([c, p, d], [d, q, c]) > worse([p, q, c], [q, p, d]) + 1e-9
            && self.flip(p, q).is_some()
    }

    /// Flips the side from `p` to `q` if both new triangles are proper ones.
    fn flip(&mut self, p: u32, q: u32) -> Option<[u32; 2]> {
        let ((i, c), (j, d)) = (self.beside(p, q)?, self.beside(q, p)?);
        let (one, two) = ([c, p, d], [d, q, c]);
        if self.area(one) <= 0.0 || self.area(two) <= 0.0 {
            return None;
        }
        self.triangles[i] = one;
        self.triangles[j] = two;
        Some([c, d])
    }

    /// Makes a line a side of the triangles, by flipping everything that crosses it (Sloan, 1993).
    fn enforce(&mut self, [p, q]: [u32; 2]) -> Option<()> {
        self.fixed.insert([p.min(q), p.max(q)]);
        let left = |s: &Self, v: u32| s.area([p, q, v]) > 0.0;
        for _ in 0..200 {
            if self.beside(p, q).or_else(|| self.beside(q, p)).is_some() {
                return Some(());
            }
            let sides: Vec<[u32; 2]> = self
                .triangles
                .iter()
                .flat_map(|t| [0, 1, 2].map(|k| [t[k], t[(k + 1) % 3]]))
                .filter(|&[u, v]| u < v && ![u, v].iter().any(|w| *w == p || *w == q))
                .filter(|&[u, v]| {
                    left(self, u) != left(self, v)
                        && (self.area([u, v, p]) > 0.0) != (self.area([u, v, q]) > 0.0)
                })
                .collect();
            let mut flipped = false;
            for [u, v] in sides {
                flipped |= self.flip(u, v).is_some();
            }
            if !flipped {
                return None;
            }
        }
        None
    }

    /// Flips sides that are not fixed as long as that makes the worse of two triangles better.
    fn improve(&mut self) {
        for _ in 0..10 {
            let mut changed = false;
            let sides: Vec<[u32; 2]> = self
                .triangles
                .iter()
                .flat_map(|t| [0, 1, 2].map(|k| [t[k], t[(k + 1) % 3]]))
                .filter(|&[u, v]| u < v && !self.fixed.contains(&[u, v]))
                .collect();
            for [p, q] in sides {
                changed |= self.flip_if_better(p, q);
            }
            if !changed {
                break;
            }
        }
    }
}

/// For each piece, whether it is inside of the other mesh.
fn classify(
    pieces: &[([u32; 3], bool)],
    lines: &[[u32; 2]],
    exact: &[P3],
    count_a: usize,
    triangles: &[[u32; 3]],
) -> Vec<bool> {
    let borders: HashSet<[u32; 2]> = lines.iter().map(|&[p, q]| [p.min(q), p.max(q)]).collect();
    let mut part: Vec<usize> = (0..pieces.len()).collect();
    fn root(part: &mut [usize], mut i: usize) -> usize {
        while part[i] != i {
            part[i] = part[part[i]];
            i = part[i];
        }
        i
    }
    let mut first: HashMap<[u32; 2], usize> = HashMap::with_capacity(2 * pieces.len());
    for (i, (t, _)) in pieces.iter().enumerate() {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let side = [p.min(q), p.max(q)];
            if borders.contains(&side) {
                continue;
            }
            let other = *first.entry(side).or_insert(i);
            let (x, y) = (root(&mut part, i), root(&mut part, other));
            part[x] = y;
        }
    }
    // Ask at the middle of the largest triangle, which is the farthest from any rounding.
    let corners = |t: [u32; 3]| t.map(|v| exact[v as usize]);
    let mut largest: HashMap<usize, (f64, usize)> = HashMap::new();
    for (i, (t, _)) in pieces.iter().enumerate() {
        let [a, b, c] = corners(*t);
        let n = cross(minus(b, a), minus(c, a));
        let size = dot(n, n);
        let best = largest.entry(root(&mut part, i)).or_insert((size, i));
        if size > best.0 {
            *best = (size, i);
        }
    }
    let solid = |range: &[[u32; 3]]| {
        InsideTest::from_triangles(range.iter().map(|t| corners(*t)).collect())
    };
    let (in_a, in_b) = (solid(&triangles[..count_a]), solid(&triangles[count_a..]));
    let answers: HashMap<usize, bool> = largest
        .into_iter()
        .map(|(root, (_, i))| {
            let (t, from_b) = pieces[i];
            let [a, b, c] = corners(t);
            let middle = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            (
                root,
                (if from_b { &in_a } else { &in_b }).winding(middle) != 0,
            )
        })
        .collect();
    (0..pieces.len())
        .map(|i| answers[&root(&mut part, i)])
        .collect()
}

/// Joins vertices that are closer than `tolerance`, and removes what becomes flat that way: a
/// triangle with two equal corners, or two triangles back to back. Neither opens the surface.
fn join_close(
    positions: &[[f32; 3]],
    triangles: impl Iterator<Item = [u32; 3]>,
    tolerance: f32,
) -> TriMesh {
    let cell = |p: [f32; 3]| p.map(|v| (f64::from(v) / f64::from(tolerance)).floor() as i64);
    let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let mut kept: Vec<[f32; 3]> = Vec::new();
    let mut new_index = vec![u32::MAX; positions.len()];
    let triangles: Vec<[u32; 3]> = triangles.collect();
    // In the order of the vertices, so that those of the input win over those on the lines.
    let mut used: Vec<u32> = triangles.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    for v in used {
        let p = positions[v as usize];
        let [x, y, z] = cell(p);
        let near = (-1..=1)
            .flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])))
            .filter_map(|c| grid.get(&c))
            .flatten()
            .copied()
            .find(|&k| crate::vec3::distance(kept[k as usize], p) <= tolerance);
        new_index[v as usize] = near.unwrap_or_else(|| {
            let index = kept.len() as u32;
            kept.push(p);
            grid.entry([x, y, z]).or_default().push(index);
            index
        });
    }
    let mut waiting: HashMap<[u32; 3], Vec<(usize, bool)>> = HashMap::new();
    let mut indices: Vec<Option<[u32; 3]>> = Vec::with_capacity(triangles.len());
    for t in triangles {
        let [a, b, c] = t.map(|v| new_index[v as usize]);
        if a == b || b == c || a == c {
            continue;
        }
        // The same corners in sorted order, and whether that is an odd number of swaps away.
        let mut key = [a, b, c];
        key.sort_unstable();
        let odd = [a, b, c] != key && [b, c, a] != key && [c, a, b] != key;
        let same = waiting.entry(key).or_default();
        if let Some(k) = same.iter().position(|(_, other)| *other != odd) {
            let (back, _) = same.swap_remove(k);
            indices[back] = None;
        } else {
            same.push((indices.len(), odd));
            indices.push(Some([a, b, c]));
        }
    }
    TriMesh {
        positions: kept,
        indices: indices.into_iter().flatten().collect(),
        normals: None,
    }
    .welded()
}
