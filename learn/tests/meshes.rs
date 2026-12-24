//! The model and the measures on the pages about meshes.

use geometry::wasm::WasmTriMesh;
use learn::mesh::{
    DRY, add_noise, cell_surface, duck, edge_lengths, fan, flood_steps, roughness, smallest_angles,
    tet_quality,
};

fn near(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() < tolerance, "{a} is not {b}");
}

#[test]
fn the_duck_is_closed_at_every_size() {
    let fine = duck(48).volume();
    for cells in [8, 12, 24] {
        let mesh = duck(cells);
        assert_eq!(mesh.open_edges(), 0, "{cells}");
        near(mesh.volume() / fine, 1.0, 1.5 / cells as f32);
    }
}

#[test]
fn remeshing_makes_the_triangles_of_the_duck_even() {
    let share_of_bad = |mesh: &WasmTriMesh| {
        let angles = smallest_angles(mesh);
        angles.iter().filter(|a| **a < 25.0).count() as f32 / angles.len() as f32
    };
    let before = duck(24);
    let after = before.remesh(0.1, 6).unwrap();
    assert!(share_of_bad(&before) > 0.15 && share_of_bad(&after) < 0.01);
    let lengths = edge_lengths(&after);
    let average = lengths.iter().sum::<f32>() / lengths.len() as f32;
    near(average, 0.1, 0.01);
    // Two triangles share three edges in a closed mesh.
    assert_eq!(2 * lengths.len(), after.indices().len());
}

#[test]
fn smoothing_takes_out_the_noise() {
    let clean = duck(24).remesh(0.13, 6).unwrap();
    let noisy = add_noise(&clean, 0.03);
    assert!(roughness(&noisy) > 1.5 * roughness(&clean));
    for (method, strength, steps) in [
        ("uniform", 0.5, 10),
        ("cotangent", 0.5, 10),
        ("implicit", 5.0, 1),
    ] {
        let smooth = noisy.smooth(method, strength, steps).unwrap();
        assert!(roughness(&smooth) < 1.1 * roughness(&clean), "{method}");
    }
}

#[test]
fn only_the_plain_average_moves_a_point_in_a_flat_fan() {
    let ring = [
        2.0, 0.1, 0.9, 1.0, -0.7, 0.8, -1.0, -0.2, -0.3, -1.1, 0.9, -0.9,
    ];
    let middle = fan(0.2, 0.1, &ring).unwrap();
    let moved = |method| {
        let p = middle.smooth(method, 1.0, 1).unwrap().positions();
        (p[0] - 0.2).hypot(p[1] - 0.1)
    };
    assert!(moved("uniform") > 0.05);
    near(moved("cotangent"), 0.0, 1e-5);
}

#[test]
fn a_cell_has_a_surface_unless_all_corners_are_the_same() {
    for solid in 0..=255 {
        let triangles = cell_surface(solid).indices().len() / 3;
        assert_eq!(triangles == 0, solid == 0 || solid == 255, "{solid}");
        assert!(triangles <= 5, "{solid}: {triangles}");
    }
    assert_eq!(cell_surface(1).indices().len(), 3);
}

#[test]
fn the_flood_stops_where_the_library_says() {
    let voxels = duck(24).voxels(20).unwrap();
    let steps = flood_steps(&voxels);
    let solid: Vec<u8> = steps
        .iter()
        .map(|s| u8::from(*s == 0 || *s == DRY))
        .collect();
    assert_eq!(solid, voxels.filled().cells());
    assert!(steps.contains(&1) && steps.contains(&4) && steps.contains(&DRY));
}

#[test]
fn both_balls_belong_to_the_quality() {
    let third = 1.0 / 3.0_f32.sqrt();
    let base = [
        [third, 0.0, 0.0],
        [-0.5 * third, 0.0, 0.5],
        [-0.5 * third, 0.0, -0.5],
    ];
    let tip = |height: f32| tet_quality(&base[0], &base[1], &base[2], &[0.0, height, 0.0]).unwrap();
    let regular = tip((2.0_f32 / 3.0).sqrt());
    near(regular.ratio, 1.0, 1e-4);
    near(regular.angle, 70.53, 0.02);
    for height in [0.1, 0.3, 0.8, 1.5] {
        let q = tip(height);
        near(q.ratio, 3.0 * q.inner / q.outer, 1e-4);
        near(q.inner_center()[1], q.inner, 1e-4); // the inner ball lies on the floor
        near((q.outer_center()[1] - height).abs(), q.outer, 1e-4);
    }
}
