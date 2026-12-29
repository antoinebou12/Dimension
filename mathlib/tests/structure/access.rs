//! The model of a cache, and the sparse formats on the heat problem of a plate.

use mathlib::linear::product::LoopOrder;
use mathlib::structure::access::{CacheModel, Walk, product_misses, sum_walk, walk};
use mathlib::structure::{patterns, sparse::mul_triplets};
use mathlib::{
    Matrix, SparseMatrixCCS, SparseMatrixCRS, SparseStorage, Storage, Vector, solve_cg_sparse,
};

#[test]
fn a_walk_along_memory_fetches_each_line_once() {
    let n = 64;
    let misses = |order| {
        let mut cache = CacheModel::new(8, 32);
        walk(n, n, Storage::Column, order).for_each(|[_, _, position]| {
            cache.read(position);
        });
        assert_eq!(cache.hits() + cache.misses(), n * n);
        cache.misses()
    };
    assert_eq!(misses(Walk::ByColumn), n * n / 8);
    // A row spans 64 lines and only 32 fit, so each line is gone before it is needed again.
    assert_eq!(misses(Walk::ByRow), n * n);

    let ones = Matrix::from_vec(&vec![1.0; n * n], n, n, Storage::Row);
    assert_eq!(sum_walk(&ones, Walk::ByRow), 4096.0);
    assert_eq!(sum_walk(&ones, Walk::ByColumn), 4096.0);
}

#[test]
fn a_blocked_product_fetches_the_fewest_lines() {
    let misses = |order| product_misses(order, 48, [16, 8], 8, 64);
    let [ijk, ikj, jki, blocked] = [
        LoopOrder::Ijk,
        LoopOrder::Ikj,
        LoopOrder::Jki,
        LoopOrder::Blocked,
    ]
    .map(misses);
    assert!(blocked < jki && jki < ijk && ijk < ikj);
}

#[test]
fn all_formats_multiply_like_a_dense_matrix() {
    for triplets in [patterns::plate(6, 5), patterns::scattered(30, 7, 3)] {
        let n = 30;
        let mut dense = Matrix::with_storage(n, n, Storage::Column);
        for t in &triplets {
            dense.set(t.i as usize, t.j as usize, t.val);
        }
        let x = Vector::from_slice(&(0..n).map(|i| (i as f64).cos()).collect::<Vec<_>>());
        let expected = &dense * &x;
        let crs = SparseMatrixCRS::from_triplets(n, n, &triplets);
        let ccs = SparseMatrixCCS::from_triplets(n, n, &triplets);
        for y in [
            &crs * &x,
            ccs.mul_vector(&x),
            mul_triplets(n, &triplets, &x),
        ] {
            for i in 0..n {
                assert!((y.get(i) - expected.get(i)).abs() < 1e-14);
            }
        }
        // 8 bytes for each value, 4 for each index, 4 for each start.
        assert_eq!(crs.bytes(), 12 * triplets.len() + 4 * (n + 1));
        assert_eq!(ccs.bytes(), crs.bytes());
    }
}

#[test]
fn heat_in_a_plate_flows_from_warm_to_cold() {
    let (width, height) = (9, 7);
    let plate = SparseMatrixCRS::from_triplets(63, 63, &patterns::plate(width, height));
    let mut heater = vec![0.0; 63];
    heater[4 + 3 * width] = 1.0;
    let warm = solve_cg_sparse(&plate, &Vector::from_slice(&heater), 1e-12, 500).unwrap();
    let at = |x: usize, y: usize| warm.get(x + y * width);
    // Colder with each step away from the heater, and the same on both sides of it.
    assert!((4..8).all(|x| at(x, 3) > at(x + 1, 3)) && at(8, 3) > 0.0);
    assert!((0..9).all(|x| (at(x, 1) - at(8 - x, 5)).abs() < 1e-10));
}
