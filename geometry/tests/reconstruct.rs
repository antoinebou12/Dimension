//! Surfaces from points that a scanner measured on a known shape.

mod common;

use common::assert_near;
use geometry::reconstruct::{plane_field, poisson_field, GridField, PointCloud};
use geometry::topology::Topology;
use geometry::{reconstruct_surface, scan_mesh, GeometryError, TriMesh};
use std::f32::consts::PI;

const MAJOR: f32 = 1.0;
const MINOR: f32 = 0.4;

fn ball() -> TriMesh {
    TriMesh::icosphere(1.0, 5)
}

fn ring() -> TriMesh {
    TriMesh::torus(MAJOR, MINOR, 160, 64)
}

/// Points from six places, which see all of a ball or a ring.
fn scan(shape: &TriMesh, count: usize, noise: f32) -> Vec<[f32; 3]> {
    let eyes = [5.0, -5.0].map(|d| [[d, 0.0, 0.0], [0.0, d, 0.0], [0.0, 0.0, d]]);
    scan_mesh(shape, eyes.as_flattened(), count, noise)
}

fn off_ball([x, y, z]: [f32; 3]) -> f32 {
    ((x * x + y * y + z * z).sqrt() - 1.0).abs()
}

fn off_ring([x, y, z]: [f32; 3]) -> f32 {
    ((x.hypot(z) - MAJOR).hypot(y) - MINOR).abs()
}

/// Mean and largest distance of the vertices to the exact shape.
fn errors(mesh: &TriMesh, off: fn([f32; 3]) -> f32) -> (f32, f32) {
    let all = mesh.positions.iter().map(|&p| off(p));
    let mean = all.clone().sum::<f32>() / mesh.num_vertices() as f32;
    (mean, all.fold(0.0, f32::max))
}

fn euler(mesh: &TriMesh) -> i64 {
    Topology::of(mesh).unwrap().euler_characteristic()
}

#[test]
fn a_scan_becomes_a_closed_mesh_close_to_the_true_shape() {
    let ring_volume = 2.0 * PI * PI * MAJOR * MINOR * MINOR;
    for (shape, off, sides, volume) in [
        (ball(), off_ball as fn([f32; 3]) -> f32, 2, 4.0 / 3.0 * PI),
        (ring(), off_ring, 0, ring_volume),
    ] {
        let cloud = PointCloud::new(scan(&shape, 3000, 0.0), 12).unwrap();
        let field = poisson_field(&cloud, GridField::around(&cloud, 48).unwrap());
        let mesh = field.surface();
        assert!(mesh.is_closed());
        assert_eq!(euler(&mesh), sides);
        assert_near("volume", mesh.volume(), volume, 0.03 * volume);
        let (mean, most) = errors(&mesh, off);
        // The largest error is in the hole of the ring, where the scanner sees the surface at a
        // flat angle and measures few points.
        let (small, large) = (0.1 * field.cell, field.cell);
        assert!(mean < small && most < large, "errors {mean} and {most}");
    }
}

#[test]
fn all_normals_point_out_of_a_ring() {
    let cloud = PointCloud::new(scan(&ring(), 3000, 0.0), 12).unwrap();
    for (&[x, y, z], plane) in cloud.points().iter().zip(&cloud.planes) {
        // Away from the circle in the middle of the tube.
        let far = MAJOR / x.hypot(z);
        let out = [x - x * far, y, z - z * far].map(|v| v / MINOR);
        let same: f32 = out.iter().zip(plane.normal()).map(|(a, b)| a * b).sum();
        assert!(same > 0.85, "{same} at {x} {y} {z}");
    }
}

#[test]
fn more_noise_makes_a_larger_error_but_no_holes() {
    let mut last = 0.0;
    for noise in [0.0, 0.01, 0.02, 0.04] {
        let mesh = reconstruct_surface(&scan(&ball(), 3000, noise), 12, 48).unwrap();
        assert!(mesh.is_closed());
        let (mean, most) = errors(&mesh, off_ball);
        assert!(mean > last, "{mean} after {last} with noise {noise}");
        // Neighbors share their errors, so the surface is off by less than a single point.
        assert!(mean < 0.01 + 0.8 * noise, "{mean} with noise {noise}");
        assert!(most < 0.04 + 4.0 * noise, "{most} with noise {noise}");
        last = mean;
    }
}

#[test]
fn poisson_closes_a_hole_and_planes_do_not() {
    let mut points = scan(&ball(), 3000, 0.0);
    points.retain(|p| p[1] < 0.8);
    let cloud = PointCloud::new(points, 12).unwrap();
    let grid = GridField::around(&cloud, 48).unwrap();
    let closed = poisson_field(&cloud, grid.clone()).surface();
    assert!(closed.is_closed());
    assert_eq!(euler(&closed), 2);
    assert_near("volume", closed.volume(), 4.0 / 3.0 * PI, 0.25);

    let open = plane_field(&cloud, grid).surface();
    assert!(open.open_edges() > 20);
    assert!(open.positions.iter().all(|p| p[1] < 0.95));
    let (mean, most) = errors(&open, off_ball);
    assert!(mean < 0.01 && most < 0.05, "errors {mean} and {most}");
}

#[test]
fn the_function_is_one_inside_and_zero_outside_of_a_circle() {
    let point = |i: usize| {
        let angle = 2.0 * PI * i as f32 / 60.0;
        [angle.cos(), angle.sin()]
    };
    let cloud = PointCloud::new((0..60).map(point).collect(), 5).unwrap();
    let field = poisson_field(&cloud, GridField::new([-1.6; 2], 0.05, [64; 2]));
    assert_near("inside", field.value([0.3, -0.4]), 1.0, 0.03);
    assert_near("outside", field.value([0.9, 0.9]), 0.0, 0.03);
    assert_near("on the circle", field.level, 0.5, 0.05);
}

#[test]
fn wrong_input_is_an_error() {
    let points = scan(&ball(), 100, 0.0);
    let invalid = |result| matches!(result, Err(GeometryError::InvalidParameter(_)));
    assert!(invalid(reconstruct_surface(&points, 3, 32)));
    assert!(invalid(reconstruct_surface(&points, 12, 200)));
    assert!(invalid(reconstruct_surface(&[[f32::NAN; 3]; 20], 12, 32)));
    assert!(invalid(reconstruct_surface(&[[1.0; 3]; 20], 12, 32)));
    let few = reconstruct_surface(&points[..5], 12, 32);
    assert!(matches!(few, Err(GeometryError::EmptyInput)));
}
