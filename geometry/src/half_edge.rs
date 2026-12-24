//! Half-edge mesh: a triangle mesh that knows its neighbors.
//!
//! Every triangle has three half-edges, one per side, and each knows its twin in the triangle on
//! the other side. That makes it cheap to walk around a vertex and to change the triangles in one
//! place: flip, split or collapse an edge.
//!
//! The half-edges of face `f` are always `3 * f`, `3 * f + 1` and `3 * f + 2`.

use crate::hash::FastMap;
use crate::vec3::lerp;
use crate::{GeometryError, TriMesh};

/// Index of a vertex in the half-edge mesh.
pub type VertexId = usize;
/// Index of a half-edge.
pub type HalfEdgeId = usize;
/// Index of a face.
pub type FaceId = usize;

/// One vertex: position and one outgoing half-edge.
#[derive(Clone, Debug)]
pub struct HeVertex {
    /// Position (x, y, z).
    pub position: [f32; 3],
    /// A half-edge that leaves this vertex. On a border it is the one from which
    /// [`HalfEdgeMesh::outgoing`] reaches all others.
    pub half_edge: HalfEdgeId,
}

/// One half-edge: next (same face), twin (opposite direction), origin vertex, face.
#[derive(Clone, Debug)]
pub struct HalfEdge {
    /// Next half-edge around the face (CCW).
    pub next: HalfEdgeId,
    /// Twin half-edge (same edge, opposite direction). `None` on boundary.
    pub twin: Option<HalfEdgeId>,
    /// Vertex this half-edge leaves from.
    pub origin: VertexId,
    /// Face to the left of this half-edge.
    pub face: Option<FaceId>,
}

/// One face: any half-edge on its boundary.
#[derive(Clone, Debug)]
pub struct HeFace {
    /// Any half-edge on the boundary of this face.
    pub half_edge: HalfEdgeId,
}

/// Half-edge mesh: vertices, half-edges, faces with full connectivity.
#[derive(Clone, Debug, Default)]
pub struct HalfEdgeMesh {
    /// Vertices.
    pub vertices: Vec<HeVertex>,
    /// Half-edges.
    pub half_edges: Vec<HalfEdge>,
    /// Faces.
    pub faces: Vec<HeFace>,
}

const fn after(h: HalfEdgeId) -> HalfEdgeId {
    if h % 3 == 2 {
        h - 2
    } else {
        h + 1
    }
}

const fn before(h: HalfEdgeId) -> HalfEdgeId {
    if h.is_multiple_of(3) {
        h + 2
    } else {
        h - 1
    }
}

fn invalid<T>(why: &str) -> Result<T, GeometryError> {
    Err(GeometryError::InvalidTopology(why.to_string()))
}

impl HalfEdgeMesh {
    /// Builds a half-edge mesh from an indexed triangle mesh.
    ///
    /// Vertices at exactly the same position are joined, and triangles that lose a corner this way
    /// are left out. Where two parts of the surface only touch in a point, each part keeps its own
    /// vertex.
    ///
    /// # Errors
    /// Returns `GeometryError::NonManifold` if more than two triangles share an edge, or if two
    /// neighbors are not turned the same way.
    /// Returns `GeometryError::EmptyInput` if the mesh has no triangles.
    pub fn from_tri_mesh(mesh: &TriMesh) -> Result<Self, GeometryError> {
        let mesh = mesh.welded();
        if mesh.indices.is_empty() {
            return Err(GeometryError::EmptyInput);
        }
        let mut out = Self {
            vertices: mesh
                .positions
                .iter()
                .map(|&position| HeVertex {
                    position,
                    half_edge: usize::MAX,
                })
                .collect(),
            half_edges: Vec::with_capacity(3 * mesh.indices.len()),
            faces: Vec::with_capacity(mesh.indices.len()),
        };
        let mut by_ends: FastMap<(VertexId, VertexId), HalfEdgeId> =
            FastMap::with_capacity_and_hasher(3 * mesh.indices.len(), Default::default());
        for t in &mesh.indices {
            let first = out.push_face(t.map(|v| v as usize));
            for h in first..first + 3 {
                let ends = (out.origin(h), out.target(h));
                if by_ends.insert(ends, h).is_some() {
                    return Err(GeometryError::NonManifold(
                        "two triangles use the same edge in the same direction".to_string(),
                    ));
                }
                if let Some(&twin) = by_ends.get(&(ends.1, ends.0)) {
                    out.link(h, Some(twin));
                }
            }
        }
        // Give every fan of triangles around a vertex its own vertex.
        let mut seen = vec![false; out.half_edges.len()];
        for h in 0..out.half_edges.len() {
            if seen[h] {
                continue;
            }
            let mut v = out.origin(h);
            if out.vertices[v].half_edge != usize::MAX {
                let copy = out.vertices[v].clone();
                v = out.vertices.len();
                out.vertices.push(copy);
            }
            out.anchor(v, h);
            let fan: Vec<_> = out.outgoing(v).collect();
            for g in fan {
                seen[g] = true;
                out.half_edges[g].origin = v;
            }
        }
        Ok(out)
    }

    /// Converts this half-edge mesh back to an indexed triangle mesh.
    #[must_use]
    pub fn to_tri_mesh(&self) -> TriMesh {
        TriMesh {
            positions: self.vertices.iter().map(|v| v.position).collect(),
            indices: (0..self.faces.len())
                .map(|f| self.face_vertices(f).map(|v| v as u32))
                .collect(),
            normals: None,
        }
    }

    /// Vertex that a half-edge leaves.
    #[inline]
    #[must_use]
    pub fn origin(&self, h: HalfEdgeId) -> VertexId {
        self.half_edges[h].origin
    }

    /// Vertex that a half-edge leads to.
    #[inline]
    #[must_use]
    pub fn target(&self, h: HalfEdgeId) -> VertexId {
        self.half_edges[after(h)].origin
    }

    /// Previous half-edge of the same face.
    #[inline]
    #[must_use]
    pub fn previous(&self, h: HalfEdgeId) -> HalfEdgeId {
        before(h)
    }

    /// The three corners of a face.
    #[must_use]
    pub fn face_vertices(&self, face: FaceId) -> [VertexId; 3] {
        [0, 1, 2].map(|k| self.half_edges[3 * face + k].origin)
    }

    /// Positions of the three corners of a face.
    #[must_use]
    pub fn face_positions(&self, face: FaceId) -> [[f32; 3]; 3] {
        self.face_vertices(face).map(|v| self.vertices[v].position)
    }

    /// Half-edges that leave a vertex, one per triangle around it.
    pub fn outgoing(&self, v: VertexId) -> impl Iterator<Item = HalfEdgeId> + '_ {
        let start = self.vertices[v].half_edge;
        std::iter::successors(Some(start), move |&h| {
            self.half_edges[h].twin.map(after).filter(|&g| g != start)
        })
    }

    /// Returns an iterator over vertex indices adjacent to the given vertex.
    pub fn vertex_neighbors(&self, v: VertexId) -> VertexNeighbors<'_> {
        let start = self.vertices[v].half_edge;
        // On a border, the last neighbor has no half-edge that leads to it from here.
        let extra = before(start);
        VertexNeighbors {
            mesh: self,
            start,
            current: Some(start),
            extra: self.half_edges[extra].twin.is_none().then_some(extra),
        }
    }

    /// `true` if the vertex is on a border of the surface.
    #[must_use]
    pub fn is_boundary(&self, v: VertexId) -> bool {
        self.half_edges[before(self.vertices[v].half_edge)]
            .twin
            .is_none()
    }

    /// Replaces the edge between two triangles by the other diagonal of their quadrilateral.
    ///
    /// All ids stay valid; `he_id` and its twin are the new edge.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidTopology` on a border or if the other diagonal exists already.
    pub fn edge_flip(&mut self, he_id: HalfEdgeId) -> Result<(), GeometryError> {
        let h = he_id;
        let Some(t) = self.half_edges[h].twin else {
            return invalid("cannot flip boundary edge");
        };
        let (a, b) = (self.origin(h), self.origin(t));
        let (c, d) = (self.origin(before(h)), self.origin(before(t)));
        if c == d || self.vertex_neighbors(c).any(|v| v == d) {
            return invalid("flip would create an edge that exists already");
        }
        let [bc, ca] = [after(h), before(h)].map(|e| self.half_edges[e].twin);
        let [ad, db] = [after(t), before(t)].map(|e| self.half_edges[e].twin);
        // Triangles abc and bad become dca and cdb.
        for (e, v) in [
            (h, d),
            (after(h), c),
            (before(h), a),
            (t, c),
            (after(t), d),
            (before(t), b),
        ] {
            self.half_edges[e].origin = v;
        }
        self.link(after(h), ca);
        self.link(before(h), ad);
        self.link(after(t), db);
        self.link(before(t), bc);
        for (v, e) in [(a, before(h)), (b, before(t)), (c, after(h)), (d, after(t))] {
            self.anchor(v, e);
        }
        Ok(())
    }

    /// Splits the edge at its midpoint: adds a new vertex and updates connectivity.
    ///
    /// Returns the new vertex id. All ids stay valid, and `he_id` ends at the new vertex.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidTopology` if the half-edge does not exist.
    pub fn edge_split(&mut self, he_id: HalfEdgeId) -> Result<VertexId, GeometryError> {
        let h = he_id;
        if h >= self.half_edges.len() {
            return invalid("no such half-edge");
        }
        let (a, b, c) = (self.origin(h), self.target(h), self.origin(before(h)));
        let twin = self.half_edges[h].twin;
        let middle = lerp(self.vertices[a].position, self.vertices[b].position, 0.5);
        let m = self.vertices.len();
        self.vertices.push(HeVertex {
            position: middle,
            half_edge: h,
        });
        // Triangle abc becomes amc and mbc.
        let bc = self.half_edges[after(h)].twin;
        let n = self.push_face([m, b, c]);
        self.half_edges[after(h)].origin = m;
        self.link(n + 1, bc);
        self.link(n + 2, Some(after(h)));
        let mut anchors = vec![(a, h), (b, n + 1), (c, n + 2), (m, n)];
        if let Some(t) = twin {
            // Triangle bad becomes bmd and mad.
            let d = self.origin(before(t));
            let ad = self.half_edges[after(t)].twin;
            let k = self.push_face([m, a, d]);
            self.half_edges[after(t)].origin = m;
            self.link(k + 1, ad);
            self.link(k + 2, Some(after(t)));
            self.link(k, Some(h));
            self.link(n, Some(t));
            anchors.push((d, k + 2));
        }
        for (v, e) in anchors {
            self.anchor(v, e);
        }
        Ok(m)
    }

    /// Collapses an edge: its target moves into its origin, and the two triangles beside it vanish.
    ///
    /// Returns the id of the remaining vertex, which keeps the position of the origin. Removing
    /// triangles and a vertex changes other ids: the last ones take the free places.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidTopology` if the result would not be a proper surface.
    pub fn edge_collapse(&mut self, he_id: HalfEdgeId) -> Result<VertexId, GeometryError> {
        let h = he_id;
        let twin = self.half_edges[h].twin;
        let (a, b, c) = (self.origin(h), self.target(h), self.origin(before(h)));
        if twin.is_some() && self.is_boundary(a) && self.is_boundary(b) {
            return invalid("collapse would pinch the surface between two borders");
        }
        let around_a: Vec<_> = self.vertex_neighbors(a).collect();
        let shared = self
            .vertex_neighbors(b)
            .filter(|v| around_a.contains(v))
            .count();
        if shared != 1 + usize::from(twin.is_some()) {
            return invalid("collapse would fold the surface onto itself");
        }
        let mut sides = vec![c];
        sides.extend(twin.map(|t| self.origin(before(t))));
        for &v in &sides {
            let needed = if self.is_boundary(v) { 3 } else { 4 };
            if self.vertex_neighbors(v).count() < needed {
                return invalid("collapse would leave a vertex without triangles");
            }
        }
        // Close the gap that each removed triangle leaves.
        let gaps: Vec<_> = std::iter::once(h)
            .chain(twin)
            .map(|e| [after(e), before(e)].map(|s| self.half_edges[s].twin))
            .collect();
        let from_b: Vec<_> = self.outgoing(b).collect();
        for e in from_b {
            self.half_edges[e].origin = a;
        }
        for &[p, q] in &gaps {
            match (p, q) {
                (Some(p), _) => self.link(p, q),
                (None, Some(q)) => self.half_edges[q].twin = None,
                (None, None) => {}
            }
        }
        for e in gaps.iter().flatten().flatten().copied() {
            for e in [e, after(e)] {
                self.anchor(self.origin(e), e);
            }
        }
        let mut faces: Vec<_> = std::iter::once(h).chain(twin).map(|e| e / 3).collect();
        faces.sort_unstable();
        while let Some(f) = faces.pop() {
            self.remove_face(f);
        }
        Ok(self.remove_vertex(b, a))
    }

    /// Collects boundary half-edge loops (each loop is a list of half-edge ids).
    #[must_use]
    pub fn boundary_loops(&self) -> Vec<Vec<HalfEdgeId>> {
        let mut used = vec![false; self.half_edges.len()];
        let mut loops = Vec::new();
        for start in 0..self.half_edges.len() {
            let mut h = start;
            let mut found = Vec::new();
            while self.half_edges[h].twin.is_none() && !used[h] {
                used[h] = true;
                found.push(h);
                // The border goes on with the last half-edge around the next vertex.
                h = self.outgoing(self.target(h)).last().unwrap_or(h);
            }
            if !found.is_empty() {
                loops.push(found);
            }
        }
        loops
    }

    /// Number of vertices.
    #[must_use]
    pub fn num_vertices(&self) -> usize {
        self.vertices.len()
    }

    /// Number of faces.
    #[must_use]
    pub fn num_faces(&self) -> usize {
        self.faces.len()
    }

    /// Number of half-edges.
    #[must_use]
    pub fn num_half_edges(&self) -> usize {
        self.half_edges.len()
    }

    /// Adds a triangle without neighbors and returns its first half-edge.
    fn push_face(&mut self, corners: [VertexId; 3]) -> HalfEdgeId {
        let first = self.half_edges.len();
        for (k, origin) in corners.into_iter().enumerate() {
            self.half_edges.push(HalfEdge {
                next: after(first + k),
                twin: None,
                origin,
                face: Some(first / 3),
            });
        }
        self.faces.push(HeFace { half_edge: first });
        first
    }

    fn link(&mut self, h: HalfEdgeId, twin: Option<HalfEdgeId>) {
        self.half_edges[h].twin = twin;
        if let Some(t) = twin {
            self.half_edges[t].twin = Some(h);
        }
    }

    /// Stores where to start walking around `v`: on a border at its first triangle.
    fn anchor(&mut self, v: VertexId, outgoing: HalfEdgeId) {
        let mut h = outgoing;
        while let Some(g) = self.half_edges[before(h)].twin {
            h = g;
            if h == outgoing {
                break;
            }
        }
        self.vertices[v].half_edge = h;
    }

    /// Removes a triangle that nothing refers to any more. The last triangle takes its place.
    fn remove_face(&mut self, f: FaceId) {
        let last = self.faces.len() - 1;
        if f != last {
            for k in 0..3 {
                let (from, to) = (3 * last + k, 3 * f + k);
                let HalfEdge { twin, origin, .. } = self.half_edges[from];
                self.half_edges[to].origin = origin;
                self.link(to, twin);
                if self.vertices[origin].half_edge == from {
                    self.vertices[origin].half_edge = to;
                }
            }
        }
        self.half_edges.truncate(3 * last);
        self.faces.pop();
    }

    /// Removes an unused vertex. The last vertex takes its place. Returns the new id of `watched`.
    fn remove_vertex(&mut self, v: VertexId, watched: VertexId) -> VertexId {
        let last = self.vertices.len() - 1;
        if v != last {
            let around: Vec<_> = self.outgoing(last).collect();
            for h in around {
                self.half_edges[h].origin = v;
            }
        }
        self.vertices.swap_remove(v);
        if watched == last {
            v
        } else {
            watched
        }
    }
}

/// Iterator over vertex indices adjacent to a given vertex.
pub struct VertexNeighbors<'a> {
    mesh: &'a HalfEdgeMesh,
    start: HalfEdgeId,
    current: Option<HalfEdgeId>,
    extra: Option<HalfEdgeId>,
}

impl Iterator for VertexNeighbors<'_> {
    type Item = VertexId;

    fn next(&mut self) -> Option<VertexId> {
        let Some(h) = self.current else {
            return self.extra.take().map(|e| self.mesh.origin(e));
        };
        self.current = self.mesh.half_edges[h]
            .twin
            .map(after)
            .filter(|&g| g != self.start);
        Some(self.mesh.target(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles that share the edge from 0 to 2.
    fn kite() -> HalfEdgeMesh {
        let positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let mesh =
            TriMesh::from_positions_and_indices(positions, vec![[0, 1, 2], [0, 2, 3]]).unwrap();
        HalfEdgeMesh::from_tri_mesh(&mesh).unwrap()
    }

    fn check(mesh: &HalfEdgeMesh) {
        assert_eq!(mesh.half_edges.len(), 3 * mesh.faces.len());
        for (h, e) in mesh.half_edges.iter().enumerate() {
            assert_eq!((e.next, e.face), (after(h), Some(h / 3)));
            assert_ne!(mesh.origin(h), mesh.target(h));
            if let Some(t) = e.twin {
                assert_eq!(mesh.half_edges[t].twin, Some(h));
                assert_eq!(
                    (mesh.origin(t), mesh.target(t)),
                    (mesh.target(h), mesh.origin(h))
                );
            }
        }
        let mut around = 0;
        for v in 0..mesh.num_vertices() {
            for h in mesh.outgoing(v) {
                assert_eq!(mesh.origin(h), v);
                around += 1;
            }
            let mut neighbors: Vec<_> = mesh.vertex_neighbors(v).collect();
            let count = neighbors.len();
            neighbors.sort_unstable();
            neighbors.dedup();
            assert_eq!(neighbors.len(), count, "vertex {v} has a neighbor twice");
        }
        assert_eq!(
            around,
            mesh.num_half_edges(),
            "some triangles are not reachable"
        );
    }

    #[test]
    fn neighbors_on_a_border_are_complete() {
        let mesh = kite();
        check(&mesh);
        for (v, want) in [
            (0, vec![1, 2, 3]),
            (1, vec![0, 2]),
            (2, vec![0, 1, 3]),
            (3, vec![0, 2]),
        ] {
            let mut found: Vec<_> = mesh.vertex_neighbors(v).collect();
            found.sort_unstable();
            assert_eq!(found, want);
            assert!(mesh.is_boundary(v));
        }
        assert_eq!(
            mesh.boundary_loops()
                .iter()
                .map(Vec::len)
                .collect::<Vec<_>>(),
            [4]
        );
    }

    #[test]
    fn flip_swaps_the_diagonal_and_back() {
        let mut mesh = kite();
        let h = (0..6).find(|&h| mesh.half_edges[h].twin.is_some()).unwrap();
        mesh.edge_flip(h).unwrap();
        check(&mesh);
        assert_eq!([mesh.origin(h), mesh.target(h)].map(|v| v % 2), [1, 1]);
        assert!((mesh.to_tri_mesh().area() - 1.0).abs() < 1e-6);
        mesh.edge_flip(h).unwrap();
        check(&mesh);
        assert_eq!([mesh.origin(h), mesh.target(h)].map(|v| v % 2), [0, 0]);
        let border = (0..6).find(|&h| mesh.half_edges[h].twin.is_none()).unwrap();
        assert!(mesh.edge_flip(border).is_err());
    }

    #[test]
    fn a_tetrahedron_refuses_flips_and_collapses() {
        let p = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let t = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
        let mesh = TriMesh::from_positions_and_indices(p, t).unwrap();
        let mut mesh = HalfEdgeMesh::from_tri_mesh(&mesh).unwrap();
        for h in 0..12 {
            assert!(mesh.edge_flip(h).is_err() && mesh.edge_collapse(h).is_err());
        }
        check(&mesh);
    }

    #[test]
    fn split_keeps_the_surface() {
        for (mesh, border) in [(TriMesh::icosphere(1.0, 1), 0), (kite().to_tri_mesh(), 4)] {
            let mut he = HalfEdgeMesh::from_tri_mesh(&mesh).unwrap();
            for h in 0..he.num_half_edges() {
                let m = he.edge_split(h).unwrap();
                assert_eq!(he.target(h), m);
            }
            check(&he);
            let out = he.to_tri_mesh();
            assert!((out.area() - mesh.area()).abs() < 1e-4);
            assert_eq!(he.boundary_loops().len(), usize::from(border > 0));
        }
    }

    #[test]
    fn a_ball_survives_as_many_collapses_as_possible() {
        let mut mesh = HalfEdgeMesh::from_tri_mesh(&TriMesh::icosphere(1.0, 2)).unwrap();
        let mut h = 0;
        while h < mesh.num_half_edges() {
            let before = mesh.num_faces();
            match mesh.edge_collapse(h) {
                Ok(v) => {
                    assert!(v < mesh.num_vertices());
                    assert_eq!(mesh.num_faces(), before - 2);
                    check(&mesh);
                }
                Err(_) => h += 1,
            }
        }
        // Vertices − edges + faces stays 2.
        assert_eq!(2 * mesh.num_vertices(), mesh.num_faces() + 4);
        assert!(mesh.num_faces() < 20, "{}", mesh.num_faces());
        assert_eq!(mesh.to_tri_mesh().open_edges(), 0);
    }

    #[test]
    fn collapses_on_a_border_keep_one_border() {
        let mut mesh = kite();
        for _ in 0..3 {
            for h in 0..mesh.num_half_edges() {
                mesh.edge_split(h).unwrap();
            }
        }
        let mut h = 0;
        while h < mesh.num_half_edges() {
            if mesh.edge_collapse(h).is_err() {
                h += 1;
            } else {
                check(&mesh);
            }
        }
        assert_eq!(mesh.boundary_loops().len(), 1);
    }

    #[test]
    fn parts_that_touch_in_a_point_get_their_own_vertex() {
        let one = TriMesh::cuboid([0.5; 3]);
        let mut both = one.clone();
        both.positions
            .extend(one.positions.iter().map(|p| p.map(|v| v + 1.0)));
        both.indices
            .extend(one.indices.iter().map(|t| t.map(|v| v + 8)));
        let mesh = HalfEdgeMesh::from_tri_mesh(&both).unwrap();
        check(&mesh);
        assert_eq!(mesh.num_vertices(), 16);
    }

    #[test]
    fn wrong_meshes_are_errors() {
        let p = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let turned = TriMesh::from_positions_and_indices(p, vec![[0, 1, 2], [0, 1, 3]]).unwrap();
        assert!(matches!(
            HalfEdgeMesh::from_tri_mesh(&turned),
            Err(GeometryError::NonManifold(_))
        ));
        assert!(matches!(
            HalfEdgeMesh::from_tri_mesh(&TriMesh::new()),
            Err(GeometryError::EmptyInput)
        ));
    }
}
