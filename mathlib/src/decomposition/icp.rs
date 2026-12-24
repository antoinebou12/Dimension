//! Iterative Closest Point (ICP) for rigid alignment of two 3D point clouds.
//!
//! Point sets are represented as matrices with **3 rows** and **N columns** (points as columns).
//! Uses nearest-neighbor correspondence, SVD-based best-fit rigid transform, and iteration
//! until convergence or max iterations.

use super::svd::svd_econ;
use crate::math3d::{Matrix4f, matrix4f_mul};
use crate::matrix::Matrix;
use crate::types::Storage;

/// Returns the index of the column in `target` (3×N) closest to point `p` (x, y, z).
///
/// # Panics
///
/// Panics if `target` does not have 3 rows or has 0 columns.
#[must_use]
pub fn nearest_neighbor(p: &[f64; 3], target: &Matrix<f64>) -> usize {
    assert_eq!(target.rows(), 3, "ICP point sets must have 3 rows");
    assert!(target.cols() > 0, "target must have at least one point");
    let mut best = 0usize;
    let mut best_d2 = f64::INFINITY;
    for j in 0..target.cols() {
        let dx = p[0] - target.get(0, j);
        let dy = p[1] - target.get(1, j);
        let dz = p[2] - target.get(2, j);
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best = j;
        }
    }
    best
}

/// Sum of Euclidean distances between corresponding columns of A and B (same column count).
///
/// # Panics
///
/// Panics if A and B do not have 3 rows or if their column counts differ.
#[must_use]
pub fn error(a: &Matrix<f64>, b: &Matrix<f64>) -> f64 {
    assert_eq!(a.rows(), 3);
    assert_eq!(b.rows(), 3);
    assert_eq!(a.cols(), b.cols());
    let mut sum = 0.0;
    for j in 0..a.cols() {
        let dx = a.get(0, j) - b.get(0, j);
        let dy = a.get(1, j) - b.get(1, j);
        let dz = a.get(2, j) - b.get(2, j);
        sum += (dx * dx + dy * dy + dz * dz).sqrt();
    }
    sum
}

/// Rotation `R` that maximizes `trace(R·H)`: the Kabsch solution `R = V·diag(1, 1, d)·Uᵀ`.
///
/// `d` is ±1, chosen so that `R` is a rotation and not a reflection. Flat and collinear point
/// sets leave singular directions undefined. Those are completed from the well-defined ones, so
/// the result is always orthonormal, and collinear sets get the smallest rotation that works.
fn rotation_from_covariance(h: &Matrix<f64>) -> Matrix<f64> {
    let svd = svd_econ(h);
    let sigma: [f64; 3] = std::array::from_fn(|k| svd.sigma().get(k));
    let column = |m: &Matrix<f64>, k: usize| -> [f64; 3] { std::array::from_fn(|i| m.get(i, k)) };
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

    let mut order = [0, 1, 2];
    order.sort_by(|&i, &j| sigma[j].total_cmp(&sigma[i]));
    let mut r = Matrix::with_storage(3, 3, Storage::Column);
    r.set_identity();
    let tolerance = 1e-9 * sigma[order[0]];
    if sigma[order[0]] <= f64::MIN_POSITIVE {
        return r; // all points coincide: nothing to rotate
    }
    let (u0, v0) = (column(svd.u(), order[0]), column(svd.v(), order[0]));
    if sigma[order[1]] <= tolerance {
        // Collinear: rotate u0 onto v0 along the shortest arc (Rodrigues' formula).
        let axis = cross(u0, v0);
        let c = dot(u0, v0);
        if c < -1.0 + 1e-12 {
            // Half turn about any axis perpendicular to u0.
            let helper = if u0[0].abs() < 0.6 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let p = cross(u0, helper);
            let inv = 2.0 / dot(p, p);
            for i in 0..3 {
                for j in 0..3 {
                    let id = if i == j { 1.0 } else { 0.0 };
                    r.set(i, j, inv * p[i] * p[j] - id);
                }
            }
            return r;
        }
        let k = 1.0 / (1.0 + c);
        let skew = [
            [0.0, -axis[2], axis[1]],
            [axis[2], 0.0, -axis[0]],
            [-axis[1], axis[0], 0.0],
        ];
        for i in 0..3 {
            for j in 0..3 {
                let id = if i == j { c } else { 0.0 };
                r.set(i, j, id + skew[i][j] + k * axis[i] * axis[j]);
            }
        }
        return r;
    }
    // Taking the third pair from cross products gives both bases the same handedness, which is
    // exactly the `d` in the formula above.
    let (u1, v1) = (column(svd.u(), order[1]), column(svd.v(), order[1]));
    let (u2, v2) = (cross(u0, u1), cross(v0, v1));
    for i in 0..3 {
        for j in 0..3 {
            r.set(i, j, v0[i] * u0[j] + v1[i] * u1[j] + v2[i] * u2[j]);
        }
    }
    r
}

/// Best-fit rigid transform (R, t) such that R * A + t ≈ B (column-wise).
///
/// A and B must be 3×N with the same N. Uses SVD of H = A_centered * B_centered^T;
/// R = V * U^T, with reflection correction; t = centroid_B - R * centroid_A.
/// Returns a 4×4 matrix (R | t; 0 0 0 1) in column-major f32.
///
/// # Panics
///
/// Panics if A and B do not have 3 rows or if their column counts differ.
#[must_use]
pub fn best_fit_rigid(a: &Matrix<f64>, b: &Matrix<f64>) -> Matrix4f {
    assert_eq!(a.rows(), 3);
    assert_eq!(b.rows(), 3);
    assert_eq!(a.cols(), b.cols());
    let n = a.cols() as f64;
    if n == 0.0 {
        let mut out = Matrix4f::with_storage(4, 4, Storage::Column);
        out.set_identity();
        return out;
    }

    // Centroids
    let mut ca = [0.0_f64; 3];
    let mut cb = [0.0_f64; 3];
    for j in 0..a.cols() {
        ca[0] += a.get(0, j);
        ca[1] += a.get(1, j);
        ca[2] += a.get(2, j);
        cb[0] += b.get(0, j);
        cb[1] += b.get(1, j);
        cb[2] += b.get(2, j);
    }
    ca[0] /= n;
    ca[1] /= n;
    ca[2] /= n;
    cb[0] /= n;
    cb[1] /= n;
    cb[2] /= n;

    // H = A_centered * B_centered^T (3×3)
    let mut h = Matrix::with_storage(3, 3, Storage::Column);
    h.set_zero();
    for j in 0..a.cols() {
        let ax = a.get(0, j) - ca[0];
        let ay = a.get(1, j) - ca[1];
        let az = a.get(2, j) - ca[2];
        let bx = b.get(0, j) - cb[0];
        let by = b.get(1, j) - cb[1];
        let bz = b.get(2, j) - cb[2];
        for i in 0..3 {
            for k in 0..3 {
                let a_ik = match i {
                    0 => ax,
                    1 => ay,
                    _ => az,
                };
                let b_kj = match k {
                    0 => bx,
                    1 => by,
                    _ => bz,
                };
                h.set(i, k, h.get(i, k) + a_ik * b_kj);
            }
        }
    }

    let r = rotation_from_covariance(&h);

    // t = centroid_B - R * centroid_A
    let ra0 = r.get(0, 0) * ca[0] + r.get(0, 1) * ca[1] + r.get(0, 2) * ca[2];
    let ra1 = r.get(1, 0) * ca[0] + r.get(1, 1) * ca[1] + r.get(1, 2) * ca[2];
    let ra2 = r.get(2, 0) * ca[0] + r.get(2, 1) * ca[1] + r.get(2, 2) * ca[2];
    let t0 = cb[0] - ra0;
    let t1 = cb[1] - ra1;
    let t2 = cb[2] - ra2;

    // Build 4×4 (R|t; 0 0 0 1) in column-major f32
    let mut out = Matrix4f::with_storage(4, 4, Storage::Column);
    out.set_zero();
    for i in 0..3 {
        for j in 0..3 {
            out.set(i, j, r.get(i, j) as f32);
        }
    }
    out.set(0, 3, t0 as f32);
    out.set(1, 3, t1 as f32);
    out.set(2, 3, t2 as f32);
    out.set(3, 3, 1.0);
    out
}

/// Transform each column of `points` (3×N) by 4×4 matrix `t`, writing into `out` (3×N).
///
/// Uses homogeneous transform: out(:,j) = T * [points(:,j); 1], then drop w.
///
/// # Panics
///
/// Panics if dimensions are incompatible (points and out must be 3×N, t must be 4×4).
pub fn transform_points3(t: &Matrix4f, points: &Matrix<f64>, out: &mut Matrix<f64>) {
    assert_eq!(points.rows(), 3);
    assert_eq!(out.rows(), 3);
    assert_eq!(points.cols(), out.cols());
    assert_eq!(t.rows(), 4);
    assert_eq!(t.cols(), 4);
    for j in 0..points.cols() {
        // Stay in f64: rounding the points to f32 first would put a floor under the ICP error.
        let p = [points.get(0, j), points.get(1, j), points.get(2, j), 1.0];
        for i in 0..3 {
            out.set(i, j, (0..4).map(|k| f64::from(t.get(i, k)) * p[k]).sum());
        }
    }
}

/// Run ICP until error < `epsilon`, the error stops improving, or `max_iter` iterations.
///
/// - `source`: 3×N source point cloud (will not be modified).
/// - `target`: 3×N target point cloud (reference).
/// - `transform`: initial 4×4 transform applied to source; updated in place to the final alignment.
/// - Returns the final error (sum of distances) and the number of iterations used.
///
/// # Panics
///
/// Panics if source and target do not have 3 rows and the same number of columns.
pub fn icp_run(
    source: &Matrix<f64>,
    target: &Matrix<f64>,
    transform: &mut Matrix4f,
    epsilon: f64,
    max_iter: usize,
) -> (f64, usize) {
    assert_eq!(source.rows(), 3);
    assert_eq!(target.rows(), 3);
    assert_eq!(source.cols(), target.cols());
    let n = source.cols();
    if n == 0 {
        return (0.0, 0);
    }

    let mut transformed = Matrix::with_storage(3, n, Storage::Column);
    let mut matched = Matrix::with_storage(3, n, Storage::Column);
    let mut previous = f64::INFINITY;

    for iter in 0..max_iter {
        transform_points3(transform, source, &mut transformed);
        for j in 0..n {
            let p = [
                transformed.get(0, j),
                transformed.get(1, j),
                transformed.get(2, j),
            ];
            let k = nearest_neighbor(&p, target);
            matched.set(0, j, target.get(0, k));
            matched.set(1, j, target.get(1, k));
            matched.set(2, j, target.get(2, k));
        }
        let err = error(&transformed, &matched);
        // ICP never increases the error, so no progress means it has reached a (local) minimum.
        if err < epsilon || err >= previous * (1.0 - 1e-6) {
            return (err, iter + 1);
        }
        previous = err;
        let t_new = best_fit_rigid(&transformed, &matched);
        *transform = matrix4f_mul(&t_new, transform);
    }
    transform_points3(transform, source, &mut transformed);
    for j in 0..n {
        let p = [
            transformed.get(0, j),
            transformed.get(1, j),
            transformed.get(2, j),
        ];
        let k = nearest_neighbor(&p, target);
        matched.set(0, j, target.get(0, k));
        matched.set(1, j, target.get(1, k));
        matched.set(2, j, target.get(2, k));
    }
    (error(&transformed, &matched), max_iter)
}

/// One ICP step: transform source by current T, find nearest-neighbor correspondences,
/// compute best-fit rigid, and return the delta (4×4) to apply as T = delta * T.
///
/// Caller can apply: `*transform = matrix4f_mul(&delta, transform)`.
/// Returns (delta, current_error).
#[must_use]
pub fn icp_step(
    source: &Matrix<f64>,
    target: &Matrix<f64>,
    transform: &Matrix4f,
) -> (Matrix4f, f64) {
    assert_eq!(source.rows(), 3);
    assert_eq!(target.rows(), 3);
    assert_eq!(source.cols(), target.cols());
    let n = source.cols();
    let mut transformed = Matrix::with_storage(3, n, Storage::Column);
    let mut matched = Matrix::with_storage(3, n, Storage::Column);
    transform_points3(transform, source, &mut transformed);
    for j in 0..n {
        let p = [
            transformed.get(0, j),
            transformed.get(1, j),
            transformed.get(2, j),
        ];
        let k = nearest_neighbor(&p, target);
        matched.set(0, j, target.get(0, k));
        matched.set(1, j, target.get(1, k));
        matched.set(2, j, target.get(2, k));
    }
    let err = error(&transformed, &matched);
    let delta = best_fit_rigid(&transformed, &matched);
    (delta, err)
}
