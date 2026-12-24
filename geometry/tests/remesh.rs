//! Isotropic remeshing.

mod common;

use common::{assert_near, edge_lengths, moved, smallest_angles};
use geometry::{csg_difference, remesh_isotropic, GeometryError, Remesher, TriMesh};

/// Checks what every result must fulfill: closed, even, and the same shape.
fn check(name: &str, mesh: &TriMesh, target: f32, volume_tolerance: f32) -> TriMesh {
    let out = remesh_isotropic(mesh, target, 8).unwrap();
    assert_eq!(
        out.open_edges(),
        mesh.open_edges().min(1) * out.open_edges(),
        "{name}"
    );
    let lengths = edge_lengths(&out);
    let mean = lengths.iter().sum::<f32>() / lengths.len() as f32;
    assert_near(&format!("{name}, mean edge"), mean / target, 1.0, 0.15);
    let even = lengths
        .iter()
        .filter(|l| (0.6..=1.5).contains(&(*l / target)))
        .count();
    assert!(
        even as f32 > 0.97 * lengths.len() as f32,
        "{name}: {even} of {}",
        lengths.len()
    );
    let angles = smallest_angles(&out);
    let good = angles.iter().filter(|a| **a > 30.0).count();
    assert!(
        good as f32 > 0.95 * angles.len() as f32,
        "{name}: {good} of {}",
        angles.len()
    );
    let change = (out.volume() - mesh.volume()).abs() / mesh.volume().abs();
    assert!(
        change < volume_tolerance,
        "{name}: volume changed by {change}"
    );
    out
}

#[test]
fn a_ball_with_long_and_short_edges_gets_even() {
    // Stretching and pulling back leaves the same ball with uneven triangles.
    let uneven = TriMesh::icosphere(1.0, 3).map_positions(|p| {
        let q = [p[0], p[1] + 0.8 * (1.0 - p[1] * p[1]), p[2]];
        let r = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
        q.map(|v| v / r)
    });
    check("ball", &uneven, 0.15, 0.01);
    check("coarser ball", &uneven, 0.3, 0.05);
}

#[test]
fn a_ring_keeps_its_hole() {
    let out = check("ring", &TriMesh::torus(1.0, 0.35, 60, 9), 0.14, 0.03);
    // Vertices − edges + faces is 0 for a ring and 2 for a ball.
    let edges = 3 * out.num_triangles() / 2;
    assert_eq!(out.num_vertices() + out.num_triangles(), edges);
}

#[test]
fn a_box_keeps_its_sharp_edges() {
    let cube = TriMesh::cuboid([0.5; 3]);
    let out = check("box", &cube, 0.12, 1e-3);
    for corner in &cube.positions {
        assert!(
            out.positions.iter().any(|p| p == corner),
            "corner {corner:?} is gone"
        );
    }
    for p in &out.positions {
        let far = p.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert_near("distance to the middle", far, 0.5, 1e-4);
    }
}

#[test]
fn the_result_of_a_cut_can_be_remeshed() {
    let drill = TriMesh::cylinder(0.25, 1.0, 32);
    let part =
        csg_difference(&TriMesh::cuboid([0.5; 3]), &moved(&drill, [0.05, 0.0, 0.0])).unwrap();
    let out = remesh_isotropic(&part, 0.08, 8).unwrap();
    assert_eq!(out.open_edges(), 0);
    assert_near("volume", out.volume(), part.volume(), 0.01 * part.volume());
}

#[test]
fn a_sheet_keeps_its_border() {
    let corners = vec![
        [0.0, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [3.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ];
    let sheet = TriMesh::from_positions_and_indices(corners, vec![[0, 2, 1], [0, 3, 2]]).unwrap();
    let out = remesh_isotropic(&sheet, 0.2, 8).unwrap();
    assert_near("area", out.area(), 3.0, 1e-4);
    assert!(out.num_triangles() > 100, "{}", out.num_triangles());
    let angles = smallest_angles(&out);
    let good = angles.iter().filter(|a| **a > 30.0).count();
    assert!(
        good as f32 > 0.9 * angles.len() as f32,
        "{good} of {}",
        angles.len()
    );
}

#[test]
fn bad_input_is_an_error() {
    assert!(matches!(
        remesh_isotropic(&TriMesh::new(), 0.5, 1),
        Err(GeometryError::EmptyInput)
    ));
    for length in [0.0, -1.0, f32::NAN] {
        let ball = TriMesh::icosphere(1.0, 1);
        assert!(remesh_isotropic(&ball, length, 1).is_err(), "{length}");
    }
}

#[test]
fn long_thin_triangles_do_not_become_thousands() {
    // A fan of long triangles around the hole.
    let drill = TriMesh::cylinder(0.4, 2.0, 64);
    let part = csg_difference(&TriMesh::cuboid([1.0, 0.5, 1.0]), &drill).unwrap();
    let mut work = Remesher::new(&part, 0.1).unwrap();
    let mut most = 0;
    for _ in 0..work.halvings() + 5 {
        work.split_long_edges();
        most = most.max(work.mesh().num_triangles());
        work.collapse_short_edges();
        work.flip_edges();
        work.relax();
    }
    let end = work.mesh().num_triangles();
    assert!(most < 2 * end, "{most} on the way to {end}");
}
