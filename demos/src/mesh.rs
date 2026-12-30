//! Bindings of the models, measures and floods of `geometry` for the pages about meshes.

use crate::vector;
use collision::Aabb;
use geometry::wasm::{Voxels, WasmTriMesh};
use geometry::{HalfEdgeMesh, TetMesh, TriMesh, isosurface, models};
use wasm_bindgen::prelude::*;

/// Marks a cell that the flood never reaches, in [`flood_steps`].
pub const DRY: u16 = u16::MAX;

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

/// A duck that looks along x and is about 2.75 long, as triangles from marching cubes. `cells` is
/// the number of cells along its length.
#[wasm_bindgen]
#[must_use]
pub fn duck(cells: usize) -> WasmTriMesh {
    models::duck(cells).into()
}

/// Marching cubes in a single cell with sides from 0 to 1. Bit `i` of `solid` fills corner `i`,
/// and bits 0, 1 and 2 of `i` are its x, y and z.
#[wasm_bindgen(js_name = cellSurface)]
#[must_use]
pub fn cell_surface(solid: u8) -> WasmTriMesh {
    let unit = Aabb::new([0.0; 3], [1.0; 3]);
    let corner = |p: [f32; 3]| (0..3).fold(0, |i, k| i | u8::from(p[k] > 0.5) << k);
    let value = |p| {
        if solid >> corner(p) & 1 == 1 {
            -1.0
        } else {
            1.0
        }
    };
    isosurface(&unit, [1; 3], value).into()
}

/// The mesh with every vertex moved by a random amount up to `size` in every direction.
#[wasm_bindgen(js_name = addNoise)]
#[must_use]
pub fn add_noise(mesh: &WasmTriMesh, size: f32) -> WasmTriMesh {
    // Always the same seed, so that every visit shows the same bumps.
    mesh.mesh().with_noise(size, 1).into()
}

/// Length of each edge between two triangles.
#[wasm_bindgen(js_name = edgeLengths)]
#[must_use]
pub fn edge_lengths(mesh: &WasmTriMesh) -> Vec<f32> {
    mesh.mesh().edge_lengths()
}

/// Smallest angle of each triangle, in degrees. 60 is the best possible.
#[wasm_bindgen(js_name = smallestAngles)]
#[must_use]
pub fn smallest_angles(mesh: &WasmTriMesh) -> Vec<f32> {
    let angles = mesh.mesh().smallest_angles().into_iter();
    angles.map(f32::to_degrees).collect()
}

/// Average angle between the faces of two neighbors, in degrees. Bumps make it large.
#[wasm_bindgen]
#[must_use]
pub fn roughness(mesh: &WasmTriMesh) -> f32 {
    HalfEdgeMesh::from_tri_mesh(mesh.mesh()).map_or(f32::NAN, |mesh| mesh.roughness().to_degrees())
}

/// When a flood from the border of the grid gets to each voxel: 1 for the empty ones on the
/// border, one more for each step from there, 0 for solid voxels and [`DRY`] for hollow ones.
///
/// `geometry::flood_fill` makes exactly the hollow ones solid.
#[wasm_bindgen(js_name = floodSteps)]
#[must_use]
pub fn flood_steps(voxels: &Voxels) -> Vec<u16> {
    let grid = voxels.grid();
    let steps = geometry::flood_steps(grid).into_iter().zip(&grid.cells);
    let number = |(step, solid): (Option<u32>, &bool)| match step {
        _ if *solid => 0,
        Some(step) => step as u16,
        None => DRY,
    };
    steps.map(number).collect()
}

/// Quality of one tetrahedron.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug)]
pub struct TetQuality {
    /// Three times the inner radius divided by the outer one: 1 is regular, 0 is flat.
    #[wasm_bindgen(readonly)]
    pub ratio: f32,
    /// Smallest angle between two sides, in degrees.
    #[wasm_bindgen(readonly)]
    pub angle: f32,
    /// Radius of the largest ball inside.
    #[wasm_bindgen(readonly)]
    pub inner: f32,
    /// Radius of the ball through all corners.
    #[wasm_bindgen(readonly)]
    pub outer: f32,
    inner_center: [f32; 3],
    outer_center: [f32; 3],
}

#[wasm_bindgen]
impl TetQuality {
    /// Middle of the inner ball.
    #[wasm_bindgen(getter, js_name = innerCenter)]
    #[must_use]
    pub fn inner_center(&self) -> Vec<f32> {
        self.inner_center.to_vec()
    }

    /// Middle of the outer ball.
    #[wasm_bindgen(getter, js_name = outerCenter)]
    #[must_use]
    pub fn outer_center(&self) -> Vec<f32> {
        self.outer_center.to_vec()
    }
}

/// Measures the tetrahedron with the corners `a`, `b`, `c` and `d`.
#[wasm_bindgen(js_name = tetQuality)]
pub fn tet_quality(a: &[f32], b: &[f32], c: &[f32], d: &[f32]) -> Result<TetQuality, JsError> {
    let p = [
        vector("a", a)?,
        vector("b", b)?,
        vector("c", c)?,
        vector("d", d)?,
    ];
    let mesh = TetMesh::from_vertices_and_tets(&p, vec![[0, 1, 2, 3]], true);
    let balls = mesh.inner_ball(&p, 0).zip(mesh.outer_ball(&p, 0));
    let (inner, outer) = balls.ok_or_else(|| failed("a flat tetrahedron has no balls"))?;
    Ok(TetQuality {
        ratio: mesh.radius_ratio(&p, 0),
        angle: mesh.min_dihedral_angle(&p, 0).to_degrees(),
        inner: inner.radius,
        outer: outer.radius,
        inner_center: inner.center,
        outer_center: outer.center,
    })
}

/// A flat fan of triangles around the point (x, y), with corners `ring` as pairs in order.
///
/// Smoothing keeps its border, so it moves the middle only.
#[wasm_bindgen]
pub fn fan(x: f32, y: f32, ring: &[f32]) -> Result<WasmTriMesh, JsError> {
    let (corners, rest) = ring.as_chunks::<2>();
    if corners.len() < 3 || !rest.is_empty() {
        return Err(failed("the ring needs at least three pairs of numbers"));
    }
    let n = corners.len() as u32;
    let positions = std::iter::once([x, y, 0.0])
        .chain(corners.iter().map(|[x, y]| [*x, *y, 0.0]))
        .collect();
    let triangles = (0..n).map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    TriMesh::from_positions_and_indices(positions, triangles)
        .map(WasmTriMesh::from)
        .map_err(failed)
}
