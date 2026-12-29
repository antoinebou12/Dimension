use algorithms::mechanics::fracture::{FractureWorld, LoadMode, fracture_criterion};

#[test]
fn sideways_shear_rotates_principal_crack_plane() {
    let tensile = fracture_criterion(100.0, 0.0, 80.0);
    assert!(tensile.will_fracture);
    assert!((tensile.crack_angle_deg.abs() - 90.0).abs() < 1e-6);

    let pure_shear = fracture_criterion(0.0, 60.0, 80.0);
    assert!(pure_shear.will_fracture, "sqrt(3)*60 > 80");
    assert!(
        (pure_shear.crack_angle_deg.abs() - 45.0).abs() < 1e-6,
        "pure sideways shear must crack at ~45 deg, got {}",
        pure_shear.crack_angle_deg
    );
}

#[test]
fn fracture_world_breaks_under_impact_and_sideways_shear() {
    let mut impact = FractureWorld::new(LoadMode::ImpactDrop, 0.05);
    for _ in 0..110 {
        impact.step(1.0 / 60.0);
    }
    assert!(impact.broken_count > 3, "impact drop should snap bonds");

    let mut shear = FractureWorld::new(LoadMode::SidewaysShear, 0.65);
    for _ in 0..120 {
        shear.step(1.0 / 60.0);
    }
    assert!(
        shear.broken_count > 2,
        "sideways shear should fracture beam"
    );
    let max_plastic = shear
        .shards
        .iter()
        .map(|s| s.plastic_strain)
        .fold(0.0_f64, f64::max);
    assert!(
        max_plastic > 0.05,
        "ductile shear should accumulate plastic strain before breaking"
    );
}

#[test]
fn notched_plate_shatter_drop_and_interactive_strike() {
    let mut notched = FractureWorld::new(LoadMode::NotchedPlate, 0.08);
    let initial = notched.broken_count;
    assert!(initial >= 2, "notched plate starts with pre-cut notch");
    for _ in 0..100 {
        notched.step(1.0 / 60.0);
    }
    assert!(
        notched.broken_count > initial,
        "crack should propagate from notch tip"
    );

    let mut shatter = FractureWorld::new(LoadMode::ShatterDrop, 0.04);
    for _ in 0..120 {
        shatter.step(1.0 / 60.0);
    }
    assert!(
        shatter.broken_count > 3,
        "shatter drop should break bonds on floor impact, got {}",
        shatter.broken_count
    );

    let mut beam = FractureWorld::new(LoadMode::ThreePointBend, 0.05);
    beam.strike(0.0, 1.2, 0.0, -14.0);
    for _ in 0..35 {
        beam.step(1.0 / 60.0);
    }
    assert!(
        beam.broken_count > 0,
        "interactive strike should crack the beam"
    );
}
