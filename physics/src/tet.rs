//! Tetrahedral mesh topology: vertices, tetrahedra, rest-pose data.
//!
//! [`TetMesh`] stores the connectivity and precomputed inverse rest-shape
//! matrices (Dm⁻¹) and rest volumes used by Neo-Hookean constraints.

use mathlib::math3d::{mat3_det, mat3_inverse};

/// Tetrahedral mesh: connectivity and rest-pose data.
///
/// Each tetrahedron references four particle indices. The precomputed
/// `dm_inv` and `rest_volumes` arrays are parallel to `tets`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TetMesh {
    /// Tetrahedra as 4-tuples of particle indices `[p0, p1, p2, p3]`.
    pub tets: Vec<[usize; 4]>,
    /// Inverse rest-shape matrices Dm⁻¹ (one 3×3 row-major per tet).
    pub dm_inv: Vec<[f32; 9]>,
    /// Rest-pose volumes V₀ (one per tet, always positive).
    pub rest_volumes: Vec<f32>,
}

impl TetMesh {
    /// Build a [`TetMesh`] from vertex positions and tet indices.
    ///
    /// Computes Dm⁻¹ and V₀ for each tetrahedron. Tetrahedra whose rest-shape
    /// matrix is singular (degenerate) are assigned identity Dm⁻¹ and zero volume.
    ///
    /// # Arguments
    ///
    /// * `positions` — vertex positions (x, y, z) for all particles.
    /// * `tets` — tetrahedral indices (each references 4 positions).
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::tet::TetMesh;
    /// let verts = vec![
    ///     [0.0, 0.0, 0.0],
    ///     [1.0, 0.0, 0.0],
    ///     [0.0, 1.0, 0.0],
    ///     [0.0, 0.0, 1.0],
    /// ];
    /// let mesh = TetMesh::from_vertices_and_tets(&verts, vec![[0, 1, 2, 3]]);
    /// assert_eq!(mesh.tets.len(), 1);
    /// assert!(mesh.rest_volumes[0] > 0.0);
    /// ```
    #[must_use]
    pub fn from_vertices_and_tets(positions: &[[f32; 3]], tets: Vec<[usize; 4]>) -> Self {
        let mut dm_inv = Vec::with_capacity(tets.len());
        let mut rest_volumes = Vec::with_capacity(tets.len());

        for tet in &tets {
            let p0 = positions[tet[0]];
            let p1 = positions[tet[1]];
            let p2 = positions[tet[2]];
            let p3 = positions[tet[3]];

            // Dm = [p1-p0 | p2-p0 | p3-p0] as columns → row-major storage
            let dm = edges_to_mat3(&p0, &p1, &p2, &p3);
            let det = mat3_det(&dm);
            let vol = det.abs() / 6.0;

            if let Some(inv) = mat3_inverse(&dm) {
                dm_inv.push(inv);
            } else {
                // Degenerate tet — use identity as fallback
                dm_inv.push([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
            }
            rest_volumes.push(vol);
        }

        Self {
            tets,
            dm_inv,
            rest_volumes,
        }
    }

    /// Generate a regular tetrahedral mesh from a cube grid.
    ///
    /// Creates `nx × ny × nz` hex cells, each subdivided into 6 tetrahedra,
    /// with the given `spacing` between adjacent vertices.
    ///
    /// Returns `(positions, TetMesh)`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::tet::TetMesh;
    /// let (verts, mesh) = TetMesh::cube(2, 2, 2, 1.0);
    /// assert_eq!(verts.len(), 27); // (2+1)^3
    /// assert_eq!(mesh.tets.len(), 2 * 2 * 2 * 6); // 6 tets per cell
    /// ```
    #[must_use]
    pub fn cube(nx: usize, ny: usize, nz: usize, spacing: f32) -> (Vec<[f32; 3]>, Self) {
        Self::cells([nx, ny, nz], spacing, |_| true)
    }

    /// Like [`cube`](Self::cube), but only with the cells for which `filled` says yes, so you can
    /// build letters, rings and stairs. Vertices without a cell are left out.
    ///
    /// Returns `(positions, TetMesh)`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::tet::TetMesh;
    /// // An L: three cells, and the fourth corner of the square is empty.
    /// let (verts, mesh) = TetMesh::cells([2, 2, 1], 1.0, |[x, y, _]| x == 0 || y == 0);
    /// assert_eq!(verts.len(), 2 * 8);
    /// assert_eq!(mesh.tets.len(), 3 * 6);
    /// ```
    #[must_use]
    pub fn cells(
        size: [usize; 3],
        spacing: f32,
        filled: impl Fn([usize; 3]) -> bool,
    ) -> (Vec<[f32; 3]>, Self) {
        let [nx, ny, nz] = size;
        let (vx, vy, vz) = (nx + 1, ny + 1, nz + 1);
        let idx = |ix: usize, it: usize, iz: usize| -> usize { iz * vy * vx + it * vx + ix };

        let mut tets = Vec::with_capacity(nx * ny * nz * 6);
        for iz in 0..nz {
            for it in 0..ny {
                for ix in 0..nx {
                    if !filled([ix, it, iz]) {
                        continue;
                    }
                    let v0 = idx(ix, it, iz);
                    let v1 = idx(ix + 1, it, iz);
                    let v2 = idx(ix + 1, it + 1, iz);
                    let v3 = idx(ix, it + 1, iz);
                    let v4 = idx(ix, it, iz + 1);
                    let v5 = idx(ix + 1, it, iz + 1);
                    let v6 = idx(ix + 1, it + 1, iz + 1);
                    let v7 = idx(ix, it + 1, iz + 1);

                    // Six tetrahedra around the diagonal v0-v6 (Kuhn). Neighboring cells
                    // split their shared face the same way, so the mesh has no cracks.
                    tets.push([v0, v5, v1, v6]);
                    tets.push([v0, v1, v2, v6]);
                    tets.push([v0, v2, v3, v6]);
                    tets.push([v0, v3, v7, v6]);
                    tets.push([v0, v7, v4, v6]);
                    tets.push([v0, v4, v5, v6]);
                }
            }
        }

        // Number only the vertices that a cell uses, in the same order as before.
        let mut numbers = vec![usize::MAX; vx * vy * vz];
        for v in tets.iter().flatten() {
            numbers[*v] = 0;
        }
        let mut positions = Vec::new();
        for (v, number) in numbers.iter_mut().enumerate() {
            if *number == 0 {
                *number = positions.len();
                let at = [v % vx, v / vx % vy, v / (vx * vy)];
                positions.push(at.map(|i| i as f32 * spacing));
            }
        }
        for v in tets.iter_mut().flatten() {
            *v = numbers[*v];
        }

        let mesh = Self::from_vertices_and_tets(&positions, tets);
        (positions, mesh)
    }

    /// Where the `num_vertices` vertices were in the shape without stress, and to which connected
    /// part each of them belongs. The first vertex of each part is at the origin.
    ///
    /// The mesh only remembers the edges of its tetrahedra, so this walks from one to the next.
    #[must_use]
    pub fn rest_positions(&self, num_vertices: usize) -> Vec<([f32; 3], usize)> {
        let mut around = vec![Vec::new(); num_vertices];
        for (i, tet) in self.tets.iter().enumerate() {
            for &v in tet {
                around[v].push(i);
            }
        }
        let mut found = vec![None; num_vertices];
        let mut parts = 0;
        for start in 0..num_vertices {
            if found[start].is_some() {
                continue;
            }
            found[start] = Some(([0.0; 3], parts));
            let mut open = vec![start];
            while let Some(v) = open.pop() {
                let here = found[v].map_or([0.0; 3], |(place, _)| place);
                for &i in &around[v] {
                    let Some(edges) = mat3_inverse(&self.dm_inv[i]) else {
                        continue;
                    };
                    // The corners of the tetrahedron, seen from its first one.
                    let corner = |k: usize| match k {
                        0 => [0.0; 3],
                        _ => [0, 1, 2].map(|row| edges[3 * row + k - 1]),
                    };
                    let tet = self.tets[i];
                    let own = corner(tet.iter().position(|w| *w == v).unwrap_or(0));
                    for (k, &w) in tet.iter().enumerate() {
                        if found[w].is_none() {
                            let there = corner(k);
                            let place = [0, 1, 2].map(|j| here[j] + there[j] - own[j]);
                            found[w] = Some((place, parts));
                            open.push(w);
                        }
                    }
                }
            }
            parts += 1;
        }
        found.into_iter().flatten().collect()
    }

    /// Mass of each of the `num_vertices` vertices: a quarter of every tetrahedron around it.
    #[must_use]
    pub fn lumped_masses(&self, num_vertices: usize, density: f32) -> Vec<f32> {
        let mut masses = vec![0.0; num_vertices];
        for (tet, volume) in self.tets.iter().zip(&self.rest_volumes) {
            for &v in tet {
                masses[v] += 0.25 * density * volume;
            }
        }
        masses
    }

    /// Total signed volume of the mesh with its vertices at `positions`.
    #[must_use]
    pub fn volume(&self, positions: &[[f32; 3]]) -> f32 {
        let tets = self.tets.iter().zip(&self.dm_inv);
        tets.map(|(t, inverse)| {
            let [a, b, c, d] = t.map(|v| positions[v]);
            // The rest pose decides which sign counts as positive.
            mat3_det(&edges_to_mat3(&a, &b, &c, &d)) * mat3_det(inverse).signum() / 6.0
        })
        .sum()
    }

    /// Triangles of the surface, counterclockwise when seen from outside.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::tet::TetMesh;
    /// let (_, mesh) = TetMesh::cube(2, 1, 1, 1.0);
    /// assert_eq!(mesh.surface().len(), 2 * (2 + 2 + 2 + 2 + 1 + 1));
    /// ```
    #[must_use]
    pub fn surface(&self) -> Vec<[usize; 3]> {
        // An inner face belongs to two tetrahedra; a face that shows up once is on the surface.
        let mut faces: Vec<([usize; 3], [usize; 3])> = Vec::with_capacity(4 * self.tets.len());
        for (tet, inverse) in self.tets.iter().zip(&self.dm_inv) {
            let [a, b, c, d] = *tet;
            let [c, d] = if mat3_det(inverse) > 0.0 {
                [c, d]
            } else {
                [d, c]
            };
            for face in [[a, c, b], [a, b, d], [b, c, d], [a, d, c]] {
                let mut key = face;
                key.sort_unstable();
                faces.push((key, face));
            }
        }
        faces.sort_unstable();
        let runs = faces.chunk_by(|x, y| x.0 == y.0);
        runs.filter(|run| run.len() == 1)
            .map(|run| run[0].1)
            .collect()
    }

    /// The vertices that are inside of a tetrahedron that they do not belong to, sorted. `positions`
    /// is where all vertices are now.
    ///
    /// A body without them does not go through itself. A vertex counts from a depth of 2 % of the
    /// tetrahedron on, so that touching is not enough.
    ///
    /// # Examples
    ///
    /// ```
    /// # use physics::tet::TetMesh;
    /// let corners = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    /// let shifted = |by: f32| corners.map(|p: [f32; 3]| p.map(|c| c + by));
    /// // The first corner of the second one is in the middle of the first one.
    /// let points = [corners, shifted(0.2)].concat();
    /// let mesh = TetMesh::from_vertices_and_tets(&points, vec![[0, 1, 2, 3], [4, 5, 6, 7]]);
    /// assert_eq!(mesh.vertices_inside(&points), [4]);
    /// assert!(mesh.vertices_inside(&[corners, shifted(2.0)].concat()).is_empty());
    /// ```
    #[must_use]
    pub fn vertices_inside(&self, positions: &[[f32; 3]]) -> Vec<usize> {
        const DEPTH: f32 = 0.02;
        let volume = |[a, b, c, d]: [[f32; 3]; 4]| mat3_det(&edges_to_mat3(&a, &b, &c, &d));
        // The box around each tetrahedron sorts out most of them.
        let solids = self.tets.iter().map(|tet| {
            let c = tet.map(|v| positions[v]);
            let edge = |k: usize, pick: fn(f32, f32) -> f32| c.iter().map(|p| p[k]).reduce(pick);
            let low = [0, 1, 2].map(|k| edge(k, f32::min).unwrap_or(0.0));
            let high = [0, 1, 2].map(|k| edge(k, f32::max).unwrap_or(0.0));
            (tet, c, low, high, volume(c))
        });
        let solids: Vec<_> = solids.collect();
        let mut vertices = self.tets.concat();
        vertices.sort_unstable();
        vertices.dedup();
        vertices.retain(|v| {
            let p = positions[*v];
            solids.iter().any(|(tet, c, low, high, whole)| {
                (0..3).all(|k| (low[k]..high[k]).contains(&p[k]))
                    && !tet.contains(v)
                    // The four parts that a point cuts a tetrahedron into all have the same sign.
                    && (0..4).all(|k| {
                        let mut part = *c;
                        part[k] = p;
                        volume(part) / whole > DEPTH
                    })
            })
        });
        vertices
    }

    /// Number of tetrahedra.
    #[must_use]
    pub fn num_tets(&self) -> usize {
        self.tets.len()
    }
}

/// Build the edge matrix Dm from four vertex positions.
///
/// Dm columns = (p1-p0, p2-p0, p3-p0), stored in row-major.
///
/// Row-major layout with columns as edge vectors:
/// ```text
/// [ (p1-p0).x  (p2-p0).x  (p3-p0).x ]
/// [ (p1-p0).y  (p2-p0).y  (p3-p0).y ]
/// [ (p1-p0).z  (p2-p0).z  (p3-p0).z ]
/// ```
fn edges_to_mat3(p0: &[f32; 3], p1: &[f32; 3], p2: &[f32; 3], p3: &[f32; 3]) -> [f32; 9] {
    [
        p1[0] - p0[0],
        p2[0] - p0[0],
        p3[0] - p0[0],
        p1[1] - p0[1],
        p2[1] - p0[1],
        p3[1] - p0[1],
        p1[2] - p0[2],
        p2[2] - p0[2],
        p3[2] - p0[2],
    ]
}
