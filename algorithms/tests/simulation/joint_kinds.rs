//! The less common joints, against the formulas of mechanical engineering.

use algorithms::simulation::joints::*;
use std::f64::consts::PI;

const FRAME: f64 = 1.0 / 60.0;
const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
const FREE: [f64; 2] = [-PI, PI];
const FAR: [f64; 2] = [-1e3, 1e3];

fn hinge(motor: Motor) -> Kind {
    Kind::Hinge {
        limits: FREE,
        motor,
    }
}

fn speed(speed: f64, strength: f64) -> Motor {
    Motor::Speed { speed, strength }
}

/// A body on a wall at the origin, without gravity.
fn on_a_wall(body: Body, kind: Kind, axis: [f64; 3]) -> Machine {
    let mut machine = Machine {
        gravity: [0.0; 3],
        ..Machine::default()
    };
    machine.add(Body::fixed([0.0; 3]));
    machine.add(body);
    machine.connect([0, 1], kind, [0.0; 3], axis);
    machine
}

#[test]
fn a_universal_joint_turns_the_second_shaft_unevenly() {
    let bend: f64 = 0.6;
    let second = [bend.cos(), bend.sin(), 0.0];
    let mut machine = Machine {
        gravity: [0.0; 3],
        ..Machine::default()
    };
    let frame = machine.add(Body::fixed([0.0; 3]));
    let a = machine.add(Body::rod([[-1.0, 0.0, 0.0], [0.0; 3]], 0.05, 1.0));
    let b = machine.add(Body::rod([[0.0; 3], second], 0.05, 1.0));
    let drive = machine.connect([frame, a], hinge(speed(3.0, 100.0)), [-1.0, 0.0, 0.0], X);
    let output = machine.connect([frame, b], hinge(Motor::Off), second, second);
    machine.connect_sides([a, b], Kind::Universal, [[0.0; 3]; 2], [X, second]);
    let (mut slowest, mut fastest) = (f64::MAX, 0.0_f64);
    let mut before = 0.0;
    for i in 0..240 {
        machine.step(FRAME);
        let (first, turned) = (machine.turned(drive), machine.turned(output));
        // tan(second) = cos(bend) · tan(first)
        let expected = (bend.cos() * first.sin()).atan2(first.cos());
        let error = (turned - expected + PI).rem_euclid(2.0 * PI) - PI;
        assert!(error.abs() < 2e-3, "{turned} {expected}");
        let pace = (turned - before) / (3.0 * FRAME);
        before = turned;
        // In the first step, the motor still speeds up.
        if i > 0 {
            (slowest, fastest) = (slowest.min(pace), fastest.max(pace));
        }
    }
    // Both shafts make the same number of turns, but the second one hurries twice in each.
    assert!((machine.turned(drive) - 12.0).abs() < 0.05);
    assert!((slowest - bend.cos()).abs() < 0.02, "{slowest}");
    assert!((fastest - 1.0 / bend.cos()).abs() < 0.02, "{fastest}");
}

#[test]
fn a_nut_falls_slowly_along_a_screw() {
    let (mass, half) = (2.0, 0.1);
    let nut = Body::cuboid([0.0; 3], [half; 3], mass);
    for lead in [0.5, -0.5] {
        let kind = Kind::Screw { lead, limits: FAR };
        let mut machine = on_a_wall(nut, kind, Y);
        machine.gravity = [0.0, -9.81, 0.0];
        (0..60).for_each(|_| machine.step(FRAME));
        // The fall also has to turn the nut, which makes the nut heavier by inertia / rise².
        let inertia = 2.0 / 3.0 * mass * half * half;
        let rise: f64 = lead / (2.0 * PI);
        let expected = -0.5 * 9.81 / (1.0 + inertia / (mass * rise * rise));
        let travel = machine.reading(0);
        assert!(
            (travel / expected - 1.0).abs() < 0.03,
            "{travel} {expected}"
        );
        assert!((travel - rise * machine.turned(0)).abs() < 1e-6);
    }
}

#[test]
fn a_screw_stops_at_its_limit() {
    let kind = Kind::Screw {
        lead: 0.2,
        limits: [0.0, 0.3],
    };
    let mut machine = on_a_wall(Body::cuboid([0.0; 3], [0.1; 3], 1.0), kind, X);
    machine.bodies[1].spin = [20.0, 0.0, 0.0];
    for _ in 0..120 {
        machine.step(FRAME);
        assert!(machine.reading(0) < 0.3 + 1e-3, "{}", machine.reading(0));
        assert!((machine.reading(0) - 0.2 * machine.turned(0) / (2.0 * PI)).abs() < 2e-3);
    }
}

#[test]
fn gears_divide_the_speed_and_multiply_the_torque() {
    let mut machine = Machine {
        gravity: [0.0; 3],
        ..Machine::default()
    };
    let frame = machine.add(Body::fixed([0.0; 3]));
    let small = machine.add(Body::new([0.0; 3], 1.0, [0.02; 3]));
    let large = machine.add(Body::new([0.4, 0.0, 0.0], 4.0, [0.5; 3]));
    let first = machine.connect([frame, small], hinge(speed(1e3, 0.4)), [0.0; 3], Z);
    let second = machine.connect([frame, large], hinge(Motor::Off), [0.4, 0.0, 0.0], Z);
    let ratio = -0.25;
    let gear = machine.mesh([first, second], ratio);
    (0..120).for_each(|_| machine.step(FRAME));
    // The motor feels the second wheel, weakened by the square of the ratio.
    let expected = 0.4 * 2.0 / (0.02 + ratio * ratio * 0.5);
    let spin = machine.bodies[small].spin[2];
    assert!((spin / expected - 1.0).abs() < 1e-3, "{spin} {expected}");
    let other = machine.bodies[large].spin[2];
    assert!((other - ratio * spin).abs() < 4e-3, "{other} {spin}");
    assert!(machine.gear_error(gear).abs() < 1e-9);
    // Several full turns are no problem.
    assert!(machine.turned(second).abs() > PI && machine.turned(first) > 4.0 * PI);
}

#[test]
fn a_rope_only_pulls_and_a_rod_also_pushes() {
    let swing = |limits| {
        let mut machine = Machine::default();
        machine.add(Body::fixed([0.0; 3]));
        machine.add(Body::ball([0.3, 0.0, 0.0], 0.05, 1.0));
        let points = [[0.0; 3], [0.3, 0.0, 0.0]];
        machine.connect_sides([0, 1], Kind::Distance { limits }, points, [X; 2]);
        machine
    };
    let mut rope = swing([0.0, 1.0]);
    rope.step(0.2);
    // The rope is loose, so the ball falls straight down.
    let [x, y, _] = rope.bodies[1].position;
    assert!(x == 0.3 && (y + 0.5 * 9.81 * 0.04).abs() < 0.02, "{x} {y}");
    for _ in 0..300 {
        rope.step(FRAME);
        assert!(rope.reading(0) < 1.0 + 1e-3);
    }
    let mut rod = swing([0.3, 0.3]);
    for _ in 0..300 {
        rod.step(FRAME);
        assert!((rod.reading(0) - 0.3).abs() < 1e-3);
    }
    assert!(rod.largest_error() < 1e-3);
}

#[test]
fn a_plane_and_a_cylinder_leave_the_right_motions() {
    // A slope of 30 degrees. Half of the gravity pulls along it.
    let normal = [-0.5, 0.75_f64.sqrt(), 0.0];
    let mut machine = on_a_wall(Body::cuboid([0.0; 3], [0.1; 3], 1.0), Kind::Plane, normal);
    machine.gravity = [0.0, -9.81, 0.0];
    machine.bodies[1].spin = normal.map(|n| 4.0 * n);
    (0..60).for_each(|_| machine.step(FRAME));
    let way = machine.reading(0);
    assert!((way / (0.25 * 9.81) - 1.0).abs() < 0.06, "{way}");
    assert!((machine.turned(0) - 4.0).abs() < 1e-2);
    assert!(machine.largest_error() < 1e-6);

    // A ring on a pole falls freely and keeps its spin, and a push to the side does nothing.
    let kind = Kind::Cylinder { limits: FAR };
    let mut machine = on_a_wall(Body::cuboid([0.0; 3], [0.1; 3], 1.0), kind, Y);
    machine.gravity = [3.0, -9.81, 0.0];
    machine.bodies[1].spin = [0.0, 4.0, 0.0];
    (0..60).for_each(|_| machine.step(FRAME));
    assert!((machine.reading(0) / (-0.5 * 9.81) - 1.0).abs() < 0.06);
    assert!((machine.turned(0) - 4.0).abs() < 1e-2);
    assert!(machine.bodies[1].position[0].abs() < 1e-3);
}

#[test]
fn a_shoulder_limits_the_cone_and_the_twist() {
    // The arm hangs down, and the middle of its cone looks to the side and down.
    let arm = Body::rod([[0.0; 3], [0.0, -0.6, 0.0]], 0.05, 1.0);
    let twist = [-0.4, 0.9];
    let kind = Kind::Shoulder { cone: 1.2, twist };
    let mut machine = Machine {
        gravity: [0.0; 3],
        ..Machine::default()
    };
    machine.add(Body::fixed([0.0; 3]));
    machine.add(arm);
    let axes = [[1.0, -1.0, 0.0], [0.0, -1.0, 0.0]];
    machine.connect_sides([0, 1], kind, [[0.0; 3]; 2], axes);
    assert!((machine.reading(0) - PI / 4.0).abs() < 1e-9);
    assert!(machine.turned(0).abs() < 1e-9);
    // Twist the arm around itself, in both directions.
    let start = machine.clone();
    for (pull, limit) in [(-6.0, twist[1]), (6.0, twist[0])] {
        machine = start.clone();
        machine.bodies[1].spin = [0.0, pull, 0.0];
        let mut reached: f64 = 0.0;
        for _ in 0..60 {
            machine.step(FRAME);
            let now = machine.turned(0);
            assert!((twist[0] - 0.01..twist[1] + 0.01).contains(&now), "{now}");
            reached = reached.max(now * limit.signum());
            assert!(machine.reading(0) < 1.2 + 1e-3);
        }
        assert!((reached - limit.abs()).abs() < 0.02, "{reached} {limit}");
    }
    // Pull it up. The cone holds it back.
    machine = start;
    machine.gravity = [-2.0, 9.81, 1.0];
    machine.drag = 1.0;
    for _ in 0..600 {
        machine.step(FRAME);
        assert!(machine.reading(0) < 1.2 + 2e-3, "{}", machine.reading(0));
    }
    assert!((machine.reading(0) - 1.2).abs() < 2e-3);
}

#[test]
fn a_rod_has_the_inertia_of_all_its_points() {
    let (radius, long, mass) = (0.3, 0.8, 2.0);
    let rod = Body::rod([[0.0; 3], [0.0, 0.0, long]], radius, mass);
    // Add up small cubes that lie inside.
    let (n, step) = (60, 0.025);
    let (mut count, mut sums) = (0.0, [0.0; 2]);
    let at = |i: i32| (f64::from(i) + 0.5) * step;
    for x in -n..n {
        for y in -n..n {
            for z in -n..n {
                let [x, y, z] = [x, y, z].map(at);
                let past = (x.abs() - 0.5 * long).max(0.0);
                if past * past + y * y + z * z <= radius * radius {
                    count += 1.0;
                    sums[0] += y * y + z * z;
                    sums[1] += x * x + y * y;
                }
            }
        }
    }
    let [around, across, other] = rod.inverse_inertia.map(|w| 1.0 / w);
    assert!((around / (mass * sums[0] / count) - 1.0).abs() < 0.01);
    assert!((across / (mass * sums[1] / count) - 1.0).abs() < 0.01);
    assert_eq!(across, other);
    // It lies along its own x axis.
    let end = rod.to_world([0.5 * long, 0.0, 0.0]);
    assert!((end[2] - long).abs() < 1e-12 && end[0].abs() < 1e-12);
}

#[test]
fn the_momentum_stays_with_every_kind() {
    let kinds = [
        Kind::Shoulder {
            cone: 0.5,
            twist: [-0.3, 0.3],
        },
        Kind::Universal,
        Kind::Cylinder {
            limits: [-0.1, 0.1],
        },
        Kind::Screw {
            lead: 0.3,
            limits: [-0.1, 0.1],
        },
        Kind::Plane,
        Kind::Distance {
            limits: [0.0, 0.05],
        },
        hinge(Motor::Off),
        hinge(Motor::Off),
    ];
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
    machine.mesh([6, 7], -2.0);
    machine.bodies[0].velocity = [0.3, -0.6, 0.2];
    machine.bodies[2].spin = [2.0, 1.0, -3.0];
    machine.bodies[8].spin = [1.0, 4.0, 0.0];
    let momentum = |machine: &Machine| {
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
    };
    let start = momentum(&machine);
    (0..300).for_each(|_| machine.step(FRAME));
    for (now, before) in momentum(&machine).into_iter().zip(start) {
        assert!((now - before).abs() < 2e-2, "{now} {before}");
    }
    assert!(machine.largest_error() < 2e-3);
    assert!(machine.gear_error(0).abs() < 1e-2);
}
