use mathlib::{Matrix, Storage, Svd, svd_econ};

#[test]
fn svd_econ_matches_full_leading_columns() {
    let mut a = Matrix::with_storage(3, 2, Storage::Column);
    a.set(0, 0, 1.0);
    a.set(1, 0, 0.0);
    a.set(2, 0, 0.0);
    a.set(0, 1, 0.0);
    a.set(1, 1, 2.0);
    a.set(2, 1, 0.0);
    let econ = svd_econ(&a);
    assert_eq!(econ.u().rows(), 3);
    assert_eq!(econ.u().cols(), 2);
    assert_eq!(econ.v().rows(), 2);
    assert_eq!(econ.v().cols(), 2);
    assert_eq!(econ.sigma().rows(), 2);
    let mut full = Svd::new(&a);
    full.decompose();
    let k = 2usize;
    for j in 0..k {
        assert!((econ.sigma().get(j) - full.sigma().get(j)).abs() < 1e-10);
        for i in 0..3 {
            assert!((econ.u().get(i, j) - full.u().get(i, j)).abs() < 1e-10);
        }
        for i in 0..2 {
            assert!((econ.v().get(i, j) - full.v().get(i, j)).abs() < 1e-10);
        }
    }
}

#[test]
fn svd_new_and_decompose() {
    let mut a = Matrix::with_storage(3, 3, Storage::Column);
    a.set_identity();
    let mut svd = Svd::new(&a);
    svd.decompose();
    let u = svd.u();
    let sigma = svd.sigma();
    assert_eq!(u.rows(), 3);
    assert_eq!(u.cols(), 3);
    assert_eq!(sigma.rows(), 3);
    // Identity has singular values 1, 1, 1; SVD may store or order them differently
    let max_sigma = (0..3).map(|i| sigma.get(i).abs()).fold(0.0_f64, f64::max);
    assert!(
        max_sigma > 0.9 && max_sigma < 1.1,
        "largest singular value of identity should be ~1, got {}",
        max_sigma
    );
}

/// Checks everything that defines an SVD, for the economical form of `a`.
fn assert_is_svd(name: &str, a: &Matrix<f64>) {
    let svd = svd_econ(a);
    let (m, n) = (a.rows(), a.cols());
    let k = m.min(n);
    let scale = (0..n)
        .flat_map(|j| (0..m).map(move |i| (i, j)))
        .map(|(i, j)| a.get(i, j).abs())
        .fold(1e-300, f64::max);
    for i in 0..m {
        for j in 0..n {
            let r: f64 = (0..k)
                .map(|c| svd.u().get(i, c) * svd.sigma().get(c) * svd.v().get(j, c))
                .sum();
            let want = a.get(i, j);
            assert!(
                (r - want).abs() < 1e-11 * scale,
                "{name}: A[{i},{j}] = {want}, UΣVᵀ = {r}"
            );
        }
    }
    for c in 0..k {
        let sigma = svd.sigma().get(c);
        assert!(sigma >= 0.0, "{name}: negative singular value {sigma}");
        if c > 0 {
            assert!(
                svd.sigma().get(c - 1) >= sigma,
                "{name}: values are not sorted"
            );
        }
        for d in 0..=c {
            let want = if c == d { 1.0 } else { 0.0 };
            let v: f64 = (0..n).map(|i| svd.v().get(i, c) * svd.v().get(i, d)).sum();
            assert!((v - want).abs() < 1e-11, "{name}: VᵀV[{c},{d}] = {v}");
            let u: f64 = (0..m).map(|i| svd.u().get(i, c) * svd.u().get(i, d)).sum();
            assert!((u - want).abs() < 1e-11, "{name}: UᵀU[{c},{d}] = {u}");
        }
    }
}

fn from_fn(m: usize, n: usize, f: impl Fn(usize, usize) -> f64) -> Matrix<f64> {
    let mut a = Matrix::with_storage(m, n, Storage::Column);
    for i in 0..m {
        for j in 0..n {
            a.set(i, j, f(i, j));
        }
    }
    a
}

#[test]
fn svd_reconstructs_every_shape_and_rank() {
    // Not separable, so these have full rank.
    let dense = |i: usize, j: usize| ((i * i * 7 + j * 13 + i * j * 3) as f64).sin();
    for (m, n) in [
        (1, 1),
        (2, 2),
        (3, 3),
        (5, 3),
        (3, 5),
        (8, 8),
        (20, 6),
        (6, 20),
        (30, 30),
    ] {
        assert_is_svd(&format!("dense {m}x{n}"), &from_fn(m, n, dense));
    }
    assert_is_svd(
        "rank 1",
        &from_fn(3, 3, |i, j| [1.0, 2.0, 3.0][i] * [1.0, 2.0, 3.0][j]),
    );
    assert_is_svd("rank 2", &from_fn(5, 4, |i, j| (i + 2 * j) as f64));
    assert_is_svd(
        "diagonal",
        &from_fn(4, 4, |i, j| if i == j { 4.0 - i as f64 } else { 0.0 }),
    );
    assert_is_svd(
        "negative diagonal",
        &from_fn(3, 3, |i, j| if i == j { -1.0 } else { 0.0 }),
    );
    assert_is_svd("tiny", &from_fn(4, 4, |i, j| 1e-150 * dense(i, j)));
    assert_is_svd("huge", &from_fn(4, 4, |i, j| 1e150 * dense(i, j)));
}

#[test]
fn svd_known_singular_values() {
    // AᵀA = [[9, 12], [12, 41]] has eigenvalues 45 and 5.
    let mut a = Matrix::with_storage(2, 2, Storage::Column);
    a.set(0, 0, 3.0);
    a.set(1, 0, 0.0);
    a.set(0, 1, 4.0);
    a.set(1, 1, 5.0);
    let svd = svd_econ(&a);
    assert!((svd.sigma().get(0) - 45.0_f64.sqrt()).abs() < 1e-12);
    assert!((svd.sigma().get(1) - 5.0_f64.sqrt()).abs() < 1e-12);
}
