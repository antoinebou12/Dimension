//! Smoothing.

mod common;

use common::{assert_near, noise, rough_ball, roughness};
use geometry::{smooth_cotangent, smooth_implicit, smooth_uniform, TriMesh};

type Smooth = fn(&mut TriMesh) -> Result<(), geometry::GeometryError>;
const ALL: [(&str, Smooth); 3] = [
    ("uniform", |m| smooth_uniform(m, 10, 0.5)),
    ("cotangent", |m| smooth_cotangent(m, 10, 0.5)),
    ("implicit", |m| smooth_implicit(m, 2.5, 2)),
];

#[test]
fn smoothing_removes_roughness_and_keeps_the_triangles() {
    for (name, smooth) in ALL {
        let before = rough_ball(3, 0.1);
        let mut mesh = before.clone();
        smooth(&mut mesh).unwrap();
        assert!(
            roughness(&mesh) < 0.3 * roughness(&before),
            "{name}: {} to {}",
            roughness(&before),
            roughness(&mesh)
        );
        assert_eq!(mesh.indices, before.indices, "{name}");
        assert_eq!(mesh.open_edges(), 0, "{name}");
        assert!(mesh.volume() > 0.8 * before.volume(), "{name}");
    }
}

/// A flat sheet with uneven triangles. Smoothing has nothing to do there.
fn uneven_sheet() -> TriMesh {
    let n = 9;
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let inner = i > 0 && j > 0 && i + 1 < n && j + 1 < n;
            let shift = |k: usize| {
                if inner {
                    0.3 * noise(k + 2 * (j * n + i))
                } else {
                    0.0
                }
            };
            positions.push([i as f32 + shift(0), 0.0, j as f32 + shift(1)]);
            if i + 1 < n && j + 1 < n {
                let [a, b] = [(j * n + i) as u32, (j * n + i + 1) as u32];
                let [c, d] = [a + n as u32, b + n as u32];
                indices.extend([[a, c, b], [b, c, d]]);
            }
        }
    }
    TriMesh::from_positions_and_indices(positions, indices).unwrap()
}

fn largest_move(a: &TriMesh, b: &TriMesh) -> f32 {
    let far =
        |(p, q): (&[f32; 3], &[f32; 3])| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
    a.positions
        .iter()
        .zip(&b.positions)
        .map(far)
        .fold(0.0, f32::max)
}

#[test]
fn cotangent_weights_do_not_slide_vertices_in_a_flat_sheet() {
    let sheet = uneven_sheet();
    let mut uniform = sheet.clone();
    smooth_uniform(&mut uniform, 1, 0.5).unwrap();
    assert!(largest_move(&sheet, &uniform) > 0.1);
    let mut cotangent = sheet.clone();
    smooth_cotangent(&mut cotangent, 1, 0.5).unwrap();
    assert!(largest_move(&sheet, &cotangent) < 1e-5);
    let mut implicit = sheet.clone();
    smooth_implicit(&mut implicit, 10.0, 1).unwrap();
    assert!(largest_move(&sheet, &implicit) < 1e-4);
}

#[test]
fn the_border_stays_in_place() {
    for (name, smooth) in ALL {
        let mut sheet = uneven_sheet();
        for (i, p) in sheet.positions.iter_mut().enumerate() {
            p[1] = 0.3 * noise(i + 1000);
        }
        let mut mesh = sheet.clone();
        smooth(&mut mesh).unwrap();
        for (i, (p, q)) in sheet.positions.iter().zip(&mesh.positions).enumerate() {
            let border = i % 9 == 0 || i % 9 == 8 || i / 9 == 0 || i / 9 == 8;
            assert_eq!(p == q, border, "{name}, vertex {i}");
        }
    }
}

#[test]
fn a_large_implicit_step_is_stable_where_explicit_steps_explode() {
    let before = rough_ball(3, 0.1);
    let mut explicit = before.clone();
    smooth_uniform(&mut explicit, 60, 2.5).unwrap();
    assert!(roughness(&explicit) > 10.0 * roughness(&before) || !roughness(&explicit).is_finite());
    let mut implicit = before.clone();
    smooth_implicit(&mut implicit, 50.0, 3).unwrap();
    assert!(
        roughness(&implicit) < 0.2 * roughness(&before),
        "{}",
        roughness(&implicit) / roughness(&before)
    );
}

#[test]
fn a_small_implicit_step_matches_a_small_explicit_step() {
    let before = rough_ball(2, 0.05);
    let (mut a, mut b) = (before.clone(), before.clone());
    smooth_cotangent(&mut a, 1, 0.01).unwrap();
    smooth_implicit(&mut b, 0.01, 1).unwrap();
    let moved = largest_move(&before, &a);
    assert_near("difference", largest_move(&a, &b) / moved, 0.0, 0.05);
}

#[test]
fn separate_triangles_are_joined_first() {
    // Files such as STL store three vertices per triangle.
    let ball = rough_ball(2, 0.1);
    let corners: Vec<[f32; 3]> = (0..ball.num_triangles())
        .flat_map(|i| ball.triangle(i))
        .collect();
    let indices = (0..ball.num_triangles() as u32)
        .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
        .collect();
    let mut soup = TriMesh::from_positions_and_indices(corners, indices).unwrap();
    smooth_uniform(&mut soup, 5, 0.5).unwrap();
    assert_eq!(soup.num_vertices(), ball.num_vertices());
    assert_eq!(soup.open_edges(), 0);
}

#[test]
fn an_empty_mesh_is_an_error() {
    for (_, smooth) in ALL {
        assert!(smooth(&mut TriMesh::new()).is_err());
    }
}
