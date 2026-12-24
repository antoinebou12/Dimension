//! Example: 3D math — type-based API and raw array API.
//!
//! Demonstrates [`Point3`], [`Vector3f`], [`make_rotation`], [`matrix4_mul_vector3`],
//! and the raw array API: [`mat3_det`], [`mat3_inverse`], [`quat_rotate_vec`], [`vec3_cross`].

use mathlib::math3d::{
    center, make_rotation, mat3_det, mat3_inverse, mat3_mul, quat_rotate_vec, quat_to_mat3,
    rotation_matrix_to_euler_xyz, transform_vector, vec3_cross, vec3_dot, Matrix4f, Point3,
    Vector3f, MAT3_IDENTITY, QUAT_IDENTITY,
};
use mathlib::cg::vector3;

fn main() {
    println!("=== math3d: type-based and raw array API ===\n");

    // --- Type-based API ---
    let a = Point3::new(1.0, 2.0, 3.0);
    let b = Point3::new(4.0, 6.0, 8.0);
    let mid = center(&a, &b);
    println!("Center of (1,2,3) and (4,6,8): ({}, {}, {})", mid.coords.get(0), mid.coords.get(1), mid.coords.get(2));

    let rot = make_rotation(0.0, std::f32::consts::FRAC_PI_2, 0.0); // 90° around Y
    let mut m4 = Matrix4f::with_dimensions(4, 4);
    m4.set_identity();
    for i in 0..3 {
        for j in 0..3 {
            m4.set(i, j, rot.get(i, j));
        }
    }
    let x_axis = vector3(1.0, 0.0, 0.0);
    let transformed = transform_vector(&m4, &x_axis);
    println!("Rotate (1,0,0) by 90° around Y: ({}, {}, {})", transformed.get(0), transformed.get(1), transformed.get(2));

    let (roll, pitch, yaw) = rotation_matrix_to_euler_xyz(&rot);
    println!("Euler XYZ (rad): roll={:.4}, pitch={:.4}, yaw={:.4}\n", roll, pitch, yaw);

    // --- Raw array API ---
    let det_id = mat3_det(&MAT3_IDENTITY);
    println!("det(I) = {}", det_id);

    let m = [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0];
    let inv = mat3_inverse(&m).unwrap();
    println!("Inverse of diag(2,3,4): [{:.4}, ...]", inv[0]);

    let prod = mat3_mul(&m, &inv);
    println!("M * M^(-1) diagonal: ({}, {}, {})", prod[0], prod[4], prod[8]);

    let v = [1.0, 0.0, 0.0];
    let u = [0.0, 1.0, 0.0];
    let cross = vec3_cross(&v, &u);
    println!("(1,0,0) × (0,1,0) = ({}, {}, {})", cross[0], cross[1], cross[2]);

    let dot_vu = vec3_dot(&v, &u);
    println!("(1,0,0) · (0,1,0) = {}", dot_vu);

    let rotated = quat_rotate_vec(&QUAT_IDENTITY, &[1.0, 2.0, 3.0]);
    println!("Quat identity * (1,2,3) = ({}, {}, {})", rotated[0], rotated[1], rotated[2]);

    let r = quat_to_mat3(&QUAT_IDENTITY);
    println!("Quat to 3x3: R[0,0]={}, R[1,1]={}, R[2,2]={}", r[0], r[4], r[8]);
}
