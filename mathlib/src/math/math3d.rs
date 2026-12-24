//! 3D math types and transformations.
//!
//! This module provides type aliases and functions for 3D graphics and geometry:
//!
//! - **Type-based API**: [`Vector3f`], [`Vector4f`], [`Matrix3f`], [`Matrix4f`], [`Point3`],
//!   homogeneous coords, [`make_rotation`], [`matrix4f_inverse`], [`transform_vector`], etc.
//! - **Raw array API**: Fixed-size `[f32; 9]` (3×3 row-major), `[f32; 3]`, `[f32; 4]` (quaternion)
//!   for physics and hot paths: [`mat3_det`], [`mat3_inverse`], [`quat_rotate_vec`], [`vec3_cross`],
//!   [`generalized_inverse_mass`], etc. The deprecated `math3d_raw` module re-exports the raw API.
//!
//! # Type Aliases
//!
//! All 3D types use `f32` to match GPU precision:
//!
//! | Type | Description |
//! |------|-------------|
//! | `Vector3f` | 3D vector (x, y, z) |
//! | `Vector4f` | 4D homogeneous vector (x, y, z, w) |
//! | `Matrix3f` | 3×3 rotation/scale matrix |
//! | `Matrix4f` | 4×4 transformation matrix (rotation, scale, translation) |
//!
//! # Key Functions
//!
//! - [`make_rotation`]: Create a 3×3 rotation matrix from Euler angles
//! - [`matrix4f_inverse`]: Invert a 4×4 matrix
//! - [`matrix4_mul_vector3`]: Transform a point by a 4×4 matrix
//! - [`transform_vector`]: Transform a direction (ignores translation)
//! - [`center`]: Compute centroid of points
//! - [`OrthonormalBasis`]: Build an orthonormal frame from a vector (e.g. normal)
//!
//! # Raw array layout (3×3 row-major)
//!
//! ```text
//! [m00 m01 m02]
//! [m10 m11 m12]     →  [m00, m01, m02, m10, m11, m12, m20, m21, m22]
//! [m20 m21 m22]
//! ```
//!
//! # Example
//!
//! ```
//! use mathlib::{Matrix4f, Vector3f, make_rotation, matrix4_mul_vector3};
//!
//! let rotation = make_rotation(0.0, std::f32::consts::FRAC_PI_2, 0.0);
//! let mut point = Vector3f::with_capacity(3);
//! point.data_mut().copy_from_slice(&[1.0, 0.0, 0.0]);
//! // Rotating (1, 0, 0) by 90° around Y gives approximately (0, 0, -1)
//! ```

use crate::matrix::Matrix;
use crate::types::Storage;
use crate::vector::Vector;
use std::ops::{Add, Sub};

/// 3D float vector (column).
pub type Vector3f = Vector<f32>;
/// 4D float vector (homogeneous).
pub type Vector4f = Vector<f32>;
/// 3×3 float matrix.
pub type Matrix3f = Matrix<f32>;
/// 4×4 float matrix (homogeneous transform).
pub type Matrix4f = Matrix<f32>;

/// 3D point: a location in space. Distinct from vectors (translations).
/// Point + Vector = Point; Point - Point = Vector.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Point3 {
    /// Coordinates (x, y, z).
    pub coords: Vector3f,
}

impl PartialEq for Point3 {
    fn eq(&self, other: &Self) -> bool {
        self.coords.get(0) == other.coords.get(0)
            && self.coords.get(1) == other.coords.get(1)
            && self.coords.get(2) == other.coords.get(2)
    }
}

impl Point3 {
    /// Creates a point (x, y, z).
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        let mut coords = Vector3f::with_capacity(3);
        coords.set(0, x);
        coords.set(1, y);
        coords.set(2, z);
        Self { coords }
    }

    /// Creates a point from a 3D vector.
    pub fn from_coordinates(v: Vector3f) -> Self {
        assert_eq!(v.rows(), 3);
        Self { coords: v }
    }

    /// Origin (0, 0, 0).
    pub fn origin() -> Self {
        let mut coords = Vector3f::with_capacity(3);
        coords.set_zero();
        Self { coords }
    }
}

impl Add<Vector3f> for Point3 {
    type Output = Point3;

    fn add(self, v: Vector3f) -> Point3 {
        assert_eq!(v.rows(), 3);
        let mut coords = Vector3f::with_capacity(3);
        for i in 0..3 {
            coords.set(i, self.coords.get(i) + v.get(i));
        }
        Point3 { coords }
    }
}

impl Add<Vector3f> for &Point3 {
    type Output = Point3;

    fn add(self, v: Vector3f) -> Point3 {
        assert_eq!(v.rows(), 3);
        let mut coords = Vector3f::with_capacity(3);
        for i in 0..3 {
            coords.set(i, self.coords.get(i) + v.get(i));
        }
        Point3 { coords }
    }
}

impl Sub for Point3 {
    type Output = Vector3f;

    fn sub(self, other: Point3) -> Vector3f {
        let mut out = Vector3f::with_capacity(3);
        for i in 0..3 {
            out.set(i, self.coords.get(i) - other.coords.get(i));
        }
        out
    }
}

impl Sub for &Point3 {
    type Output = Vector3f;

    fn sub(self, other: &Point3) -> Vector3f {
        let mut out = Vector3f::with_capacity(3);
        for i in 0..3 {
            out.set(i, self.coords.get(i) - other.coords.get(i));
        }
        out
    }
}

/// Midpoint of two points: (a + b) / 2.
#[must_use]
pub fn center(a: &Point3, b: &Point3) -> Point3 {
    let mut coords = Vector3f::with_capacity(3);
    for i in 0..3 {
        coords.set(i, (a.coords.get(i) + b.coords.get(i)) * 0.5);
    }
    Point3 { coords }
}

// --- Homogeneous coordinates -------------------------------------------------

/// Point in homogeneous form: [x, y, z, 1].
#[must_use]
pub fn point_to_homogeneous(p: &Point3) -> Vector4f {
    let mut out = Vector4f::with_capacity(4);
    out.set(0, p.coords.get(0));
    out.set(1, p.coords.get(1));
    out.set(2, p.coords.get(2));
    out.set(3, 1.0);
    out
}

/// Vector in homogeneous form: [x, y, z, 0].
#[must_use]
pub fn vector_to_homogeneous(v: &Vector3f) -> Vector4f {
    assert_eq!(v.rows(), 3);
    let mut out = Vector4f::with_capacity(4);
    out.set(0, v.get(0));
    out.set(1, v.get(1));
    out.set(2, v.get(2));
    out.set(3, 0.0);
    out
}

/// Point from homogeneous coords: divide x,y,z by w; returns None if w ≈ 0.
pub fn from_homogeneous_point(v: &Vector4f) -> Option<Point3> {
    assert_eq!(v.rows(), 4);
    let w = v.get(3);
    if w.abs() < 1e-20 {
        return None;
    }
    let mut coords = Vector3f::with_capacity(3);
    coords.set(0, v.get(0) / w);
    coords.set(1, v.get(1) / w);
    coords.set(2, v.get(2) / w);
    Some(Point3 { coords })
}

/// Vector from homogeneous coords: drop last component (typically 0).
#[must_use]
pub fn from_homogeneous_vector(v: &Vector4f) -> Vector3f {
    assert_eq!(v.rows(), 4);
    let mut out = Vector3f::with_capacity(3);
    out.set(0, v.get(0));
    out.set(1, v.get(1));
    out.set(2, v.get(2));
    out
}

/// Multiply two 4×4 matrices (column-major): `result = a * b`.
#[must_use]
pub fn matrix4f_mul(a: &Matrix4f, b: &Matrix4f) -> Matrix4f {
    let mut out = Matrix4f::with_storage(4, 4, Storage::Column);
    out.set_zero();
    for i in 0..4 {
        for j in 0..4 {
            let mut sum = 0.0_f32;
            for k in 0..4 {
                sum += a.get(i, k) * b.get(k, j);
            }
            out.set(i, j, sum);
        }
    }
    out
}

pub fn matrix4f_inverse(m: &Matrix4f) -> Matrix4f {
    let mut out = Matrix4f::with_storage(4, 4, Storage::Column);
    out.set_zero();
    for i in 0..3 {
        for j in 0..3 {
            out.set(i, j, m.get(j, i));
        }
    }
    let tx = m.get(0, 3);
    let ty = m.get(1, 3);
    let tz = m.get(2, 3);
    out.set(
        0,
        3,
        -(out.get(0, 0) * tx + out.get(0, 1) * ty + out.get(0, 2) * tz),
    );
    out.set(
        1,
        3,
        -(out.get(1, 0) * tx + out.get(1, 1) * ty + out.get(1, 2) * tz),
    );
    out.set(
        2,
        3,
        -(out.get(2, 0) * tx + out.get(2, 1) * ty + out.get(2, 2) * tz),
    );
    out.set(3, 3, 1.0);
    out
}

/// Inverse of a 3×3 orthogonal matrix (transpose).
pub fn matrix3f_inverse(m: &Matrix3f) -> Matrix3f {
    m.transpose()
}

/// Transform a 3D point (homogeneous w = 1). Translation is applied.
pub fn matrix4_mul_vector3(m: &Matrix4f, v: &Vector3f) -> Vector3f {
    assert_eq!(v.rows(), 3);
    let mut out = Vector3f::with_capacity(3);
    let v_data = v.data();
    for i in 0..3 {
        let row_i = [m.get(i, 0), m.get(i, 1), m.get(i, 2)];
        out.set(i, crate::cpu::dot_f32(&row_i, v_data));
    }
    out.set(0, out.get(0) + m.get(0, 3));
    out.set(1, out.get(1) + m.get(1, 3));
    out.set(2, out.get(2) + m.get(2, 3));
    out
}

/// Transform a 3D direction vector (3×3 part only; translation is not applied).
#[must_use]
pub fn transform_vector(m: &Matrix4f, v: &Vector3f) -> Vector3f {
    assert_eq!(v.rows(), 3);
    let mut out = Vector3f::with_capacity(3);
    let v_data = v.data();
    for i in 0..3 {
        let row_i = [m.get(i, 0), m.get(i, 1), m.get(i, 2)];
        out.set(i, crate::cpu::dot_f32(&row_i, v_data));
    }
    out
}

/// Cross product of two 3D vectors: a × b.
///
/// # Examples
///
/// ```
/// # use mathlib::math3d::{Vector3f, vector3_cross};
/// # use mathlib::cg::vector3;
/// let a = vector3(1.0, 0.0, 0.0);
/// let b = vector3(0.0, 1.0, 0.0);
/// let c = vector3_cross(&a, &b);
/// assert!((c.get(2) - 1.0).abs() < 1e-5); // a × b = (0, 0, 1)
/// ```
#[must_use]
pub fn vector3_cross(a: &Vector3f, b: &Vector3f) -> Vector3f {
    let mut out = Vector3f::with_capacity(3);
    out.set(0, a.get(1) * b.get(2) - a.get(2) * b.get(1));
    out.set(1, a.get(2) * b.get(0) - a.get(0) * b.get(2));
    out.set(2, a.get(0) * b.get(1) - a.get(1) * b.get(0));
    out
}

/// Cross product of two 3D vectors (f64): a × b.
///
/// Used by kinematics (Hessian IK and chain) for the K:r correction term.
/// Single 3D cross is scalar; batched SIMD can be added later in `cpu::simd` if needed.
///
/// # Examples
///
/// ```
/// use mathlib::math3d::vec3_cross_f64;
/// let a = [1.0_f64, 0.0, 0.0];
/// let b = [0.0_f64, 1.0, 0.0];
/// let c = vec3_cross_f64(&a, &b);
/// assert!((c[2] - 1.0).abs() < 1e-10); // a × b = (0, 0, 1)
/// ```
#[must_use]
#[inline]
pub fn vec3_cross_f64(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

// --- Orthonormal basis -------------------------------------------------------

/// Trait for computing an orthonormal basis from a single vector.
///
/// Given a vector (typically a unit normal), this yields vectors that together
/// form an orthonormal frame. Useful for building tangent frames, TBN matrices,
/// or any basis where one axis is given.
///
/// # Panics
///
/// Implementations may panic if the vector has the wrong length (e.g. [`Vector3f`]
/// must have 3 elements).
///
/// # Examples
///
/// ```
/// # use mathlib::math3d::{Vector3f, OrthonormalBasis};
/// # use mathlib::cg::vector3;
/// let n = vector3(0.0, 1.0, 0.0); // unit Y
/// let [t, b] = n.clone().orthonormal_basis();
/// // t, b are unit and orthogonal to n and to each other
/// assert!((t.norm() - 1.0).abs() < 1e-5);
/// assert!((b.norm() - 1.0).abs() < 1e-5);
/// assert!(t.dot(&n).abs() < 1e-5);
/// assert!(b.dot(&n).abs() < 1e-5);
/// assert!(t.dot(&b).abs() < 1e-5);
/// ```
pub trait OrthonormalBasis: Sized {
    /// Type of the array of orthonormal vectors that complete the basis with `self`.
    type Basis;

    /// Returns the vectors that, together with `self`, form an orthonormal basis.
    ///
    /// For a unit input, the returned vectors are unit and mutually orthogonal.
    #[must_use]
    fn orthonormal_basis(self) -> Self::Basis;

    /// Returns a single vector orthogonal to `self` with unit length (when `self` is unit).
    #[must_use]
    fn orthonormal_vector(self) -> Self;
}

impl OrthonormalBasis for Vector3f {
    type Basis = [Vector3f; 2];

    // Branchless construction from Pixar: https://graphics.pixar.com/library/OrthonormalB/paper.pdf
    fn orthonormal_basis(self) -> [Vector3f; 2] {
        assert!(self.rows() == 3, "Vector3f must have 3 elements");
        let x = self.get(0);
        let y = self.get(1);
        let z = self.get(2);
        let sign = f32::copysign(1.0, z);
        let a = -1.0 / (sign + z);
        let b = x * y * a;

        let mut t = Vector3f::with_capacity(3);
        t.set(0, 1.0 + sign * x * x * a);
        t.set(1, sign * b);
        t.set(2, -sign * x);

        let mut b_vec = Vector3f::with_capacity(3);
        b_vec.set(0, b);
        b_vec.set(1, sign + y * y * a);
        b_vec.set(2, -y);

        [t, b_vec]
    }

    fn orthonormal_vector(self) -> Vector3f {
        assert!(self.rows() == 3, "Vector3f must have 3 elements");
        let x = self.get(0);
        let y = self.get(1);
        let z = self.get(2);
        let sign = f32::copysign(1.0, z);
        let a = -1.0 / (sign + z);
        let b = x * y * a;
        let mut out = Vector3f::with_capacity(3);
        out.set(0, b);
        out.set(1, sign + y * y * a);
        out.set(2, -y);
        out
    }
}

/// Wraps an angle in radians to the range `(-π, π]`.
#[must_use]
pub fn wrap_angle_to_pi(angle: f32) -> f32 {
    use std::f32::consts::PI;
    let two_pi = 2.0 * PI;
    let mut a = angle % two_pi;
    if a > PI {
        a -= two_pi;
    } else if a <= -PI {
        a += two_pi;
    }
    a
}

/// Extracts Euler angles (roll, pitch, yaw) in radians from a 3×3 rotation matrix.
///
/// Assumes composition R = Rz * Ry * Rx (XYZ order), matching [`make_rotation`].
/// Returns `(roll, pitch, yaw)` in radians.
///
/// # Panics
///
/// Panics if R is not a valid rotation matrix (orthonormal).
#[must_use]
pub fn rotation_matrix_to_euler_xyz(r: &Matrix3f) -> (f32, f32, f32) {
    let sy = (r.get(0, 0) * r.get(0, 0) + r.get(1, 0) * r.get(1, 0)).sqrt();
    let singular = sy < 1e-6;
    let (roll, pitch, yaw) = if singular {
        let roll = r.get(1, 2).atan2(r.get(2, 2));
        let pitch = (-r.get(2, 0)).clamp(-1.0, 1.0).asin();
        (roll, pitch, 0.0)
    } else {
        let roll = r.get(2, 1).atan2(r.get(2, 2));
        let pitch = (-r.get(2, 0)).clamp(-1.0, 1.0).asin();
        let yaw = r.get(1, 0).atan2(r.get(0, 0));
        (roll, pitch, yaw)
    };
    (roll, pitch, yaw)
}

/// Returns Euler angles close to `reference` for stable reroot/IK.
///
/// Wraps each angle to stay near the reference (avoids 2π jumps).
#[must_use]
pub fn euler_angles_close_to(
    euler: (f32, f32, f32),
    reference: (f32, f32, f32),
) -> (f32, f32, f32) {
    use std::f32::consts::PI;
    let wrap_near = |a: f32, r: f32| -> f32 {
        let mut d = a - r;
        while d > PI {
            d -= 2.0 * PI;
        }
        while d < -PI {
            d += 2.0 * PI;
        }
        r + d
    };
    (
        wrap_near(euler.0, reference.0),
        wrap_near(euler.1, reference.1),
        wrap_near(euler.2, reference.2),
    )
}

/// 3×3 rotation matrix from Euler angles (roll, pitch, yaw) in radians.
/// Composition is R = Rz * Ry * Rx (XYZ order).
pub fn make_rotation(x: f32, y: f32, z: f32) -> Matrix3f {
    let cx = x.cos();
    let sx = x.sin();
    let cy = y.cos();
    let sy = y.sin();
    let cz = z.cos();
    let sz = z.sin();
    let mut r = Matrix3f::with_storage(3, 3, Storage::Column);
    r.set(0, 0, cy * cz);
    r.set(0, 1, -cx * sz + sx * sy * cz);
    r.set(0, 2, sx * sz + cx * sy * cz);
    r.set(1, 0, cy * sz);
    r.set(1, 1, cx * cz + sx * sy * sz);
    r.set(1, 2, -sx * cz + cx * sy * sz);
    r.set(2, 0, -sy);
    r.set(2, 1, sx * cy);
    r.set(2, 2, cx * cy);
    r
}

// ── Raw array-based 3D math ─────────────────────────────────────────────────
//
// Thin standalone routines for physics and other f32-heavy workloads that prefer
// fixed-size arrays over heap-allocated [`Matrix3f`] / [`Vector3f`]. All 3×3
// matrices are stored in **row-major** order (see module doc).

/// Determinant of a 3×3 matrix (row-major `[f32; 9]`).
///
/// # Examples
///
/// ```
/// # use mathlib::math3d::mat3_det;
/// let identity = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// assert!((mat3_det(&identity) - 1.0).abs() < 1e-6);
/// ```
#[must_use]
pub fn mat3_det(m: &[f32; 9]) -> f32 {
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6])
}

/// Inverse of a 3×3 matrix (row-major). Returns `None` if singular.
///
/// # Examples
///
/// ```
/// # use mathlib::math3d::mat3_inverse;
/// let m = [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0];
/// let inv = mat3_inverse(&m).unwrap();
/// assert!((inv[0] - 0.5).abs() < 1e-6);
/// assert!((inv[4] - 1.0 / 3.0).abs() < 1e-6);
/// ```
#[must_use]
pub fn mat3_inverse(m: &[f32; 9]) -> Option<[f32; 9]> {
    let det = mat3_det(m);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        (m[4] * m[8] - m[5] * m[7]) * inv_det,
        (m[2] * m[7] - m[1] * m[8]) * inv_det,
        (m[1] * m[5] - m[2] * m[4]) * inv_det,
        (m[5] * m[6] - m[3] * m[8]) * inv_det,
        (m[0] * m[8] - m[2] * m[6]) * inv_det,
        (m[2] * m[3] - m[0] * m[5]) * inv_det,
        (m[3] * m[7] - m[4] * m[6]) * inv_det,
        (m[1] * m[6] - m[0] * m[7]) * inv_det,
        (m[0] * m[4] - m[1] * m[3]) * inv_det,
    ])
}

/// Multiply two 3×3 matrices: `result = a * b` (row-major).
#[must_use]
pub fn mat3_mul(a: &[f32; 9], b: &[f32; 9]) -> [f32; 9] {
    [
        a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
        a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
        a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
        a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
        a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
        a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
        a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
        a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
        a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
    ]
}

/// Transpose a 3×3 row-major matrix.
#[must_use]
pub fn mat3_transpose(m: &[f32; 9]) -> [f32; 9] {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}

/// Solve `A x = b` for SPD 3×3 matrix using LDLᵀ decomposition.
///
/// Faster than computing the full inverse when only one solve is needed.
/// Returns `None` if the matrix is not positive definite.
///
/// # Panics
///
/// May produce NaN/Inf if the matrix is singular or not SPD.
#[must_use]
pub fn mat3_ldl_solve(a: &[f32; 9], b: &[f32; 3]) -> Option<[f32; 3]> {
    let d1 = a[0];
    if d1 <= 0.0 {
        return None;
    }
    let l21 = a[3] / d1;
    let l31 = a[6] / d1;
    let d2 = a[4] - l21 * l21 * d1;
    if d2 <= 0.0 {
        return None;
    }
    let l32 = (a[7] - l21 * l31 * d1) / d2;
    let d3 = a[8] - (l31 * l31 * d1 + l32 * l32 * d2);
    if d3 <= 0.0 {
        return None;
    }
    let y1 = b[0];
    let y2 = b[1] - l21 * y1;
    let y3 = b[2] - l31 * y1 - l32 * y2;
    let z1 = y1 / d1;
    let z2 = y2 / d2;
    let z3 = y3 / d3;
    let x3 = z3;
    let x2 = z2 - l32 * x3;
    let x1 = z1 - l21 * x2 - l31 * x3;
    Some([x1, x2, x3])
}

/// Multiply a 3×3 row-major matrix by a 3-vector: `result = M * v`.
#[must_use]
pub fn mat3_mul_vec(m: &[f32; 9], v: &[f32; 3]) -> [f32; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

/// 3×3 identity matrix (row-major).
pub const MAT3_IDENTITY: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Frobenius norm of a 3×3 matrix: `sqrt(Σ m_ij²)`.
#[must_use]
pub fn mat3_frobenius_norm(m: &[f32; 9]) -> f32 {
    let mut sum = 0.0_f32;
    for &val in m {
        sum += val * val;
    }
    sum.sqrt()
}

/// Adjugate (cofactor transpose) of a 3×3 matrix.
///
/// For computing `∂det(F)/∂F = adj(F)`.
#[must_use]
pub fn mat3_adjugate(m: &[f32; 9]) -> [f32; 9] {
    [
        m[4] * m[8] - m[5] * m[7],
        m[2] * m[7] - m[1] * m[8],
        m[1] * m[5] - m[2] * m[4],
        m[5] * m[6] - m[3] * m[8],
        m[0] * m[8] - m[2] * m[6],
        m[2] * m[3] - m[0] * m[5],
        m[3] * m[7] - m[4] * m[6],
        m[1] * m[6] - m[0] * m[7],
        m[0] * m[4] - m[1] * m[3],
    ]
}

// ── Quaternion helpers (raw [w, x, y, z]) ───────────────────────────────────

/// Rotate a 3-vector by a unit quaternion `q = [w, x, y, z]`.
///
/// Uses the formula `v' = q * [0, v] * q⁻¹` (conjugate for unit q).
///
/// # Examples
///
/// ```
/// # use mathlib::math3d::quat_rotate_vec;
/// let identity = [1.0, 0.0, 0.0, 0.0];
/// let v = [1.0, 2.0, 3.0];
/// let result = quat_rotate_vec(&identity, &v);
/// assert!((result[0] - 1.0).abs() < 1e-6);
/// ```
#[must_use]
pub fn quat_rotate_vec(q: &[f32; 4], v: &[f32; 3]) -> [f32; 3] {
    let (w, x, y, z) = (q[0], q[1], q[2], q[3]);
    // t = 2 * (q_vec × v)
    let tx = 2.0 * (y * v[2] - z * v[1]);
    let ty = 2.0 * (z * v[0] - x * v[2]);
    let tz = 2.0 * (x * v[1] - y * v[0]);
    // result = v + w * t + q_vec × t
    [
        v[0] + w * tx + (y * tz - z * ty),
        v[1] + w * ty + (z * tx - x * tz),
        v[2] + w * tz + (x * ty - y * tx),
    ]
}

/// Multiply two quaternions `a * b`. Both are `[w, x, y, z]`.
#[must_use]
pub fn quat_mul(a: &[f32; 4], b: &[f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

/// Conjugate of quaternion `[w, x, y, z]` → `[w, -x, -y, -z]`.
#[must_use]
pub fn quat_conjugate(q: &[f32; 4]) -> [f32; 4] {
    [q[0], -q[1], -q[2], -q[3]]
}

/// Normalize a quaternion to unit length.
#[must_use]
pub fn quat_normalize(q: &[f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len < 1e-12 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let inv = 1.0 / len;
    [q[0] * inv, q[1] * inv, q[2] * inv, q[3] * inv]
}

/// Identity quaternion `[1, 0, 0, 0]`.
pub const QUAT_IDENTITY: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

/// Convert a unit quaternion `[w, x, y, z]` to a 3×3 rotation matrix (row-major).
#[must_use]
pub fn quat_to_mat3(q: &[f32; 4]) -> [f32; 9] {
    let (w, x, y, z) = (q[0], q[1], q[2], q[3]);
    let x2 = x + x;
    let y2 = y + y;
    let z2 = z + z;
    let xx = x * x2;
    let xy = x * y2;
    let xz = x * z2;
    let yy = y * y2;
    let yz = y * z2;
    let zz = z * z2;
    let wx = w * x2;
    let wy = w * y2;
    let wz = w * z2;
    [
        1.0 - (yy + zz),
        xy - wz,
        xz + wy,
        xy + wz,
        1.0 - (xx + zz),
        yz - wx,
        xz - wy,
        yz + wx,
        1.0 - (xx + yy),
    ]
}

// ── Vector helpers (raw [f32; 3]) ──────────────────────────────────────────

/// 3-vector dot product.
#[inline]
#[must_use]
pub fn vec3_dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 3-vector cross product.
#[inline]
#[must_use]
pub fn vec3_cross(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Squared length of a 3-vector.
#[inline]
#[must_use]
pub fn vec3_length_sq(v: &[f32; 3]) -> f32 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

/// Length of a 3-vector.
#[inline]
#[must_use]
pub fn vec3_length(v: &[f32; 3]) -> f32 {
    vec3_length_sq(v).sqrt()
}

/// Add two 3-vectors.
#[inline]
#[must_use]
pub fn vec3_add(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Subtract two 3-vectors: `a - b`.
#[inline]
#[must_use]
pub fn vec3_sub(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Scale a 3-vector by a scalar.
#[inline]
#[must_use]
pub fn vec3_scale(v: &[f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

/// Negate a 3-vector.
#[inline]
#[must_use]
pub fn vec3_neg(v: &[f32; 3]) -> [f32; 3] {
    [-v[0], -v[1], -v[2]]
}

/// Build a 3×3 skew-symmetric (cross-product) matrix from a vector.
///
/// `skew(v) * u = v × u` for any u.
#[must_use]
pub fn skew_symmetric(v: &[f32; 3]) -> [f32; 9] {
    [0.0, -v[2], v[1], v[2], 0.0, -v[0], -v[1], v[0], 0.0]
}

/// Compute the generalized inverse mass for a rigid body at an attachment point.
///
/// `w = 1/m + (r × n)ᵀ · I⁻¹ · (r × n)`
///
/// where `r` is the world-space offset from center of mass to the contact point,
/// `n` is the constraint direction, and `I⁻¹` is the world-space inverse inertia.
#[must_use]
pub fn generalized_inverse_mass(
    inv_mass: f32,
    inv_inertia_world: &[f32; 9],
    r: &[f32; 3],
    n: &[f32; 3],
) -> f32 {
    let rxn = vec3_cross(r, n);
    let i_rxn = mat3_mul_vec(inv_inertia_world, &rxn);
    inv_mass + vec3_dot(&rxn, &i_rxn)
}

/// Bilinear form for the 3×3 effective mass block: `1/m * n_a·n_b + (r×n_a)ᵀ·I⁻¹·(r×n_b)`.
/// Used to build the contact block (normal + two tangents) for one body.
#[must_use]
pub fn generalized_inverse_mass_bilinear(
    inv_mass: f32,
    inv_inertia_world: &[f32; 9],
    r: &[f32; 3],
    n_a: &[f32; 3],
    n_b: &[f32; 3],
) -> f32 {
    let rxa = vec3_cross(r, n_a);
    let rxb = vec3_cross(r, n_b);
    let i_rxb = mat3_mul_vec(inv_inertia_world, &rxb);
    inv_mass * vec3_dot(n_a, n_b) + vec3_dot(&rxa, &i_rxb)
}

/// Bilinear form with two attachment points (for coupling between two constraints on the same body):
/// `1/m * n_a·n_b + (r_a×n_a)ᵀ·I⁻¹·(r_b×n_b)`.
#[must_use]
pub fn generalized_inverse_mass_bilinear_two_r(
    inv_mass: f32,
    inv_inertia_world: &[f32; 9],
    r_a: &[f32; 3],
    r_b: &[f32; 3],
    n_a: &[f32; 3],
    n_b: &[f32; 3],
) -> f32 {
    let rxa = vec3_cross(r_a, n_a);
    let rxb = vec3_cross(r_b, n_b);
    let i_rxb = mat3_mul_vec(inv_inertia_world, &rxb);
    inv_mass * vec3_dot(n_a, n_b) + vec3_dot(&rxa, &i_rxb)
}
