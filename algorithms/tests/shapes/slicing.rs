use algorithms::shapes::slicing::{
    FdmConfig, InfillKind, PartKind, ResinConfig, build_part, point_in_contours, rotate_and_ground,
    slice_contours, slice_fdm, slice_resin_stack,
};

#[test]
fn built_in_parts_slice_into_closed_contours() {
    for (part, z) in [
        (PartKind::Arch, 12.0),
        (PartKind::Cup, 10.0),
        (PartKind::HollowSphere, 16.0),
        (PartKind::Bracket, 10.0),
    ] {
        let mesh = build_part(part);
        let contours = slice_contours(&mesh, z);
        assert!(!contours.is_empty(), "{part:?} has no contours at z={z}");
        let total_area: f64 = contours.iter().map(|c| c.area).sum();
        assert!(total_area > 50.0, "{part:?} area={total_area}");
    }
    // Hollow cup and sphere must contain an inner hole contour (negative signed area).
    let cup_contours = slice_contours(&build_part(PartKind::Cup), 10.0);
    assert!(
        cup_contours.iter().any(|c| c.is_hole),
        "cup needs inner hole"
    );
    let sphere_contours = slice_contours(&build_part(PartKind::HollowSphere), 16.0);
    assert!(
        sphere_contours.iter().any(|c| c.is_hole),
        "hollow sphere needs inner hole"
    );
}

#[test]
fn fdm_walls_shrink_inward_and_infill_stays_inside() {
    let mesh = build_part(PartKind::Arch);
    for kind in [
        InfillKind::Rectilinear,
        InfillKind::Grid,
        InfillKind::Triangles,
        InfillKind::Gyroid,
    ] {
        let cfg = FdmConfig {
            wall_count: 2,
            infill_density: 0.3,
            infill_kind: kind,
            ..FdmConfig::default()
        };
        let layer = slice_fdm(&mesh, 26.5, &cfg);
        assert!(layer.walls.len() == 2, "{kind:?} expected 2 wall rings");
        let a0: f64 = layer.walls[0].iter().map(|c| c.area).sum();
        let a1: f64 = layer.walls[1].iter().map(|c| c.area).sum();
        assert!(
            a1 < a0,
            "{kind:?} inner wall should be smaller: {a1} vs {a0}"
        );
        assert!(!layer.infill_segments.is_empty(), "{kind:?} has no infill");
        for &[p0, p1] in &layer.infill_segments {
            let mid = [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1])];
            assert!(
                point_in_contours(mid, &layer.outer_contours),
                "{kind:?} infill midpoint {mid:?} escaped outer contour"
            );
        }
        assert!(layer.extrusion_mm > 0.0);
        assert!(!layer.gcode_preview.is_empty());
    }
}

#[test]
fn resin_detects_arch_island_and_cup_suction_fixed_by_tilting() {
    let cfg = ResinConfig {
        layer_height: 1.0,
        grid_size: 72,
        anti_alias: true,
    };
    let arch_layers = slice_resin_stack(&build_part(PartKind::Arch), &cfg);
    let max_islands = arch_layers
        .iter()
        .map(|l| l.island_count)
        .max()
        .unwrap_or(0);
    assert!(
        max_islands >= 1,
        "arch hanging tab should trigger an island"
    );

    let upright_cup = build_part(PartKind::Cup);
    let upright_layers = slice_resin_stack(&upright_cup, &cfg);
    let upright_suction: usize = upright_layers.iter().map(|l| l.suction_cup_count).sum();
    assert!(
        upright_suction > 5,
        "upright inverted cup should have sealed suction cups, got {upright_suction}"
    );

    let tilted_cup = rotate_and_ground(&upright_cup, 38.0, 12.0);
    let tilted_layers = slice_resin_stack(&tilted_cup, &cfg);
    let tilted_suction: usize = tilted_layers.iter().map(|l| l.suction_cup_count).sum();
    assert!(
        tilted_suction < upright_suction / 3,
        "tilting cup should drastically reduce suction cups: {tilted_suction} vs {upright_suction}"
    );
}
