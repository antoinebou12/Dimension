//! Cutting soft bodies along a plane.
//!
//! The plane passes through the tetrahedra, so each one that it hits becomes smaller ones:
//!
//! 1. Corners very close to the plane count as lying on it. The cut then runs through them, and
//!    no tetrahedron gets thinner than a fifth of the old one.
//! 2. Where an edge crosses the plane, a new vertex appears. Its place, speed and rest pose are
//!    the same mix of the two ends.
//! 3. The part on each side of the plane is split into tetrahedra again. Every face is split from
//!    its vertex with the lowest number, so two neighbors always agree without a crack.
//! 4. Tetrahedra that still share a face stay together. Each connected part becomes a body with
//!    its own copy of the vertices on the cut, which is what opens the cut. A crumb too small to
//!    collide with anything stays at its neighbor on the other side.
//!
//! The rest pose of the new pieces comes from the old one, so a body can be cut while it is bent
//! or squeezed: volume, mass, momentum and stress stay as they were.
//!
//! A [`Blade`] can also end inside of a body. Then both sides still hang together behind the cut.

mod blade;

pub use blade::Blade;

use std::collections::{HashMap, HashSet};
use std::fmt;

use mathlib::math3d::{mat3_det, mat3_inverse, mat3_mul};

use crate::math_util::{Mat3, V3, dot, len, mul_add, scale, sub};
use crate::particle::Particle;
use crate::softbody::SoftBody;
use crate::tet::TetMesh;
use crate::world::PhysicsWorld;

/// A corner is moved onto the cut if the cut would leave less than this share of an edge.
const SNAP: f32 = 0.2;
/// New edges are at least this long, in radii of the vertices that collide.
const LEAST_EDGE: f32 = 0.5;

/// A part that is smaller than a cube with this many shortest edges on each side is a crumb.
const CRUMB: f32 = 3.0;

/// The six edges of a tetrahedron.
const EDGES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
/// The four faces of a tetrahedron.
const FACES: [[usize; 3]; 4] = [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]];

/// Why a soft body could not be cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftCutError {
    /// There is no soft body with this index.
    NoSuchBody,
    /// The normal has no direction, or the offset is not finite.
    BadPlane,
    /// A [`Constraint`](crate::Constraint) holds a particle whose number would change.
    Constrained,
}

impl fmt::Display for SoftCutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoSuchBody => "there is no soft body with this index",
            Self::BadPlane => "a plane needs a normal with a direction and a finite offset",
            Self::Constrained => "a constraint holds a particle that the cut would renumber",
        })
    }
}

impl std::error::Error for SoftCutError {}

/// Where a vertex of a [`TetPiece`] lies in the mesh before the cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutVertex {
    /// Corners of one old tetrahedron, each with its share. The shares add up to 1.
    ///
    /// An old vertex has a share of 1 in itself, and a vertex on an old edge has two shares. Only
    /// where a cut ends can a vertex lie inside of a face or a tetrahedron, with three or four.
    /// Places that are not needed have the share 0.
    pub parts: [(usize, f32); 4],
    /// Whether the vertex lies on the cut.
    pub on_cut: bool,
}

impl CutVertex {
    /// A vertex that was there before the cut.
    fn old(vertex: usize) -> Self {
        let rest = (vertex, 0.0);
        Self {
            parts: [(vertex, 1.0), rest, rest, rest],
            on_cut: false,
        }
    }

    /// The vertex on the way from `a` to `b`. Both must lie in the same old tetrahedron.
    fn between(a: &Self, b: &Self, share: f32) -> Self {
        let mut parts = a.parts.map(|(v, s)| (v, s * (1.0 - share)));
        for (v, s) in b.old_corners() {
            let same = parts.iter().position(|p| p.0 == v && p.1 > 0.0);
            let free = || parts.iter().position(|p| p.1 == 0.0);
            if let Some(k) = same.or_else(free) {
                parts[k] = (v, parts[k].1 + s * share);
            }
        }
        Self {
            parts,
            on_cut: false,
        }
    }

    /// Value at this vertex of anything that is known at the old vertices, such as positions.
    #[must_use]
    pub fn mix(&self, old: impl Fn(usize) -> [f32; 3]) -> [f32; 3] {
        let corners = self.old_corners();
        corners.fold([0.0; 3], |sum, (v, share)| mul_add(sum, old(v), share))
    }

    /// The old vertices that this one lies between, each with its share.
    pub fn old_corners(&self) -> impl Iterator<Item = (usize, f32)> {
        self.parts.into_iter().filter(|p| p.1 > 0.0)
    }
}

/// The two sides of a cut that ends inside of a body.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Wound {
    /// Triangles in front of the blade and behind it, each with its vertices in ascending order.
    ///
    /// Vertices that both sides have are where the cut ends.
    pub sides: [Vec<[usize; 3]>; 2],
}

impl Wound {
    /// Whether both sides are there.
    fn is_whole(&self) -> bool {
        self.sides.iter().all(|side| !side.is_empty())
    }
}

/// A connected part of a [`TetMesh`] after a cut.
#[derive(Clone, Debug, PartialEq)]
pub struct TetPiece {
    /// The tetrahedra with their rest pose.
    pub mesh: TetMesh,
    /// Where the vertices come from.
    pub vertices: Vec<CutVertex>,
    /// Whether the piece is on the side to which the normal points. A piece in which the cut ends
    /// is on both sides, and this is the side of its first tetrahedron.
    pub front: bool,
    /// The cut, if both of its sides belong to this piece.
    pub wounds: Vec<Wound>,
}

/// What [`PhysicsWorld::cut_soft_body_traced`] made.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftCut {
    /// Indices of all pieces, the largest first.
    pub pieces: Vec<usize>,
    /// Where the vertices of each piece come from. Empty if the blade opened nothing.
    pub vertices: Vec<Vec<CutVertex>>,
}

/// A new tetrahedron, before it knows its piece.
#[derive(Clone, Copy)]
struct Cell {
    /// Old vertices keep their number, vertices on cut edges come after them.
    ids: [usize; 4],
    dm_inv: Mat3,
    volume: f32,
    front: bool,
}

impl TetMesh {
    /// Splits the mesh along the plane of all points `p` with `normal · p = offset`.
    ///
    /// `positions` may be deformed. Edges shorter than `2 · least_edge` are not cut; the cut
    /// passes through their nearer end instead. Parts smaller than a cube of `3 · least_edge` are
    /// not cut off. Returns the connected parts, the largest first. Together they have the rest
    /// volume of the whole mesh.
    ///
    /// # Panics
    ///
    /// Panics if `positions` has fewer elements than the mesh has vertices.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::TetMesh;
    /// let (vertices, mesh) = TetMesh::cube(3, 1, 1, 1.0);
    /// let pieces = mesh.split_by_plane(&vertices, [1.0, 0.0, 0.0], 0.75, 0.0);
    /// let volume = |i: usize| pieces[i].mesh.rest_volumes.iter().sum::<f32>();
    /// assert_eq!(pieces.len(), 2);
    /// assert!((volume(0) - 2.25).abs() < 1e-4);
    /// assert!((volume(1) - 0.75).abs() < 1e-4);
    /// ```
    #[must_use]
    pub fn split_by_plane(
        &self,
        positions: &[[f32; 3]],
        normal: [f32; 3],
        offset: f32,
        least_edge: f32,
    ) -> Vec<TetPiece> {
        let height: Vec<f32> = positions.iter().map(|p| dot(normal, *p) - offset).collect();
        let on = self.vertices_on_cut(positions, &height, least_edge);
        let side = |v: usize| match on[v] {
            true => 0,
            false if height[v] > 0.0 => 1,
            false => -1,
        };

        let mut cuts = Cuts {
            first: positions.len(),
            vertices: Vec::new(),
            numbers: HashMap::new(),
        };
        let mut cells = Vec::with_capacity(self.tets.len());
        for ((&ids, &dm_inv), &volume) in self.tets.iter().zip(&self.dm_inv).zip(&self.rest_volumes)
        {
            let sides = ids.map(side);
            if sides.contains(&1) && sides.contains(&-1) {
                split_tet(ids, sides, &height, &mut cuts, |ids, shares, front| {
                    let turned = mat3_inverse(&shares).unwrap_or(shares);
                    cells.push(Cell {
                        ids,
                        dm_inv: mat3_mul(&turned, &dm_inv),
                        volume: volume * mat3_det(&shares).abs(),
                        front,
                    });
                });
            } else {
                // Even if all corners are on the plane, most of it is on one side.
                let front = match sides.iter().sum::<i32>() {
                    0 => ids.iter().map(|&v| height[v]).sum::<f32>() > 0.0,
                    sum => sum > 0,
                };
                cells.push(Cell {
                    ids,
                    dm_inv,
                    volume,
                    front,
                });
            }
        }
        let origin = |id: usize| match id.checked_sub(positions.len()) {
            Some(new) => cuts.vertices[new],
            None => CutVertex {
                on_cut: on[id],
                ..CutVertex::old(id)
            },
        };
        let mut groups = connected(&cells);
        let crumb = (CRUMB * least_edge).powi(3);
        if groups.iter().any(|(volume, _)| *volume < crumb) {
            for (_, group) in groups.iter().filter(|(volume, _)| *volume < crumb) {
                group.iter().for_each(|&i| cells[i].front ^= true);
            }
            groups = connected(&cells);
        }
        groups
            .iter()
            .map(|(_, group)| piece(&cells, group, origin))
            .collect()
    }

    /// Finds the vertices so close to the plane that the cut should pass through them.
    fn vertices_on_cut(&self, positions: &[V3], height: &[f32], least_edge: f32) -> Vec<bool> {
        let mut on: Vec<bool> = height.iter().map(|h| *h == 0.0).collect();
        for tet in &self.tets {
            for edge in EDGES.map(|e| e.map(|k| tet[k])) {
                if let Some(near) = near_end(edge, height, positions, least_edge) {
                    on[near] = true;
                }
            }
        }
        on
    }
}

/// The end of an edge that is so close to the place where `height` crosses 0 that a new vertex
/// there would leave a splinter.
fn near_end([a, b]: [usize; 2], height: &[f32], places: &[V3], least_edge: f32) -> Option<usize> {
    if height[a] * height[b] >= 0.0 {
        return None;
    }
    let length = len(sub(places[a], places[b])).max(f32::MIN_POSITIVE);
    let least = (least_edge / length).clamp(SNAP, 0.5);
    let share = height[a] / (height[a] - height[b]);
    if share <= least {
        Some(a)
    } else {
        (1.0 - share <= least).then_some(b)
    }
}

/// The new vertices on cut edges.
struct Cuts {
    /// Number of the first new vertex.
    first: usize,
    vertices: Vec<CutVertex>,
    numbers: HashMap<[usize; 2], usize>,
}

impl Cuts {
    /// Number of the vertex on the edge from `a` to `b`, and its share of the way from `a`.
    fn on_edge(&mut self, a: usize, b: usize, height: &[f32]) -> (usize, f32) {
        let ends = [a.min(b), a.max(b)];
        let [low, high] = ends.map(|v| height[v]);
        let share = low / (low - high);
        let number = *self.numbers.entry(ends).or_insert_with(|| {
            let [low, high] = ends.map(CutVertex::old);
            self.vertices.push(CutVertex {
                on_cut: true,
                ..CutVertex::between(&low, &high, share)
            });
            self.first + self.vertices.len() - 1
        });
        (number, if a < b { share } else { 1.0 - share })
    }
}

/// A corner of a part of a tetrahedron: its number, and its place in the rest pose as shares of
/// the three edges that leave the first corner.
type Corner = (usize, V3);

/// Splits one tetrahedron. Calls `add` for each new one with its corners, the matrix whose
/// columns are its edges in terms of the old edges, and whether it is in front of the plane.
fn split_tet(
    ids: [usize; 4],
    sides: [i32; 4],
    height: &[f32],
    cuts: &mut Cuts,
    mut add: impl FnMut([usize; 4], Mat3, bool),
) {
    let old = |k: usize| -> Corner {
        let mut place = [0.0; 3];
        if k > 0 {
            place[k - 1] = 1.0;
        }
        (ids[k], place)
    };
    let mut between = |j: usize, k: usize| -> Corner {
        let (number, share) = cuts.on_edge(ids[j], ids[k], height);
        let (from, to) = (old(j).1, old(k).1);
        (number, mul_add(from, sub(to, from), share))
    };

    // The cut face. Four corners only appear with two old corners on each side.
    let of_side = |s: i32| (0..4).filter(move |k| sides[*k] == s);
    let (ahead, behind): (Vec<_>, Vec<_>) = (of_side(1).collect(), of_side(-1).collect());
    let mut lid: Vec<Corner> = of_side(0).map(old).collect();
    for (i, &j) in ahead.iter().enumerate() {
        for m in 0..behind.len() {
            // Back and forth, which walks around the four corners.
            let k = behind[if i % 2 == 0 { m } else { behind.len() - 1 - m }];
            lid.push(between(j, k));
        }
    }

    for front in [true, false] {
        let here = if front { 1 } else { -1 };
        let mut faces = vec![lid.clone()];
        for face in FACES {
            let mut part: Vec<Corner> = Vec::with_capacity(4);
            for i in 0..3 {
                let (j, k) = (face[i], face[(i + 1) % 3]);
                if sides[j] != -here {
                    part.push(old(j));
                }
                if sides[j] * sides[k] < 0 {
                    part.push(between(j, k));
                }
            }
            if part.len() > 2 {
                faces.push(part);
            }
        }
        let corners = faces.iter().flatten();
        let Some(&top) = corners.min_by_key(|c| c.0) else {
            continue;
        };
        for face in faces.iter().filter(|f| f.iter().all(|c| c.0 != top.0)) {
            // Both tetrahedra at a face start from its lowest number, so they agree.
            let lowest = (0..face.len()).min_by_key(|&i| face[i].0).unwrap_or(0);
            let around = |i: usize| face[(lowest + i) % face.len()];
            for i in 1..face.len() - 1 {
                let mut tet = [top, around(0), around(i), around(i + 1)];
                let mut shares = columns(&tet);
                if mat3_det(&shares) < 0.0 {
                    tet.swap(2, 3);
                    shares = columns(&tet);
                }
                add(tet.map(|c| c.0), shares, front);
            }
        }
    }
}

/// Matrix with the edges from the first corner to the others as columns.
fn columns(tet: &[Corner; 4]) -> Mat3 {
    let [a, b, c] = [1, 2, 3].map(|k| sub(tet[k].1, tet[0].1));
    [a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]]
}

/// Sorts tetrahedra into connected parts with their volume, the largest first.
fn connected(cells: &[Cell]) -> Vec<(f32, Vec<usize>)> {
    // Two tetrahedra belong together if they share a face and are on the same side.
    let mut faces: Vec<(bool, [usize; 3], usize)> = Vec::with_capacity(4 * cells.len());
    for (i, cell) in cells.iter().enumerate() {
        for face in FACES {
            let mut key = face.map(|k| cell.ids[k]);
            key.sort_unstable();
            faces.push((cell.front, key, i));
        }
    }
    faces.sort_unstable();
    let mut parent: Vec<usize> = (0..cells.len()).collect();
    for pair in faces.windows(2) {
        if (pair[0].0, pair[0].1) == (pair[1].0, pair[1].1) {
            join(&mut parent, [pair[0].2, pair[1].2]);
        }
    }
    groups(cells, &mut parent)
}

/// The first member of the set of `i`, which all links in `parent` lead to.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Makes one set out of the sets of both members.
fn join(parent: &mut [usize], pair: [usize; 2]) {
    let [a, b] = pair.map(|i| root(parent, i));
    parent[a.max(b)] = a.min(b);
}

/// The sets of cells with their volume, the largest first.
fn groups(cells: &[Cell], parent: &mut [usize]) -> Vec<(f32, Vec<usize>)> {
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..cells.len() {
        groups.entry(root(parent, i)).or_default().push(i);
    }
    let mut groups: Vec<(f32, Vec<usize>)> = groups
        .into_values()
        .map(|group| (group.iter().map(|&i| cells[i].volume).sum(), group))
        .collect();
    groups.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].cmp(&b.1[0])));
    groups
}

/// Makes a mesh of its own from the tetrahedra in `group`.
fn piece(cells: &[Cell], group: &[usize], origin: impl Fn(usize) -> CutVertex) -> TetPiece {
    let mut ids: Vec<usize> = group.iter().flat_map(|&i| cells[i].ids).collect();
    ids.sort_unstable();
    ids.dedup();
    let local = |id: usize| ids.binary_search(&id).unwrap_or_default();
    TetPiece {
        mesh: TetMesh {
            tets: group.iter().map(|&i| cells[i].ids.map(local)).collect(),
            dm_inv: group.iter().map(|&i| cells[i].dm_inv).collect(),
            rest_volumes: group.iter().map(|&i| cells[i].volume).collect(),
        },
        vertices: ids.iter().map(|&id| origin(id)).collect(),
        front: cells[group[0]].front,
        wounds: Vec::new(),
    }
}

/// Faces of the surface of `piece` that some cut has made.
///
/// A new triangle lies on the old surface if it was cut out of one old triangle there. That one
/// may come from an earlier cut. All other triangles of the surface are new.
fn cut_faces(
    piece: &TetPiece,
    surface: &HashSet<[usize; 3]>,
    earlier: &HashSet<[usize; 3]>,
) -> Vec<[usize; 3]> {
    let mut faces = piece.mesh.surface();
    faces.iter_mut().for_each(|face| face.sort_unstable());
    faces.retain(|face| match old_face(piece, face) {
        Some(old) if surface.contains(&old) => earlier.contains(&old),
        _ => true,
    });
    faces
}

/// The triangle of the mesh before the cut out of which this one was cut, if there is one.
fn old_face(piece: &TetPiece, face: &[usize; 3]) -> Option<[usize; 3]> {
    let vertices = face.iter().map(|&v| &piece.vertices[v]);
    let mut corners: Vec<usize> = vertices
        .flat_map(CutVertex::old_corners)
        .map(|(v, _)| v)
        .collect();
    corners.sort_unstable();
    corners.dedup();
    corners.try_into().ok()
}

/// The new wound of a piece, and what is left in it of the earlier ones.
fn wounds(piece: &TetPiece, earlier: &[Wound]) -> Vec<Wound> {
    let mut wounds = piece.wounds.clone();
    if earlier.is_empty() {
        return wounds;
    }
    let mut left = vec![Wound::default(); earlier.len()];
    for mut face in piece.mesh.surface() {
        face.sort_unstable();
        let Some(old) = old_face(piece, &face) else {
            continue;
        };
        for (left, wound) in left.iter_mut().zip(earlier) {
            for (left, side) in left.sides.iter_mut().zip(&wound.sides) {
                if side.contains(&old) {
                    left.push(face);
                }
            }
        }
    }
    wounds.extend(left.into_iter().filter(Wound::is_whole));
    wounds
}

impl PhysicsWorld {
    /// Cuts a soft body along the plane of all points `p` with `normal · p = offset`.
    ///
    /// Returns the indices of all pieces. The largest one keeps `index`, the others are added
    /// after the existing soft bodies. If the plane misses the body, the result is `[index]`.
    /// The pieces keep the speed and the stress they had, and collide with each other from now
    /// on. Vertices of the body, and all particles added after it, get new numbers.
    ///
    /// # Errors
    ///
    /// Fails if there is no such body, if the plane has no direction, or if a particle
    /// constraint refers to a vertex of the body or to a particle after it.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::PhysicsWorld;
    /// let mut world = PhysicsWorld::new();
    /// let jelly = world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 1000.0, 1e4, 0.35);
    /// let pieces = world.cut_soft_body(jelly, [1.0, 0.5, 0.0], 0.1)?;
    /// assert_eq!(pieces, [0, 1]);
    /// # Ok::<(), physics::SoftCutError>(())
    /// ```
    pub fn cut_soft_body(
        &mut self,
        index: usize,
        normal: [f32; 3],
        offset: f32,
    ) -> Result<Vec<usize>, SoftCutError> {
        let blade = Blade::new(normal, offset);
        let cut = self.replace_by_pieces(index, &blade, |mesh, places, blade, least_edge| {
            let mut pieces = mesh.split_by_plane(places, blade.normal, blade.offset, least_edge);
            if pieces.len() < 2 {
                pieces.clear();
            }
            pieces
        })?;
        Ok(cut.pieces)
    }

    /// Cuts a soft body along a [`Blade`], which may end inside of it.
    ///
    /// Works like [`cut_soft_body`](Self::cut_soft_body), but a cut that does not go all the way
    /// through leaves a single piece. Its [`wounds`](SoftBody::wounds) are the two sides of the
    /// cut. They collide with each other, so the cut can open and close, but not pass through
    /// itself.
    ///
    /// # Errors
    ///
    /// Fails in the same cases as [`cut_soft_body`](Self::cut_soft_body). An end of the blade
    /// without a direction is a [`SoftCutError::BadPlane`] too.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::{Blade, PhysicsWorld};
    /// let mut world = PhysicsWorld::new();
    /// let jelly = world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 1000.0, 1e4, 0.35);
    /// // From the top to the middle.
    /// let blade = Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0, -1.0, 0.0], 0.0);
    /// assert_eq!(world.cut_soft_body_with(jelly, &blade)?, [jelly]);
    /// assert_eq!(world.state.soft_bodies[jelly].wounds.len(), 1);
    /// # Ok::<(), physics::SoftCutError>(())
    /// ```
    pub fn cut_soft_body_with(
        &mut self,
        index: usize,
        blade: &Blade,
    ) -> Result<Vec<usize>, SoftCutError> {
        Ok(self.cut_soft_body_traced(index, blade)?.pieces)
    }

    /// Like [`cut_soft_body_with`](Self::cut_soft_body_with), and also tells where the vertices of
    /// the pieces come from, so that colors or rest positions can follow.
    ///
    /// # Errors
    ///
    /// The same as for [`cut_soft_body_with`](Self::cut_soft_body_with).
    pub fn cut_soft_body_traced(
        &mut self,
        index: usize,
        blade: &Blade,
    ) -> Result<SoftCut, SoftCutError> {
        self.replace_by_pieces(index, blade, |mesh, places, blade, least_edge| {
            mesh.split_by_blade(places, blade, least_edge)
        })
    }

    /// Replaces a soft body by the pieces that `split` returns. None means that nothing was cut.
    fn replace_by_pieces(
        &mut self,
        index: usize,
        blade: &Blade,
        split: impl Fn(&TetMesh, &[V3], &Blade, f32) -> Vec<TetPiece>,
    ) -> Result<SoftCut, SoftCutError> {
        let state = &mut self.state;
        let body = state
            .soft_bodies
            .get(index)
            .ok_or(SoftCutError::NoSuchBody)?;
        if !blade.is_valid() {
            return Err(SoftCutError::BadPlane);
        }
        let unit = |(v, d): (V3, f32)| (scale(v, 1.0 / len(v)), d / len(v));
        let (normal, offset) = unit((blade.normal, blade.offset));
        let blade = Blade {
            normal,
            offset,
            ends: blade.ends.iter().copied().map(unit).collect(),
        };

        let first = body.particle_offset;
        let range = first..first + body.num_vertices;
        let old = state.particles[range.clone()].to_vec();
        let positions: Vec<V3> = old.iter().map(|p| p.x).collect();
        let radius = old.iter().fold(0.0, |r: f32, p| r.max(p.radius));
        let pieces = split(&body.mesh, &positions, &blade, LEAST_EDGE * radius);
        if pieces.is_empty() {
            return Ok(SoftCut {
                pieces: vec![index],
                vertices: Vec::new(),
            });
        }
        let vertices = pieces.iter().map(|p| p.vertices.clone()).collect();
        let mut constraints = self.integrator.particle_constraints.iter();
        if constraints.any(|c| (0..c.num_particles()).any(|k| c.particle_index(k) >= first)) {
            return Err(SoftCutError::Constrained);
        }

        let density = density(&body.mesh, &old);
        let template = body.clone();
        let surface = template.mesh.surface().into_iter().map(|mut face| {
            face.sort_unstable();
            face
        });
        let surface: HashSet<_> = surface.collect();
        let earlier: HashSet<_> = template.cut_faces.iter().copied().collect();
        let mut particles = Vec::new();
        let mut origins = Vec::new();
        let mut bodies = Vec::with_capacity(pieces.len());
        for piece in pieces {
            let masses = piece.mesh.lumped_masses(piece.vertices.len(), density);
            bodies.push(SoftBody {
                particle_offset: first + particles.len(),
                num_vertices: piece.vertices.len(),
                cut_faces: cut_faces(&piece, &surface, &earlier),
                wounds: wounds(&piece, &template.wounds),
                mesh: piece.mesh,
                ..template.clone()
            });
            particles.extend(piece.vertices.iter().zip(masses).map(|(vertex, mass)| {
                let mut corners = vertex.old_corners();
                // Between fixed vertices nothing could move before the cut either.
                let fixed = corners.all(|(i, _)| old[i].is_kinematic());
                Particle {
                    x: vertex.mix(|i| old[i].x),
                    v: vertex.mix(|i| old[i].v),
                    inv_mass: if fixed { 0.0 } else { 1.0 / mass },
                    radius: vertex.mix(|i| [old[i].radius; 3])[0],
                    phase: old[vertex.parts[0].0].phase,
                }
            }));
            origins.extend(piece.vertices);
        }

        // Everything behind the body in the list of particles moves back.
        let added = particles.len() - old.len();
        let shift = |offset: &mut usize| {
            if *offset > first {
                *offset += added;
            }
        };
        state
            .soft_bodies
            .iter_mut()
            .for_each(|b| shift(&mut b.particle_offset));
        state
            .fluids
            .iter_mut()
            .for_each(|f| shift(&mut f.particle_offset));
        self.integrator
            .particles_were_cut(index, range.clone(), &origins);
        state.particles.splice(range, particles);
        let next = state.soft_bodies.len();
        let mut bodies = bodies.into_iter();
        if let Some(largest) = bodies.next() {
            state.soft_bodies[index] = largest;
        }
        state.soft_bodies.extend(bodies);
        let mut all = vec![index];
        all.extend(next..state.soft_bodies.len());
        Ok(SoftCut {
            pieces: all,
            vertices,
        })
    }
}

/// Density of a soft body, from its vertices that can move.
fn density(mesh: &TetMesh, particles: &[Particle]) -> f32 {
    let volumes = mesh.lumped_masses(particles.len(), 1.0);
    let free = particles.iter().zip(volumes);
    let (mass, volume) = free
        .filter(|(p, _)| !p.is_kinematic())
        .fold((0.0, 0.0), |sum, (p, v)| {
            (sum.0 + 1.0 / p.inv_mass, sum.1 + v)
        });
    if volume > 0.0 { mass / volume } else { 1.0 }
}
