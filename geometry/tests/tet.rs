//! Tetrahedra.

mod common;

use common::{assert_near, noise};
use geometry::{TetMesh, TriMesh};
use std::collections::HashMap;

fn total(mesh: &TetMesh) -> f32 {
    mesh.rest_volumes.as_ref().unwrap().iter().sum()
}

/// Sides of tetrahedra that no other tetrahedron shares.
fn surface(mesh: &TetMesh) -> usize {
    let mut sides: HashMap<[usize; 3], usize> = HashMap::new();
    for t in &mesh.tets {
        for skip in 0..4 {
            let mut side: Vec<usize> = (0..4).filter(|k| *k != skip).map(|k| t[k]).collect();
            side.sort_unstable();
            *sides.entry([side[0], side[1], side[2]]).or_default() += 1;
        }
    }
    assert!(
        sides.values().all(|n| *n <= 2),
        "three tetrahedra share one side"
    );
    sides.values().filter(|n| **n == 1).count()
}

#[test]
fn a_grid_fills_its_box_without_gaps() {
    let (positions, mesh) = TetMesh::tetrahedralize_grid(3, 2, 4, 0.5, true);
    assert_eq!((positions.len(), mesh.num_tets()), (4 * 3 * 5, 6 * 24));
    assert_near("volume", total(&mesh), 3.0, 1e-5);
    // Two triangles for every square on the outside.
    assert_eq!(surface(&mesh), 2 * 2 * (3 * 2 + 2 * 4 + 3 * 4));
}

/// Six times the signed volume.
fn det(p: [[f32; 3]; 4]) -> f32 {
    let e = [1, 2, 3].map(|i| [0, 1, 2].map(|k| p[i][k] - p[0][k]));
    e[0][0] * (e[1][1] * e[2][2] - e[1][2] * e[2][1])
        - e[0][1] * (e[1][0] * e[2][2] - e[1][2] * e[2][0])
        + e[0][2] * (e[1][0] * e[2][1] - e[1][1] * e[2][0])
}

#[test]
fn tetrahedra_are_not_inside_out() {
    let (positions, mesh) = TetMesh::tetrahedralize_grid(2, 2, 2, 1.0, false);
    for t in &mesh.tets {
        assert!(det(t.map(|i| positions[i])) > 0.0);
    }
}

#[test]
fn quality_of_known_tetrahedra() {
    let regular = vec![
        [1.0, 1.0, 1.0],
        [1.0, -1.0, -1.0],
        [-1.0, 1.0, -1.0],
        [-1.0, -1.0, 1.0],
    ];
    let corner = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let flat = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 1e-3],
    ];
    // Radius ratio and smallest angle between two sides, from the formulas for these shapes.
    let third = (1.0_f32 / 3.0).acos();
    for (name, p, ratio, angle) in [
        ("regular", regular, 1.0, third),
        (
            "corner",
            corner,
            3.0 * (3.0 - 3.0_f32.sqrt()) / 6.0 / (0.5 * 3.0_f32.sqrt()),
            (1.0 / 3.0_f32.sqrt()).acos(),
        ),
        ("flat", flat, 0.0, 0.0),
    ] {
        let mesh = TetMesh::from_vertices_and_tets(&p, vec![[0, 1, 2, 3]], false);
        assert_near(
            &format!("{name}, ratio"),
            mesh.radius_ratio(&p, 0),
            ratio,
            5e-3,
        );
        assert_near(
            &format!("{name}, angle"),
            mesh.min_dihedral_angle(&p, 0),
            angle,
            5e-3,
        );
    }
}

#[test]
fn balls_touch_the_sides_and_corners() {
    let mut i = 0;
    let mut random = || {
        i += 1;
        noise(i)
    };
    let mut seen = 0;
    while seen < 200 {
        let p: [[f32; 3]; 4] = std::array::from_fn(|_| std::array::from_fn(|_| random()));
        if det(p).abs() < 0.1 {
            continue; // Too flat for exact numbers.
        }
        seen += 1;
        let mesh = TetMesh::from_vertices_and_tets(&p, vec![[0, 1, 2, 3]], false);
        let (inner, outer) = (mesh.inner_ball(&p, 0), mesh.outer_ball(&p, 0));
        let (inner, outer) = (inner.unwrap(), outer.unwrap());
        for corner in 0..4 {
            let to: [f32; 3] = std::array::from_fn(|k| p[corner][k] - outer.center[k]);
            let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert_near("outer ball", far / outer.radius, 1.0, 1e-2);
            // The height above a side is its volume by its area, for the ball as for the corner.
            let mut lower = p;
            lower[corner] = inner.center;
            let part = det(lower) / det(p);
            let sides = [1, 2, 3].map(|k| p[(corner + k) % 4]);
            let area = TriMesh::from_positions_and_indices(sides.to_vec(), vec![[0, 1, 2]]);
            let height = part * det(p).abs() / (2.0 * area.unwrap().area());
            assert_near("inner ball", height / inner.radius, 1.0, 1e-2);
        }
        let ratio = 3.0 * inner.radius / outer.radius;
        assert_near("ratio", mesh.radius_ratio(&p, 0), ratio, 1e-3);
    }
    let flat = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
    let mesh = TetMesh::from_vertices_and_tets(&flat, vec![[0, 1, 2, 3], [0; 4]], false);
    assert!(mesh.outer_ball(&flat, 0).is_none());
    assert_eq!(mesh.inner_ball(&flat, 0).unwrap().radius, 0.0);
    assert!(mesh.inner_ball(&flat, 1).is_none() && mesh.outer_ball(&flat, 1).is_none());
}

#[test]
fn a_filled_ball_has_the_volume_of_the_ball() {
    let ball = TriMesh::icosphere(1.0, 4);
    for (n, tolerance) in [(6, 0.04), (12, 0.02), (24, 0.01)] {
        let (positions, mesh) = TetMesh::tetrahedralize_surface(&ball, [n; 3], 0.05).unwrap();
        assert_near(
            &format!("{n} cells"),
            total(&mesh) / ball.volume(),
            1.0,
            tolerance,
        );
        // A loose particle would fall through the world when the result becomes a soft body.
        let mut used = vec![false; positions.len()];
        mesh.tets.iter().flatten().for_each(|i| used[*i] = true);
        assert!(used.iter().all(|u| *u), "{n}: unused vertices");
    }
}

#[test]
fn a_ring_is_not_filled_in_the_middle() {
    let ring = TriMesh::torus(1.0, 0.35, 48, 24);
    let (positions, mesh) = TetMesh::tetrahedralize_surface(&ring, [28, 10, 28], 0.02).unwrap();
    assert_near("volume", total(&mesh) / ring.volume(), 1.0, 0.03);
    assert!(positions.iter().all(|p| p[0].hypot(p[2]) > 0.4));
}

#[test]
fn an_empty_mesh_is_an_error() {
    assert!(TetMesh::tetrahedralize_surface(&TriMesh::new(), [4; 3], 0.1).is_err());
}
