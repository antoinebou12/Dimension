use algorithms::simulation::flip::*;

const STEP: f32 = 1.0 / 120.0;

/// A box of 2 × 1 m with a block of water at the left side.
fn dam() -> FlipWater {
    let mut water = FlipWater::new(42, 22, 0.05);
    water.fill([0.05, 0.05], [0.75, 0.85]);
    water
}

#[test]
fn drops_in_the_air_fall_freely() {
    for flip in [0.0, 0.95, 1.0] {
        let mut water = FlipWater::new(40, 80, 0.05);
        water.fill([0.9, 3.0], [1.1, 3.2]);
        water.flip = flip;
        for _ in 0..60 {
            water.step(STEP, 20);
        }
        for v in &water.velocities {
            assert!(
                v[0].abs() < 1e-3 && (v[1] + 9.81 * 0.5).abs() < 1e-2,
                "{v:?}"
            );
        }
    }
}

#[test]
fn the_pressure_makes_the_flow_free_of_divergence() {
    let mut water = dam();
    water.firmness = 0.0;
    for _ in 0..40 {
        water.step(STEP, 40);
    }
    water.move_particles(STEP);
    water.write_grid();
    water.solve_pressure(STEP, 0);
    let before = water.largest_divergence();
    water.solve_pressure(STEP, 300);
    assert!(water.largest_divergence() < 1e-3 * before);
}

#[test]
fn calm_water_has_the_pressure_of_its_depth() {
    let mut water = FlipWater::new(22, 22, 0.05);
    water.fill([0.05, 0.05], [1.05, 0.65]);
    for _ in 0..240 {
        water.step(STEP, 60);
    }
    // The pressure is stored as a speed: p / density · time / size of a cell.
    let at = |row: usize| water.pressure[row * 22 + 11] * 0.05 / STEP;
    let difference = at(3) - at(9);
    assert!((difference - 9.81 * 0.3).abs() < 0.1, "{difference}");
    // It stays calm and does not shrink.
    let [motion, height] = water.energy();
    assert!(motion < 5e-3, "{motion}");
    assert!((height / (9.81 * 0.3) - 1.0).abs() < 0.03, "{height}");
}

#[test]
fn flip_stays_lively_and_pic_gets_thick() {
    let motion = |flip: f32| {
        let mut water = dam();
        water.flip = flip;
        let mut sum = 0.0;
        for i in 0..480 {
            water.step(STEP, 30);
            // Energy only gets lost, up to small errors.
            let [motion, height] = water.energy();
            assert!(motion + height < 1.02 * 9.81 * 0.4, "{i} {motion} {height}");
            sum += if i >= 240 { motion } else { 0.0 };
        }
        sum
    };
    assert!(motion(0.95) > 2.0 * motion(0.0));
}

#[test]
fn water_stays_in_the_box_and_keeps_its_volume() {
    let mut water = FlipWater::new(22, 12, 0.1);
    water.fill([0.1, 0.1], [0.8, 0.9]);
    let count = water.positions.len();
    assert_eq!(count, 14 * 16);
    let inside = |p: &[f32; 2]| (0.1..=2.1).contains(&p[0]) && (0.1..=1.1).contains(&p[1]);
    // Turning the box around shakes the water.
    for i in 0..600 {
        let angle = 0.02 * i as f32;
        water.gravity = [-9.81 * angle.sin(), -9.81 * angle.cos()];
        water.step(STEP, 30);
        assert!(water.positions.iter().all(inside));
    }
    water.gravity = [0.0, -9.81];
    for _ in 0..900 {
        water.step(STEP, 30);
    }
    assert_eq!(water.positions.len(), count);
    // Spread over the floor, the water is 0.28 m deep, so its average height is half of that.
    let average = water.energy()[1] / 9.81;
    assert!((average / 0.14 - 1.0).abs() < 0.05, "{average}");
}

#[test]
fn an_empty_box_and_a_single_drop_are_fine() {
    let mut water = FlipWater::new(3, 3, 0.1);
    water.step(STEP, 10);
    assert_eq!((water.wet_cells(), water.energy()), (0, [0.0; 2]));
    water.fill([0.1, 0.1], [0.15, 0.15]);
    for _ in 0..100 {
        water.step(STEP, 10);
    }
    assert_eq!(water.wet_cells(), 1);
    assert!(water.positions[0].iter().all(|x| (0.1..=0.2).contains(x)));
}
