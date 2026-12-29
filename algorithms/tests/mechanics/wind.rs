use algorithms::mechanics::wind::{
    BLOCK_SIDE, Block, Blocks, GRAVITY, PLATE, Wind, blow, gauge_angle, push, speed_for, tips_at,
};
use algorithms::simulation::cloth::Cloth;

const STEP: f64 = 1.0 / 240.0;

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not close to {b}");
}

/// One block in a steady wind along X after some seconds.
fn block_after(seconds: f64, size: [f64; 3], mass: f64, friction: f64, speed: f64) -> Block {
    let wind = Wind::new([speed, 0.0, 0.0]);
    let mut blocks = Blocks {
        blocks: vec![Block::new(size, [0.0; 3], mass)],
        friction,
    };
    for _ in 0..(seconds / STEP) as usize {
        blocks.step(&wind, STEP);
    }
    blocks.blocks.remove(0)
}

#[test]
fn the_push_is_straight_on_the_surface_and_goes_with_the_square() {
    // A plate of 2 m² that leans by 30°, in a wind of 10 m/s.
    let (sin, cos) = 30_f64.to_radians().sin_cos();
    let force = push(
        [2.0 * cos, 2.0 * sin, 0.0],
        [10.0, 0.0, 0.0],
        PLATE,
        1.0,
        0.0,
    );
    let straight = 0.5 * 1.225 * 1.2 * 2.0 * (10.0 * cos).powi(2);
    let along = 0.5 * 1.225 * 0.02 * 2.0 * (10.0 * sin).powi(2);
    close(force[0], straight * cos + along * sin, 1e-9);
    close(force[1], straight * sin - along * cos, 1e-9);
    // The air pushes the other way if it comes from the other side.
    let back = push(
        [2.0 * cos, 2.0 * sin, 0.0],
        [-10.0, 0.0, 0.0],
        PLATE,
        1.0,
        0.0,
    );
    close(back[0], -force[0], 1e-9);
}

#[test]
fn a_flat_sheet_falls_at_its_known_speed() {
    let mut cloth = Cloth::sheet(9, 9, 0.05, 0.1);
    cloth.air = 0.0;
    let wind = Wind::new([0.0; 3]);
    for _ in 0..300 {
        blow(&mut cloth, &wind, PLATE, STEP);
        cloth.step(STEP as f32);
    }
    let expected = speed_for(0.1 * GRAVITY, 1.0, PLATE.straight);
    for v in &cloth.velocities {
        close(f64::from(-v[1]), expected, 0.02 * expected);
    }
}

#[test]
fn a_hinged_plate_shows_the_wind_like_the_gauge_of_hooke() {
    // One row of particles is the hinge, and the other one hangs below it.
    let (density, long) = (2.0, 0.2);
    for speed in [5.0, 10.0, 20.0] {
        let mut plate = Cloth::sheet(6, 2, long as f32, density as f32);
        for (i, x) in plate.positions.iter_mut().enumerate() {
            *x = [0.0, if i < 6 { 0.0 } else { -long as f32 }, x[0]];
        }
        (0..6).for_each(|i| plate.pin(i));
        plate.air = 0.0;
        let wind = Wind::new([speed, 0.0, 0.0]);
        for _ in 0..4000 {
            blow(&mut plate, &wind, PLATE, STEP);
            plate.step(STEP as f32);
        }
        let end = plate.positions[8].map(f64::from);
        let expected = gauge_angle(speed, density, 1.0);
        close(end[0].atan2(-end[1]), expected, 0.02);
    }
}

#[test]
fn a_block_slides_or_tips_over_right_above_its_limit() {
    let (size, mass, friction) = ([0.4, 0.1, 0.4], 0.8, 0.4);
    let limit = speed_for(friction * mass * GRAVITY, 0.04, 2.0 * BLOCK_SIDE.straight);
    let still = block_after(2.0, size, mass, friction, 0.97 * limit);
    assert!(still.body.position[0] < 1e-3, "{:?}", still.body.position);
    // Later it goes with the wind, slower by exactly this limit.
    let moving = block_after(30.0, size, mass, friction, limit + 5.0);
    close(moving.body.velocity[0], 5.0, 0.15);
    close(moving.body.position[1], 0.05, 1e-3);

    let (size, mass) = ([0.2, 0.6, 0.2], 0.5);
    let limit = tips_at(size, mass);
    let upright = |speed: f64| {
        let block = block_after(3.0, size, mass, 0.9, speed);
        block.body.direction([0.0, 1.0, 0.0])[1]
    };
    assert!(upright(0.95 * limit) > 0.999);
    assert!(upright(1.05 * limit) < 0.7);
}

#[test]
fn blocks_do_not_go_through_each_other_or_the_floor() {
    let mut wind = Wind::new([12.0, 0.0, 0.0]);
    wind.gusts = 0.3;
    let place = |i: usize| [0.5 * i as f64, 0.0, 0.05 * (i % 2) as f64];
    let mut blocks = Blocks {
        blocks: (0..4)
            .map(|i| Block::new([0.2; 3], place(i), [0.15, 5.0][i % 2]))
            .collect(),
        friction: 0.5,
    };
    for _ in 0..2000 {
        wind.advance(STEP);
        blocks.step(&wind, STEP);
        for (i, a) in blocks.blocks.iter().enumerate() {
            assert!(a.corners().iter().all(|c| c[1] > -0.02));
            for b in &blocks.blocks[..i] {
                let apart: f64 = (0..3)
                    .map(|k| (a.body.position[k] - b.body.position[k]).powi(2))
                    .sum();
                assert!(apart.sqrt() > 0.18, "{}", apart.sqrt());
            }
        }
    }
}

#[test]
fn gusts_drift_with_the_wind_and_are_as_strong_as_asked() {
    let mut wind = Wind::new([8.0, 0.0, 1.0]);
    wind.gusts = 0.25;
    let place = [1.0, 2.0, -0.5];
    let before = wind.at(place);
    wind.advance(0.5);
    let after = wind.at([5.0, 2.0, 0.0]);
    let (mut mean, mut square) = ([0.0; 3], 0.0);
    let count = 200_000;
    for i in 0..count {
        let spot = [i as f64 * 0.731, i as f64 * 0.297, i as f64 * 0.113];
        let air = wind.at(spot);
        for k in 0..3 {
            let gust = air[k] - wind.velocity[k];
            mean[k] += gust / count as f64;
            square += gust * gust / count as f64;
        }
    }
    for k in 0..3 {
        close(before[k], after[k], 1e-9);
        close(mean[k], 0.0, 0.05);
    }
    close(square.sqrt(), 0.25 * 65_f64.sqrt(), 0.05);
    // As much air flows into each place as out of it.
    let d = 1e-4;
    let flow: f64 = (0..3)
        .map(|k| {
            let at = |sign: f64| {
                let mut there = place;
                there[k] += sign * d;
                wind.at(there)[k]
            };
            (at(1.0) - at(-1.0)) / (2.0 * d)
        })
        .sum();
    close(flow, 0.0, 1e-5);
}
