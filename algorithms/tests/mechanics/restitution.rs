use algorithms::mechanics::restitution::{RestitutionMap, RestitutionWorld, theoretical_heights};

#[test]
fn restitution_map_presets_and_paint_work() {
    let mut map = RestitutionMap::new_preset("zones", 64, 1);
    assert!((map.sample(0.1, 0.5) - 0.92).abs() < 1e-12);
    assert!((map.sample(0.9, 0.5) - 0.10).abs() < 1e-12);
    map.paint(0.9, 0.5, 0.08, 0.88);
    assert!((map.sample(0.9, 0.5) - 0.88).abs() < 1e-12);
    assert!((map.sample(0.1, 0.5) - 0.92).abs() < 1e-12);
}

#[test]
fn higher_restitution_preserves_more_energy_and_matches_formula() {
    let mut world = RestitutionWorld::new("zones");
    assert_eq!(world.balls.len(), 4);
    for _ in 0..180 {
        world.step(1.0 / 120.0);
    }
    let rubber = &world.balls[0];
    let clay = &world.balls[3];
    assert!(rubber.energy_ratio > clay.energy_ratio + 0.3);
    assert!(rubber.bounces > 0);
    assert!(clay.energy_ratio < 0.05);

    let heights = theoretical_heights(4.0, 0.5, 4);
    assert!((heights[0] - 4.0).abs() < 1e-12);
    assert!((heights[1] - 1.0).abs() < 1e-12);
    assert!((heights[2] - 0.25).abs() < 1e-12);
    assert!((heights[3] - 0.0625).abs() < 1e-12);
}
