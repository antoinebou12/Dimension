//! Laplacian mesh smoothing: uniform, cotangent-weight, and implicit.
//!
//! All three pull each vertex toward an average of its neighbors. Vertices on a border stay where
//! they are. Smoothing also shrinks a closed shape a little.

use crate::vec3::{add, area_normal, dot, length, lerp, scale, sub};
use crate::{GeometryError, HalfEdgeMesh, TriMesh};
use mathlib::{solve_cg_sparse, SparseMatrixCRS, SparseStorage, Triplet, Vector};

/// Uniform-weight Laplacian smoothing (explicit).
///
/// Each vertex is moved toward the centroid of its neighbors. `lambda` in (0, 1] is the blend factor.
/// This also evens out the triangles, so vertices slide along the surface.
///
/// Vertices at the same position are joined first.
///
/// # Examples
///
/// ```
/// use geometry::{smooth_uniform, TriMesh};
/// let mut mesh = TriMesh::cuboid([1.0; 3]);
/// smooth_uniform(&mut mesh, 3, 0.5)?;
/// assert!(mesh.volume() < 8.0);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
///
/// # Errors
/// Returns `GeometryError::EmptyInput` if the mesh has no triangles and
/// `GeometryError::NonManifold` if it is not a proper surface.
pub fn smooth_uniform(
    mesh: &mut TriMesh,
    iterations: usize,
    lambda: f32,
) -> Result<(), GeometryError> {
    let mut he = HalfEdgeMesh::from_tri_mesh(mesh)?;
    let weights = vec![1.0; he.num_half_edges()];
    for _ in 0..iterations {
        pull(&mut he, &weights, lambda);
    }
    *mesh = he.to_tri_mesh();
    Ok(())
}

/// Cotangent-weight Laplacian smoothing (explicit).
///
/// Weights each neighbor with cot(α) + cot(β), where α and β are the angles opposite to the edge.
/// Then vertices only move at right angles to the surface, as fast as it is curved, and flat areas
/// stay exactly as they are. `lambda` in (0, 1]; up to 2/3 is stable for triangles of any shape.
///
/// # Errors
/// Returns `GeometryError::EmptyInput` if the mesh has no triangles and
/// `GeometryError::NonManifold` if it is not a proper surface.
pub fn smooth_cotangent(
    mesh: &mut TriMesh,
    iterations: usize,
    lambda: f32,
) -> Result<(), GeometryError> {
    let mut he = HalfEdgeMesh::from_tri_mesh(mesh)?;
    for _ in 0..iterations {
        let weights = cotangent_weights(&he);
        pull(&mut he, &weights, lambda);
    }
    *mesh = he.to_tri_mesh();
    Ok(())
}

/// Implicit Laplacian smoothing (backward Euler) with cotangent weights: solves (I - dt*L)*x' = x.
///
/// An explicit step looks at where the neighbors are; this one looks at where they will be. It
/// has to solve a linear system (with conjugate gradients), but stays stable for every `timestep`.
/// One step of 10 smooths about as much as 20 steps of [`smooth_cotangent`] with 0.5.
///
/// # Errors
/// Returns `GeometryError::EmptyInput` if the mesh has no triangles,
/// `GeometryError::NonManifold` if it is not a proper surface, and
/// `GeometryError::InvalidParameter` if `timestep` is negative or not finite.
pub fn smooth_implicit(
    mesh: &mut TriMesh,
    timestep: f32,
    iterations: usize,
) -> Result<(), GeometryError> {
    if !(timestep >= 0.0 && timestep.is_finite()) {
        return Err(GeometryError::InvalidParameter(format!(
            "timestep must be zero or more, got {timestep}"
        )));
    }
    let mut he = HalfEdgeMesh::from_tri_mesh(mesh)?;
    for _ in 0..iterations {
        implicit_step(&mut he, f64::from(timestep))?;
    }
    *mesh = he.to_tri_mesh();
    Ok(())
}

/// One explicit step: moves each vertex toward the weighted average of its neighbors.
fn pull(he: &mut HalfEdgeMesh, weights: &[f32], lambda: f32) {
    let moved: Vec<_> = (0..he.num_vertices())
        .map(|v| {
            let p = he.vertices[v].position;
            if he.is_boundary(v) {
                return p;
            }
            let (mut sum, mut total) = ([0.0; 3], 0.0);
            for h in he.outgoing(v) {
                sum = add(sum, scale(he.vertices[he.target(h)].position, weights[h]));
                total += weights[h];
            }
            if total > 0.0 {
                lerp(p, scale(sum, 1.0 / total), lambda)
            } else {
                p
            }
        })
        .collect();
    for (vertex, position) in he.vertices.iter_mut().zip(moved) {
        vertex.position = position;
    }
}

/// Weight of the edge of each half-edge: cot(α) + cot(β).
///
/// Two wide angles give a negative weight, but the sum around a vertex is always above zero. It
/// must stay negative: cutting it off would make vertices slide along flat areas.
fn cotangent_weights(he: &HalfEdgeMesh) -> Vec<f32> {
    let half: Vec<f32> = (0..he.num_half_edges())
        .map(|h| {
            let [a, b, c] = [he.origin(h), he.target(h), he.origin(he.previous(h))]
                .map(|v| he.vertices[v].position);
            let sine = length(area_normal([a, b, c]));
            // Nearly flat triangles have no usable angle.
            let cosine = dot(sub(a, c), sub(b, c));
            if sine > 1e-6 * cosine.abs() {
                cosine / sine
            } else {
                0.0
            }
        })
        .collect();
    he.half_edges
        .iter()
        .zip(&half)
        .map(|(e, own)| own + e.twin.map_or(0.0, |t| half[t]))
        .collect()
}

fn implicit_step(he: &mut HalfEdgeMesh, t: f64) -> Result<(), GeometryError> {
    let weights = cotangent_weights(he);
    // Unknowns are the moves of the vertices that are not on a border.
    let mut row_of = vec![None; he.num_vertices()];
    let mut inner = Vec::new();
    for (v, row) in row_of.iter_mut().enumerate() {
        if !he.is_boundary(v) && he.outgoing(v).map(|h| weights[h]).sum::<f32>() > 0.0 {
            *row = Some(inner.len());
            inner.push(v);
        }
    }
    if inner.is_empty() || t == 0.0 {
        return Ok(());
    }
    let mut entries = Vec::with_capacity(7 * inner.len());
    let mut right = [0; 3].map(|_| {
        let mut v = Vector::<f64>::new();
        v.resize(inner.len());
        v
    });
    for (row, &v) in inner.iter().enumerate() {
        let (mut total, mut pull) = (0.0, [0.0; 3]);
        for h in he.outgoing(v) {
            let (w, n) = (f64::from(weights[h]), he.target(h));
            total += w;
            let d = sub(he.vertices[n].position, he.vertices[v].position);
            for k in 0..3 {
                pull[k] += w * f64::from(d[k]);
            }
            if let Some(column) = row_of[n] {
                entries.push(Triplet::new(-t * w, row as u32, column as u32));
            }
        }
        entries.push(Triplet::new((1.0 + t) * total, row as u32, row as u32));
        for k in 0..3 {
            right[k].set(row, t * pull[k]);
        }
    }
    let n = inner.len();
    let matrix = SparseMatrixCRS::from_triplets(n, n, &entries);
    for (k, b) in right.iter().enumerate() {
        let size = b.data().iter().map(|v| v * v).sum::<f64>().sqrt();
        if size == 0.0 {
            continue;
        }
        let moves = solve_cg_sparse(&matrix, b, 1e-7 * size, 20 * n + 100)
            .map_err(|e| GeometryError::DegenerateMesh(format!("no smooth solution: {e}")))?;
        for (row, &v) in inner.iter().enumerate() {
            he.vertices[v].position[k] += moves.data()[row] as f32;
        }
    }
    Ok(())
}
