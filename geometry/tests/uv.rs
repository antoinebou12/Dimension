//! Texture coordinates: nothing overlaps, nothing is mirrored, and the angles stay.

use geometry::uv::{project, unwrap, Projection, Unwrap, UvMap};
use geometry::{csg_difference, csg_union, GeometryError, TriMesh};
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, PI};

mod common;
use common::{moved, rough_ball};

/// A block with a hole and a dent, joined with a ring.
fn part() -> TriMesh {
    let block = TriMesh::cuboid([1.0, 0.5, 1.0]);
    let drilled = csg_difference(&block, &TriMesh::cylinder(0.4, 2.0, 48)).unwrap();
    let dent = moved(&TriMesh::icosphere(0.5, 3), [1.0, 0.5, 1.0]);
    let dented = csg_difference(&drilled, &dent).unwrap();
    let ring = moved(&TriMesh::torus(0.5, 0.15, 48, 16), [-0.9, 0.5, 0.0]);
    csg_union(&dented, &ring).unwrap()
}

fn corners(map: &UvMap, t: usize) -> [[f64; 2]; 3] {
    map.triangles[t].map(|v| map.uvs[v as usize].map(f64::from))
}

/// Negative for a triangle that is not mirrored, because v grows downward.
fn double_area([a, b, c]: [[f64; 2]; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Largest number of triangles that cover the middle of a pixel, and the share of pixels that any
/// triangle covers.
fn cover(map: &UvMap, size: usize) -> (u32, f64) {
    let mut pixels = vec![0_u32; size * size];
    for t in 0..map.triangles.len() {
        let [a, b, c] = corners(map, t).map(|p| p.map(|v| v * size as f64));
        let range = |k: usize| {
            let (lo, hi) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
            lo.max(0.0) as usize..(hi.ceil() as usize).min(size)
        };
        for y in range(1) {
            for x in range(0) {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let sides = [[a, b, p], [b, c, p], [c, a, p]].map(double_area);
                if sides.iter().all(|v| *v < -1e-3) {
                    pixels[y * size + x] += 1;
                }
            }
        }
    }
    let used = pixels.iter().filter(|n| **n > 0).count();
    let most = pixels.into_iter().max().unwrap();
    (most, used as f64 / (size * size) as f64)
}

#[test]
fn unwrapped_triangles_never_overlap() {
    let ball = TriMesh::icosphere(1.0, 4);
    let cases = [
        ("cube", TriMesh::cuboid([1.0, 2.0, 0.5]), 1.0),
        ("ball", ball.clone(), 0.5),
        ("ball in few charts", ball, FRAC_PI_2),
        ("ring", TriMesh::torus(1.0, 0.4, 64, 32), 1.0),
        ("stone", rough_ball(4, 0.05), 1.0),
        ("cut part", part(), 1.0),
        ("cut part in few charts", part(), FRAC_PI_2),
    ];
    for (name, mesh, max_angle) in cases {
        let padding = 0.004;
        let map = unwrap(&mesh, &Unwrap { max_angle, padding }).unwrap();
        let (most, used) = cover(&map, 512);
        assert_eq!(most, 1, "{name}");
        assert!(used > 0.35, "{name}: {used}");

        // Charts lie in boxes with room between them, inside of the picture and not mirrored.
        let count = *map.charts.iter().max().unwrap() as usize + 1;
        let mut boxes = vec![[1.0_f64, 1.0, 0.0, 0.0]; count];
        for (t, chart) in map.charts.iter().enumerate() {
            let own = &mut boxes[*chart as usize];
            for [x, y] in corners(&map, t) {
                *own = [own[0].min(x), own[1].min(y), own[2].max(x), own[3].max(y)];
            }
            assert!(double_area(corners(&map, t)) < 1e-6, "{name}: {t}");
        }
        let gap = f64::from(padding) - 1e-6;
        for (i, a) in boxes.iter().enumerate() {
            assert!(a.iter().all(|v| (0.0..=1.0).contains(v)), "{name}: {a:?}");
            for b in &boxes[..i] {
                let apart = |k: usize| (b[k] - a[k + 2]).max(a[k] - b[k + 2]);
                assert!(apart(0).max(apart(1)) >= gap, "{name}: {a:?} {b:?}");
            }
        }
    }
}

#[test]
fn a_surface_that_can_roll_out_keeps_its_shape() {
    let mesh = TriMesh::cylinder(0.5, 1.0, 96);
    let map = unwrap(&mesh, &Unwrap::default()).unwrap();
    for [angle, area] in map.stretch(&mesh) {
        assert!((angle - 1.0).abs() < 1e-3, "{angle}");
        assert!((area - 1.0).abs() < 1e-3, "{area}");
    }
    // A ball cannot, but its angles hardly change.
    let ball = TriMesh::icosphere(1.0, 4);
    let stretch = unwrap(&ball, &Unwrap::default()).unwrap().stretch(&ball);
    let mean = stretch.iter().map(|s| s[0]).sum::<f32>() / stretch.len() as f32;
    assert!(mean < 1.05, "{mean}");
    let areas = || stretch.iter().map(|s| s[1]);
    assert!(areas().all(|area| area > 0.5 && area < 2.0));
}

#[test]
fn projections_have_a_seam_and_no_torn_triangles() {
    let can = TriMesh::cylinder(0.5, 1.0, 48);
    let ball = TriMesh::icosphere(1.0, 3);
    for (mesh, projection) in [(&can, Projection::Cylinder), (&ball, Projection::Sphere)] {
        let map = project(mesh, projection).unwrap();
        for t in (0..map.triangles.len()).filter(|t| map.charts[*t] == 0) {
            let us = corners(&map, t).map(|p| p[0]);
            let width = us.iter().map(|u| (u - us[0]).abs()).fold(0.0, f64::max);
            // Triangles at a pole are the widest.
            assert!(width < 0.26, "{projection:?}: {us:?}");
            assert!(double_area(corners(&map, t)) < 1e-9, "{projection:?}");
        }
        // The side of the can opens along one line, and at both ends.
        if projection == Projection::Cylinder {
            assert_eq!(map.seams(mesh).len(), 1 + 2 * 48);
        }
    }
    // From the front, the top left corner of the picture is up and at -X.
    let cube = TriMesh::cuboid([1.0; 3]);
    let map = project(&cube, Projection::Box).unwrap();
    let front = map.charts.iter().position(|side| *side == 4).unwrap();
    for (v, uv) in cube.indices[front].iter().zip(map.triangles[front]) {
        let [x, y, z] = cube.positions[*v as usize];
        let want = [0.5 + 0.5 * x, 0.5 - 0.5 * y];
        assert_eq!((z, map.uvs[uv as usize]), (1.0, want));
    }
}

#[test]
fn a_split_mesh_is_the_same_surface() {
    let mesh = part();
    let map = unwrap(&mesh, &Unwrap::default()).unwrap();
    let split = map.split(&mesh);
    assert_eq!(split.triangles.len(), mesh.num_triangles());
    for (t, triangle) in split.triangles.iter().enumerate() {
        for (k, v) in triangle.iter().map(|v| *v as usize).enumerate() {
            let vertex = mesh.indices[t][k];
            assert_eq!(split.source[v], vertex);
            assert_eq!(split.positions[v], mesh.positions[vertex as usize]);
            assert_eq!(split.uvs[v], map.uvs[map.triangles[t][k] as usize]);
        }
    }
    // Every cut has two sides, and nothing else is open.
    let sides: HashSet<_> = split
        .triangles
        .iter()
        .flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        .collect();
    let alone = sides
        .iter()
        .filter(|[a, b]| !sides.contains(&[*b, *a]))
        .count();
    assert_eq!(alone, 2 * map.seams(&mesh).len());
}

#[test]
fn wrong_input_is_an_error() {
    let cube = TriMesh::cuboid([1.0; 3]);
    let options = Unwrap::default();
    let error = |mesh: &TriMesh| unwrap(mesh, &options).unwrap_err();
    assert!(matches!(error(&TriMesh::new()), GeometryError::EmptyInput));
    let point = cube.map_positions(|_| [0.0; 3]);
    assert!(matches!(error(&point), GeometryError::DegenerateMesh(_)));
    for (max_angle, padding) in [
        (0.0, 0.0),
        (f32::NAN, 0.0),
        (PI, 0.0),
        (1.0, 0.5),
        (1.0, 0.4),
    ] {
        let error = unwrap(&cube, &Unwrap { max_angle, padding }).unwrap_err();
        assert!(matches!(error, GeometryError::InvalidParameter(_)));
    }
    assert!(project(&cube, Projection::Planar([0.0; 3])).is_err());
    let torn = cube.map_positions(|p| p.map(|v| if v > 0.0 { f32::NAN } else { v }));
    error(&torn);
    assert!(project(&torn, Projection::Box).is_err());
}
