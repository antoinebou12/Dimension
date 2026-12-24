use mathlib::math3d::{
    MAT3_IDENTITY, QUAT_IDENTITY, generalized_inverse_mass, generalized_inverse_mass_bilinear,
    mat3_adjugate, mat3_det, mat3_frobenius_norm, mat3_inverse, mat3_ldl_solve, mat3_mul,
    mat3_mul_vec, mat3_transpose, quat_conjugate, quat_mul, quat_normalize, quat_rotate_vec,
    quat_to_mat3, skew_symmetric, vec3_add, vec3_cross as raw_vec3_cross, vec3_dot, vec3_length,
    vec3_length_sq, vec3_neg, vec3_scale, vec3_sub,
};
use mathlib::{
    Matrix4f, Vector3f, make_rotation, matrix3f_inverse, matrix4_mul_vector3, matrix4f_inverse,
    rotation_matrix_to_euler_xyz, transform_vector, vector3_cross, wrap_angle_to_pi,
};

#[test]
fn matrix4f_identity() {
    let mut m = Matrix4f::with_dimensions(4, 4);
    m.set_zero();
    for i in 0..4 {
        m.set(i, i, 1.0f32);
    }
    assert!((m.get(0, 0) - 1.0f32).abs() < 1e-9);
    assert!((m.get(3, 3) - 1.0f32).abs() < 1e-9);
}

#[test]
fn matrix3f_inverse_rotation() {
    let m = make_rotation(0.0, 0.0, 0.0);
    let inv = matrix3f_inverse(&m);
    let prod = &m * &inv;
    for i in 0..3 {
        for j in 0..3 {
            let expected = if i == j { 1.0f32 } else { 0.0f32 };
            assert!((prod.get(i, j) - expected).abs() < 1e-5);
        }
    }
}

#[test]
fn test_matrix4_mul_vector3() {
    let mut m = Matrix4f::with_dimensions(4, 4);
    m.set_identity();
    m.set(0, 3, 1.0f32);
    m.set(1, 3, 2.0f32);
    m.set(2, 3, 3.0f32);
    let mut v = Vector3f::with_capacity(3);
    v.set(0, 0.0f32);
    v.set(1, 0.0f32);
    v.set(2, 0.0f32);
    let out = matrix4_mul_vector3(&m, &v);
    assert!((out.get(0) - 1.0f32).abs() < 1e-9);
    assert!((out.get(1) - 2.0f32).abs() < 1e-9);
    assert!((out.get(2) - 3.0f32).abs() < 1e-9);
}

#[test]
fn make_rotation_identity() {
    let r = make_rotation(0.0, 0.0, 0.0);
    assert!((r.get(0, 0) - 1.0).abs() < 1e-5);
    assert!((r.get(1, 1) - 1.0).abs() < 1e-5);
    assert!((r.get(2, 2) - 1.0).abs() < 1e-5);
}

#[test]
fn transform_vector_no_translation() {
    let mut m = Matrix4f::with_dimensions(4, 4);
    m.set_identity();
    m.set(0, 3, 10.0);
    m.set(1, 3, 20.0);
    m.set(2, 3, 30.0);
    let mut v = Vector3f::with_capacity(3);
    v.set(0, 1.0);
    v.set(1, 0.0);
    v.set(2, 0.0);
    let out = transform_vector(&m, &v);
    assert!((out.get(0) - 1.0).abs() < 1e-9);
    assert!((out.get(1) - 0.0).abs() < 1e-9);
    assert!((out.get(2) - 0.0).abs() < 1e-9);
}

#[test]
fn matrix4f_inverse_roundtrip() {
    let mut m = Matrix4f::with_dimensions(4, 4);
    m.set_identity();
    m.set(0, 3, 1.0);
    m.set(1, 3, 2.0);
    m.set(2, 3, 3.0);
    let r = make_rotation(0.1, 0.2, 0.3);
    for i in 0..3 {
        for j in 0..3 {
            m.set(i, j, r.get(i, j));
        }
    }
    let inv = matrix4f_inverse(&m);
    let prod = &m * &inv;
    for i in 0..4 {
        for j in 0..4 {
            let expected = if i == j { 1.0f32 } else { 0.0f32 };
            assert!((prod.get(i, j) - expected).abs() < 1e-5);
        }
    }
}

#[test]
fn make_rotation_half_pi_x() {
    let r = make_rotation(std::f32::consts::FRAC_PI_2, 0.0, 0.0);
    let mut y_axis = Vector3f::with_capacity(3);
    y_axis.set(0, 0.0);
    y_axis.set(1, 1.0);
    y_axis.set(2, 0.0);
    let out = transform_vector(
        &{
            let mut m4 = Matrix4f::with_dimensions(4, 4);
            m4.set_identity();
            for i in 0..3 {
                for j in 0..3 {
                    m4.set(i, j, r.get(i, j));
                }
            }
            m4
        },
        &y_axis,
    );
    assert!((out.get(0) - 0.0).abs() < 1e-5);
    assert!((out.get(1) - 0.0).abs() < 1e-5);
    assert!((out.get(2) - 1.0).abs() < 1e-5);
}

#[test]
fn vector3_cross_perpendicular() {
    let mut a = Vector3f::with_capacity(3);
    a.set(0, 1.0);
    a.set(1, 0.0);
    a.set(2, 0.0);
    let mut b = Vector3f::with_capacity(3);
    b.set(0, 0.0);
    b.set(1, 1.0);
    b.set(2, 0.0);
    let c = vector3_cross(&a, &b);
    assert!((c.get(2) - 1.0).abs() < 1e-5);
}

#[test]
fn rotation_matrix_to_euler_xyz_roundtrip() {
    let (r, p, y) = (0.1, 0.2, 0.3);
    let m = make_rotation(r, p, y);
    let (r2, p2, y2) = rotation_matrix_to_euler_xyz(&m);
    assert!((r - r2).abs() < 1e-5);
    assert!((p - p2).abs() < 1e-5);
    assert!((y - y2).abs() < 1e-5);
}

#[test]
fn test_wrap_angle_to_pi() {
    use std::f32::consts::PI;
    assert!((wrap_angle_to_pi(0.0) - 0.0).abs() < 1e-6);
    assert!((wrap_angle_to_pi(PI) - PI).abs() < 1e-6);
    assert!((wrap_angle_to_pi(2.0 * PI) - 0.0).abs() < 1e-6);
}

// ── Raw array API (math3d) ───────────────────────────────────────────────────

#[test]
fn raw_mat3_det_identity() {
    assert!((mat3_det(&MAT3_IDENTITY) - 1.0).abs() < 1e-6);
}

#[test]
fn raw_mat3_det_diagonal() {
    let d = [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0];
    assert!((mat3_det(&d) - 24.0).abs() < 1e-5);
}

#[test]
fn raw_mat3_det_singular() {
    let zero_col = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    assert!(mat3_det(&zero_col).abs() < 1e-6);
}

#[test]
fn raw_mat3_inverse_roundtrip() {
    let m = [2.0, 0.5, 0.0, 0.5, 2.0, 0.0, 0.0, 0.0, 1.0];
    let inv = mat3_inverse(&m).unwrap();
    let prod = mat3_mul(&m, &inv);
    for i in 0..9 {
        let expected = if i == 0 || i == 4 || i == 8 { 1.0 } else { 0.0 };
        assert!(
            (prod[i] - expected).abs() < 1e-5,
            "prod[{}] = {}",
            i,
            prod[i]
        );
    }
}

#[test]
fn raw_mat3_inverse_singular() {
    let singular = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    assert!(mat3_inverse(&singular).is_none());
}

#[test]
fn raw_mat3_mul_identity() {
    let m = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let prod = mat3_mul(&MAT3_IDENTITY, &m);
    for i in 0..9 {
        assert!((prod[i] - m[i]).abs() < 1e-6);
    }
}

#[test]
fn raw_mat3_transpose() {
    let m = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let t = mat3_transpose(&m);
    assert!((t[0] - 1.0).abs() < 1e-6);
    assert!((t[1] - 4.0).abs() < 1e-6);
    assert!((t[2] - 7.0).abs() < 1e-6);
    assert!((t[3] - 2.0).abs() < 1e-6);
}

#[test]
fn raw_mat3_ldl_solve_spd() {
    // 3x3 identity -> x = b
    let a = MAT3_IDENTITY;
    let b = [1.0, 2.0, 3.0];
    let x = mat3_ldl_solve(&a, &b).unwrap();
    assert!((x[0] - 1.0).abs() < 1e-5);
    assert!((x[1] - 2.0).abs() < 1e-5);
    assert!((x[2] - 3.0).abs() < 1e-5);
}

#[test]
fn raw_mat3_ldl_solve_non_spd() {
    let a = [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]; // negative diagonal
    let b = [1.0, 2.0, 3.0];
    assert!(mat3_ldl_solve(&a, &b).is_none());
}

#[test]
fn raw_mat3_mul_vec() {
    let m = MAT3_IDENTITY;
    let v = [1.0, 2.0, 3.0];
    let out = mat3_mul_vec(&m, &v);
    assert!((out[0] - 1.0).abs() < 1e-6);
    assert!((out[1] - 2.0).abs() < 1e-6);
    assert!((out[2] - 3.0).abs() < 1e-6);
}

#[test]
fn raw_mat3_frobenius_norm() {
    assert!((mat3_frobenius_norm(&MAT3_IDENTITY) - 3.0_f32.sqrt()).abs() < 1e-6);
}

#[test]
fn raw_mat3_adjugate() {
    // M * adj(M) = det(M) * I
    let m = [1.0, 2.0, 0.0, 0.0, 1.0, 1.0, 2.0, 0.0, 1.0];
    let det = mat3_det(&m);
    let adj = mat3_adjugate(&m);
    let prod = mat3_mul(&m, &adj);
    for i in 0..3 {
        for j in 0..3 {
            let expected = if i == j { det } else { 0.0 };
            assert!((prod[i * 3 + j] - expected).abs() < 1e-4, "i={} j={}", i, j);
        }
    }
}

#[test]
fn raw_quat_rotate_vec_identity() {
    let q = QUAT_IDENTITY;
    let v = [1.0, 2.0, 3.0];
    let out = quat_rotate_vec(&q, &v);
    assert!((out[0] - 1.0).abs() < 1e-6);
    assert!((out[1] - 2.0).abs() < 1e-6);
    assert!((out[2] - 3.0).abs() < 1e-6);
}

#[test]
fn raw_quat_rotate_vec_90y() {
    // 90° around Y: (1,0,0) -> (0,0,-1). q = [cos45, 0, sin45, 0] = [0.707..., 0, 0.707..., 0]
    let half = 0.5_f32.sqrt();
    let q = [half, 0.0, half, 0.0];
    let v = [1.0, 0.0, 0.0];
    let out = quat_rotate_vec(&q, &v);
    assert!(out[0].abs() < 1e-5);
    assert!(out[1].abs() < 1e-5);
    assert!((out[2] + 1.0).abs() < 1e-5);
}

#[test]
fn raw_quat_mul_identity() {
    let q = [0.6, 0.0, 0.8, 0.0];
    let id = QUAT_IDENTITY;
    let out = quat_mul(&q, &id);
    for i in 0..4 {
        assert!((out[i] - q[i]).abs() < 1e-6);
    }
}

#[test]
fn raw_quat_conjugate() {
    let q = [1.0, 2.0, 3.0, 4.0];
    let c = quat_conjugate(&q);
    assert!((c[0] - 1.0).abs() < 1e-6);
    assert!((c[1] + 2.0).abs() < 1e-6);
    assert!((c[2] + 3.0).abs() < 1e-6);
    assert!((c[3] + 4.0).abs() < 1e-6);
}

#[test]
fn raw_quat_normalize_zero() {
    let z = [0.0, 0.0, 0.0, 0.0];
    let n = quat_normalize(&z);
    assert!((n[0] - 1.0).abs() < 1e-6);
    assert!(n[1].abs() < 1e-6);
    assert!(n[2].abs() < 1e-6);
    assert!(n[3].abs() < 1e-6);
}

#[test]
fn raw_quat_to_mat3_identity() {
    let r = quat_to_mat3(&QUAT_IDENTITY);
    for i in 0..9 {
        let expected = if i == 0 || i == 4 || i == 8 { 1.0 } else { 0.0 };
        assert!((r[i] - expected).abs() < 1e-5);
    }
}

#[test]
fn raw_vec3_dot() {
    let a = [1.0, 0.0, 0.0];
    let b = [1.0, 0.0, 0.0];
    assert!((vec3_dot(&a, &b) - 1.0).abs() < 1e-6);
    let c = [0.0, 1.0, 0.0];
    assert!(vec3_dot(&a, &c).abs() < 1e-6);
}

#[test]
fn raw_vec3_cross_perp() {
    let a = [1.0, 0.0, 0.0];
    let b = [0.0, 1.0, 0.0];
    let c = raw_vec3_cross(&a, &b);
    assert!((c[2] - 1.0).abs() < 1e-5);
}

#[test]
fn raw_vec3_length() {
    let v = [3.0, 4.0, 0.0];
    assert!((vec3_length(&v) - 5.0).abs() < 1e-5);
    assert!((vec3_length_sq(&v) - 25.0).abs() < 1e-5);
}

#[test]
fn raw_vec3_add_sub_scale_neg() {
    let a = [1.0, 2.0, 3.0];
    let b = [4.0, 5.0, 6.0];
    let sum = vec3_add(&a, &b);
    assert!((sum[0] - 5.0).abs() < 1e-6);
    let diff = vec3_sub(&b, &a);
    assert!((diff[0] - 3.0).abs() < 1e-6);
    let scaled = vec3_scale(&a, 2.0);
    assert!((scaled[0] - 2.0).abs() < 1e-6);
    let neg = vec3_neg(&a);
    assert!((neg[0] + 1.0).abs() < 1e-6);
}

#[test]
fn raw_skew_symmetric() {
    // skew(v) * u = v × u
    let v = [1.0, 2.0, 3.0];
    let u = [4.0, 5.0, 6.0];
    let skew_v = skew_symmetric(&v);
    let skew_times_u = mat3_mul_vec(&skew_v, &u);
    let cross = raw_vec3_cross(&v, &u);
    for i in 0..3 {
        assert!((skew_times_u[i] - cross[i]).abs() < 1e-5);
    }
}

#[test]
fn raw_generalized_inverse_mass() {
    let inv_mass = 1.0;
    let inv_inertia = MAT3_IDENTITY; // I^{-1} = I
    let r = [0.0, 0.0, 0.0];
    let n = [1.0, 0.0, 0.0];
    let w = generalized_inverse_mass(inv_mass, &inv_inertia, &r, &n);
    assert!(w > 0.0 && (w - 1.0).abs() < 1e-5);
}

#[test]
fn raw_generalized_inverse_mass_bilinear() {
    let inv_mass = 1.0;
    let inv_inertia = MAT3_IDENTITY;
    let r = [0.0, 0.0, 0.0];
    let n_a = [1.0, 0.0, 0.0];
    let n_b = [1.0, 0.0, 0.0];
    let w = generalized_inverse_mass_bilinear(inv_mass, &inv_inertia, &r, &n_a, &n_b);
    assert!((w - 1.0).abs() < 1e-5);
}

#[test]
fn math3d_raw_shim() {
    // Backward compatibility: math3d_raw re-exports from math3d
    let id = mathlib::math3d_raw::MAT3_IDENTITY;
    assert!((mathlib::math3d_raw::mat3_det(&id) - 1.0).abs() < 1e-6);
    let v = [1.0, 0.0, 0.0];
    let u = [0.0, 1.0, 0.0];
    let c = mathlib::math3d_raw::vec3_cross(&v, &u);
    assert!((c[2] - 1.0).abs() < 1e-5);
}
