//! Bodies of a machine that touch each other and the floor.

use algorithms::simulation::joints::*;
use std::f64::consts::PI;

const FRAME: f64 = 1.0 / 60.0;
const X: [f64; 3] = [1.0, 0.0, 0.0];
const LOOSE: Kind = Kind::Ball { cone: PI };

fn run(machine: &mut Machine, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        machine.step(FRAME);
    }
}

#[test]
fn rods_pass_through_each_other_until_they_feel_each_other() {
    let falls_to = |self_collision| {
        let mut machine = Machine {
            self_collision,
            ..Machine::default()
        };
        let mut below = Body::rod([[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]], 0.1, 1.0);
        (below.inverse_mass, below.inverse_inertia) = (0.0, [0.0; 3]);
        machine.add(below);
        machine.add(Body::rod([[0.0, 1.0, -1.0], [0.0, 1.0, 1.0]], 0.1, 1.0));
        run(&mut machine, 2.0);
        machine.bodies[1].position[1]
    };
    assert!(falls_to(false) < -10.0);
    // It lies on the other rod: both radii above its middle.
    assert!((falls_to(true) - 0.2).abs() < 1e-3, "{}", falls_to(true));
}

/// A chain that falls on the floor and coils up there.
fn coil(self_collision: bool) -> Machine {
    let mut machine = Machine {
        self_collision,
        floor: Some(0.0),
        drag: 0.5,
        ..Machine::default()
    };
    let mut last = None;
    for i in 0..16 {
        let place = |i: usize| [0.02 * (i % 2) as f64, 0.2 + 0.2 * i as f64, 0.0];
        let ends = [place(i), place(i + 1)];
        let body = machine.add(Body::rod(ends, 0.05, 0.2));
        if let Some(last) = last {
            machine.connect([last, body], LOOSE, ends[0], X);
        }
        last = Some(body);
    }
    machine.ignore_overlaps();
    machine
}

#[test]
fn a_falling_chain_piles_up_only_with_self_collision() {
    let deepest = |self_collision| {
        let mut machine = coil(self_collision);
        let mut deepest: f64 = 0.0;
        for _ in 0..180 {
            machine.step(FRAME);
            deepest = deepest.max(machine.deepest_overlap());
        }
        for body in &machine.bodies {
            assert!(body.position[1] > 0.04, "through the floor");
        }
        deepest
    };
    let (with, without) = (deepest(true), deepest(false));
    assert!(with < 0.02, "{with}");
    assert!(without > 0.08, "{without}");
}

#[test]
fn a_ball_starts_to_roll_as_the_book_says() {
    let mut machine = Machine {
        floor: Some(0.0),
        ..Machine::default()
    };
    machine.add(Body::ball([0.0, 0.1, 0.0], 0.1, 1.0));
    machine.bodies[0].velocity = [2.0, 0.0, 0.0];
    // First it slides, and friction slows it down.
    run(&mut machine, 0.05);
    let now = machine.bodies[0].velocity[0];
    assert!((now - (2.0 - 0.5 * 9.81 * 0.05)).abs() < 0.02, "{now}");
    // Then it rolls with 5/7 of the speed, whatever the friction is.
    run(&mut machine, 1.0);
    let ball = machine.bodies[0];
    assert!((ball.velocity[0] - 10.0 / 7.0).abs() < 1e-2, "{ball:?}");
    assert!((ball.spin[2] + ball.velocity[0] / 0.1).abs() < 0.1);
}

#[test]
fn friction_decides_how_far_a_rod_slides() {
    for friction in [0.2, 0.8] {
        let mut machine = Machine {
            floor: Some(0.0),
            friction,
            ..Machine::default()
        };
        machine.add(Body::rod([[-0.5, 0.1, 0.0], [0.5, 0.1, 0.0]], 0.1, 1.0));
        machine.bodies[0].velocity = [0.0, 0.0, 0.0];
        machine.bodies[0].velocity[0] = 2.0;
        run(&mut machine, 2.0);
        let expected = 4.0 / (2.0 * friction * 9.81);
        let way = machine.bodies[0].position[0];
        assert!((way / expected - 1.0).abs() < 0.05, "{way} {expected}");
    }
}

#[test]
fn a_crash_keeps_the_momentum() {
    let mut machine = Machine {
        gravity: [0.0; 3],
        self_collision: true,
        ..Machine::default()
    };
    machine.add(Body::rod([[-0.3, -0.5, 0.0], [-0.3, 0.5, 0.1]], 0.1, 1.0));
    machine.add(Body::rod([[0.2, 0.3, -0.5], [0.2, 0.4, 0.5]], 0.1, 2.0));
    machine.bodies[0].velocity = [3.0, 0.5, 0.0];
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
    let (start, energy) = (momentum(&machine), machine.energy());
    run(&mut machine, 1.0);
    assert!(machine.bodies[1].velocity[0] > 0.5, "no crash");
    assert!(machine.energy() < energy);
    for (now, before) in momentum(&machine).into_iter().zip(start) {
        assert!((now - before).abs() < 2e-2, "{now} {before}");
    }
}

#[test]
fn bodies_with_a_joint_and_ignored_pairs_do_not_push() {
    let mut machine = Machine {
        self_collision: true,
        ..Machine::default()
    };
    for i in 0..4 {
        machine.add(Body::ball([0.15 * i as f64, 0.0, 0.0], 0.1, 1.0));
    }
    machine.connect([0, 1], LOOSE, [0.075, 0.0, 0.0], X);
    assert_eq!(machine.pairs().len(), 5);
    assert!((machine.deepest_overlap() - 0.05).abs() < 1e-12);
    machine.ignore_overlaps();
    // The balls 1 and 2, and 2 and 3 overlapped, and only the far pairs are left.
    assert_eq!(machine.pairs(), [[0, 2], [0, 3], [1, 3]]);
    assert_eq!(machine.deepest_overlap(), 0.0);
}

#[test]
fn an_overlap_from_the_start_goes_away_slowly() {
    let mut machine = Machine {
        gravity: [0.0; 3],
        self_collision: true,
        ..Machine::default()
    };
    machine.add(Body::ball([0.0; 3], 0.1, 1.0));
    machine.add(Body::ball([0.05, 0.0, 0.0], 0.1, 1.0));
    for _ in 0..120 {
        machine.step(FRAME);
        let speed = machine.bodies[1].velocity[0];
        assert!(speed < 0.5, "{speed}");
    }
    assert_eq!(machine.deepest_overlap(), 0.0);
}
