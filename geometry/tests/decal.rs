//! Decals: pieces of a surface inside of a box.

use geometry::decal::{project_decal, DecalMesh, DecalSurface, Projector};
use geometry::TriMesh;
use std::f32::consts::{FRAC_PI_2, PI};

const STICKER: Projector = Projector {
    center: [0.1, -0.2, 1.0],
    normal: [0.0, 0.0, 2.0],
    up: [1.0, 1.0, 0.5],
    half: [0.4, 0.2, 0.3],
    max_angle: 1.2,
};

fn area(decal: &DecalMesh) -> f32 {
    TriMesh::from_positions_and_indices(decal.positions.clone(), decal.triangles.clone())
        .map_or(0.0, |mesh| mesh.area())
}

#[test]
fn a_sticker_on_a_flat_side_keeps_its_size_and_shows_the_whole_picture() {
    let cube = TriMesh::cuboid([1.0; 3]);
    let decal = project_decal(&cube, &STICKER).unwrap();
    assert!((area(&decal) - 4.0 * 0.4 * 0.2).abs() < 1e-5);
    assert!(decal.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    for k in 0..2 {
        let values = || decal.uvs.iter().map(|uv| uv[k]);
        let (lo, hi) = (values().fold(1.0, f32::min), values().fold(0.0, f32::max));
        assert!(lo.abs() < 1e-6 && (hi - 1.0).abs() < 1e-6, "{lo} {hi}");
    }
    // `up` is the diagonal, so the top of the picture is there.
    for (p, uv) in decal.positions.iter().zip(&decal.uvs) {
        let up = ((p[0] - 0.1) + (p[1] + 0.2)) / 2f32.sqrt();
        assert!((uv[1] - (0.5 - up / 0.4)).abs() < 1e-5, "{p:?} {uv:?}");
    }
}

#[test]
fn a_decal_covers_what_is_in_the_box_and_faces_it() {
    let ball = TriMesh::icosphere(1.0, 5);
    // A box around the whole ball: only the angle limits the decal, to a cap.
    let around = Projector {
        center: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        up: [1.0, 0.0, 0.0],
        half: [2.0; 3],
        max_angle: PI / 3.0,
    };
    let cap = 2.0 * PI * (1.0 - (PI / 3.0).cos());
    let decal = project_decal(&ball, &around).unwrap();
    assert!((area(&decal) / cap - 1.0).abs() < 0.03, "{}", area(&decal));

    let small = Projector {
        half: [0.3, 0.2, 1.5],
        max_angle: FRAC_PI_2,
        ..around
    };
    let decal = project_decal(&ball, &small).unwrap();
    let at = |p: &[f32; 3]| (p[0].abs() / 0.2).max(p[2].abs() / 0.3);
    assert!(decal
        .positions
        .iter()
        .all(|p| at(p) < 1.0 + 1e-5 && p[1] > 0.0));
    // Neighbors share the corners of their cuts, so nothing is open except for the border.
    let piece = TriMesh::from_positions_and_indices(decal.positions, decal.triangles)
        .unwrap()
        .welded();
    let on_border = piece.positions.iter().filter(|p| at(p) > 1.0 - 1e-5);
    assert_eq!(piece.open_edges(), on_border.count());
}

#[test]
fn a_tree_finds_the_same_pieces() {
    let mut ball = TriMesh::icosphere(1.0, 5);
    ball.compute_normals();
    let surface = DecalSurface::new(&ball);
    for i in 0..30 {
        let (sin, cos) = (0.7 * i as f32).sin_cos();
        let projector = Projector {
            center: [cos, 0.0, sin],
            normal: [cos, 0.2, sin],
            half: [0.1 + 0.01 * i as f32, 0.2, 0.2],
            ..STICKER
        };
        let decal = surface.project(&projector).unwrap();
        assert!(!decal.triangles.is_empty());
        assert_eq!(decal, project_decal(&ball, &projector).unwrap());
    }
    let away = Projector {
        center: [0.0, 5.0, 0.0],
        ..STICKER
    };
    assert_eq!(surface.project(&away).unwrap(), DecalMesh::default());
    let normal = [0.0; 3];
    let up = STICKER.normal;
    let half = [0.1, 0.0, 0.1];
    let center = [f32::NAN; 3];
    for wrong in [
        Projector { normal, ..STICKER },
        Projector { up, ..STICKER },
        Projector { half, ..STICKER },
        Projector { center, ..STICKER },
    ] {
        assert!(surface.project(&wrong).is_err());
    }
}
