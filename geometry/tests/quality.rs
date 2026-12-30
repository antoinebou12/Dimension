//! Measures of triangles against other formulas for the same numbers.

mod common;

use common::{rough_ball, smallest_angles};
use geometry::{HalfEdgeMesh, TriMesh};
use std::f32::consts::TAU;

#[test]
fn angles_match_those_from_the_directions_of_the_sides() {
    let ball = rough_ball(3, 0.1);
    let angles = ball.smallest_angles();
    assert_eq!(angles.len(), ball.num_triangles());
    for (angle, want) in angles.iter().zip(smallest_angles(&ball)) {
        assert!((angle.to_degrees() - want).abs() < 0.05, "{angle} {want}");
    }
}

#[test]
fn every_edge_of_a_closed_mesh_has_one_length() {
    let ball = TriMesh::icosphere(2.0, 2);
    let lengths = ball.edge_lengths();
    assert_eq!(lengths.len(), 3 * ball.num_triangles() / 2);
    // Vertices and triangles are 2 more than the edges, as Euler found.
    assert_eq!(
        ball.num_vertices() + ball.num_triangles(),
        lengths.len() + 2
    );
}

#[test]
fn a_round_surface_folds_a_little_at_each_edge() {
    // A long cylinder with many sides: only the edges along it have a fold, one of every three.
    let sides = 40;
    let ring = TriMesh::torus(1000.0, 1.0, 4000, sides);
    let rough = HalfEdgeMesh::from_tri_mesh(&ring).unwrap().roughness();
    let want = TAU / sides as f32 / 3.0;
    assert!((rough / want - 1.0).abs() < 0.05, "{rough} {want}");
}
