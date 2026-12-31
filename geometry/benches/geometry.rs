//! Benchmarks for geometry operations.

use criterion::{criterion_group, criterion_main, Criterion};
use geometry::exact::exact_boolean;
use geometry::geodesic::{HeatMethod, SurfacePoint};
use geometry::{
    convex_pieces, csg_difference, flood_fill, isosurface, loose_parts, marching_cubes,
    remesh_isotropic, smooth_cotangent, smooth_implicit, smooth_uniform, split_by_plane,
    voxelize_mesh, ConvexSettings, CsgOp, InsideTest, TetMesh, TriMesh,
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

    let tube = TriMesh::torus(1.0, 0.4, 128, 48);
    c.bench_function("distances/prepare 12k triangles", |b| {
        b.iter(|| HeatMethod::new(&tube).unwrap())
    });
    let method = HeatMethod::new(&tube).unwrap();
    let start = SurfacePoint::at_vertex(&tube, 0).unwrap();
    c.bench_function("distances/from one point on 12k triangles", |b| {
        b.iter(|| method.distances(&[start]).unwrap())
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
    c.bench_function("cut/two 4k rings with whole numbers", |b| {
        b.iter(|| exact_boolean(&ring, &other, CsgOp::Difference).unwrap())
    });
    c.bench_function("cut/flat, 4k ring and its loose parts", |b| {
        b.iter(|| {
            let sides = split_by_plane(&ring, [1.0, 0.2, 0.1], 0.1).unwrap();
            sides.map(|side| loose_parts(&side).len())
        })
    });
    let tool = TriMesh::icosphere(0.15, 1);
    c.bench_function("cut/20 balls in a row", |b| {
        b.iter(|| {
            (0..20).fold(TriMesh::cuboid([0.5; 3]), |block, i| {
                let (z, x) = (0.314 * i as f32).sin_cos();
                let at = |p: [f32; 3]| [p[0] + 0.3 * x, p[1] + 0.5, p[2] + 0.3 * z];
                csg_difference(&block, &tool.map_positions(at)).unwrap()
            })
        })
    });

    let ring = TriMesh::torus(1.0, 0.25, 48, 16);
    c.bench_function("convex pieces/ring, 1.5k triangles", |b| {
        b.iter(|| convex_pieces(&ring, &ConvexSettings::default()).unwrap())
    });
}

criterion_group!(benches, algorithms);
criterion_main!(benches);
