//! WASM bindings for raw 3D math: mat3, quat, vec3 (array-based API).

use wasm_bindgen::prelude::*;

use crate::math3d::{
    mat3_det, mat3_inverse, mat3_mul, mat3_mul_vec, quat_rotate_vec, quat_to_mat3, vec3_cross,
    vec3_dot,
};

/// Determinant of 3×3 row-major matrix (9 elements).
#[wasm_bindgen(js_name = mat3Det)]
pub fn mat3_det_wasm(
    m00: f32,
    m01: f32,
    m02: f32,
    m10: f32,
    m11: f32,
    m12: f32,
    m20: f32,
    m21: f32,
    m22: f32,
) -> f32 {
    let m = [m00, m01, m02, m10, m11, m12, m20, m21, m22];
    mat3_det(&m)
}

/// Inverse of 3×3 row-major matrix. Returns null if singular, else array of 9 elements.
#[wasm_bindgen(js_name = mat3Inverse)]
pub fn mat3_inverse_wasm(
    m00: f32,
    m01: f32,
    m02: f32,
    m10: f32,
    m11: f32,
    m12: f32,
    m20: f32,
    m21: f32,
    m22: f32,
) -> Option<Vec<f32>> {
    let m = [m00, m01, m02, m10, m11, m12, m20, m21, m22];
    mat3_inverse(&m).map(|arr| arr.to_vec())
}

/// Multiply two 3×3 row-major matrices. Returns array of 9 elements.
#[wasm_bindgen(js_name = mat3Mul)]
pub fn mat3_mul_wasm(
    a00: f32,
    a01: f32,
    a02: f32,
    a10: f32,
    a11: f32,
    a12: f32,
    a20: f32,
    a21: f32,
    a22: f32,
    b00: f32,
    b01: f32,
    b02: f32,
    b10: f32,
    b11: f32,
    b12: f32,
    b20: f32,
    b21: f32,
    b22: f32,
) -> Vec<f32> {
    let a = [a00, a01, a02, a10, a11, a12, a20, a21, a22];
    let b = [b00, b01, b02, b10, b11, b12, b20, b21, b22];
    mat3_mul(&a, &b).to_vec()
}

/// Multiply 3×3 row-major matrix by 3-vector. Returns [x, y, z].
#[wasm_bindgen(js_name = mat3MulVec)]
pub fn mat3_mul_vec_wasm(
    m00: f32,
    m01: f32,
    m02: f32,
    m10: f32,
    m11: f32,
    m12: f32,
    m20: f32,
    m21: f32,
    m22: f32,
    vx: f32,
    vy: f32,
    vz: f32,
) -> Vec<f32> {
    let m = [m00, m01, m02, m10, m11, m12, m20, m21, m22];
    let v = [vx, vy, vz];
    mat3_mul_vec(&m, &v).to_vec()
}

/// Rotate vector (vx, vy, vz) by unit quaternion (qw, qx, qy, qz). Returns [x, y, z].
#[wasm_bindgen(js_name = quatRotateVec)]
pub fn quat_rotate_vec_wasm(
    qw: f32,
    qx: f32,
    qy: f32,
    qz: f32,
    vx: f32,
    vy: f32,
    vz: f32,
) -> Vec<f32> {
    let q = [qw, qx, qy, qz];
    let v = [vx, vy, vz];
    quat_rotate_vec(&q, &v).to_vec()
}

/// Unit quaternion to 3×3 row-major rotation matrix. Returns 9 elements.
#[wasm_bindgen(js_name = quatToMat3)]
pub fn quat_to_mat3_wasm(qw: f32, qx: f32, qy: f32, qz: f32) -> Vec<f32> {
    let q = [qw, qx, qy, qz];
    quat_to_mat3(&q).to_vec()
}

/// Dot product of two 3-vectors.
#[wasm_bindgen(js_name = vec3Dot)]
pub fn vec3_dot_wasm(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> f32 {
    let a = [ax, ay, az];
    let b = [bx, by, bz];
    vec3_dot(&a, &b)
}

/// Cross product a × b. Returns [x, y, z].
#[wasm_bindgen(js_name = vec3Cross)]
pub fn vec3_cross_wasm(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> Vec<f32> {
    let a = [ax, ay, az];
    let b = [bx, by, bz];
    vec3_cross(&a, &b).to_vec()
}
