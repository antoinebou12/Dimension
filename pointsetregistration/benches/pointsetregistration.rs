//! Benchmarks for ICP demo: step and run with varying point counts.

use criterion::{criterion_group, criterion_main, Criterion};
use pointsetregistration::IcpDemoState;
use std::hint::black_box;

fn make_cloud_3xn(n: usize, translate: (f64, f64, f64)) -> Vec<f64> {
    let mut data = Vec::with_capacity(3 * n);
    for i in 0..n {
        let t = (i as f64) * 0.137;
        data.push(t.cos() + translate.0);
        data.push(t.sin() + translate.1);
        data.push(t * 0.1 + translate.2);
    }
    data
}

fn bench_icp_step(c: &mut Criterion, n: usize) {
    let ref_data = make_cloud_3xn(n, (0.0, 0.0, 0.0));
    let src_data = make_cloud_3xn(n, (0.3, 0.2, 0.1));
    c.bench_function(&format!("icp_step_{}", n), |b| {
        b.iter(|| {
            let mut state = IcpDemoState::new();
            state.set_reference(n, &ref_data);
            state.set_source(n, &src_data);
            let err = state.step();
            black_box(err);
        });
    });
}

fn bench_icp_run(c: &mut Criterion, n: usize) {
    let ref_data = make_cloud_3xn(n, (0.0, 0.0, 0.0));
    let src_data = make_cloud_3xn(n, (0.3, 0.2, 0.1));
    c.bench_function(&format!("icp_run_{}", n), |b| {
        b.iter(|| {
            let mut state = IcpDemoState::new();
            state.set_reference(n, &ref_data);
            state.set_source(n, &src_data);
            let (err, iters) = state.run(1e-8, 50);
            black_box((err, iters));
        });
    });
}

fn benches(c: &mut Criterion) {
    bench_icp_step(c, 100);
    bench_icp_step(c, 1_000);
    bench_icp_step(c, 5_000);
    bench_icp_run(c, 100);
    bench_icp_run(c, 1_000);
    bench_icp_run(c, 5_000);
}

criterion_group!(benches_group, benches);
criterion_main!(benches_group);
