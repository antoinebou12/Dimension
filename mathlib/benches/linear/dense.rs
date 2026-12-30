//! Benchmarks for dense products, element-wise operations and the sparse product of a real problem.
//!
//! Short runs, to compare the same machine before and after a change:
//! `cargo bench --bench benchmarks -- dense_`.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group};
use mathlib::{Matrix, SparseMatrixCCS, SparseMatrixCRS, SparseStorage, Storage, Triplet, Vector};
use std::hint::black_box;
use std::time::Duration;

fn matrix(n: usize) -> Matrix<f64> {
    let data: Vec<f64> = (0..n * n).map(|i| (i as f64 * 0.1).sin()).collect();
    Matrix::from_vec(&data, n, n, Storage::Column)
}

fn matrix32(n: usize) -> Matrix<f32> {
    let data: Vec<f32> = (0..n * n).map(|i| (i as f32 * 0.1).sin()).collect();
    Matrix::from_vec(&data, n, n, Storage::Column)
}

/// Heat in a square plate with `side` × `side` cells: 4 on the diagonal, -1 for each neighbor.
fn plate(side: usize) -> Vec<Triplet<f64>> {
    let mut out = Vec::with_capacity(5 * side * side);
    for y in 0..side {
        for x in 0..side {
            let cell = (y * side + x) as u32;
            out.push(Triplet::new(4.0, cell, cell));
            if x > 0 {
                out.push(Triplet::new(-1.0, cell, cell - 1));
            }
            if x + 1 < side {
                out.push(Triplet::new(-1.0, cell, cell + 1));
            }
            if y > 0 {
                out.push(Triplet::new(-1.0, cell, cell - side as u32));
            }
            if y + 1 < side {
                out.push(Triplet::new(-1.0, cell, cell + side as u32));
            }
        }
    }
    out
}

fn short(
    c: &mut Criterion,
    name: &str,
    body: impl Fn(&mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>),
) {
    let mut group = c.benchmark_group(name);
    group.sample_size(15);
    group.warm_up_time(Duration::from_millis(500));
    group.measurement_time(Duration::from_secs(2));
    body(&mut group);
    group.finish();
}

pub fn bench_dense(c: &mut Criterion) {
    short(c, "dense_product", |group| {
        for n in [4, 32, 128, 256, 512] {
            group.throughput(Throughput::Elements((n * n * n) as u64));
            let (a, b) = (matrix(n), matrix(n));
            group.bench_with_input(BenchmarkId::new("f64", n), &n, |bench, _| {
                bench.iter(|| black_box(&a) * black_box(&b));
            });
            let (a, b) = (matrix32(n), matrix32(n));
            group.bench_with_input(BenchmarkId::new("f32", n), &n, |bench, _| {
                bench.iter(|| black_box(&a) * black_box(&b));
            });
        }
    });
    short(c, "dense_elementwise", |group| {
        let n = 1024;
        let (a, b) = (matrix(n), matrix(n));
        group.bench_function("add", |bench| bench.iter(|| black_box(&a) + black_box(&b)));
        group.bench_function("scale", |bench| bench.iter(|| 1.5 * black_box(&a)));
        group.bench_function("transpose", |bench| {
            bench.iter(|| black_box(&a).transpose())
        });
    });
    short(c, "dense_vector", |group| {
        let n = 1024;
        let a = matrix(n);
        let x = Vector::from_slice(&a.data()[..n]);
        group.bench_function("matvec", |bench| {
            bench.iter(|| black_box(&a) * black_box(&x))
        });
        let long: Vec<f64> = (0..65536).map(|i| f64::from(i).sin()).collect();
        let v = Vector::from_slice(&long);
        group.bench_function("dot_f64", |bench| {
            bench.iter(|| black_box(&v).dot(black_box(&v)))
        });
        let long32: Vec<f32> = long.iter().map(|&v| v as f32).collect();
        let v = Vector::from_slice(&long32);
        group.bench_function("dot_f32", |bench| {
            bench.iter(|| black_box(&v).dot(black_box(&v)))
        });
    });
    short(c, "dense_against_sparse", |group| {
        let side = 200;
        let n = side * side;
        let triplets = plate(side);
        let x = Vector::from_slice(&(0..n).map(|i| (i as f64 * 0.01).cos()).collect::<Vec<_>>());
        let crs = SparseMatrixCRS::from_triplets(n, n, &triplets);
        let ccs = SparseMatrixCCS::from_triplets(n, n, &triplets);
        group.bench_function("crs_plate", |bench| {
            bench.iter(|| black_box(&crs).mul_vector(black_box(&x)))
        });
        group.bench_function("ccs_plate", |bench| {
            bench.iter(|| black_box(&ccs).mul_vector(black_box(&x)))
        });
        let small = SparseMatrixCRS::from_triplets(900, 900, &plate(30));
        group.bench_function("crs_transpose_900", |bench| {
            bench.iter(|| black_box(&small).transpose())
        });
    });
}

criterion_group!(benches, bench_dense);
