use algorithms::simulation::height_field::*;
use std::f32::consts::PI;

const FRAME: f32 = 1.0 / 60.0;

fn ball(position: [f32; 3], radius: f32, density: f32) -> Ball {
    Ball {
        position,
        velocity: [0.0; 3],
        radius,
        density,
        held: false,
    }
}

#[test]
fn a_standing_wave_has_the_speed_from_the_book() {
    let (columns, spacing, depth) = (80, 0.05, 0.5);
    let mut basin = Basin::new(columns, 3, spacing, depth);
    basin.damping = 0.0;
    // Half a wave fits into the basin.
    for (i, h) in basin.heights.iter_mut().enumerate() {
        *h += 0.01 * (PI * ((i % columns) as f32 + 0.5) / columns as f32).cos();
    }
    // The water at the wall falls below the average after a quarter of the period.
    let length = columns as f32 * spacing;
    let quarter = 0.5 * length / (9.81 * depth).sqrt();
    let step = 0.9 * basin.step_limit();
    let mut time = 0.0;
    let mut before = basin.heights[0];
    let found = loop {
        basin.step(step);
        time += step;
        let now = basin.heights[0];
        if now < depth {
            break time - step * (depth - now) / (before - now);
        }
        before = now;
    };
    assert!((found / quarter - 1.0).abs() < 0.01, "{found} {quarter}");
}

#[test]
fn no_water_is_lost() {
    let mut basin = Basin::new(40, 30, 0.05, 0.6);
    let start = basin.volume();
    assert!((start - 2.0 * 1.5 * 0.6).abs() < 1e-4);
    for i in 0..4 {
        let x = 0.4 + 0.4 * i as f32;
        basin
            .balls
            .push(ball([x, 1.0, 0.7], 0.15, 0.3 + 0.5 * i as f32));
    }
    for _ in 0..240 {
        basin.step(FRAME);
        assert!((basin.volume() / start - 1.0).abs() < 1e-4);
    }
    // The balls push the water up by the volume of their lower parts.
    assert!(basin.level() > 0.605);
    // Without the balls, the level goes back.
    basin.balls.clear();
    basin.step(FRAME);
    assert!((basin.level() - 0.6).abs() < 1e-4);
}

#[test]
fn a_ball_floats_as_deep_as_archimedes_says() {
    for density in [0.1, 0.5, 0.85] {
        let mut basin = Basin::new(50, 50, 0.04, 0.8);
        basin.balls.push(ball([1.0, 0.9, 1.0], 0.2, density));
        for _ in 0..720 {
            basin.step(FRAME);
        }
        let expected = floating_depth(0.2, density);
        let found = basin.sunk_depth(0);
        assert!(
            (found - expected).abs() < 0.006,
            "{density}: {found} {expected}"
        );
        assert!(basin.balls[0].velocity.iter().all(|v| v.abs() < 0.05));
    }
}

#[test]
fn heavy_balls_sink_to_the_floor() {
    let mut basin = Basin::new(30, 30, 0.05, 0.8);
    basin.balls.push(ball([0.7, 1.0, 0.7], 0.15, 3.0));
    let mut time = 0.0;
    while basin.balls[0].position[1] > 0.151 {
        basin.step(FRAME);
        time += FRAME;
        assert!(time < 3.0, "still sinking");
    }
    // Water slows it down: without water, it would need this long only.
    assert!(time > (2.0_f32 * 0.85 / 9.81).sqrt());
    assert_eq!(basin.sunk_depth(0), 0.3);
}

#[test]
fn the_cap_below_the_water_weighs_as_much_as_the_ball() {
    for density in [0.0, 0.01, 0.3, 0.7, 1.0] {
        let depth = floating_depth(0.3, density);
        let cap = PI * depth * depth * (3.0 * 0.3 - depth) / 3.0;
        let whole = 4.0 / 3.0 * PI * 0.3_f32.powi(3);
        assert!((cap / whole - density).abs() < 1e-5, "{density}");
    }
}

#[test]
fn wild_stirring_does_not_explode() {
    let mut basin = Basin::new(50, 40, 0.05, 0.5);
    let mut stick = ball([1.0, 0.3, 1.0], 0.2, 1.0);
    stick.held = true;
    basin.balls.push(stick);
    basin.balls.push(ball([1.6, 0.6, 1.2], 0.15, 0.2));
    let start = basin.volume();
    for i in 0..600 {
        let angle = 0.2 * i as f32;
        basin.balls[0].velocity = [6.0 * angle.cos(), (0.5 * angle).sin(), 6.0 * angle.sin()];
        // Very long steps are cut into small ones.
        basin.step(if i % 100 == 0 { 1.0 } else { FRAME });
        let highest = basin.heights.iter().fold(0.0_f32, |a, h| a.max(h.abs()));
        assert!(highest < 3.0, "{highest}");
        let [x, y, z] = basin.balls[1].position;
        assert!((0.0..2.5).contains(&x) && (0.0..5.0).contains(&y) && (0.0..2.0).contains(&z));
    }
    assert!((basin.volume() / start - 1.0).abs() < 1e-3);
}

#[test]
fn short_waves_calm_down_first() {
    // The tallest wave that is left after a second, for waves of a few columns or of the whole basin.
    let left = |length: f32| {
        let mut basin = Basin::new(64, 4, 0.02, 0.5);
        basin.damping = 0.0;
        for (i, h) in basin.heights.iter_mut().enumerate() {
            *h += 0.01 * (2.0 * PI * ((i % 64) as f32 + 0.5) / length).cos();
        }
        (0..60).for_each(|_| basin.step(FRAME));
        let speeds = basin.speeds.iter().map(|v| v * v).sum::<f32>();
        let energy = speeds
            + (basin.wave_speed() * 2.0 * PI / (length * 0.02)).powi(2)
                * basin.heights.iter().map(|h| (h - 0.5).powi(2)).sum::<f32>();
        energy.sqrt() / (basin.wave_speed() * 2.0 * PI / (length * 0.02))
    };
    let still = 0.01 * (128.0_f32).sqrt();
    assert!(left(4.0) < 0.1 * still, "{}", left(4.0) / still);
    assert!(left(64.0) > 0.95 * still, "{}", left(64.0) / still);
}

#[test]
fn balls_push_each_other_apart() {
    let mut basin = Basin::new(40, 40, 0.05, 0.5);
    basin.gravity = 1e-6;
    basin.balls.push(ball([0.8, 1.0, 1.0], 0.1, 0.5));
    basin.balls.push(ball([1.2, 1.0, 1.0], 0.1, 0.5));
    basin.balls[0].velocity[0] = 1.0;
    (0..30).for_each(|_| basin.step(0.01));
    let [a, b] = [0, 1].map(|i| basin.balls[i]);
    // They stick together and share the momentum.
    assert!((a.velocity[0] - 0.5).abs() < 1e-3 && (b.velocity[0] - 0.5).abs() < 1e-3);
    assert!((b.position[0] - a.position[0] - 0.2).abs() < 1e-3);
}

#[test]
fn one_column_is_a_basin_too() {
    let mut basin = Basin::new(1, 1, 0.1, 0.5);
    basin.balls.push(ball([0.05, 0.5, 0.05], 0.04, 0.5));
    (0..10).for_each(|_| basin.step(FRAME));
    assert!((basin.volume() - 0.005).abs() < 1e-6);
}

#[test]
fn varied_floor_conserves_volume_and_slows_waves_over_shallow_water() {
    for kind in ["shoal", "beach"] {
        let mut basin = Basin::new(36, 28, 0.05, 0.6);
        basin.set_floor_profile(kind);
        let vol0 = basin.volume();
        basin.make_wave(0.08);
        assert!((basin.volume() / vol0 - 1.0).abs() < 1e-4, "{kind}");
        for _ in 0..180 {
            basin.step(FRAME);
        }
        assert!((basin.volume() / vol0 - 1.0).abs() < 1e-4, "{kind}");
        assert!(basin.heights.iter().all(|h| h.is_finite()));
    }

    // Compare wave arrival speed on a flat deep floor vs a shallow shoal.
    let travel = |kind: &str| {
        let mut b = Basin::new(40, 12, 0.05, 0.6);
        b.damping = 0.0;
        b.viscosity = 0.0;
        b.set_floor_profile(kind);
        b.make_wave(0.04);
        let target_col = 28;
        let row = 6;
        let rest = b.heights[row * 40 + target_col];
        let mut steps = 0usize;
        while steps < 400 {
            b.step(0.01);
            steps += 1;
            if (b.heights[row * 40 + target_col] - rest).abs() > 0.006 {
                break;
            }
        }
        steps
    };
    let deep_steps = travel("flat");
    let shallow_steps = travel("shoal");
    assert!(
        shallow_steps > deep_steps,
        "expected shoal ({shallow_steps}) to slow wave vs flat ({deep_steps})"
    );
}
