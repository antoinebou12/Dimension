//! WebAssembly bindings for geometry operations.
//!
//! Enable with `--features wasm`. In JavaScript, a mesh is an object, and every operation returns a
//! new one:
//!
//! ```js
//! const drilled = TriMesh.cuboid([1, 1, 1]).subtract(TriMesh.cylinder(0.5, 2, 48));
//! const even = drilled.remesh(0.1, 8);
//! draw(even.positions, even.indices);
//! ```

use crate::{
    csg_union, flood_fill, loose_parts, marching_cubes, remesh_isotropic, smooth_cotangent,
    smooth_implicit, smooth_uniform, split_by_plane, voxelize_mesh, CsgCut, CsgOp, GeometryError,
    Remesher, TetMesh, TriMesh, VoxelGrid,
};
use wasm_bindgen::prelude::*;

fn error(e: GeometryError) -> JsError {
    JsError::new(&e.to_string())
}

fn flat<T: Copy, const N: usize>(rows: &[[T; N]]) -> Vec<T> {
    rows.as_flattened().to_vec()
}

fn triple(what: &str, v: &[f32]) -> Result<[f32; 3], JsError> {
    match <[f32; 3]>::try_from(v) {
        Ok(v) if v.iter().all(|c| c.is_finite()) => Ok(v),
        _ => Err(JsError::new(&format!(
            "{what} must be an array of three finite numbers"
        ))),
    }
}

/// A triangle mesh: positions (xyz per vertex) and indices (3 per triangle).
#[wasm_bindgen(js_name = TriMesh)]
pub struct WasmTriMesh {
    mesh: TriMesh,
}

impl WasmTriMesh {
    /// The mesh inside.
    #[must_use]
    pub fn mesh(&self) -> &TriMesh {
        &self.mesh
    }
}

impl From<TriMesh> for WasmTriMesh {
    fn from(mesh: TriMesh) -> Self {
        Self { mesh }
    }
}

#[wasm_bindgen(js_class = TriMesh)]
impl WasmTriMesh {
    /// Makes a mesh from flat arrays.
    #[wasm_bindgen(constructor)]
    pub fn new(positions: &[f32], indices: &[u32]) -> Result<WasmTriMesh, JsError> {
        let (points, rest) = positions.as_chunks::<3>();
        if !rest.is_empty() {
            return Err(JsError::new("positions length must be multiple of 3"));
        }
        let (triangles, rest) = indices.as_chunks::<3>();
        if !rest.is_empty() {
            return Err(JsError::new("indices length must be multiple of 3"));
        }
        TriMesh::from_positions_and_indices(points.to_vec(), triangles.to_vec())
            .map(Self::from)
            .map_err(error)
    }

    /// Box around the origin with three half sizes.
    pub fn cuboid(half: &[f32]) -> Result<WasmTriMesh, JsError> {
        Ok(TriMesh::cuboid(triple("half", half)?).into())
    }

    /// Ball around the origin. Each subdivision makes four triangles of one, starting with 20.
    #[must_use]
    pub fn ball(radius: f32, subdivisions: u32) -> WasmTriMesh {
        TriMesh::icosphere(radius, subdivisions.min(7)).into()
    }

    /// Ring around the Y axis.
    #[must_use]
    pub fn ring(major: f32, minor: f32, around: u32, tube: u32) -> WasmTriMesh {
        TriMesh::torus(major, minor, around.min(1024), tube.min(1024)).into()
    }

    /// Upright cylinder around the origin.
    #[must_use]
    pub fn cylinder(radius: f32, half_height: f32, sides: u32) -> WasmTriMesh {
        TriMesh::cylinder(radius, half_height, sides.min(4096)).into()
    }

    /// Flat positions (x,y,z per vertex).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn positions(&self) -> Vec<f32> {
        flat(&self.mesh.positions)
    }

    /// Flat triangle indices (3 per face).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn indices(&self) -> Vec<u32> {
        flat(&self.mesh.indices)
    }

    /// Volume inside the mesh.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.mesh.volume()
    }

    /// Area of the surface.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn area(&self) -> f32 {
        self.mesh.area()
    }

    /// Number of triangle sides without a neighbor. 0 for a closed mesh.
    #[wasm_bindgen(getter, js_name = openEdges)]
    #[must_use]
    pub fn open_edges(&self) -> usize {
        self.mesh.open_edges()
    }

    /// The same mesh somewhere else.
    pub fn moved(&self, by: &[f32]) -> Result<WasmTriMesh, JsError> {
        let by = triple("by", by)?;
        let place = |p: [f32; 3]| [0, 1, 2].map(|k| p[k] + by[k]);
        Ok(self.mesh.map_positions(place).into())
    }

    /// The same mesh, turned around the origin by a unit quaternion `[w, x, y, z]`.
    pub fn turned(&self, q: &[f32]) -> Result<WasmTriMesh, JsError> {
        let q = <[f32; 4]>::try_from(q).map_err(|_| JsError::new("a quaternion has 4 numbers"))?;
        let [w, u] = [[q[0]; 3], [q[1], q[2], q[3]]];
        let turn = |p: [f32; 3]| {
            let t = crate::vec3::scale(crate::vec3::cross(u, p), 2.0);
            let c = crate::vec3::cross(u, t);
            [0, 1, 2].map(|k| p[k] + w[k] * t[k] + c[k])
        };
        Ok(self.mesh.map_positions(turn).into())
    }

    /// Smooths the surface. `method` is `"uniform"`, `"cotangent"` or `"implicit"`, and `strength`
    /// is the blend factor, or the time step of the implicit method.
    pub fn smooth(
        &self,
        method: &str,
        strength: f32,
        steps: usize,
    ) -> Result<WasmTriMesh, JsError> {
        let mut mesh = self.mesh.clone();
        match method {
            "uniform" => smooth_uniform(&mut mesh, steps, strength),
            "cotangent" => smooth_cotangent(&mut mesh, steps, strength),
            "implicit" => smooth_implicit(&mut mesh, strength, steps),
            other => return Err(JsError::new(&format!("unknown method {other:?}"))),
        }
        .map_err(error)?;
        Ok(mesh.into())
    }

    /// Makes all edges about `length` long and the triangles even.
    pub fn remesh(&self, length: f32, iterations: usize) -> Result<WasmTriMesh, JsError> {
        remesh_isotropic(&self.mesh, length, iterations)
            .map(Self::from)
            .map_err(error)
    }

    /// Everything inside of this mesh or the other one.
    pub fn union(&self, other: &WasmTriMesh) -> Result<WasmTriMesh, JsError> {
        Ok(self.cut(other)?.union())
    }

    /// Everything inside of both meshes.
    pub fn intersect(&self, other: &WasmTriMesh) -> Result<WasmTriMesh, JsError> {
        Ok(self.cut(other)?.intersection())
    }

    /// Everything inside of this mesh, but not of the other one.
    pub fn subtract(&self, other: &WasmTriMesh) -> Result<WasmTriMesh, JsError> {
        Ok(self.cut(other)?.difference())
    }

    /// Cuts both meshes where they cross, for more than one result or to look at the parts.
    pub fn cut(&self, other: &WasmTriMesh) -> Result<MeshCut, JsError> {
        CsgCut::new(&self.mesh, &other.mesh)
            .map(|cut| MeshCut { cut })
            .map_err(error)
    }

    /// Cuts along the plane of all points whose dot product with `normal` is `offset`.
    ///
    /// Returns the part in front of the plane and the part behind it. One of them has no triangles
    /// if the plane misses the mesh.
    #[wasm_bindgen(js_name = splitByPlane)]
    pub fn split_by_plane(&self, normal: &[f32], offset: f32) -> Result<Vec<WasmTriMesh>, JsError> {
        split_by_plane(&self.mesh, triple("normal", normal)?, offset)
            .map(|sides| sides.map(Self::from).into())
            .map_err(error)
    }

    /// The parts that do not touch each other, the one with the largest volume first.
    #[wasm_bindgen(js_name = looseParts)]
    #[must_use]
    pub fn loose_parts(&self) -> Vec<WasmTriMesh> {
        loose_parts(&self.mesh)
            .into_iter()
            .map(Self::from)
            .collect()
    }

    /// Marks the voxels that the surface passes through, with `cells` voxels along the longest
    /// side of the mesh and one more all around.
    pub fn voxels(&self, cells: usize) -> Result<Voxels, JsError> {
        let (resolution, padding) = self.cubes(cells, 1)?;
        voxelize_mesh(&self.mesh, resolution, padding)
            .map(|grid| Voxels { grid })
            .map_err(error)
    }

    /// Fills the mesh with tetrahedra, in `cells` cubes along its longest side.
    pub fn tetrahedra(&self, cells: usize) -> Result<Tetrahedra, JsError> {
        let (resolution, padding) = self.cubes(cells, 0)?;
        TetMesh::tetrahedralize_surface(&self.mesh, resolution, padding)
            .map(|(positions, mesh)| Tetrahedra { positions, mesh })
            .map_err(error)
    }
}

impl WasmTriMesh {
    /// Number of cubes along each axis for `cells` along the longest side, and the free space
    /// that `border` more cubes on each side need.
    fn cubes(&self, cells: usize, border: usize) -> Result<([usize; 3], f32), JsError> {
        if !(1..=200).contains(&cells) {
            return Err(JsError::new("the number of cells must be from 1 to 200"));
        }
        let bounds = self
            .mesh
            .bounds()
            .ok_or_else(|| error(GeometryError::EmptyInput))?;
        let size = [0, 1, 2].map(|k| bounds.max[k] - bounds.min[k]);
        let cube = size.into_iter().fold(0.0, f32::max) / cells as f32;
        let count = size.map(|s| ((s / cube - 1e-3).ceil().max(1.0) as usize) + 2 * border);
        Ok((count, border as f32 * cube))
    }
}

/// Two meshes, cut where they cross.
#[wasm_bindgen]
pub struct MeshCut {
    cut: CsgCut,
}

#[wasm_bindgen]
impl MeshCut {
    /// Positions of all vertices.
    #[must_use]
    pub fn positions(&self) -> Vec<f32> {
        flat(self.cut.positions())
    }

    /// Corners of all pieces, three each.
    #[must_use]
    pub fn corners(&self) -> Vec<u32> {
        self.cut.pieces().iter().flat_map(|p| p.corners).collect()
    }

    /// Two bits per piece: 1 if it is from the second mesh, 2 if it is inside of the other one.
    #[must_use]
    pub fn sides(&self) -> Vec<u8> {
        let bits = |p: &crate::csg::Piece| u8::from(p.from_b) | u8::from(p.inside) << 1;
        self.cut.pieces().iter().map(bits).collect()
    }

    /// The lines where the surfaces cross, as pairs of vertices.
    #[must_use]
    pub fn lines(&self) -> Vec<u32> {
        flat(self.cut.lines())
    }

    /// Everything inside of one of the meshes.
    #[must_use]
    pub fn union(&self) -> WasmTriMesh {
        self.cut.result(CsgOp::Union).into()
    }

    /// Everything inside of both meshes.
    #[must_use]
    pub fn intersection(&self) -> WasmTriMesh {
        self.cut.result(CsgOp::Intersection).into()
    }

    /// Everything inside of the first mesh, but not of the second one.
    #[must_use]
    pub fn difference(&self) -> WasmTriMesh {
        self.cut.result(CsgOp::Difference).into()
    }
}

/// A grid of voxels.
#[wasm_bindgen]
pub struct Voxels {
    grid: VoxelGrid,
}

impl Voxels {
    /// The grid inside.
    #[must_use]
    pub fn grid(&self) -> &VoxelGrid {
        &self.grid
    }
}

#[wasm_bindgen]
impl Voxels {
    /// Number of voxels along x, y and z.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn size(&self) -> Vec<usize> {
        vec![self.grid.nx, self.grid.ny, self.grid.nz]
    }

    /// Corner of the grid.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn min(&self) -> Vec<f32> {
        self.grid.min.to_vec()
    }

    /// Side length of a voxel.
    #[wasm_bindgen(getter, js_name = cellSize)]
    #[must_use]
    pub fn cell_size(&self) -> f32 {
        self.grid.cell_size
    }

    /// 1 for each solid voxel; x runs fastest, then y, then z.
    #[must_use]
    pub fn cells(&self) -> Vec<u8> {
        self.grid.cells.iter().map(|c| u8::from(*c)).collect()
    }

    /// The same shape without hollow parts.
    #[must_use]
    pub fn filled(&self) -> Voxels {
        let mut grid = self.grid.clone();
        flood_fill(&mut grid);
        Self { grid }
    }

    /// Closed surface around the solid voxels, by marching cubes.
    #[must_use]
    pub fn surface(&self) -> WasmTriMesh {
        marching_cubes(&self.grid).into()
    }
}

/// A solid made of tetrahedra.
#[wasm_bindgen]
pub struct Tetrahedra {
    positions: Vec<[f32; 3]>,
    mesh: TetMesh,
}

#[wasm_bindgen]
impl Tetrahedra {
    /// A block of `nx` × `ny` × `nz` cubes, six tetrahedra each.
    #[must_use]
    pub fn block(nx: usize, ny: usize, nz: usize, size: f32) -> Tetrahedra {
        let [nx, ny, nz] = [nx, ny, nz].map(|n| n.min(64));
        let (positions, mesh) = TetMesh::tetrahedralize_grid(nx, ny, nz, size, true);
        Self { positions, mesh }
    }

    /// Flat positions (x,y,z per vertex).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn positions(&self) -> Vec<f32> {
        flat(&self.positions)
    }

    /// Flat indices (4 per tetrahedron).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn indices(&self) -> Vec<u32> {
        self.mesh.tets.iter().flatten().map(|v| *v as u32).collect()
    }

    /// Volume of all tetrahedra together.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.mesh.rest_volumes.iter().flatten().sum()
    }

    /// Radius ratio of each tetrahedron: 1 is regular, 0 is flat.
    #[must_use]
    pub fn quality(&self) -> Vec<f32> {
        (0..self.mesh.num_tets())
            .map(|i| self.mesh.radius_ratio(&self.positions, i))
            .collect()
    }

    /// Smallest angle between two sides of each tetrahedron, in radians.
    #[must_use]
    pub fn angles(&self) -> Vec<f32> {
        (0..self.mesh.num_tets())
            .map(|i| self.mesh.min_dihedral_angle(&self.positions, i))
            .collect()
    }
}

/// Isotropic remeshing one pass at a time.
#[wasm_bindgen(js_name = Remesher)]
pub struct WasmRemesher {
    inner: Remesher,
}

#[wasm_bindgen(js_class = Remesher)]
impl WasmRemesher {
    /// Starts with a mesh and the edge length to reach.
    #[wasm_bindgen(constructor)]
    pub fn new(mesh: &WasmTriMesh, length: f32) -> Result<WasmRemesher, JsError> {
        Remesher::new(&mesh.mesh, length)
            .map(|inner| Self { inner })
            .map_err(error)
    }

    /// How often the longest edge must be split in half until it is short enough.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn halvings(&self) -> usize {
        self.inner.halvings()
    }

    /// Splits long edges once and returns how many.
    pub fn split(&mut self) -> usize {
        self.inner.split_long_edges()
    }

    /// Collapses short edges and returns how many.
    pub fn collapse(&mut self) -> usize {
        self.inner.collapse_short_edges()
    }

    /// Flips edges to even out the number of neighbors and returns how many.
    pub fn flip(&mut self) -> usize {
        self.inner.flip_edges()
    }

    /// Moves the vertices along the surface.
    pub fn relax(&mut self) {
        self.inner.relax();
    }

    /// The current mesh.
    #[must_use]
    pub fn mesh(&self) -> WasmTriMesh {
        self.inner.mesh().into()
    }
}

/// Voxelizes a mesh and returns the isosurface as a triangle mesh.
#[wasm_bindgen(js_name = voxelizeAndExtract)]
pub fn voxelize_and_extract(
    positions: &[f32],
    indices: &[u32],
    res_x: usize,
    res_y: usize,
    res_z: usize,
    padding: f32,
    do_flood_fill: bool,
) -> Result<WasmTriMesh, JsError> {
    let mesh = WasmTriMesh::new(positions, indices)?.mesh;
    let mut grid = voxelize_mesh(&mesh, [res_x, res_y, res_z], padding).map_err(error)?;
    if do_flood_fill {
        flood_fill(&mut grid);
    }
    Ok(marching_cubes(&grid).into())
}

/// CSG union of two meshes.
#[wasm_bindgen(js_name = csgUnion)]
pub fn wasm_csg_union(
    a_positions: &[f32],
    a_indices: &[u32],
    b_positions: &[f32],
    b_indices: &[u32],
) -> Result<WasmTriMesh, JsError> {
    let a = WasmTriMesh::new(a_positions, a_indices)?.mesh;
    let b = WasmTriMesh::new(b_positions, b_indices)?.mesh;
    csg_union(&a, &b).map(WasmTriMesh::from).map_err(error)
}

/// Isotropic remeshing.
#[wasm_bindgen(js_name = remeshIsotropic)]
pub fn wasm_remesh_isotropic(
    positions: &[f32],
    indices: &[u32],
    target_edge_length: f32,
    iterations: usize,
) -> Result<WasmTriMesh, JsError> {
    WasmTriMesh::new(positions, indices)?.remesh(target_edge_length, iterations)
}

/// Uniform Laplacian smoothing (in-place; returns new mesh).
#[wasm_bindgen(js_name = smoothUniform)]
pub fn wasm_smooth_uniform(
    positions: &[f32],
    indices: &[u32],
    iterations: usize,
    lambda: f32,
) -> Result<WasmTriMesh, JsError> {
    WasmTriMesh::new(positions, indices)?.smooth("uniform", lambda, iterations)
}
