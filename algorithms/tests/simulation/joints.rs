use algorithms::simulation::joints::*;
use std::f64::consts::PI;

const FRAME: f64 = 1.0 / 60.0;
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const X: [f64; 3] = [1.0, 0.0, 0.0];
const FREE: [f64; 2] = [-PI, PI];

fn hinge(limits: [f64; 2], motor: Motor) -> Kind {
    Kind::Hinge { limits, motor }
}

/// A rod that hangs from a wall at the origin and points along x at the start.
fn rod(kind: Kind) -> Machine {
    let mut machine = Machine::default();
    machine.add(Body::fixed([0.0; 3]));
    machine.add(Body::cuboid([0.5, 0.0, 0.0], [0.5, 0.05, 0.05], 2.0));
    machine.connect([0, 1], kind, [0.0; 3], Z);
    machine
}

/// Boxes in a row, each connected to the one before, without a wall.
fn free_chain(kinds: &[Kind]) -> Machine {
    let mut machine = Machine {
        gravity: [0.0; 3],
        ..Machine::default()
    };
    let at = |i: usize| [0.5 * i as f64, 0.1 * (i % 2) as f64, 0.0];
    for i in 0..=kinds.len() {
        machine.add(Body::cuboid(at(i), [0.2, 0.05, 0.1], 1.0 + i as f64));
    }
    for (i, kind) in kinds.iter().enumerate() {
        let point = [0.5 * i as f64 + 0.25, 0.0, 0.05];
        machine.connect([i, i + 1], *kind, point, [1.0, 2.0, -0.5]);
    }
    machine
}

/// Sum of mass × velocity, and the angular momentum around the origin.
fn momentum(machine: &Machine) -> [f64; 6] {
    let mut sum = [0.0; 6];
    for body in &machine.bodies {
        let (m, x, v) = (1.0 / body.inverse_mass, body.position, body.velocity);
        let own = body.angular_momentum();
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            sum[k] += m * v[k];
            sum[3 + k] += m * (x[i] * v[j] - x[j] * v[i]) + own[k];
        }
    }
    sum
}

#[test]
fn a_small_swing_takes_the_time_from_the_book() {
    let mut machine = rod(hinge(FREE, Motor::Off));
    // Hang straight down, and start with a small push.
    machine.bodies[1].position = [0.0, -0.5, 0.0];
    let half = 0.5_f64.sqrt();
    machine.bodies[1].orientation = [half, 0.0, 0.0, -half];
    machine.bodies[1].spin = [0.0, 0.0, 0.1];
    machine.bodies[1].velocity = [0.05, 0.0, 0.0];
    let mut crossings = Vec::new();
    let mut before = 0.0;
    for i in 1..=600 {
        machine.step(0.01);
        let x = machine.bodies[1].position[0];
        if before < 0.0 && x >= 0.0 {
            crossings.push(0.01 * (i as f64 - x / (x - before)));
        }
        before = x;
    }
    // T = 2π √(I / (m g d)), with the moment of inertia around the hinge.
    let inertia: f64 = 2.0 * ((1.0 + 0.01) / 12.0 + 0.25);
    let expected = 2.0 * PI * (inertia / (2.0 * 9.81 * 0.5)).sqrt();
    let period = crossings[1] - crossings[0];
    assert!(
        (period / expected - 1.0).abs() < 1e-3,
        "{period} {expected}"
    );
}

#[test]
fn small_steps_keep_the_energy_of_a_pendulum() {
    let lost = |substeps| {
        let mut machine = rod(hinge(FREE, Motor::Off));
        machine.substeps = substeps;
        let start = machine.energy();
        // From the side down to the lowest point, half a meter of height turns into motion.
        let swing = 2.0 * 9.81 * 0.5;
        for _ in 0..240 {
            machine.step(FRAME);
            assert!(
                machine.energy() < start + 1e-3 * swing,
                "energy from nothing"
            );
        }
        assert!(machine.largest_error() < 1e-5);
        (start - machine.energy()) / swing
    };
    // Twice as many small steps lose half as much.
    let (few, many) = (lost(20), lost(40));
    assert!(many < 0.05, "{many}");
    assert!((1.8..2.2).contains(&(few / many)), "{few} {many}");
}

#[test]
fn a_long_chain_stays_together() {
    let worst = |substeps| {
        let mut machine = Machine {
            substeps,
            ..Machine::default()
        };
        machine.add(Body::fixed([0.0; 3]));
        for i in 0..12 {
            let start = [0.2 * i as f64, 0.0, 0.0];
            let middle = [start[0] + 0.1, 0.0, 0.0];
            machine.add(Body::cuboid(middle, [0.09, 0.02, 0.02], 0.2));
            machine.connect([i, i + 1], Kind::Ball { cone: PI }, start, X);
        }
        let mut worst: f64 = 0.0;
        for _ in 0..600 {
            machine.step(FRAME);
            worst = worst.max(machine.largest_error());
        }
        worst
    };
    let (few, many) = (worst(10), worst(40));
    assert!(many < 0.004, "{many}");
    // The error falls with the square of the number of small steps.
    assert!(few > 8.0 * many, "{few} {many}");
}

#[test]
fn without_gravity_the_momentum_stays() {
    let mut machine = free_chain(&[
        Kind::Fixed,
        Kind::Ball { cone: 0.4 },
        hinge(
            [-0.5, 0.5],
            Motor::Speed {
                speed: 2.0,
                strength: 0.1,
            },
        ),
        Kind::Slider {
            limits: [-0.1, 0.1],
            motor: Motor::Spring {
                target: 0.05,
                stiffness: 100.0,
                damping: 1.0,
            },
        },
        hinge(FREE, Motor::Off),
    ]);
    machine.bodies[0].velocity = [0.3, -0.6, 0.2];
    machine.bodies[2].spin = [2.0, 1.0, -3.0];
    machine.bodies[4].velocity = [-0.5, 0.4, 0.1];
    // The first step makes the speeds fit the joints. That keeps the momentum, too.
    let start = momentum(&machine);
    for _ in 0..300 {
        machine.step(FRAME);
    }
    for (now, before) in momentum(&machine).into_iter().zip(start) {
        assert!((now - before).abs() < 2e-2, "{now} {before}");
    }
    assert!(machine.largest_error() < 1e-3);
}

#[test]
fn limits_are_kept() {
    let mut machine = rod(hinge([-0.6, 0.2], Motor::Off));
    let mut lowest: f64 = 0.0;
    for _ in 0..300 {
        machine.step(FRAME);
        lowest = lowest.min(machine.reading(0));
    }
    assert!((lowest + 0.6).abs() < 1e-3, "{lowest}");
    assert!((machine.reading(0) + 0.6).abs() < 1e-4);

    // The axis of the ball joint points along the rod, so it leaves the cone when the rod falls.
    let mut machine = Machine::default();
    machine.add(Body::fixed([0.0; 3]));
    machine.add(Body::cuboid([0.5, 0.0, 0.0], [0.5, 0.05, 0.05], 2.0));
    machine.connect([0, 1], Kind::Ball { cone: 0.5 }, [0.0; 3], X);
    for _ in 0..300 {
        machine.step(FRAME);
        assert!(machine.reading(0) < 0.5 + 1e-3);
    }
    assert!((machine.reading(0) - 0.5).abs() < 1e-3);

    // A drawer that slides down until it hits the stop.
    let mut machine = Machine::default();
    machine.add(Body::fixed([0.0; 3]));
    machine.add(Body::cuboid([0.0, -0.2, 0.0], [0.1; 3], 1.0));
    let kind = Kind::Slider {
        limits: [-0.1, 0.3],
        motor: Motor::Off,
    };
    machine.connect([0, 1], kind, [0.0; 3], [0.0, -1.0, 0.0]);
    machine.step(0.1);
    assert!((machine.reading(0) - 0.049).abs() < 3e-3);
    (0..60).for_each(|_| machine.step(FRAME));
    assert!((machine.reading(0) - 0.3).abs() < 1e-4);
}

#[test]
fn a_fixed_joint_makes_one_body_of_two() {
    let mut machine = free_chain(&[Kind::Fixed]);
    machine.bodies[1].spin = [0.0, 4.0, 1.0];
    let between = |m: &Machine| m.bodies[0].to_local(m.bodies[1].position);
    let start = between(&machine);
    for _ in 0..120 {
        machine.step(FRAME);
    }
    let end = between(&machine);
    for k in 0..3 {
        assert!((end[k] - start[k]).abs() < 1e-3, "{end:?} {start:?}");
    }
    assert!(machine.reading(0) < 1e-3);
}

#[test]
fn motors_reach_their_speed_and_springs_their_place() {
    let speed = Motor::Speed {
        speed: 3.0,
        strength: 100.0,
    };
    let mut machine = rod(hinge(FREE, speed));
    (0..60).for_each(|_| machine.step(FRAME));
    let spin = machine.bodies[1].spin[2];
    assert!((spin - 3.0).abs() < 0.06, "{spin}");

    // This motor can not lift the rod, which needs m g d = 9.81 N m.
    let weak = Motor::Speed {
        speed: 3.0,
        strength: 5.0,
    };
    let mut machine = rod(hinge(FREE, weak));
    machine.drag = 1.0;
    (0..1200).for_each(|_| machine.step(FRAME));
    // It holds the rod where sin(angle from the lowest point) is 5 / 9.81.
    let angle = machine.reading(0) + PI / 2.0;
    assert!((angle.sin() - 5.0 / 9.81).abs() < 0.01, "{angle}");

    // A box on a spring sinks by m g / k.
    let mut machine = Machine::default();
    machine.add(Body::fixed([0.0; 3]));
    machine.add(Body::cuboid([0.0, 0.5, 0.0], [0.1; 3], 2.0));
    let spring = Motor::Spring {
        target: 0.0,
        stiffness: 400.0,
        damping: 20.0,
    };
    let kind = Kind::Slider {
        limits: [-1.0, 1.0],
        motor: spring,
    };
    machine.connect([0, 1], kind, [0.0, 0.5, 0.0], [0.0, 1.0, 0.0]);
    (0..300).for_each(|_| machine.step(FRAME));
    let expected = -2.0 * 9.81 / 400.0;
    assert!((machine.reading(0) - expected).abs() < 1e-5);
}

#[test]
fn the_crank_moves_the_piston_as_geometry_says() {
    let (crank, rod) = (0.3, 1.0);
    let mut machine = Machine::default();
    let frame = machine.add(Body::fixed([0.0; 3]));
    let wheel = machine.add(Body::ball([0.0; 3], 0.3, 3.0));
    let middle = [crank + 0.5 * rod, 0.0, 0.0];
    let bar = machine.add(Body::cuboid(middle, [0.5 * rod, 0.03, 0.03], 0.5));
    let end = [crank + rod, 0.0, 0.0];
    let piston = machine.add(Body::cuboid(end, [0.1; 3], 1.0));
    let motor = Motor::Speed {
        speed: 5.0,
        strength: 200.0,
    };
    machine.connect([frame, wheel], hinge(FREE, motor), [0.0; 3], Z);
    machine.connect([wheel, bar], hinge(FREE, Motor::Off), [crank, 0.0, 0.0], Z);
    machine.connect([bar, piston], hinge(FREE, Motor::Off), end, Z);
    let slider = Kind::Slider {
        limits: [-9.0, 9.0],
        motor: Motor::Off,
    };
    machine.connect([frame, piston], slider, end, X);
    for _ in 0..240 {
        machine.step(FRAME);
        let angle = machine.reading(0);
        let expected = crank * angle.cos() + (rod * rod - (crank * angle.sin()).powi(2)).sqrt();
        let place = machine.bodies[piston].position;
        assert!(
            (place[0] - expected).abs() < 1e-3,
            "{} {expected}",
            place[0]
        );
        assert!(place[1].abs() < 1e-3 && place[2].abs() < 1e-9);
    }
}

#[test]
fn a_hand_pulls_a_body_to_its_target() {
    let mut machine = Machine {
        drag: 5.0,
        ..Machine::default()
    };
    machine.add(Body::ball([0.0; 3], 0.1, 1.0));
    machine.hand = Some(Hand {
        body: 0,
        point: [0.0, 0.1, 0.0],
        target: [0.5, 1.0, 0.0],
        stiffness: 500.0,
    });
    (0..300).for_each(|_| machine.step(FRAME));
    // The ball hangs below the hand, and the spring of the hand gives way by m g / k.
    let [x, y, _] = machine.bodies[0].position;
    assert!((x - 0.5).abs() < 1e-3);
    assert!((y - (1.0 - 0.1 - 9.81 / 500.0)).abs() < 1e-3, "{y}");
}
