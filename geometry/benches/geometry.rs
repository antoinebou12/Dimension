//! Benchmarks for geometry operations.

use criterion::{criterion_group, criterion_main, Criterion};
use geometry::{
    csg_difference, flood_fill, isosurface, marching_cubes, remesh_isotropic, smooth_cotangent,
    smooth_implicit, smooth_uniform, voxelize_mesh, InsideTest, TetMesh, TriMesh,
};
use std::hint::black_box;

fn algorithms(c: &mut Criterion) {
    let ball = TriMesh::icosphere(1.0, 4);
    c.bench_function("normals/5k triangles", |b| {
        b.iter(|| {
            let mut m = ball.clone();
            m.compute_normals();
            m
        });
    });
    type Smooth = fn(&mut TriMesh);
    let smooth: [(&str, Smooth); 3] = [
        ("uniform", |m| smooth_uniform(m, 10, 0.5).unwrap()),
        ("cotangent", |m| smooth_cotangent(m, 10, 0.5).unwrap()),
        ("implicit", |m| smooth_implicit(m, 5.0, 1).unwrap()),
    ];
    for (name, smooth) in smooth {
        c.bench_function(&format!("smooth/{name}, 5k triangles"), |b| {
            b.iter(|| {
                let mut m = ball.clone();
                smooth(&mut m);
                m
            });
        });
    }
    c.bench_function("remesh/5 iterations to 3k triangles", |b| {
        b.iter(|| remesh_isotropic(black_box(&ball), 0.1, 5).unwrap());
    });

    c.bench_function("voxelize/48³", |b| {
        b.iter(|| voxelize_mesh(&ball, [48; 3], 0.1).unwrap())
    });
    let shell = voxelize_mesh(&ball, [48; 3], 0.1).unwrap();
    c.bench_function("flood fill/48³", |b| {
        b.iter(|| {
            let mut grid = shell.clone();
            flood_fill(&mut grid);
            grid
        });
    });
    c.bench_function("marching cubes/48³ voxels", |b| {
        b.iter(|| marching_cubes(&shell))
    });
    let field = |p: [f32; 3]| p[0] * p[0] + p[1] * p[1] + p[2] * p[2] - 1.0;
    let bounds = collision::Aabb::new([-1.2; 3], [1.2; 3]);
    c.bench_function("marching cubes/48³ field", |b| {
        b.iter(|| isosurface(&bounds, [48; 3], field))
    });

    c.bench_function("inside test/build and 1000 points", |b| {
        b.iter(|| {
            let test = InsideTest::new(&ball);
            (0..1000)
                .filter(|i| test.contains([0.002 * *i as f32, 0.3, 0.1]))
                .count()
        });
    });
    c.bench_function("tetrahedra/24³", |b| {
        b.iter(|| TetMesh::tetrahedralize_surface(&ball, [24; 3], 0.05).unwrap());
    });

    let cube = TriMesh::cuboid([0.8; 3]);
    let ring = TriMesh::torus(0.8, 0.3, 64, 32);
    let other = ring.map_positions(|[x, y, z]| [x + 0.4, -z, y]);
    c.bench_function("cut/box and 5k ball", |b| {
        b.iter(|| csg_difference(&cube, &ball).unwrap())
    });
    c.bench_function("cut/two 4k rings", |b| {
        b.iter(|| csg_difference(&ring, &other).unwrap())
    });
}

criterion_group!(benches, algorithms);
criterion_main!(benches);
