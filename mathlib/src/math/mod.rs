//! Math / CG: 3D types, camera, quaternion, dual quaternion, trig, easing, curve, RBF interpolation.

pub mod cg;
pub mod curve;
pub mod dual_quaternion;
pub mod easing;
pub mod frustum;
/// 3D types and helpers: Point3, Vector3f/4f, Matrix3f/4f, homogeneous, inverse, rotation, and raw array API.
pub mod math3d;

/// Deprecated: raw API moved to [`math3d`]. Re-exports for backward compatibility.
#[deprecated(since = "0.1.0", note = "Use math3d module; raw API is now in math3d")]
pub mod math3d_raw {
    pub use super::math3d::{
        MAT3_IDENTITY, QUAT_IDENTITY, generalized_inverse_mass, generalized_inverse_mass_bilinear,
        generalized_inverse_mass_bilinear_two_r, mat3_adjugate, mat3_det, mat3_frobenius_norm,
        mat3_inverse, mat3_ldl_solve, mat3_mul, mat3_mul_vec, mat3_transpose, quat_conjugate,
        quat_mul, quat_normalize, quat_rotate_vec, quat_to_mat3, skew_symmetric, vec3_add,
        vec3_cross, vec3_dot, vec3_length, vec3_length_sq, vec3_neg, vec3_scale, vec3_sub,
    };
}
pub mod quantize;
pub mod quaternion;
pub mod rbf;
pub mod trig;
pub mod twist;
