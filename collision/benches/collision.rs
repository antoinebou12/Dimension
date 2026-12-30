//! Criterion benchmarks for collision crate.

use collision::contact::capsule_obb;
use collision::sdf::Torus;
use collision::{
    convex_contact, convex_hull_2d, gjk_distance, obb_obb, point_in_polygon_2d,
    polyhedron_polyhedron, ray_aabb, ray_capsule, ray_obb, ray_polygon_2d, ray_segment, ray_sphere,
    ray_triangle, sdf_sphere_contact, Aabb, BspTree, BvhBuildStrategy, BvhTree, Capsule,
    ConvexHull, Dop14, Frustum, Obb, PlacedPolyhedron, Polyhedron, SdfGrid, Sphere,
};
use criterion::{criterion_group, criterion_main, Criterion};
use mathlib::cg::matrix4f_identity;
use std::hint::black_box;
use std::sync::Arc;

fn items_100() -> Vec<(u32, Aabb)> {
    (0..100)
        .map(|i| {
            let x = (i % 10) as f32;
            let y = ((i / 10) % 10) as f32;
            let z = (i / 100) as f32;
            (i, Aabb::new([x, y, z], [x + 1.0, y + 1.0, z + 1.0]))
        })
        .collect()
}

fn items_1000() -> Vec<(u32, Aabb)> {
    (0..1000)
        .map(|i| {
            let x = (i % 10) as f32;
            let y = ((i / 10) % 10) as f32;
            let z = (i / 100) as f32;
            (i, Aabb::new([x, y, z], [x + 1.0, y + 1.0, z + 1.0]))
        })
        .collect()
}

fn bench_ray_aabb(c: &mut Criterion) {
    let aabb = Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let origin = [0.5, 0.5, 2.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("ray_aabb", |b| {
        b.iter(|| {
            black_box(ray_aabb(
                black_box(&origin),
                black_box(&dir),
                black_box(&aabb),
            ))
        })
    });
}

fn bench_ray_triangle(c: &mut Criterion) {
    let origin = [0.0, 0.0, 1.0];
    let dir = [0.0, 0.0, -1.0];
    let v0 = [0.0, 0.0, 0.0];
    let v1 = [1.0, 0.0, 0.0];
    let v2 = [0.5, 1.0, 0.0];
    c.bench_function("ray_triangle", |b| {
        b.iter(|| {
            black_box(ray_triangle(
                black_box(&origin),
                black_box(&dir),
                black_box(&v0),
                black_box(&v1),
                black_box(&v2),
            ))
        })
    });
}

fn bench_aabb_union(c: &mut Criterion) {
    let a = Aabb::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let other = Aabb::new([2.0, 0.0, 0.0], [3.0, 1.0, 1.0]);
    c.bench_function("aabb_union", |b| {
        b.iter(|| black_box(a.union(black_box(&other))))
    });
}

fn bench_frustum_intersects_aabb(c: &mut Criterion) {
    let view_proj = matrix4f_identity();
    let frustum = Frustum::from_view_proj(&view_proj);
    let aabb = Aabb::new([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]);
    c.bench_function("frustum_intersects_aabb", |b| {
        b.iter(|| black_box(frustum.intersects_aabb(black_box(&aabb))))
    });
}

fn bench_ray_sphere(c: &mut Criterion) {
    let sphere = Sphere::new([0.0, 0.0, 0.0], 1.0);
    let origin = [0.0, 0.0, 2.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("ray_sphere", |b| {
        b.iter(|| {
            black_box(ray_sphere(
                black_box(&origin),
                black_box(&dir),
                black_box(&sphere),
            ))
        })
    });
}

fn bench_ray_obb(c: &mut Criterion) {
    let rot = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let obb = Obb::new([0.0, 0.0, 0.0], [0.5, 0.5, 0.5], rot);
    let origin = [0.0, 0.0, 2.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("ray_obb", |b| {
        b.iter(|| {
            black_box(ray_obb(
                black_box(&origin),
                black_box(&dir),
                black_box(&obb),
            ))
        })
    });
}

fn bench_ray_capsule(c: &mut Criterion) {
    let cap = Capsule::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
    let origin = [0.5, 0.0, 2.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("ray_capsule", |b| {
        b.iter(|| {
            black_box(ray_capsule(
                black_box(&origin),
                black_box(&dir),
                black_box(&cap),
            ))
        })
    });
}

fn bench_sphere_aabb(c: &mut Criterion) {
    let sphere = Sphere::new([1.0, 2.0, 3.0], 0.5);
    c.bench_function("sphere_aabb", |b| b.iter(|| black_box(sphere.aabb())));
}

fn bench_sphere_intersects_aabb(c: &mut Criterion) {
    let sphere = Sphere::new([1.0, 1.0, 1.0], 1.0);
    let aabb = Aabb::new([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]);
    c.bench_function("sphere_intersects_aabb", |b| {
        b.iter(|| black_box(sphere.intersects_aabb(black_box(&aabb))))
    });
}

fn bench_capsule_aabb(c: &mut Criterion) {
    let cap = Capsule::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
    c.bench_function("capsule_aabb", |b| b.iter(|| black_box(cap.aabb())));
}

fn bench_obb_aabb(c: &mut Criterion) {
    let rot = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let obb = Obb::new([1.0, 2.0, 3.0], [0.5, 0.5, 0.5], rot);
    c.bench_function("obb_aabb", |b| b.iter(|| black_box(obb.aabb())));
}

fn bench_aabb_union_many(c: &mut Criterion) {
    let aabbs: Vec<Aabb> = (0..100)
        .map(|i| {
            let x = (i % 10) as f32;
            let y = ((i / 10) % 10) as f32;
            let z = (i / 100) as f32;
            Aabb::new([x, y, z], [x + 0.5, y + 0.5, z + 0.5])
        })
        .collect();
    c.bench_function("aabb_union_many_100", |b| {
        b.iter(|| black_box(Aabb::union_many(aabbs.iter().copied())))
    });
}

fn bench_bsp_build(c: &mut Criterion) {
    let items = items_100();
    c.bench_function("bsp_build_100", |b| {
        b.iter(|| BspTree::build(black_box(&items)))
    });
}

fn bench_bsp_build_1000(c: &mut Criterion) {
    let items = items_1000();
    c.bench_function("bsp_build_1000", |b| {
        b.iter(|| BspTree::build(black_box(&items)))
    });
}

fn bench_bsp_intersect_ray(c: &mut Criterion) {
    let items = items_100();
    let tree = BspTree::build(&items);
    let origin = [5.0, 5.0, 10.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("bsp_intersect_ray_100", |b| {
        b.iter(|| black_box(tree.intersect_ray(black_box(&origin), black_box(&dir))))
    });
}

fn bench_bsp_intersect_ray_1000(c: &mut Criterion) {
    let items = items_1000();
    let tree = BspTree::build(&items);
    let origin = [5.0, 5.0, 10.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("bsp_intersect_ray_1000", |b| {
        b.iter(|| black_box(tree.intersect_ray(black_box(&origin), black_box(&dir))))
    });
}

fn bench_bvh_build(c: &mut Criterion) {
    let items = items_100();
    c.bench_function("bvh_build_100", |b| {
        b.iter(|| BvhTree::build(black_box(&items)))
    });
}

fn bench_bvh_build_100_sah(c: &mut Criterion) {
    let items = items_100();
    c.bench_function("bvh_build_100_sah", |b| {
        b.iter(|| BvhTree::build_with_strategy(black_box(&items), BvhBuildStrategy::Sah))
    });
}

fn bench_bvh_build_1000(c: &mut Criterion) {
    let items = items_1000();
    c.bench_function("bvh_build_1000", |b| {
        b.iter(|| BvhTree::build(black_box(&items)))
    });
}

/// Large enough for the feature `parallel` to share the work between threads.
fn bench_bvh_build_50000(c: &mut Criterion) {
    let items: Vec<(u32, Aabb)> = (0..50_000)
        .map(|i| {
            let min = [i * 7 % 101, i * 13 % 103, i * 29 % 107].map(|x| x as f32);
            (i, Aabb::new(min, min.map(|x| x + 1.0)))
        })
        .collect();
    c.bench_function("bvh_build_50000", |b| {
        b.iter(|| BvhTree::build(black_box(&items)))
    });
}

fn bench_bvh_build_100_morton(c: &mut Criterion) {
    let items = items_100();
    c.bench_function("bvh_build_100_morton", |b| {
        b.iter(|| BvhTree::build_with_strategy(black_box(&items), BvhBuildStrategy::Morton))
    });
}

fn bench_bvh_build_1000_morton(c: &mut Criterion) {
    let items = items_1000();
    c.bench_function("bvh_build_1000_morton", |b| {
        b.iter(|| BvhTree::build_with_strategy(black_box(&items), BvhBuildStrategy::Morton))
    });
}

fn bench_bvh_intersect_ray(c: &mut Criterion) {
    let items = items_100();
    let tree = BvhTree::build(&items);
    let origin = [5.0, 5.0, 10.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("bvh_intersect_ray_100", |b| {
        b.iter(|| black_box(tree.intersect_ray(black_box(&origin), black_box(&dir))))
    });
}

fn bench_bvh_intersect_ray_100_sah(c: &mut Criterion) {
    let items = items_100();
    let tree = BvhTree::build_with_strategy(&items, BvhBuildStrategy::Sah);
    let origin = [5.0, 5.0, 10.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("bvh_intersect_ray_100_sah", |b| {
        b.iter(|| black_box(tree.intersect_ray(black_box(&origin), black_box(&dir))))
    });
}

fn bench_bvh_intersect_ray_1000(c: &mut Criterion) {
    let items = items_1000();
    let tree = BvhTree::build(&items);
    let origin = [5.0, 5.0, 10.0];
    let dir = [0.0, 0.0, -1.0];
    c.bench_function("bvh_intersect_ray_1000", |b| {
        b.iter(|| black_box(tree.intersect_ray(black_box(&origin), black_box(&dir))))
    });
}

fn bench_ray_segment(c: &mut Criterion) {
    let origin = [0.5, 0.5, 1.0];
    let dir = [0.0, 0.0, -1.0];
    let seg_a = [0.0, 0.0, 0.0];
    let seg_b = [1.0, 1.0, 0.0];
    c.bench_function("ray_segment", |b| {
        b.iter(|| {
            black_box(ray_segment(
                black_box(&origin),
                black_box(&dir),
                black_box(&seg_a),
                black_box(&seg_b),
            ))
        })
    });
}

fn bench_bsp_intersect_frustum(c: &mut Criterion) {
    let items = items_100();
    let tree = BspTree::build(&items);
    let view_proj = matrix4f_identity();
    let frustum = Frustum::from_view_proj(&view_proj);
    c.bench_function("bsp_intersect_frustum_100", |b| {
        b.iter(|| black_box(tree.intersect_frustum(black_box(&frustum))))
    });
}

fn bench_bvh_intersect_frustum(c: &mut Criterion) {
    let items = items_100();
    let tree = BvhTree::build(&items);
    let view_proj = matrix4f_identity();
    let frustum = Frustum::from_view_proj(&view_proj);
    c.bench_function("bvh_intersect_frustum_100", |b| {
        b.iter(|| black_box(tree.intersect_frustum(black_box(&frustum))))
    });
}

fn bench_convex_hull_2d(c: &mut Criterion) {
    let pts: Vec<[f32; 2]> = (0..100)
        .flat_map(|i| {
            let x = (i % 10) as f32;
            let y = (i / 10) as f32;
            [[x, y], [x + 0.5, y + 0.3]]
        })
        .collect();
    c.bench_function("convex_hull_2d_200", |b| {
        b.iter(|| black_box(convex_hull_2d(black_box(&pts))))
    });
}

fn bench_point_in_polygon_2d(c: &mut Criterion) {
    let polygon = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    let point = [5.0, 5.0];
    c.bench_function("point_in_polygon_2d", |b| {
        b.iter(|| black_box(point_in_polygon_2d(black_box(&point), black_box(&polygon))))
    });
}

fn bench_ray_polygon_2d(c: &mut Criterion) {
    let polygon = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
    let origin = [1.0, -1.0];
    let dir = [0.0, 1.0];
    c.bench_function("ray_polygon_2d", |b| {
        b.iter(|| {
            black_box(ray_polygon_2d(
                black_box(&origin),
                black_box(&dir),
                black_box(&polygon),
            ))
        })
    });
}

/// All overlapping pairs of 1000 boxes, and updating the tree when they move a little.
fn bench_bvh_pairs(c: &mut Criterion) {
    let items = items_1000();
    let mut tree = BvhTree::build(&items);
    c.bench_function("bvh_pairs_1000", |b| {
        b.iter(|| {
            let mut pairs = 0;
            tree.for_each_pair(|_, _| pairs += 1);
            pairs
        })
    });
    c.bench_function("bvh_refit_1000", |b| {
        b.iter(|| tree.refit(|&i| items[i as usize].1))
    });
}

/// The same overlapping boxes with SAT and with GJK + EPA, and a capsule on a box.
fn bench_contacts(c: &mut Criterion) {
    let (sin, cos) = 0.3_f32.sin_cos();
    let flat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let turned = [cos, 0.0, -sin, 0.0, 1.0, 0.0, sin, 0.0, cos];
    let floor = Obb::new([0.0; 3], [1.0, 0.5, 1.0], flat);
    let crate_box = Obb::new([0.2, 0.98, 0.1], [0.5; 3], turned);
    let pill = Capsule::new([-0.4, 0.7, 0.0], [0.4, 0.7, 0.0], 0.21);
    let mut group = c.benchmark_group("contact");
    group.bench_function("box_box_sat", |b| {
        b.iter(|| obb_obb(black_box(&floor), black_box(&crate_box), 0.01))
    });
    group.bench_function("box_box_gjk_epa", |b| {
        b.iter(|| convex_contact(black_box(&floor), black_box(&crate_box), 0.01))
    });
    group.bench_function("capsule_box", |b| {
        b.iter(|| capsule_obb(black_box(&pill), black_box(&floor), 0.01))
    });
    group.finish();
}

fn bench_gjk_distance(c: &mut Criterion) {
    let points: Vec<[f32; 3]> = (0..64)
        .map(|i| {
            let (height, turn) = (1.0 - (2 * i + 1) as f32 / 64.0, 2.4 * i as f32);
            let r = (1.0 - height * height).sqrt();
            [r * turn.cos(), height, r * turn.sin()]
        })
        .collect();
    let hull = ConvexHull::new(&points);
    let ball = Sphere::new([2.5, 0.4, 0.3], 0.5);
    c.bench_function("gjk_distance_hull_64", |b| {
        b.iter(|| gjk_distance(black_box(&hull), black_box(&ball)))
    });
}

fn bench_kdop(c: &mut Criterion) {
    let a = Dop14::from_points(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    let b = a.translated([0.4, 0.2, 0.1]);
    c.bench_function("kdop14_overlap", |bench| {
        bench.iter(|| black_box(&a).intersects(black_box(&b)))
    });
}

/// A ball against a ring: the formula, and the same ring sampled on a 32³ grid.
fn bench_sdf(c: &mut Criterion) {
    let ring = Torus {
        center: [0.0; 3],
        major: 1.0,
        minor: 0.3,
    };
    let grid = SdfGrid::sample(&ring, Aabb::new([-1.5; 3], [1.5; 3]), [32; 3]);
    let ball = Sphere::new([1.0, 0.45, 0.1], 0.2);
    let mut group = c.benchmark_group("sdf_sphere_contact");
    group.bench_function("formula", |b| {
        b.iter(|| sdf_sphere_contact(black_box(&ball), black_box(&ring), 0.01))
    });
    group.bench_function("grid", |b| {
        b.iter(|| sdf_sphere_contact(black_box(&ball), black_box(&grid), 0.01))
    });
    group.finish();
}

/// Convex solids, as the pieces of a cut body use them.
fn bench_polyhedron(c: &mut Criterion) {
    // Points on a ball, spread out evenly.
    let points: Vec<[f32; 3]> = (0..400)
        .map(|i| {
            let y = 1.0 - (i as f32 + 0.5) / 200.0;
            let (sin, cos) = (2.399_963 * i as f32).sin_cos();
            let r = (1.0 - y * y).sqrt();
            [r * cos, y, r * sin]
        })
        .collect();
    let mut group = c.benchmark_group("polyhedron");
    group.bench_function("hull of 400 points with 48 corners", |b| {
        b.iter(|| Polyhedron::from_points(black_box(&points), 1e-3, 48))
    });
    let ball = Arc::new(Polyhedron::from_points(&points, 1e-3, 48).unwrap());
    let cube = Arc::new(Polyhedron::cuboid([0.5; 3]));
    let straight = [1.0, 0.0, 0.0, 0.0];
    let low = PlacedPolyhedron::new(cube.clone(), [0.0; 3], straight);
    let high = PlacedPolyhedron::new(cube, [0.2, 0.99, 0.1], straight);
    let round = PlacedPolyhedron::new(ball, [0.2, 1.48, 0.1], straight);
    group.bench_function("two cubes", |b| {
        b.iter(|| polyhedron_polyhedron(black_box(&high), black_box(&low), 0.01))
    });
    group.bench_function("cube and 48 corners", |b| {
        b.iter(|| polyhedron_polyhedron(black_box(&round), black_box(&low), 0.01))
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_bvh_pairs,
    bench_contacts,
    bench_gjk_distance,
    bench_kdop,
    bench_sdf,
    bench_ray_aabb,
    bench_ray_triangle,
    bench_ray_segment,
    bench_ray_sphere,
    bench_ray_obb,
    bench_ray_capsule,
    bench_aabb_union,
    bench_aabb_union_many,
    bench_frustum_intersects_aabb,
    bench_sphere_aabb,
    bench_sphere_intersects_aabb,
    bench_capsule_aabb,
    bench_obb_aabb,
    bench_bsp_build,
    bench_bsp_build_1000,
    bench_bsp_intersect_ray,
    bench_bsp_intersect_ray_1000,
    bench_bsp_intersect_frustum,
    bench_bvh_build,
    bench_bvh_build_100_sah,
    bench_bvh_build_100_morton,
    bench_bvh_build_1000,
    bench_bvh_build_50000,
    bench_bvh_build_1000_morton,
    bench_bvh_intersect_ray,
    bench_bvh_intersect_ray_100_sah,
    bench_bvh_intersect_ray_1000,
    bench_bvh_intersect_frustum,
    bench_convex_hull_2d,
    bench_point_in_polygon_2d,
    bench_ray_polygon_2d,
    bench_polyhedron
);
criterion_main!(benches);
