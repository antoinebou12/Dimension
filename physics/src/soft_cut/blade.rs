//! Cuts that end inside of a body.
//!
//! A plane that goes on forever always leaves two pieces. A blade has an end, so both sides of the
//! cut can still hang together behind it:
//!
//! 1. Every edge that crosses the plane where the blade is gets split there, one edge after the
//!    other. Splitting an edge divides all tetrahedra around it, so neighbors always agree, and
//!    tetrahedra far away from the blade stay as they are.
//! 2. The faces that now lie in the plane are split in the same way where the blade ends.
//! 3. The faces that are completely under the blade are open from now on.
//! 4. Around each vertex of an open face, tetrahedra stay together if a way leads from one to the
//!    other without crossing an open face. Each such group gets its own copy of the vertex. At the
//!    end of the cut there is always a way around, so the vertex there stays one.

use std::collections::{BTreeSet, HashMap, HashSet};

use mathlib::math3d::{mat3_inverse, mat3_mul};

use super::{
    CRUMB, Cell, CutVertex, EDGES, FACES, TetPiece, Wound, columns, groups, join, near_end, root,
};
use crate::math_util::{V3, dot, len, mul_add, sub};
use crate::tet::TetMesh;

/// A flat blade that may end inside of a body.
///
/// It lies in the plane of all points `p` with `normal · p = offset`, and covers the part of it
/// that all of its `ends` allow.
///
/// # Examples
///
/// ```
/// use physics::{Blade, TetMesh};
/// let (vertices, mesh) = TetMesh::cube(4, 4, 4, 0.25);
/// // From the top down to half of the height.
/// let blade = Blade::new([1.0, 0.0, 0.0], 0.5).until([0.0, -1.0, 0.0], -0.5);
/// let pieces = mesh.split_by_blade(&vertices, &blade, 0.0);
/// // The block is still in one piece, but the cut has two sides.
/// assert_eq!(pieces.len(), 1);
/// assert_eq!(pieces[0].wounds.len(), 1);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Blade {
    /// Points to the front side of the cut.
    pub normal: [f32; 3],
    /// Distance of the plane from the origin, times the length of the normal.
    pub offset: f32,
    /// The blade only covers points `p` with `direction · p <= reach`, for each pair here.
    pub ends: Vec<([f32; 3], f32)>,
}

impl Blade {
    /// A blade without an end. It cuts everything in its plane.
    #[must_use]
    pub fn new(normal: [f32; 3], offset: f32) -> Self {
        Self {
            normal,
            offset,
            ends: Vec::new(),
        }
    }

    /// Ends the blade: it covers no point with `direction · p > reach`.
    #[must_use]
    pub fn until(mut self, direction: [f32; 3], reach: f32) -> Self {
        self.ends.push((direction, reach));
        self
    }

    /// Whether all directions point somewhere and all numbers are finite.
    pub(super) fn is_valid(&self) -> bool {
        let planes = self.ends.iter().copied();
        let mut planes = planes.chain([(self.normal, self.offset)]);
        planes.all(|(v, d)| len(v).is_finite() && len(v) > 0.0 && d.is_finite())
    }
}

/// A face, as its three vertices in ascending order.
type Face = [usize; 3];

/// The four faces of a tetrahedron.
fn faces(ids: [usize; 4]) -> [Face; 4] {
    FACES.map(|face| {
        let mut key = face.map(|k| ids[k]);
        key.sort_unstable();
        key
    })
}

/// A mesh whose edges are split one by one.
struct Refiner {
    /// Old vertices keep their number, new ones come after them.
    vertices: Vec<CutVertex>,
    places: Vec<V3>,
    /// The side of the plane on which each vertex is: 1, -1, or 0 on the cut.
    sides: Vec<i32>,
    /// For each end of the blade, how far each vertex is beyond it. 0 is exactly at the end.
    beyond: Vec<Vec<f32>>,
    cells: Vec<Cell>,
    /// The cells around each vertex. Some of them may have lost the vertex since then.
    around: Vec<Vec<usize>>,
}

impl Refiner {
    /// Splits the edge from `a` to `b`, and with it all tetrahedra around it.
    fn split_edge(&mut self, a: usize, b: usize, share: f32) {
        let new = self.vertices.len();
        let vertex = CutVertex::between(&self.vertices[a], &self.vertices[b], share);
        self.vertices.push(vertex);
        let way = sub(self.places[b], self.places[a]);
        self.places.push(mul_add(self.places[a], way, share));
        self.sides.push(0);
        for values in &mut self.beyond {
            values.push(values[a] + share * (values[b] - values[a]));
        }
        self.around.push(Vec::new());

        for i in self.around[a].clone() {
            let cell = self.cells[i];
            let find = |v: usize| cell.ids.iter().position(|id| *id == v);
            let (Some(from), Some(to)) = (find(a), find(b)) else {
                continue;
            };
            // In one part the new vertex takes the place of `b`, in the other one that of `a`.
            let [with_a, with_b] = [(to, share), (from, 1.0 - share)].map(|(k, size)| {
                let mut corners = [0, 1, 2, 3].map(|k| (cell.ids[k], corner(k)));
                let way = sub(corner(to), corner(from));
                corners[k] = (new, mul_add(corner(from), way, share));
                let shares = columns(&corners);
                let turned = mat3_inverse(&shares).unwrap_or(shares);
                Cell {
                    ids: corners.map(|c| c.0),
                    dm_inv: mat3_mul(&turned, &cell.dm_inv),
                    volume: cell.volume * size,
                    front: cell.front,
                }
            });
            self.around[new].push(i);
            self.cells[i] = with_a;
            for v in with_b.ids {
                self.around[v].push(self.cells.len());
            }
            self.cells.push(with_b);
        }
    }

    /// Decides for each cell on which side of the plane it is.
    fn choose_sides(&mut self, height: impl Fn(V3) -> f32) {
        for cell in &mut self.cells {
            cell.front = match cell.ids.iter().map(|&v| self.sides[v]).sum::<i32>() {
                // Even if all corners count as lying on the plane, most of it is on one side.
                0 => {
                    cell.ids
                        .iter()
                        .map(|&v| height(self.places[v]))
                        .sum::<f32>()
                        > 0.0
                }
                sum => sum > 0,
            };
        }
    }

    /// Faces on the cut that have a cell in front of them and one behind.
    fn faces_on_cut(&self) -> Vec<Face> {
        let mut seen: HashMap<Face, bool> = HashMap::new();
        let mut found = Vec::new();
        for cell in &self.cells {
            for face in faces(cell.ids) {
                let on_cut = face.iter().all(|&v| self.sides[v] == 0);
                if on_cut && seen.insert(face, cell.front) == Some(!cell.front) {
                    found.push(face);
                }
            }
        }
        found
    }

    /// Splits the faces on the cut where the blade ends.
    fn split_at_end(&mut self, (direction, reach): (V3, f32), least_edge: f32) {
        let beyond = |p: &V3| dot(direction, *p) - reach;
        let exact: Vec<f32> = self.places.iter().map(beyond).collect();
        let on_cut = self.faces_on_cut();
        let edges = on_cut
            .iter()
            .flat_map(|&[a, b, c]| [[a, b], [a, c], [b, c]]);
        let edges: BTreeSet<[usize; 2]> = edges.collect();
        let mut values = exact.clone();
        for &[a, b] in &edges {
            if let Some(near) = near_end([a, b], &exact, &self.places, least_edge) {
                values[near] = 0.0;
            }
        }
        let crossing = edges.iter().filter(|[a, b]| values[*a] * values[*b] < 0.0);
        let crossing: Vec<_> = crossing.collect();
        self.beyond.push(values);
        for &&[a, b] in &crossing {
            self.split_edge(a, b, exact[a] / (exact[a] - exact[b]));
            // Without rounding it would be 0 already.
            if let Some(last) = self.beyond.last_mut().and_then(|values| values.last_mut()) {
                *last = 0.0;
            }
        }
    }

    /// Whether a face on the cut is completely under the blade.
    fn is_covered(&self, face: &Face) -> bool {
        self.beyond.iter().all(|values| {
            let at = face.map(|v| values[v]);
            at.iter().all(|v| *v <= 0.0) && at.iter().any(|v| *v < 0.0)
        })
    }
}

/// Corner `k` of a tetrahedron, as shares of the three edges that leave its first corner.
fn corner(k: usize) -> V3 {
    [1, 2, 3].map(|i| if i == k { 1.0 } else { 0.0 })
}

impl TetMesh {
    /// Cuts the mesh along a [`Blade`], which may end inside of it.
    ///
    /// Returns the connected parts, the largest first. If the cut does not go all the way through,
    /// this is a single one, and its [`wounds`](TetPiece::wounds) are the two sides of the cut. If
    /// the blade opens nothing, the result is empty.
    ///
    /// `positions` and `least_edge` work as in [`split_by_plane`](Self::split_by_plane). Only
    /// tetrahedra close to the blade are split.
    ///
    /// # Panics
    ///
    /// Panics if `positions` has fewer elements than the mesh has vertices.
    #[must_use]
    pub fn split_by_blade(
        &self,
        positions: &[[f32; 3]],
        blade: &Blade,
        least_edge: f32,
    ) -> Vec<TetPiece> {
        let height = |p: V3| dot(blade.normal, p) - blade.offset;
        let heights: Vec<f32> = positions.iter().map(|p| height(*p)).collect();
        let on = self.vertices_on_cut(positions, &heights, least_edge);
        let side = |(on, height): (&bool, &f32)| match on {
            true => 0,
            false if *height > 0.0 => 1,
            false => -1,
        };
        let mut around = vec![Vec::new(); positions.len()];
        for (i, tet) in self.tets.iter().enumerate() {
            tet.iter().for_each(|&v| around[v].push(i));
        }
        let rest = self.dm_inv.iter().zip(&self.rest_volumes);
        let cells = self.tets.iter().zip(rest);
        let mut mesh = Refiner {
            vertices: (0..positions.len()).map(CutVertex::old).collect(),
            places: positions.to_vec(),
            sides: on.iter().zip(&heights).map(side).collect(),
            beyond: Vec::new(),
            cells: cells
                .map(|(&ids, (&dm_inv, &volume))| Cell {
                    ids,
                    dm_inv,
                    volume,
                    front: false,
                })
                .collect(),
            around,
        };

        for [a, b] in self.edges_under(blade, positions, &heights, &mesh.sides) {
            mesh.split_edge(a, b, heights[a] / (heights[a] - heights[b]));
        }
        mesh.choose_sides(height);
        for end in &blade.ends {
            mesh.split_at_end(*end, least_edge);
        }
        let on_cut = mesh.faces_on_cut().into_iter();
        let mut open: HashSet<Face> = on_cut.filter(|face| mesh.is_covered(face)).collect();

        let mut parts = connected(&mesh.cells, &open);
        let crumb = (CRUMB * least_edge).powi(3);
        if parts.len() > 1 && parts.iter().any(|(volume, _)| *volume < crumb) {
            for (_, cells) in parts.iter().filter(|(volume, _)| *volume < crumb) {
                for face in cells.iter().flat_map(|&i| faces(mesh.cells[i].ids)) {
                    open.remove(&face);
                }
            }
            parts = connected(&mesh.cells, &open);
        }
        let copies = copies(&mesh.cells, &open, mesh.vertices.len());
        open.iter()
            .flatten()
            .for_each(|&v| mesh.vertices[v].on_cut = true);
        let pieces: Vec<TetPiece> = parts
            .iter()
            .map(|(_, cells)| piece(&mesh, cells, &copies, &open))
            .collect();
        // Without a second copy of any vertex, the faces are open only by name.
        let opened = pieces.iter().map(|p| p.vertices.len()).sum::<usize>() > mesh.vertices.len();
        if opened { pieces } else { Vec::new() }
    }

    /// The edges that cross the plane, of all tetrahedra that the blade reaches.
    fn edges_under(
        &self,
        blade: &Blade,
        positions: &[V3],
        heights: &[f32],
        sides: &[i32],
    ) -> BTreeSet<[usize; 2]> {
        let crosses = |[a, b]: &[usize; 2]| sides[*a] * sides[*b] < 0;
        let mut found = BTreeSet::new();
        for tet in &self.tets {
            let edges = EDGES.map(|e| e.map(|k| tet[k]));
            // Corners of the part of the plane inside of this tetrahedron.
            let mut section: Vec<V3> = Vec::with_capacity(4);
            for [a, b] in edges.into_iter().filter(crosses) {
                let share = heights[a] / (heights[a] - heights[b]);
                let way = sub(positions[b], positions[a]);
                section.push(mul_add(positions[a], way, share));
            }
            if section.is_empty() {
                continue;
            }
            let corners = tet.iter().filter(|v| sides[**v] == 0);
            section.extend(corners.map(|&v| positions[v]));
            let mut ends = blade.ends.iter();
            if ends.all(|(direction, reach)| section.iter().any(|p| dot(*direction, *p) < *reach)) {
                let crossing = edges.into_iter().filter(crosses);
                found.extend(crossing.map(|[a, b]| [a.min(b), a.max(b)]));
            }
        }
        found
    }
}

/// Calls `visit` for each closed face between two cells, with both cells.
fn closed_faces(cells: &[Cell], open: &HashSet<Face>, mut visit: impl FnMut(Face, [usize; 2])) {
    let mut all: Vec<(Face, usize)> = Vec::with_capacity(4 * cells.len());
    for (i, cell) in cells.iter().enumerate() {
        all.extend(faces(cell.ids).map(|face| (face, i)));
    }
    all.sort_unstable();
    for pair in all.windows(2) {
        if pair[0].0 == pair[1].0 && !open.contains(&pair[0].0) {
            visit(pair[0].0, [pair[0].1, pair[1].1]);
        }
    }
}

/// Sorts the cells into connected parts with their volume, the largest first.
fn connected(cells: &[Cell], open: &HashSet<Face>) -> Vec<(f32, Vec<usize>)> {
    let mut parent: Vec<usize> = (0..cells.len()).collect();
    closed_faces(cells, open, |_, pair| join(&mut parent, pair));
    groups(cells, &mut parent)
}

/// For each corner of each cell, which copy of its vertex it gets.
fn copies(cells: &[Cell], open: &HashSet<Face>, vertices: usize) -> Vec<[usize; 4]> {
    let mut touched = vec![false; vertices];
    open.iter().flatten().for_each(|&v| touched[v] = true);
    // Corner k of cell i has the number 4 i + k.
    let mut parent: Vec<usize> = (0..4 * cells.len()).collect();
    closed_faces(cells, open, |face, pair| {
        for v in face.into_iter().filter(|v| touched[*v]) {
            let number = |i: usize| {
                let k = cells[i].ids.iter().position(|id| *id == v);
                4 * i + k.unwrap_or_default()
            };
            join(&mut parent, pair.map(number));
        }
    });
    let mut copy = |i: usize, k: usize| match touched[cells[i].ids[k]] {
        true => root(&mut parent, 4 * i + k),
        false => 0,
    };
    (0..cells.len())
        .map(|i| [0, 1, 2, 3].map(|k| copy(i, k)))
        .collect()
}

/// Makes a mesh of its own from some of the cells.
fn piece(mesh: &Refiner, cells: &[usize], copies: &[[usize; 4]], open: &HashSet<Face>) -> TetPiece {
    // The vertex comes first, so vertices keep their order.
    let name = |i: usize, k: usize| (mesh.cells[i].ids[k], copies[i][k]);
    let corners = cells.iter().flat_map(|&i| [0, 1, 2, 3].map(|k| name(i, k)));
    let mut names: Vec<(usize, usize)> = corners.collect();
    names.sort_unstable();
    names.dedup();
    let local = |i: usize, k: usize| names.binary_search(&name(i, k)).unwrap_or_default();

    let mut sides = [HashSet::new(), HashSet::new()];
    for &i in cells {
        let ids = [0, 1, 2, 3].map(|k| local(i, k));
        for (old, new) in faces(mesh.cells[i].ids).into_iter().zip(faces(ids)) {
            if open.contains(&old) {
                sides[usize::from(!mesh.cells[i].front)].insert(new);
            }
        }
    }
    // A face with the same vertices on both sides has not opened.
    let [ahead, behind] = &sides;
    let mut wound = Wound {
        sides: [
            ahead.difference(behind).copied().collect(),
            behind.difference(ahead).copied().collect(),
        ],
    };
    wound.sides.iter_mut().for_each(|side| side.sort_unstable());

    let own = || cells.iter().map(|&i| &mesh.cells[i]);
    TetPiece {
        mesh: TetMesh {
            tets: cells
                .iter()
                .map(|&i| [0, 1, 2, 3].map(|k| local(i, k)))
                .collect(),
            dm_inv: own().map(|c| c.dm_inv).collect(),
            rest_volumes: own().map(|c| c.volume).collect(),
        },
        vertices: names.iter().map(|&(v, _)| mesh.vertices[v]).collect(),
        front: own().next().is_some_and(|c| c.front),
        wounds: Vec::from_iter(wound.is_whole().then_some(wound)),
    }
}
