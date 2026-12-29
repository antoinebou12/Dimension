//! In-app model generation, mesh editing, diagnostics, and tetrahedralization backed by `geometry`.

use algorithms::shapes::fast_voxels::{FastVoxelGrid, VoxelOp};
use geometry::{TetMesh, TriMesh, smooth_uniform};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Human- and software-readable geometry diagnostics for a mesh node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshStats {
    /// Surface vertex count.
    pub vertex_count: usize,
    /// Surface triangle count.
    pub triangle_count: usize,
    /// Tetrahedral mesh vertex count (`0` if not tetrahedralized).
    pub tet_vertex_count: usize,
    /// Tetrahedron count (`0` if not tetrahedralized).
    pub tet_count: usize,
    /// Axis-aligned bounding box minimum `[x, y, z]` in meters.
    pub bounds_min: [f32; 3],
    /// Axis-aligned bounding box maximum `[x, y, z]` in meters.
    pub bounds_max: [f32; 3],
    /// Bounding box extent `[w, h, d]` in meters.
    pub size: [f32; 3],
    /// Total surface area in square meters.
    pub surface_area: f32,
    /// Signed enclosed volume in cubic meters (absolute value returned).
    pub volume: f32,
    /// True when the welded surface has zero open boundary edges.
    pub watertight: bool,
    /// Average tetrahedron radius ratio (`1.0` = regular, `0.0` = flat).
    pub mean_tet_quality: f32,
    /// Minimum dihedral angle across all tetrahedra in degrees.
    pub min_dihedral_deg: f32,
}

/// Built-in watertight model names exposed in the Model Loader.
pub const BUILTIN_MODELS: &[&str] = &["torus", "l-bracket", "icosphere", "cylinder", "cube"];

/// Indexed triangle mesh vertex positions and triangle index triplets.
pub type SurfaceMesh = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// Tetrahedralization output: tet vertex positions, tetrahedron indices, and diagnostics.
pub type TetResult = (Vec<[f32; 3]>, Vec<[u32; 4]>, MeshStats);

/// Generates a watertight built-in triangle mesh centered near the origin.
///
/// # Errors
/// Returns an error if `name` is unknown.
pub fn builtin_model(name: &str) -> Result<SurfaceMesh, String> {
    let mesh = match name {
        "torus" => TriMesh::torus(0.55, 0.22, 22, 12),
        "icosphere" => TriMesh::icosphere(0.52, 2),
        "cylinder" => TriMesh::cylinder(0.4, 0.55, 22),
        "cube" => TriMesh::cuboid([0.46, 0.46, 0.46]),
        "l-bracket" => l_bracket_mesh(),
        other => {
            return Err(format!(
                "unknown built-in model '{other}'; expected one of {BUILTIN_MODELS:?}"
            ));
        }
    };
    Ok((mesh.positions, mesh.indices))
}

/// Watertight CAD-style L-bracket built from a 2D L-profile extruded along Z.
fn l_bracket_mesh() -> TriMesh {
    // CCW L-shape in XY plane: 6 vertices.
    let profile: [[f32; 2]; 6] = [
        [-0.55, -0.55],
        [0.55, -0.55],
        [0.55, -0.18],
        [-0.18, -0.18],
        [-0.18, 0.55],
        [-0.55, 0.55],
    ];
    let hz = 0.24_f32;
    let mut positions = Vec::with_capacity(12);
    for &[x, y] in &profile {
        positions.push([x, y, -hz]);
    }
    for &[x, y] in &profile {
        positions.push([x, y, hz]);
    }
    // Front (+Z) and back (-Z) caps (2 rectangles = 4 triangles each), outward CCW winding.
    let mut indices = vec![
        // Front cap (+Z, indices 6..12)
        [6, 7, 8],
        [6, 8, 9],
        [6, 9, 10],
        [6, 10, 11],
        // Back cap (-Z, indices 0..6, reversed)
        [0, 2, 1],
        [0, 3, 2],
        [0, 4, 3],
        [0, 5, 4],
    ];
    // Side walls around the 6 perimeter edges.
    for i in 0..6u32 {
        let j = (i + 1) % 6;
        indices.push([i, j, j + 6]);
        indices.push([i, j + 6, i + 6]);
    }
    let mut mesh = TriMesh {
        positions,
        indices,
        normals: None,
    };
    if mesh.volume() < 0.0 {
        for tri in &mut mesh.indices {
            tri.swap(1, 2);
        }
    }
    mesh
}

/// Ensures triangle winding points outward on a closed surface mesh.
fn orient_outward(mesh: &mut TriMesh) {
    if mesh.volume() < 0.0 {
        for tri in &mut mesh.indices {
            tri.swap(1, 2);
        }
    }
}

/// Tetrahedralizes a closed surface mesh using `geometry::TetMesh::tetrahedralize_surface`.
///
/// Welds duplicate STL vertices and fixes inverted winding before sampling inside/outside.
///
/// # Errors
/// Returns an error if the mesh is invalid or no tetrahedra fall inside the surface.
pub fn tetrahedralize_mesh(
    vertices: &[[f32; 3]],
    indices: &[[u32; 3]],
    resolution: usize,
) -> Result<TetResult, String> {
    let raw = TriMesh::from_positions_and_indices(vertices.to_vec(), indices.to_vec())
        .map_err(|e| format!("invalid surface mesh: {e}"))?;
    let mut welded = raw.welded();
    if welded.num_triangles() == 0 {
        return Err("surface mesh has no non-degenerate triangles".to_string());
    }
    orient_outward(&mut welded);

    let res = resolution.clamp(3, 14);
    let (tet_verts, tet_mesh) = TetMesh::tetrahedralize_surface(&welded, [res, res, res], 0.04)
        .map_err(|e| format!("tetrahedralization failed: {e}"))?;
    if tet_mesh.tets.is_empty() {
        return Err(
            "no interior tetrahedra generated; try raising resolution or using a closed mesh"
                .to_string(),
        );
    }

    let tets_u32: Vec<[u32; 4]> = tet_mesh.tets.iter().map(|t| t.map(|v| v as u32)).collect();
    let stats = mesh_stats(vertices, indices, &tet_verts, &tets_u32);
    Ok((tet_verts, tets_u32, stats))
}

/// Applies uniform Laplacian smoothing to a triangle mesh via `geometry::smooth_uniform`.
///
/// # Errors
/// Returns an error if the mesh is empty or non-manifold.
pub fn smooth_mesh(
    vertices: &[[f32; 3]],
    indices: &[[u32; 3]],
    iterations: usize,
    lambda: f32,
) -> Result<SurfaceMesh, String> {
    let raw = TriMesh::from_positions_and_indices(vertices.to_vec(), indices.to_vec())
        .map_err(|e| format!("invalid surface mesh: {e}"))?;
    let mut welded = raw.welded();
    orient_outward(&mut welded);
    let iters = iterations.clamp(1, 20);
    let factor = lambda.clamp(0.05, 0.9);
    smooth_uniform(&mut welded, iters, factor)
        .map_err(|e| format!("smoothing failed (ensure mesh is manifold): {e}"))?;
    Ok((welded.positions, welded.indices))
}

/// Scales a mesh uniformly and optionally centers it around the local origin.
pub fn transform_mesh(vertices: &mut [[f32; 3]], scale: f32, center_to_origin: bool) {
    let factor = if scale.is_finite() {
        scale.clamp(0.1, 10.0)
    } else {
        1.0
    };
    if center_to_origin && !vertices.is_empty() {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in vertices.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        let center = [
            0.5 * (lo[0] + hi[0]),
            0.5 * (lo[1] + hi[1]),
            0.5 * (lo[2] + hi[2]),
        ];
        for v in vertices.iter_mut() {
            for k in 0..3 {
                v[k] = (v[k] - center[k]) * factor;
            }
        }
    } else {
        for v in vertices.iter_mut() {
            for coord in v.iter_mut() {
                *coord *= factor;
            }
        }
    }
}

/// Computes surface and tetrahedral mesh diagnostics.
#[must_use]
pub fn mesh_stats(
    vertices: &[[f32; 3]],
    indices: &[[u32; 3]],
    tet_vertices: &[[f32; 3]],
    tets: &[[u32; 4]],
) -> MeshStats {
    let mut bounds_min = [0.0; 3];
    let mut bounds_max = [0.0; 3];
    let mut surface_area = 0.0;
    let mut volume = 0.0;
    let mut watertight = false;

    if let Ok(raw) = TriMesh::from_positions_and_indices(vertices.to_vec(), indices.to_vec()) {
        let welded = raw.welded();
        if let Some(aabb) = welded.bounds() {
            bounds_min = aabb.min;
            bounds_max = aabb.max;
        }
        surface_area = welded.area();
        volume = welded.volume().abs();
        watertight = welded.open_edges() == 0;
    }

    let size = [
        (bounds_max[0] - bounds_min[0]).max(0.0),
        (bounds_max[1] - bounds_min[1]).max(0.0),
        (bounds_max[2] - bounds_min[2]).max(0.0),
    ];

    let (mean_tet_quality, min_dihedral_deg) = if !tet_vertices.is_empty() && !tets.is_empty() {
        let tets_usize: Vec<[usize; 4]> = tets.iter().map(|t| t.map(|v| v as usize)).collect();
        let tm = TetMesh::from_vertices_and_tets(tet_vertices, tets_usize, false);
        let mut quality_sum = 0.0_f32;
        let mut min_dihedral = std::f32::consts::PI;
        for i in 0..tm.num_tets() {
            quality_sum += tm.radius_ratio(tet_vertices, i);
            min_dihedral = min_dihedral.min(tm.min_dihedral_angle(tet_vertices, i));
        }
        (
            quality_sum / tm.num_tets() as f32,
            min_dihedral.to_degrees(),
        )
    } else {
        (0.0, 0.0)
    };

    MeshStats {
        vertex_count: vertices.len(),
        triangle_count: indices.len(),
        tet_vertex_count: tet_vertices.len(),
        tet_count: tets.len(),
        bounds_min,
        bounds_max,
        size,
        surface_area,
        volume,
        watertight,
        mean_tet_quality,
        min_dihedral_deg,
    }
}

/// Packs unique tetrahedron wireframe edges as `[ax, ay, az, bx, by, bz, ...]`.
#[must_use]
pub fn tet_wireframe_edges(tet_vertices: &[[f32; 3]], tets: &[[u32; 4]]) -> Vec<f32> {
    let mut seen: HashSet<(u32, u32)> = HashSet::with_capacity(tets.len() * 3);
    let mut out = Vec::with_capacity(tets.len() * 18);
    const PAIRS: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    for tet in tets {
        for (a_idx, b_idx) in PAIRS {
            let (ia, ib) = (tet[a_idx], tet[b_idx]);
            let key = if ia < ib { (ia, ib) } else { (ib, ia) };
            if seen.insert(key)
                && let (Some(pa), Some(pb)) =
                    (tet_vertices.get(ia as usize), tet_vertices.get(ib as usize))
            {
                out.extend_from_slice(&[pa[0], pa[1], pa[2], pb[0], pb[1], pb[2]]);
            }
        }
    }
    out
}

/// Returns the number of solid voxels produced by a CSG boolean operation.
#[must_use]
pub fn voxel_csg_count(op: &str, shape_a: &str, shape_b: &str, smooth_passes: usize) -> usize {
    let grid = FastVoxelGrid::build_csg(VoxelOp::from_name(op), shape_a, shape_b, smooth_passes);
    grid.cells.iter().filter(|&&c| c != 0).count()
}

/// Builds a closed outward-wound surface mesh from a 16x16x16 voxel CSG grid using
/// 6-neighbor boundary face culling, reusing `algorithms::shapes::fast_voxels`.
#[must_use]
pub fn voxel_csg_mesh(
    op: &str,
    shape_a: &str,
    shape_b: &str,
    smooth_passes: usize,
    voxel_size: f32,
) -> SurfaceMesh {
    let grid = FastVoxelGrid::build_csg(VoxelOp::from_name(op), shape_a, shape_b, smooth_passes);
    let s = grid.size;
    let vs = voxel_size.clamp(0.04, 0.22);
    let half_span = (s as f32 * 0.5) * vs;

    let is_solid = |x: isize, y: isize, z: isize| -> bool {
        if x < 0 || y < 0 || z < 0 || x >= s as isize || y >= s as isize || z >= s as isize {
            return false;
        }
        grid.cells[z as usize * s * s + y as usize * s + x as usize] != 0
    };

    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<[u32; 3]> = Vec::new();

    // 6 neighbor directions paired with CCW outward quad corners.
    const FACES: [([isize; 3], [[f32; 3]; 4]); 6] = [
        (
            [1, 0, 0],
            [
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 1.0, 1.0],
                [1.0, 0.0, 1.0],
            ],
        ),
        (
            [-1, 0, 0],
            [
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 1.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0],
            ],
        ),
        (
            [0, 1, 0],
            [
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, 0.0],
            ],
        ),
        (
            [0, -1, 0],
            [
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
            ],
        ),
        (
            [0, 0, 1],
            [
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
        ),
        (
            [0, 0, -1],
            [
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
        ),
    ];

    for z in 0..s {
        for y in 0..s {
            for x in 0..s {
                if grid.cells[z * s * s + y * s + x] == 0 {
                    continue;
                }
                let base_pos = [
                    x as f32 * vs - half_span,
                    y as f32 * vs - half_span,
                    z as f32 * vs - half_span,
                ];
                for (dir, corners) in FACES {
                    if is_solid(
                        x as isize + dir[0],
                        y as isize + dir[1],
                        z as isize + dir[2],
                    ) {
                        continue;
                    }
                    let start = vertices.len() as u32;
                    for c in corners {
                        vertices.push([
                            base_pos[0] + c[0] * vs,
                            base_pos[1] + c[1] * vs,
                            base_pos[2] + c[2] * vs,
                        ]);
                    }
                    indices.push([start, start + 1, start + 2]);
                    indices.push([start, start + 2, start + 3]);
                }
            }
        }
    }
    (vertices, indices)
}
