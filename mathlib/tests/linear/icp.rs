//! Tests for Iterative Closest Point (ICP): nearest_neighbor, best_fit_rigid, error, icp_run.

use mathlib::decomposition::icp::{
    best_fit_rigid, error, icp_run, icp_step, nearest_neighbor, transform_points3,
};
use mathlib::{Matrix, Matrix4f, Storage};

fn make_identity_4x4() -> Matrix4f {
    let mut m = Matrix4f::with_storage(4, 4, Storage::Column);
    m.set_identity();
    m
}

#[test]
fn nearest_neighbor_single_point() {
    let mut target = Matrix::with_storage(3, 3, Storage::Column);
    target.set(0, 0, 1.0);
    target.set(1, 0, 0.0);
    target.set(2, 0, 0.0);
    target.set(0, 1, 0.0);
    target.set(1, 1, 1.0);
    target.set(2, 1, 0.0);
    target.set(0, 2, 0.0);
    target.set(1, 2, 0.0);
    target.set(2, 2, 1.0);
    let p = [1.1, 0.0, 0.0];
    let k = nearest_neighbor(&p, &target);
    assert_eq!(k, 0, "closest to (1,0,0) should be column 0");
    let p2 = [0.0, 1.01, 0.0];
    let k2 = nearest_neighbor(&p2, &target);
    assert_eq!(k2, 1);
    let p3 = [0.0, 0.0, 1.0];
    let k3 = nearest_neighbor(&p3, &target);
    assert_eq!(k3, 2);
}

#[test]
fn icp_error_identical() {
    let mut a = Matrix::with_storage(3, 2, Storage::Column);
    a.set(0, 0, 1.0);
    a.set(1, 0, 0.0);
    a.set(2, 0, 0.0);
    a.set(0, 1, 0.0);
    a.set(1, 1, 1.0);
    a.set(2, 1, 0.0);
    let err = error(&a, &a);
    assert!(err.abs() < 1e-10, "error(A,A) should be 0, got {}", err);
}

#[test]
fn icp_error_known() {
    let mut a = Matrix::with_storage(3, 2, Storage::Column);
    a.set(0, 0, 0.0);
    a.set(1, 0, 0.0);
    a.set(2, 0, 0.0);
    a.set(0, 1, 1.0);
    a.set(1, 1, 0.0);
    a.set(2, 1, 0.0);
    let mut b = Matrix::with_storage(3, 2, Storage::Column);
    b.set(0, 0, 0.0);
    b.set(1, 0, 0.0);
    b.set(2, 0, 0.0);
    b.set(0, 1, 2.0);
    b.set(1, 1, 0.0);
    b.set(2, 1, 0.0);
    let err = error(&a, &b);
    assert!(
        (err - 1.0).abs() < 1e-10,
        "one pair distance 1, got {}",
        err
    );
}

#[test]
fn best_fit_rigid_identity() {
    let mut a = Matrix::with_storage(3, 4, Storage::Column);
    for j in 0..4 {
        a.set(0, j, (j as f64) * 0.1);
        a.set(1, j, (j as f64) * 0.2);
        a.set(2, j, (j as f64) * 0.3);
    }
    let t = best_fit_rigid(&a, &a);
    assert_eq!(t.rows(), 4);
    assert_eq!(t.cols(), 4);
    assert!((t.get(0, 0) - 1.0).abs() < 1e-5);
    assert!((t.get(1, 1) - 1.0).abs() < 1e-5);
    assert!((t.get(2, 2) - 1.0).abs() < 1e-5);
    assert!(t.get(0, 3).abs() < 1e-5);
    assert!(t.get(1, 3).abs() < 1e-5);
    assert!(t.get(2, 3).abs() < 1e-5);
}

#[test]
fn transform_points3_identity() {
    let mut pts = Matrix::with_storage(3, 2, Storage::Column);
    pts.set(0, 0, 1.0);
    pts.set(1, 0, 2.0);
    pts.set(2, 0, 3.0);
    pts.set(0, 1, 4.0);
    pts.set(1, 1, 5.0);
    pts.set(2, 1, 6.0);
    let t = make_identity_4x4();
    let mut out = Matrix::with_storage(3, 2, Storage::Column);
    transform_points3(&t, &pts, &mut out);
    assert!((out.get(0, 0) - 1.0).abs() < 1e-6);
    assert!((out.get(1, 0) - 2.0).abs() < 1e-6);
    assert!((out.get(2, 0) - 3.0).abs() < 1e-6);
    assert!((out.get(0, 1) - 4.0).abs() < 1e-6);
    assert!((out.get(1, 1) - 5.0).abs() < 1e-6);
    assert!((out.get(2, 1) - 6.0).abs() < 1e-6);
}

#[test]
fn icp_run_convergence() {
    let mut source = Matrix::with_storage(3, 5, Storage::Column);
    for j in 0..5 {
        source.set(0, j, (j as f64) * 0.5);
        source.set(1, j, (j as f64) * 0.1);
        source.set(2, j, 0.0);
    }
    let mut target = Matrix::with_storage(3, 5, Storage::Column);
    target.copy_from(&source);
    let mut transform = make_identity_4x4();
    let (err, iters) = icp_run(&source, &target, &mut transform, 1e-8, 20);
    assert!(
        err < 1e-6,
        "error should be small when source=target, got {}",
        err
    );
    assert!(
        iters <= 2,
        "should converge in 1–2 iters when already aligned, got {}",
        iters
    );
}

#[test]
fn icp_step_reduces_error() {
    let mut source = Matrix::with_storage(3, 4, Storage::Column);
    source.set(0, 0, 0.0);
    source.set(1, 0, 0.0);
    source.set(2, 0, 0.0);
    source.set(0, 1, 1.0);
    source.set(1, 1, 0.0);
    source.set(2, 1, 0.0);
    source.set(0, 2, 0.0);
    source.set(1, 2, 1.0);
    source.set(2, 2, 0.0);
    source.set(0, 3, 1.0);
    source.set(1, 3, 1.0);
    source.set(2, 3, 0.0);
    let mut target = Matrix::with_storage(3, 4, Storage::Column);
    target.copy_from(&source);
    let t = make_identity_4x4();
    let (_delta, err0) = icp_step(&source, &target, &t);
    assert!(
        err0 < 1e-6,
        "when source=target error should be ~0, got {}",
        err0
    );
}

/// A flat cloud leaves the third singular direction undefined, and the recovered matrix must
/// still be the true rotation rather than a reflection of it.
#[test]
fn best_fit_rigid_recovers_a_rotation_from_flat_points() {
    let (s, c) = 0.7_f64.sin_cos();
    let rotate = |p: [f64; 3]| {
        // Rotation about Z, then about X.
        let q = [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]];
        [q[0], c * q[1] - s * q[2], s * q[1] + c * q[2]]
    };
    let mut a = Matrix::with_storage(3, 5, Storage::Column);
    let mut b = Matrix::with_storage(3, 5, Storage::Column);
    let points = [[0.0, 0.0], [1.0, 0.1], [0.2, 2.0], [-1.5, 0.4], [0.7, -0.9]];
    for (j, [x, y]) in points.into_iter().enumerate() {
        let q = rotate([x, y, 0.0]);
        for i in 0..3 {
            a.set(i, j, [x, y, 0.0][i]);
            b.set(i, j, q[i] + 0.25);
        }
    }
    let t = best_fit_rigid(&a, &b);
    let mut moved = Matrix::with_storage(3, 5, Storage::Column);
    transform_points3(&t, &a, &mut moved);
    // The transform is stored as f32, which bounds the achievable error.
    assert!(error(&moved, &b) < 2e-6, "error {}", error(&moved, &b));
    let m = |i, j| f64::from(t.get(i, j));
    let det = m(0, 0) * (m(1, 1) * m(2, 2) - m(1, 2) * m(2, 1))
        - m(0, 1) * (m(1, 0) * m(2, 2) - m(1, 2) * m(2, 0))
        + m(0, 2) * (m(1, 0) * m(2, 1) - m(1, 1) * m(2, 0));
    assert!((det - 1.0).abs() < 1e-5, "det {det}");
}
