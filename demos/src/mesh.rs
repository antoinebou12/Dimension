//! What the pages about meshes need: a model to work on, and measures of its triangles.

use crate::vector;
use collision::sdf::smooth_union;
use collision::{Aabb, Capsule, Sphere};
use geometry::wasm::{Voxels, WasmTriMesh};
use geometry::{HalfEdgeMesh, TetMesh, TriMesh, isosurface};
use wasm_bindgen::prelude::*;

/// Marks a cell that the flood never reaches, in [`flood_steps`].
pub const DRY: u16 = u16::MAX;

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(a: [f32; 3]) -> f32 {
    a.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// Distance to an ellipsoid. Exact at the surface and close to it, which is all that matters here.
fn ellipsoid(center: [f32; 3], radii: [f32; 3]) -> impl Fn([f32; 3]) -> f32 {
    move |p| {
        let q = sub(p, center);
        let once: [f32; 3] = std::array::from_fn(|k| q[k] / radii[k]);
        let twice: [f32; 3] = std::array::from_fn(|k| once[k] / radii[k]);
        let (once, twice) = (length(once), length(twice));
        if twice > 0.0 {
            once * (once - 1.0) / twice
        } else {
            -radii[0].min(radii[1]).min(radii[2])
        }
    }
}

/// The distance to the surface of the [`duck`].
pub(crate) fn duck_distance() -> impl Fn([f32; 3]) -> f32 {
    let body = ellipsoid([-0.1, -0.05, 0.0], [1.0, 0.58, 0.68]);
    let tail = Capsule::new([-0.85, 0.15, 0.0], [-1.2, 0.5, 0.0], 0.13);
    let neck = Capsule::new([0.45, 0.2, 0.0], [0.62, 0.65, 0.0], 0.24);
    let head = Sphere::new([0.68, 0.92, 0.0], 0.4);
    let beak = ellipsoid([1.12, 0.85, 0.0], [0.3, 0.09, 0.2]);
    let wing = |side: f32| ellipsoid([-0.25, 0.08, 0.62 * side], [0.52, 0.27, 0.13]);
    let trunk = smooth_union(smooth_union(body, tail, 0.35), neck, 0.3);
    let bird = smooth_union(smooth_union(trunk, head, 0.12), beak, 0.08);
    let bird = smooth_union(smooth_union(bird, wing(1.0), 0.05), wing(-1.0), 0.05);
    move |p| collision::Sdf::distance(&bird, p)
}

/// A duck that looks along x and is about 2.6 long, as triangles from marching cubes. `cells` is
/// the number of cells along its length.
#[wasm_bindgen]
#[must_use]
pub fn duck(cells: usize) -> WasmTriMesh {
    let cells = cells.clamp(4, 96);
    let step = 3.0 / cells as f32;
    let count = [3.0_f32, 2.2, 1.8].map(|size| (size / step).ceil() as usize);
    let min = [-1.5, -0.75, -0.5 * count[2] as f32 * step];
    let max = std::array::from_fn(|k| min[k] + count[k] as f32 * step);
    isosurface(&Aabb::new(min, max), count, duck_distance()).into()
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
    let mut state = 1_u32;
    let mut random = || {
        // A linear congruential generator, so that every visit shows the same bumps.
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    let moved = |p: [f32; 3]| p.map(|v| v + size * random());
    mesh.mesh().map_positions(moved).into()
}

/// Length of each edge between two triangles.
#[wasm_bindgen(js_name = edgeLengths)]
#[must_use]
pub fn edge_lengths(mesh: &WasmTriMesh) -> Vec<f32> {
    let mesh = mesh.mesh();
    let sides = mesh
        .indices
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]);
    // Each edge appears once in each direction.
    sides
        .filter(|[a, b]| a < b)
        .map(|side| side.map(|v| mesh.positions[v as usize]))
        .map(|[p, q]| length(sub(p, q)))
        .collect()
}

/// Smallest angle of each triangle, in degrees. 60 is the best possible.
#[wasm_bindgen(js_name = smallestAngles)]
#[must_use]
pub fn smallest_angles(mesh: &WasmTriMesh) -> Vec<f32> {
    let mesh = mesh.mesh();
    (0..mesh.num_triangles())
        .map(|i| {
            let t = mesh.triangle(i);
            let side = |k: usize| length(sub(t[(k + 2) % 3], t[(k + 1) % 3]));
            (0..3)
                .map(|k| {
                    let (a, b, c) = (side(k), side((k + 1) % 3), side((k + 2) % 3));
                    let cos = (b * b + c * c - a * a) / (2.0 * b * c);
                    cos.clamp(-1.0, 1.0).acos().to_degrees()
                })
                .fold(180.0, f32::min)
        })
        .collect()
}

/// Average angle between the faces of two neighbors, in degrees. Bumps make it large.
#[wasm_bindgen]
#[must_use]
pub fn roughness(mesh: &WasmTriMesh) -> f32 {
    let Ok(mesh) = HalfEdgeMesh::from_tri_mesh(mesh.mesh()) else {
        return f32::NAN;
    };
    let normal = |face: usize| {
        let [a, b, c] = mesh.face_positions(face);
        let (u, v) = (sub(b, a), sub(c, a));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let size = length(n).max(f32::MIN_POSITIVE);
        n.map(|v| v / size)
    };
    let (mut sum, mut count) = (0.0, 0);
    for (h, edge) in mesh.half_edges.iter().enumerate() {
        if let Some(twin) = edge.twin.filter(|twin| h < *twin) {
            // Face f has the half-edges 3f to 3f + 2.
            let (a, b) = (normal(h / 3), normal(twin / 3));
            let cos: f32 = (0..3).map(|k| a[k] * b[k]).sum();
            sum += cos.clamp(-1.0, 1.0).acos().to_degrees();
            count += 1;
        }
    }
    sum / count.max(1) as f32
}

/// When a flood from the border of the grid gets to each voxel: 1 for the empty ones on the
/// border, one more for each step from there, 0 for solid voxels and [`DRY`] for hollow ones.
///
/// `geometry::flood_fill` makes exactly the hollow ones solid.
#[wasm_bindgen(js_name = floodSteps)]
#[must_use]
pub fn flood_steps(voxels: &Voxels) -> Vec<u16> {
    let grid = voxels.grid();
    let size = [grid.nx, grid.ny, grid.nz];
    let stride = [1, grid.nx, grid.nx * grid.ny];
    let mut steps: Vec<u16> = grid
        .cells
        .iter()
        .map(|c| if *c { 0 } else { DRY })
        .collect();
    let on_border =
        |i: &usize| (0..3).any(|k| [0, size[k] - 1].contains(&(i / stride[k] % size[k])));
    let mut front: Vec<usize> = (0..steps.len())
        .filter(on_border)
        .filter(|i| !grid.cells[*i])
        .collect();
    front.iter().for_each(|i| steps[*i] = 1);
    for step in 2.. {
        let mut next = Vec::new();
        for i in front {
            for k in 0..3 {
                let at = i / stride[k] % size[k];
                let back = (at > 0).then(|| i - stride[k]);
                let ahead = (at + 1 < size[k]).then(|| i + stride[k]);
                for j in back.into_iter().chain(ahead) {
                    if steps[j] == DRY {
                        steps[j] = step;
                        next.push(j);
                    }
                }
            }
        }
        if next.is_empty() {
            break;
        }
        front = next;
    }
    steps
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
    // The balls are only for the picture; both measures are from the library.
    let cross = |u: [f32; 3], v: [f32; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let area = |i: usize, j: usize, k: usize| 0.5 * length(cross(sub(p[j], p[i]), sub(p[k], p[i])));
    // The middle of the inner ball is the average of the corners, weighted by the sides opposite.
    let weights = [area(1, 2, 3), area(0, 2, 3), area(0, 1, 3), area(0, 1, 2)];
    let total: f32 = weights.iter().sum();
    let inner_center =
        std::array::from_fn(|k| (0..4).map(|i| weights[i] * p[i][k]).sum::<f32>() / total);
    let [u, v, w] = [sub(p[1], p[0]), sub(p[2], p[0]), sub(p[3], p[0])];
    let volume6 = dot(u, cross(v, w));
    let (x, y, z) = (cross(v, w), cross(w, u), cross(u, v));
    let to_outer: [f32; 3] = std::array::from_fn(|k| {
        (dot(u, u) * x[k] + dot(v, v) * y[k] + dot(w, w) * z[k]) / (2.0 * volume6)
    });
    if !(total > 0.0 && length(to_outer).is_finite()) {
        return Err(failed("a flat tetrahedron has no balls"));
    }
    Ok(TetQuality {
        ratio: mesh.radius_ratio(&p, 0),
        angle: mesh.min_dihedral_angle(&p, 0).to_degrees(),
        inner: volume6.abs() / (2.0 * total),
        outer: length(to_outer),
        inner_center,
        outer_center: std::array::from_fn(|k| p[0][k] + to_outer[k]),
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
