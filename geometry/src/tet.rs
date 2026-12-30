//! Tetrahedral mesh: grid and surface-based tetrahedralization.

use crate::vec3::{add, area_normal, cross, dot, length, normalize, scale, sub};
use crate::{GeometryError, InsideTest, TriMesh};
use collision::Sphere;
use mathlib::math3d::{mat3_det, mat3_inverse};

/// Tetrahedral mesh: vertex positions and tet connectivity.
///
/// Optionally stores inverse rest-shape matrices and rest volumes for physics use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TetMesh {
    /// Tetrahedra as 4-tuples of vertex indices `[p0, p1, p2, p3]`.
    pub tets: Vec<[usize; 4]>,
    /// Optional inverse rest-shape matrices Dm⁻¹ (one 3×3 row-major per tet).
    pub dm_inv: Option<Vec<[f32; 9]>>,
    /// Optional rest-pose volumes V₀ (one per tet).
    pub rest_volumes: Option<Vec<f32>>,
}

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

impl TetMesh {
    /// Builds a [`TetMesh`] from vertex positions and tet indices.
    ///
    /// Optionally computes Dm⁻¹ and rest volumes. Degenerate tets get identity Dm⁻¹ and zero volume.
    #[must_use]
    pub fn from_vertices_and_tets(
        positions: &[[f32; 3]],
        tets: Vec<[usize; 4]>,
        compute_rest: bool,
    ) -> Self {
        let (dm_inv, rest_volumes) = if compute_rest {
            let mut dm_inv = Vec::with_capacity(tets.len());
            let mut rest_volumes = Vec::with_capacity(tets.len());
            for tet in &tets {
                let p0 = positions[tet[0]];
                let p1 = positions[tet[1]];
                let p2 = positions[tet[2]];
                let p3 = positions[tet[3]];
                let dm = edges_to_mat3(&p0, &p1, &p2, &p3);
                let det = mat3_det(&dm);
                let vol = det.abs() / 6.0;
                if let Some(inv) = mat3_inverse(&dm) {
                    dm_inv.push(inv);
                } else {
                    dm_inv.push([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                }
                rest_volumes.push(vol);
            }
            (Some(dm_inv), Some(rest_volumes))
        } else {
            (None, None)
        };
        Self {
            tets,
            dm_inv,
            rest_volumes,
        }
    }

    /// Generates a regular tetrahedral grid: 6 tetrahedra per cube, all around the same diagonal
    /// (Kuhn). Neighbors share whole sides, so the grid has no gaps.
    ///
    /// Returns `(positions, TetMesh)`.
    #[must_use]
    pub fn tetrahedralize_grid(
        nx: usize,
        ny: usize,
        nz: usize,
        spacing: f32,
        compute_rest: bool,
    ) -> (Vec<[f32; 3]>, Self) {
        let vx = nx + 1;
        let vy = ny + 1;
        let vz = nz + 1;
        let num_verts = vx * vy * vz;
        let mut positions = Vec::with_capacity(num_verts);
        for iz in 0..vz {
            for it in 0..vy {
                for ix in 0..vx {
                    positions.push([
                        ix as f32 * spacing,
                        it as f32 * spacing,
                        iz as f32 * spacing,
                    ]);
                }
            }
        }
        let idx = |ix: usize, it: usize, iz: usize| -> usize { iz * vy * vx + it * vx + ix };
        let mut tets = Vec::with_capacity(nx * ny * nz * 6);
        for iz in 0..nz {
            for it in 0..ny {
                for ix in 0..nx {
                    let v0 = idx(ix, it, iz);
                    let v1 = idx(ix + 1, it, iz);
                    let v2 = idx(ix + 1, it + 1, iz);
                    let v3 = idx(ix, it + 1, iz);
                    let v4 = idx(ix, it, iz + 1);
                    let v5 = idx(ix + 1, it, iz + 1);
                    let v6 = idx(ix + 1, it + 1, iz + 1);
                    let v7 = idx(ix, it + 1, iz + 1);
                    tets.push([v0, v5, v1, v6]);
                    tets.push([v0, v1, v2, v6]);
                    tets.push([v0, v2, v3, v6]);
                    tets.push([v0, v3, v7, v6]);
                    tets.push([v0, v7, v4, v6]);
                    tets.push([v0, v4, v5, v6]);
                }
            }
        }
        let mesh = Self::from_vertices_and_tets(&positions, tets, compute_rest);
        (positions, mesh)
    }

    /// Tetrahedralizes the interior of a closed triangle mesh by covering its AABB with a grid and
    /// keeping tets whose centroid is inside the mesh.
    ///
    /// The surface of the result has steps, and their size shrinks with the cells. Only vertices
    /// that a tetrahedron uses are returned. Assumes a watertight mesh; [`InsideTest`] decides what
    /// is inside.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if the mesh has no triangles and
    /// `GeometryError::InvalidParameter` if a resolution is zero.
    pub fn tetrahedralize_surface(
        mesh: &TriMesh,
        resolution: [usize; 3],
        padding: f32,
    ) -> Result<(Vec<[f32; 3]>, Self), GeometryError> {
        let (min, cell_size) = crate::voxel::grid_around(mesh, resolution, padding)?;
        let [nx, ny, nz] = resolution;
        let (grid, all) = Self::tetrahedralize_grid(nx, ny, nz, cell_size, false);
        let inside = InsideTest::new(mesh);
        let mut positions = Vec::new();
        let mut new_index = vec![usize::MAX; grid.len()];
        let mut tets = Vec::new();
        for tet in all.tets {
            let corners = tet.map(|i| add(min, grid[i]));
            let sum = corners.into_iter().fold([0.0; 3], add);
            if !inside.contains(scale(sum, 0.25)) {
                continue;
            }
            tets.push([0, 1, 2, 3].map(|k| {
                let slot = &mut new_index[tet[k]];
                if *slot == usize::MAX {
                    *slot = positions.len();
                    positions.push(corners[k]);
                }
                *slot
            }));
        }
        let mesh = Self::from_vertices_and_tets(&positions, tets, true);
        Ok((positions, mesh))
    }

    /// Number of tetrahedra.
    #[must_use]
    pub fn num_tets(&self) -> usize {
        self.tets.len()
    }

    /// Radius ratio (inscribed radius / circumscribed radius * 3) for tet at index `i`; higher is better.
    ///
    /// 1 for a regular tetrahedron and 0 for a flat one.
    #[must_use]
    pub fn radius_ratio(&self, positions: &[[f32; 3]], i: usize) -> f32 {
        let p = self.tets[i].map(|v| positions[v]);
        let [a, b, c] = [1, 2, 3].map(|k| sub(p[k], p[0]));
        let volume = dot(a, cross(b, c)).abs() / 6.0;
        let sides: f32 = SIDES
            .iter()
            .map(|s| 0.5 * length(area_normal(s.map(|k| p[k]))))
            .sum();
        // The center of the outer ball is this vector / (12 · volume) away from the first corner.
        let outer = add(
            scale(cross(b, c), dot(a, a)),
            add(scale(cross(c, a), dot(b, b)), scale(cross(a, b), dot(c, c))),
        );
        let divisor = sides * length(outer);
        if divisor > 0.0 {
            3.0 * (3.0 * volume) * (12.0 * volume) / divisor
        } else {
            0.0
        }
    }

    /// Minimum dihedral angle (radians) in the tet at index `i`: the smallest angle between two of
    /// its sides. A regular tetrahedron has 1.23 (70.5°).
    #[must_use]
    pub fn min_dihedral_angle(&self, positions: &[[f32; 3]], i: usize) -> f32 {
        let p = self.tets[i].map(|v| positions[v]);
        // All four normals point outward, or all inward.
        let n = SIDES.map(|s| normalize(area_normal(s.map(|k| p[k]))));
        let mut smallest = std::f32::consts::PI;
        for a in 0..4 {
            for b in a + 1..4 {
                smallest = smallest.min((-dot(n[a], n[b])).clamp(-1.0, 1.0).acos());
            }
        }
        smallest
    }

    /// The largest ball inside of the tet at index `i`, or `None` if the tet is a point.
    #[must_use]
    pub fn inner_ball(&self, positions: &[[f32; 3]], i: usize) -> Option<Sphere> {
        let p = self.tets[i].map(|v| positions[v]);
        // Its middle is the average of the corners, weighted by the areas of the sides opposite.
        let areas = [[1, 2, 3], [0, 2, 3], [0, 1, 3], [0, 1, 2]]
            .map(|s: [usize; 3]| 0.5 * length(area_normal(s.map(|k| p[k]))));
        let total: f32 = areas.iter().sum();
        let [a, b, c] = [1, 2, 3].map(|k| sub(p[k], p[0]));
        let center = [0, 1, 2].map(|k| (0..4).map(|i| areas[i] * p[i][k]).sum::<f32>() / total);
        (total > 0.0).then(|| Sphere::new(center, dot(a, cross(b, c)).abs() / (2.0 * total)))
    }

    /// The ball through all four corners of the tet at index `i`, or `None` if the tet is flat.
    ///
    /// # Examples
    ///
    /// ```
    /// use geometry::TetMesh;
    /// let corner = [[0.0; 3], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]];
    /// let mesh = TetMesh::from_vertices_and_tets(&corner, vec![[0, 1, 2, 3]], false);
    /// let ball = mesh.outer_ball(&corner, 0).unwrap();
    /// assert_eq!((ball.center, ball.radius), ([1.0; 3], 3.0_f32.sqrt()));
    /// ```
    #[must_use]
    pub fn outer_ball(&self, positions: &[[f32; 3]], i: usize) -> Option<Sphere> {
        let p = self.tets[i].map(|v| positions[v]);
        let [a, b, c] = [1, 2, 3].map(|k| sub(p[k], p[0]));
        let volume_6 = dot(a, cross(b, c));
        let (x, y, z) = (cross(b, c), cross(c, a), cross(a, b));
        let middle = [0, 1, 2]
            .map(|k| (dot(a, a) * x[k] + dot(b, b) * y[k] + dot(c, c) * z[k]) / (2.0 * volume_6));
        let radius = length(middle);
        radius
            .is_finite()
            .then(|| Sphere::new(add(p[0], middle), radius))
    }
}

/// Corners of the four sides of a tetrahedron, all turned the same way.
const SIDES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
