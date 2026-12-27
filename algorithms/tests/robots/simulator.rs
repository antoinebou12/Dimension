use algorithms::robots::models;
use algorithms::robots::simulator::{Servo, Simulator};
use algorithms::robots::urdf::Robot;

fn arm() -> Simulator {
    let robot = Robot::read(models::ARM).unwrap();
    Simulator::new(&robot).unwrap()
}

fn total(simulator: &mut Simulator) -> f64 {
    let (motion, height) = simulator
        .mechanism
        .energy(&simulator.positions, &simulator.speeds);
    motion + height
}

/// How much energy a step of this size adds or loses in one second of free fall and swings.
fn drift(dt: f64) -> f64 {
    let mut simulator = arm();
    simulator.damping.fill(0.0);
    simulator.friction.fill(0.0);
    simulator.positions = vec![0.0, 0.6, 0.5];
    simulator.speeds = vec![0.8, 0.0, 0.0];
    simulator.stops.fill([f64::NEG_INFINITY, f64::INFINITY]);
    let before = total(&mut simulator);
    let mut largest: f64 = 0.0;
    for _ in 0..(1.0 / dt).round() as usize {
        simulator.step(&[0.0; 3], dt);
        largest = largest.max((total(&mut simulator) - before).abs());
    }
    largest
}

#[test]
fn half_the_step_gives_half_the_error() {
    let [coarse, fine] = [0.002, 0.001].map(drift);
    assert!((1.8..2.2).contains(&(coarse / fine)), "{coarse} {fine}");
}

#[test]
fn friction_holds_a_joint_until_the_push_is_strong_enough() {
    let mut simulator = arm();
    simulator.damping.fill(0.0);
    simulator.friction = vec![0.0, 100.0, 1.0];
    // Gravity pulls at the elbow with 0.7 · 9.81 · 0.15 + 0.3 · 9.81 · 0.33 = 2.0 N·m.
    simulator.positions = vec![0.0, std::f64::consts::FRAC_PI_2, 0.0];
    let start = simulator.positions.clone();
    for _ in 0..200 {
        simulator.step(&[0.0, 0.0, -1.2], 0.002);
    }
    // 0.8 N·m are left, and friction can hold 1.
    let moved = simulator
        .positions
        .iter()
        .zip(&start)
        .map(|(a, b)| (a - b).abs());
    assert!(
        moved.fold(0.0, f64::max) < 1e-9,
        "{:?}",
        simulator.positions
    );
    assert!(
        (simulator.held[2] + 0.80).abs() < 0.01,
        "{:?}",
        simulator.held
    );
    for _ in 0..200 {
        simulator.step(&[0.0, 0.0, -0.8], 0.002);
    }
    assert!(simulator.positions[2] > 0.1);
}

#[test]
fn stops_are_never_passed() {
    let mut simulator = arm();
    simulator.speeds = vec![4.0, 5.0, 6.0];
    let mut most = [0.0_f64; 3];
    for _ in 0..2000 {
        let before = simulator.speeds.clone();
        simulator.step(&[15.0, 30.0, 15.0], 0.005);
        // The accelerations hold what friction and the stops have added.
        for (i, before) in before.iter().enumerate() {
            let expected = before + 0.005 * simulator.accelerations[i];
            assert!((simulator.speeds[i] - expected).abs() < 1e-9);
        }
        for (i, most) in most.iter_mut().enumerate() {
            *most = most.max(simulator.positions[i] - simulator.stops[i][1]);
        }
    }
    assert!(most.iter().all(|&m| m < 1e-6), "{most:?}");
    assert!(
        simulator.speeds.iter().all(|v| v.abs() < 1e-6),
        "{:?}",
        simulator.speeds
    );
    // The stop of the elbow takes what the motor gives, and holds the weight.
    assert!(simulator.held[2] < -10.0);
}

#[test]
fn a_spring_alone_sags_by_weight_over_stiffness() {
    let robot = Robot::read(models::ARM).unwrap();
    let servos: Vec<_> = robot
        .moving()
        .map(|joint| Servo::new(joint, 100.0, 8.0))
        .collect();
    let wanted = [0.3, 1.0, 0.4];
    for compensated in [false, true] {
        let mut simulator = arm();
        simulator.friction.fill(0.0);
        simulator.rotor.fill(0.05);
        let mut gravity = [0.0; 3];
        for _ in 0..3000 {
            let still = [0.0; 3];
            let mechanism = &mut simulator.mechanism;
            mechanism.torques(&simulator.positions, &still, &still, &mut gravity);
            let extra = if compensated { gravity } else { still };
            let torques: Vec<_> = (0..3)
                .map(|i| {
                    servos[i].torque(
                        wanted[i],
                        simulator.positions[i],
                        simulator.speeds[i],
                        extra[i],
                    )
                })
                .collect();
            simulator.step(&torques, 0.002);
        }
        for i in 0..3 {
            let error = wanted[i] - simulator.positions[i];
            let expected = if compensated { 0.0 } else { gravity[i] / 100.0 };
            assert!((error - expected).abs() < 1e-6, "{i}: {error} {expected}");
        }
    }
}

/// The largest values that the pages allow, and wilder ones.
#[test]
fn nothing_explodes() {
    let robot = Robot::read(models::ARM).unwrap();
    for stiffness in [0.0, 30.0, 400.0] {
        for damping in [0.0, 20.0] {
            for rotor in [0.0, 0.05] {
                for dt in [0.0005, 0.02, 0.1] {
                    let servos: Vec<_> = robot
                        .moving()
                        .map(|j| Servo::new(j, stiffness, damping))
                        .collect();
                    let mut simulator = arm();
                    simulator.rotor.fill(rotor);
                    for step in 0..2000 {
                        let wanted = if step / 100 % 2 == 0 { 1.5 } else { -1.5 };
                        let torques: Vec<_> = (0..3)
                            .map(|i| {
                                servos[i].torque(
                                    wanted,
                                    simulator.positions[i],
                                    simulator.speeds[i],
                                    0.0,
                                )
                            })
                            .collect();
                        simulator.step(&torques, dt);
                        for i in 0..3 {
                            let [low, high] = simulator.stops[i];
                            let at = simulator.positions[i];
                            assert!(
                                at > low - 0.05 && at < high + 0.05,
                                "{stiffness} {damping} {rotor} {dt} {at}"
                            );
                            assert!(
                                simulator.speeds[i].abs() < 2000.0,
                                "{:?} {stiffness} {damping} {rotor} {dt}",
                                simulator.speeds
                            );
                        }
                    }
                }
            }
        }
    }
}
