//! Small by-value helpers for the solvers, on top of [`collision::vec3`].
//!
//! Matrices are row-major `[f32; 9]`, quaternions are `[w, x, y, z]`.

pub(crate) use collision::vec3::{
    V3, add, any_perpendicular, cross, dot, len, len_sq, mul_add, neg, normalize_or, scale, sub,
};
use mathlib::math3d::{mat3_mul, mat3_transpose, quat_mul, quat_normalize, quat_to_mat3};

pub(crate) type Mat3 = [f32; 9];
pub(crate) type Quat = [f32; 4];

#[inline]
pub(crate) fn mat_vec(m: &Mat3, v: V3) -> V3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

/// Rotates `v` by the unit quaternion `q`.
#[inline]
pub(crate) fn rotate(q: &Quat, v: V3) -> V3 {
    let u = [q[1], q[2], q[3]];
    let t = scale(cross(u, v), 2.0);
    add(mul_add(v, t, q[0]), cross(u, t))
}

/// Rotates `v` by the inverse of the unit quaternion `q`.
#[inline]
pub(crate) fn rotate_inv(q: &Quat, v: V3) -> V3 {
    rotate(&conjugate(q), v)
}

#[inline]
pub(crate) fn conjugate(q: &Quat) -> Quat {
    [q[0], -q[1], -q[2], -q[3]]
}

/// Turns `q` by the world-space rotation vector `r` (axis times angle), exactly.
#[inline]
pub(crate) fn turn(q: &Quat, r: V3) -> Quat {
    let angle = len(r);
    // sin(x/2)/x tends to 1/2, so tiny rotations stay accurate.
    let (w, s) = if angle < 1e-4 {
        (1.0, 0.5)
    } else {
        let (sin, cos) = (0.5 * angle).sin_cos();
        (cos, sin / angle)
    };
    quat_normalize(&quat_mul(&[w, r[0] * s, r[1] * s, r[2] * s], q))
}

/// Rotation vector (axis times angle, shortest way round) of a unit quaternion.
#[inline]
pub(crate) fn rotation_vector(q: &Quat) -> V3 {
    let q = if q[0] < 0.0 { q.map(|c| -c) } else { *q };
    let v = [q[1], q[2], q[3]];
    let s = len(v);
    if s < 1e-6 {
        scale(v, 2.0)
    } else {
        scale(v, 2.0 * s.atan2(q[0]) / s)
    }
}

/// Shortens a 2D vector to at most `max`.
#[inline]
pub(crate) fn clamp_length2(v: [f32; 2], max: f32) -> [f32; 2] {
    let size = v[0].hypot(v[1]);
    if size > max {
        v.map(|c| c * max / size)
    } else {
        v
    }
}

/// `R · m · Rᵀ`: a body-frame tensor seen from the world frame.
#[inline]
pub(crate) fn rotate_tensor(m: &Mat3, q: &Quat) -> Mat3 {
    let r = quat_to_mat3(q);
    mat3_mul(&mat3_mul(&r, m), &mat3_transpose(&r))
}

/// Solves `m · x = b` with Cramer's rule. Returns zero when `m` is singular.
#[inline]
pub(crate) fn solve3(m: &Mat3, b: V3) -> V3 {
    let (c0, c1, c2) = ([m[0], m[3], m[6]], [m[1], m[4], m[7]], [m[2], m[5], m[8]]);
    let c12 = cross(c1, c2);
    let det = dot(c0, c12);
    if det.abs() <= f32::MIN_POSITIVE {
        return [0.0; 3];
    }
    let inv = 1.0 / det;
    [
        dot(b, c12) * inv,
        dot(c0, cross(b, c2)) * inv,
        dot(c0, cross(c1, b)) * inv,
    ]
}

/// Adds `Σ_ij (r × e_i) · I⁻¹ (r × e_j)` to `k`: how easily a push at `r` moves the point `r`.
#[inline]
pub(crate) fn add_point_mobility(k: &mut Mat3, inv_mass: f32, inv_inertia: &Mat3, r: V3) {
    let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let arms = axes.map(|e| cross(r, e));
    for j in 0..3 {
        let turned = mat_vec(inv_inertia, arms[j]);
        for i in 0..3 {
            k[3 * i + j] += dot(arms[i], turned);
        }
        k[4 * j] += inv_mass;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_round_trips() {
        let r = [0.3, -1.2, 0.7];
        let q = turn(&[1.0, 0.0, 0.0, 0.0], r);
        assert!(len(sub(rotation_vector(&q), r)) < 1e-5);
        let v = [1.0, 2.0, 3.0];
        assert!(len(sub(rotate_inv(&q, rotate(&q, v)), v)) < 1e-5);
    }

    #[test]
    fn solve3_inverts_mat_vec() {
        let m = [4.0, 1.0, 0.5, 1.0, 3.0, 0.2, 0.5, 0.2, 2.0];
        let x = [0.4, -0.6, 1.5];
        assert!(len(sub(solve3(&m, mat_vec(&m, x)), x)) < 1e-5);
    }
}
