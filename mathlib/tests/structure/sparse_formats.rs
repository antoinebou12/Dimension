//! Tests for sparse matrix formats (CRS, CCS, BCRS, CDS, JDS, SKS).

use mathlib::{
    SparseMatrixBCRS, SparseMatrixCCS, SparseMatrixCDS, SparseMatrixCRS, SparseMatrixJDS,
    SparseMatrixSKS, SparseStorage, Triplet, Vector,
};

fn make_vector(data: &[f64]) -> Vector<f64> {
    let mut v = Vector::with_capacity(data.len());
    for (i, &val) in data.iter().enumerate() {
        v.set(i, val);
    }
    v
}

#[test]
fn sparse_ccs_triplets_get_mul_vector() {
    let triplets = [
        Triplet::new(6.0_f64, 0, 0),
        Triplet::new(1.0_f64, 1, 1),
        Triplet::new(2.5_f64, 2, 1),
        Triplet::new(-0.1_f64, 2, 2),
    ];
    let ccs = SparseMatrixCCS::from_triplets(3, 3, &triplets);
    assert_eq!(ccs.rows(), 3);
    assert_eq!(ccs.cols(), 3);
    assert!(ccs.get(2, 0).abs() < 1e-9);
    assert!((ccs.get(0, 0) - 6.0_f64).abs() < 1e-9);
    assert!((ccs.get(2, 1) - 2.5_f64).abs() < 1e-9);

    let v = make_vector(&[1.0, 2.0, 3.0]);
    let vout = ccs.mul_vector(&v);
    assert!((vout.get(0) - 6.0_f64).abs() < 1e-9);
    assert!((vout.get(1) - 2.0_f64).abs() < 1e-9);
    assert!((vout.get(2) - 4.7_f64).abs() < 1e-9);
}

#[test]
fn sparse_ccs_mul_vector_transpose() {
    let triplets = [
        Triplet::new(1.0_f64, 0, 0),
        Triplet::new(2.0_f64, 1, 0),
        Triplet::new(3.0_f64, 2, 0),
    ];
    let ccs = SparseMatrixCCS::from_triplets(3, 1, &triplets);
    let v = make_vector(&[1.0, 2.0, 3.0]);
    let vout = ccs.mul_vector_transpose(&v);
    assert_eq!(vout.rows(), 1);
    assert!((vout.get(0) - 14.0_f64).abs() < 1e-9);
}

#[test]
fn sparse_cds_triplets_get_mul_vector() {
    // Matrix: [1 0.5 0; 0 2 0.5; 0 0 3]
    let triplets = [
        Triplet::new(1.0_f64, 0, 0),
        Triplet::new(2.0_f64, 1, 1),
        Triplet::new(3.0_f64, 2, 2),
        Triplet::new(0.5_f64, 0, 1),
        Triplet::new(0.5_f64, 1, 2),
    ];
    let mut cds = SparseMatrixCDS::from_triplets(3, 3, &triplets);
    assert_eq!(cds.rows(), 3);
    assert_eq!(cds.cols(), 3);
    assert!((cds.get(0, 0) - 1.0_f64).abs() < 1e-9);
    assert!((cds.get(1, 1) - 2.0_f64).abs() < 1e-9);
    assert!((cds.get(0, 1) - 0.5_f64).abs() < 1e-9);

    // A * v with v = [1, 2, 3] => [1*1+0.5*2, 2*2+0.5*3, 3*3] = [2, 5.5, 9]
    let v = make_vector(&[1.0_f64, 2.0, 3.0]);
    let vout = cds.mul_vector(&v);
    assert!((vout.get(0) - 2.0_f64).abs() < 1e-9);
    assert!((vout.get(1) - 5.5_f64).abs() < 1e-9);
    assert!((vout.get(2) - 9.0_f64).abs() < 1e-9);

    // This diagonal was not stored before.
    cds.set(2, 0, 4.0);
    assert_eq!((cds.get(2, 0), cds.nnz()), (4.0, 6));
}

#[test]
fn sparse_cds_mul_vector_transpose() {
    let triplets = [Triplet::new(1.0_f64, 0, 0), Triplet::new(2.0_f64, 1, 1)];
    let cds = SparseMatrixCDS::from_triplets(2, 2, &triplets);
    let v = make_vector(&[3.0, 4.0]);
    let vout = cds.mul_vector_transpose(&v);
    assert!((vout.get(0) - 3.0).abs() < 1e-9);
    assert!((vout.get(1) - 8.0).abs() < 1e-9);
}

/// Compares a format with the dense matrix. All numbers are whole, so the results are exact.
fn check<S: SparseStorage<f64>>(name: &str, rows: usize, cols: usize, triplets: &[Triplet<f64>]) {
    let mut dense = vec![vec![0.0; cols]; rows];
    for t in triplets {
        dense[t.i as usize][t.j as usize] += t.val;
    }
    let a = S::from_triplets(rows, cols, triplets);
    assert_eq!((a.rows(), a.cols()), (rows, cols), "{name}: size");
    for (i, row) in dense.iter().enumerate() {
        for (j, &value) in row.iter().enumerate() {
            assert_eq!(a.get(i, j), value, "{name}: get({i}, {j})");
        }
    }
    let entries = dense.iter().flatten().filter(|&&v| v != 0.0).count();
    assert_eq!(a.nnz(), entries, "{name}: nnz");

    let x: Vec<f64> = (1..=cols).map(|k| k as f64).collect();
    let y: Vec<f64> = (1..=rows).map(|k| k as f64).collect();
    let (mut ax, mut aty) = (vec![0.0; rows], vec![0.0; cols]);
    for i in 0..rows {
        for j in 0..cols {
            ax[i] += dense[i][j] * x[j];
            aty[j] += dense[i][j] * y[i];
        }
    }
    assert_eq!(a.mul_vector(&make_vector(&x)).data(), ax, "{name}: A x");
    let product = a.mul_vector_transpose(&make_vector(&y));
    assert_eq!(product.data(), aty, "{name}: A^T y");
}

type Matrix = (&'static str, usize, usize, &'static [(f64, u32, u32)]);
const MATRICES: [Matrix; 7] = [
    (
        "an empty row and column, 5 is no multiple of the block size",
        5,
        5,
        &[
            (1.0, 4, 4),
            (4.0, 0, 0),
            (-1.0, 0, 4),
            (3.0, 2, 3),
            (2.0, 2, 1),
            (7.0, 4, 0),
        ],
    ),
    (
        "only above the diagonal",
        4,
        4,
        &[(1.0, 0, 1), (2.0, 0, 3), (3.0, 1, 2)],
    ),
    (
        "tall",
        5,
        2,
        &[(1.0, 0, 0), (2.0, 1, 1), (3.0, 4, 0), (4.0, 3, 1)],
    ),
    (
        "wide",
        2,
        5,
        &[(1.0, 0, 0), (2.0, 0, 4), (3.0, 1, 2), (4.0, 1, 0)],
    ),
    (
        "duplicates",
        3,
        3,
        &[
            (1.0, 0, 0),
            (5.0, 2, 1),
            (2.0, 0, 0),
            (4.0, 1, 2),
            (-3.0, 2, 1),
        ],
    ),
    ("only zeros", 3, 4, &[]),
    ("empty", 0, 0, &[]),
];

#[test]
fn every_format_equals_the_dense_matrix() {
    for (name, rows, cols, entries) in MATRICES {
        let triplets: Vec<_> = entries
            .iter()
            .map(|&(value, i, j)| Triplet::new(value, i, j))
            .collect();
        check::<SparseMatrixCDS<f64>>(&format!("CDS, {name}"), rows, cols, &triplets);
        check::<SparseMatrixBCRS<f64>>(&format!("BCRS, {name}"), rows, cols, &triplets);
        check::<SparseMatrixJDS<f64>>(&format!("JDS, {name}"), rows, cols, &triplets);
        check::<SparseMatrixSKS<f64>>(&format!("SKS, {name}"), rows, cols, &triplets);
        // These two keep duplicates as two entries, and only their products add them up.
        if name != "duplicates" {
            check::<SparseMatrixCRS<f64>>(&format!("CRS, {name}"), rows, cols, &triplets);
            check::<SparseMatrixCCS<f64>>(&format!("CCS, {name}"), rows, cols, &triplets);
        }
    }
}
