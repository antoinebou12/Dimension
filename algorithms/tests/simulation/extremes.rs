//! Nothing may explode at any place of a slider on the pages, also if a hand pulls wildly.
//!
//! The other files test the same for springs, height fields, tearing, Verlet cloth and wet cloth.

use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::flip::FlipWater;
use algorithms::simulation::joints::{Body, Hand, Kind, Machine, Motor};
use algorithms::simulation::particle_fluid::ParticleFluid;
use algorithms::simulation::stable_fluids::{Disk, Fluid};

const FRAME: f32 = 1.0 / 60.0;

/// The largest number, or infinity if there is one that is not a number.
fn largest<'a>(numbers: impl IntoIterator<Item = &'a f32>) -> f32 {
    let more = |most: f32, x: &f32| {
        if x.is_nan() {
            f32::INFINITY
        } else {
            most.max(x.abs())
        }
    };
    numbers.into_iter().fold(0.0, more)
}

/// Checks that moving water has calmed down after its last push. The fastest drop is a matter of
/// luck, because splashes are chaotic. The typical speed (root mean square) is not.
fn assert_calm(velocities: &[[f32; 2]]) {
    let squares: f32 = velocities.iter().map(|[x, y]| x * x + y * y).sum();
    let typical = (squares / velocities.len() as f32).sqrt();
    assert!(typical < 1.5, "still at {typical} m/s");
}

#[test]
fn cloth_survives_the_wind_and_a_hand_that_jumps() {
    for (substeps, iterations) in [(1, 1), (1, 30), (30, 1)] {
        for (bending, friction, feels) in [(1e-4, 1.0, true), (10.0, 0.0, false)] {
            let mut cloth = Cloth::sheet(15, 15, 0.05, 0.2);
            (cloth.substeps, cloth.iterations) = (substeps, iterations);
            (cloth.bend_compliance, cloth.friction) = (bending, friction);
            cloth.self_collision = feels;
            cloth.floor = Some(-0.7);
            cloth.ball = Some(Ball {
                center: [0.0, -0.4, 0.0],
                radius: 0.25,
            });
            cloth.air = 1.0;
            for i in 0..120 {
                cloth.wind = [12.0 * (0.1 * i as f32).sin(), 0.0, 3.0];
                let side = if i / 10 % 2 == 0 { 0.8 } else { -0.8 };
                match i % 60 {
                    0..40 => cloth.grab(7, [side, 0.6, -side]),
                    _ => cloth.release(),
                }
                cloth.step(FRAME);
                let far = largest(cloth.positions.as_flattened());
                assert!(
                    far < 30.0,
                    "{substeps} {iterations} {bending} {feels} {i} {far}"
                );
            }
        }
    }
}

#[test]
fn a_chain_with_one_step_in_a_picture_stays_in_reach() {
    for substeps in [1, 40] {
        let mut machine = Machine {
            substeps,
            drag: 0.1,
            ..Machine::default()
        };
        machine.add(Body::fixed([0.0; 3]));
        for i in 0..8 {
            let start = [0.2 * f64::from(i), 0.0, 0.0];
            let middle = [start[0] + 0.1, 0.0, 0.0];
            let i = i as usize;
            machine.add(Body::cuboid(middle, [0.09, 0.02, 0.02], 0.2));
            let kind = if i.is_multiple_of(2) {
                Kind::Ball { cone: 0.6 }
            } else {
                Kind::Hinge {
                    limits: [-0.5, 0.5],
                    motor: Motor::Speed {
                        speed: 4.0,
                        strength: 6.0,
                    },
                }
            };
            machine.connect([i, i + 1], kind, start, [0.0, 0.0, 1.0]);
        }
        for i in 0..400 {
            let side = if i / 15 % 2 == 0 { 1.5 } else { -1.5 };
            machine.hand = (i % 90 < 60).then_some(Hand {
                body: 8,
                point: [0.09, 0.0, 0.0],
                target: [side, 1.0, -side],
                stiffness: 200.0,
            });
            machine.step(1.0 / 60.0);
            for body in &machine.bodies {
                let far = body.position.iter().fold(0.0, |far: f64, x| {
                    if x.is_nan() {
                        f64::INFINITY
                    } else {
                        far.max(x.abs())
                    }
                });
                assert!(far < 6.0, "{substeps} {i} {far}");
            }
        }
    }
}

#[test]
fn smoke_survives_the_strongest_swirl_and_a_fast_disk() {
    for (over_relaxation, rounds) in [(1.0, 1), (1.95, 1), (1.95, 100)] {
        let mut fluid = Fluid::tunnel(72, 36, 0.02, 1.5);
        (fluid.over_relaxation, fluid.swirl) = (over_relaxation, 5.0);
        for row in 0..36 {
            fluid.dye[row * 72..(row + 1) * 72].fill((row / 6 % 2) as f32);
        }
        for i in 0..150 {
            // 2 cells in each picture, up and down.
            let up = if i / 10 % 2 == 0 { 1.0 } else { -1.0 };
            let way = (i % 10) as f32 - 5.0;
            fluid.set_obstacle(Some(Disk {
                center: [0.4, 0.36 + 0.02 * up * way],
                radius: 0.12,
                velocity: [0.0, up * 0.04 / FRAME],
            }));
            fluid.push([1.0, 0.4], 0.1, [6.0 * up, -6.0]);
            fluid.step(FRAME, rounds);
            let speed = largest(&fluid.right).max(largest(&fluid.up));
            assert!(speed < 15.0, "{over_relaxation} {rounds} {i} {speed}");
            assert!(largest(&fluid.dye) <= 1.0 + 1e-3);
        }
    }
}

#[test]
fn particles_survive_every_choice_and_a_hand_in_the_water() {
    for rounds in [1, 10] {
        for (spread, cohesion, viscosity) in [(0.0, 0.0, 0.0), (0.05, 1.0, 0.5)] {
            let mut water = ParticleFluid::new([1.8, 1.2], 0.05);
            water.fill([0.0, 0.0], [0.8, 0.9]);
            (water.substeps, water.rounds) = (2, rounds);
            (water.spread, water.cohesion, water.viscosity) = (spread, cohesion, viscosity);
            for i in 0..200 {
                let angle = 0.3 * i as f32;
                for (x, v) in water.positions.iter().zip(&mut water.velocities) {
                    if i < 80 && (x[0] - 0.9).hypot(x[1] - 0.3) < 0.2 {
                        *v = [5.0 * angle.cos(), 5.0 * angle.sin()];
                    }
                }
                water.step(FRAME);
                let inside =
                    |x: &[f32; 2]| (0.0..=1.8).contains(&x[0]) && (0.0..=1.2).contains(&x[1]);
                assert!(water.positions.iter().all(inside));
                let speed = largest(water.velocities.as_flattened());
                assert!(
                    speed < 25.0,
                    "{rounds} {spread} {cohesion} {viscosity} {i} {speed}"
                );
            }
            assert_calm(&water.velocities);
        }
    }
}

#[test]
fn flip_survives_one_round_and_a_hand_in_the_water() {
    for (flip, firmness, rounds) in [(1.0, 0.0, 1), (1.0, 0.1, 1), (1.0, 0.1, 60), (0.0, 0.0, 1)] {
        let mut water = FlipWater::new(42, 32, 0.05);
        water.fill([0.05, 0.05], [0.85, 1.05]);
        (water.flip, water.firmness) = (flip, firmness);
        for i in 0..400 {
            let angle = 0.15 * i as f32;
            for (x, v) in water.positions.iter().zip(&mut water.velocities) {
                if i < 150 && (x[0] - 1.0).hypot(x[1] - 0.3) < 0.2 {
                    *v = [5.0 * angle.cos(), 5.0 * angle.sin()];
                }
            }
            water.step(FRAME / 2.0, rounds);
            let inside = |x: &[f32; 2]| (0.0..=2.1).contains(&x[0]) && (0.0..=1.6).contains(&x[1]);
            assert!(water.positions.iter().all(inside));
            let speed = largest(water.velocities.as_flattened());
            assert!(speed < 20.0, "{flip} {firmness} {rounds} {i} {speed}");
        }
        assert_calm(&water.velocities);
    }
}
