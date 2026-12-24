//! Benchmarks for 3D math: points, homogeneous coords, transforms, and raw array API.

use criterion::{Criterion, criterion_group};
use mathlib::math3d::{
    MAT3_IDENTITY, QUAT_IDENTITY, mat3_adjugate, mat3_det, mat3_frobenius_norm, mat3_inverse,
    mat3_ldl_solve, mat3_mul, mat3_mul_vec, mat3_transpose, quat_mul, quat_normalize,
    quat_rotate_vec, quat_to_mat3, vec3_add, vec3_cross, vec3_dot, vec3_length, vec3_scale,
    vec3_sub,
};
use mathlib::{
    Matrix4f, Point3, Vector3f, center, from_homogeneous_point, from_homogeneous_vector,
    make_rotation, matrix4_mul_vector3, matrix4f_inverse, point_to_homogeneous, transform_vector,
    vector_to_homogeneous,
};
use std::f32::consts::FRAC_1_SQRT_2;
use std::hint::black_box;

fn sample_mat3() -> [f32; 9] {
    [1.0, 0.2, 0.1, 0.2, 2.0, 0.0, 0.1, 0.0, 1.5]
}

fn sample_vec3() -> [f32; 3] {
    [1.0, 2.0, 3.0]
}

fn sample_quat() -> [f32; 4] {
    [FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2, 0.0]
}

fn sample_matrix4() -> Matrix4f {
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
    m
}

fn sample_vector3() -> Vector3f {
    let mut v = Vector3f::with_capacity(3);
    v.set(0, 1.0);
    v.set(1, 2.0);
    v.set(2, 3.0);
    v
}

fn sample_point() -> Point3 {
    Point3::new(1.0, 2.0, 3.0)
}

pub fn bench_math3d(c: &mut Criterion) {
    let mut group = c.benchmark_group("math3d");

    group.bench_function("matrix4_mul_vector3", |b| {
        let m = sample_matrix4();
        let v = sample_vector3();
        b.iter(|| black_box(matrix4_mul_vector3(black_box(&m), black_box(&v))))
    });

    group.bench_function("transform_vector", |b| {
        let m = sample_matrix4();
        let v = sample_vector3();
        b.iter(|| black_box(transform_vector(black_box(&m), black_box(&v))))
    });

    group.bench_function("make_rotation", |b| {
        b.iter(|| {
            black_box(make_rotation(
                black_box(0.1),
                black_box(0.2),
                black_box(0.3),
            ))
        })
    });

    group.bench_function("matrix4f_inverse", |b| {
        let m = sample_matrix4();
        b.iter(|| black_box(matrix4f_inverse(black_box(&m))))
    });

    group.bench_function("point_add_vector", |b| {
        let p = sample_point();
        let v = sample_vector3();
        b.iter(|| black_box(black_box(&p) + black_box(v.clone())))
    });

    group.bench_function("point_sub_point", |b| {
        let a = sample_point();
        let b_pt = Point3::new(4.0, 5.0, 6.0);
        b.iter(|| black_box(black_box(&a) - black_box(&b_pt)))
    });

    group.bench_function("center", |b| {
        let a = sample_point();
        let b_pt = Point3::new(4.0, 5.0, 6.0);
        b.iter(|| black_box(center(black_box(&a), black_box(&b_pt))))
    });

    group.bench_function("point_to_homogeneous", |b| {
        let p = sample_point();
        b.iter(|| black_box(point_to_homogeneous(black_box(&p))))
    });

    group.bench_function("from_homogeneous_point", |b| {
        let p = sample_point();
        let h = point_to_homogeneous(&p);
        b.iter(|| black_box(from_homogeneous_point(black_box(&h))))
    });

    group.bench_function("vector_to_homogeneous", |b| {
        let v = sample_vector3();
        b.iter(|| black_box(vector_to_homogeneous(black_box(&v))))
    });

    group.bench_function("from_homogeneous_vector", |b| {
        let v = sample_vector3();
        let h = vector_to_homogeneous(&v);
        b.iter(|| black_box(from_homogeneous_vector(black_box(&h))))
    });

    // Raw array API
    group.bench_function("raw_mat3_det", |b| {
        let m = sample_mat3();
        b.iter(|| black_box(mat3_det(black_box(&m))))
    });
    group.bench_function("raw_mat3_inverse", |b| {
        let m = sample_mat3();
        b.iter(|| black_box(mat3_inverse(black_box(&m))))
    });
    group.bench_function("raw_mat3_mul", |b| {
        let a = sample_mat3();
        let b_mat = sample_mat3();
        b.iter(|| black_box(mat3_mul(black_box(&a), black_box(&b_mat))))
    });
    group.bench_function("raw_mat3_mul_vec", |b| {
        let m = sample_mat3();
        let v = sample_vec3();
        b.iter(|| black_box(mat3_mul_vec(black_box(&m), black_box(&v))))
    });
    group.bench_function("raw_mat3_transpose", |b| {
        let m = sample_mat3();
        b.iter(|| black_box(mat3_transpose(black_box(&m))))
    });
    group.bench_function("raw_mat3_ldl_solve", |b| {
        let a = MAT3_IDENTITY;
        let b_vec = sample_vec3();
        b.iter(|| black_box(mat3_ldl_solve(black_box(&a), black_box(&b_vec))))
    });
    group.bench_function("raw_mat3_frobenius_norm", |b| {
        let m = sample_mat3();
        b.iter(|| black_box(mat3_frobenius_norm(black_box(&m))))
    });
    group.bench_function("raw_mat3_adjugate", |b| {
        let m = sample_mat3();
        b.iter(|| black_box(mat3_adjugate(black_box(&m))))
    });
    group.bench_function("raw_quat_rotate_vec", |b| {
        let q = sample_quat();
        let v = sample_vec3();
        b.iter(|| black_box(quat_rotate_vec(black_box(&q), black_box(&v))))
    });
    group.bench_function("raw_quat_mul", |b| {
        let a = sample_quat();
        let b_q = sample_quat();
        b.iter(|| black_box(quat_mul(black_box(&a), black_box(&b_q))))
    });
    group.bench_function("raw_quat_to_mat3", |b| {
        let q = sample_quat();
        b.iter(|| black_box(quat_to_mat3(black_box(&q))))
    });
    group.bench_function("raw_quat_normalize", |b| {
        let q = sample_quat();
        b.iter(|| black_box(quat_normalize(black_box(&q))))
    });
    group.bench_function("raw_vec3_dot", |b| {
        let a = sample_vec3();
        let b_vec = sample_vec3();
        b.iter(|| black_box(vec3_dot(black_box(&a), black_box(&b_vec))))
    });
    group.bench_function("raw_vec3_cross", |b| {
        let a = sample_vec3();
        let b_vec = sample_vec3();
        b.iter(|| black_box(vec3_cross(black_box(&a), black_box(&b_vec))))
    });
    group.bench_function("raw_vec3_length", |b| {
        let v = sample_vec3();
        b.iter(|| black_box(vec3_length(black_box(&v))))
    });
    group.bench_function("raw_vec3_add", |b| {
        let a = sample_vec3();
        let b_vec = sample_vec3();
        b.iter(|| black_box(vec3_add(black_box(&a), black_box(&b_vec))))
    });
    group.bench_function("raw_vec3_sub", |b| {
        let a = sample_vec3();
        let b_vec = sample_vec3();
        b.iter(|| black_box(vec3_sub(black_box(&a), black_box(&b_vec))))
    });
    group.bench_function("raw_vec3_scale", |b| {
        let v = sample_vec3();
        b.iter(|| black_box(vec3_scale(black_box(&v), black_box(2.0))))
    });

    group.finish();
}

criterion_group!(benches, bench_math3d);
