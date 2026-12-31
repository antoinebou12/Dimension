//! Joints with known answers, in every rigid body solver.

use physics::{Drive, Path, PhysicsConfig, PhysicsWorld, PoseDrive, SolverKind, Spring};
use std::f32::consts::TAU;

const DT: f32 = 1.0 / 60.0;
const G: f32 = 9.81;
const X: [f32; 3] = [1.0, 0.0, 0.0];
const Y: [f32; 3] = [0.0, 1.0, 0.0];
const Z: [f32; 3] = [0.0, 0.0, 1.0];

fn world(kind: SolverKind) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.state.config = PhysicsConfig::default().with_solver(kind);
    w.state.config.sleep_threshold = 0.0;
    w
}

fn run(world: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

#[track_caller]
fn near(got: f32, want: f32, tolerance: f32) {
    assert!((got - want).abs() <= tolerance, "got {got}, want {want}");
}

fn place(w: &PhysicsWorld, joint: usize) -> [f32; 6] {
    w.joints()[joint].position(&w.state.rigid_bodies)
}

fn a_slider_drops_onto_its_limit_and_feels_the_weight(kind: SolverKind) {
    let mut w = world(kind);
    let rail = w.add_anchor([0.0; 3]);
    let cart = w.add_box([0.3, 0.0, 0.0], [0.1, 0.2, 0.1], 2.0);
    let j = w.joint(cart, rail, [0.3, 0.0, 0.0], Y).slider();
    let j = w.add_joint(j.with_limits(-1.5, 1.0));
    run(&mut w, 0.4);
    near(place(&w, j)[0], -0.5 * G * 0.16, 0.05);
    run(&mut w, 3.0);
    let p = place(&w, j);
    near(p[0], -1.5, 2e-3);
    assert!(p[1..].iter().all(|c| c.abs() < 2e-3), "{p:?}");
    near(w.joints()[j].force()[1], 2.0 * G, 0.2);
    w.joint_mut(j).drive(Drive::Speed {
        target: 0.5,
        max: 100.0,
    });
    run(&mut w, 1.0);
    near(place(&w, j)[0], -1.0, 0.02);
    near(w.joints()[j].speed(&w.state.rigid_bodies), 0.5, 0.01);
}

fn a_hinge_motor_reaches_its_speed_and_respects_its_torque(kind: SolverKind) {
    for (torque, want) in [(100.0, 3.0), (0.1, 0.4)] {
        let mut w = world(kind);
        w.state.config.gravity = [0.0; 3];
        let base = w.add_anchor([0.0; 3]);
        // Moment of inertia: 0.5 kg·m².
        let rotor = w.add_box([0.0, 1.0, 0.0], [0.5; 3], 3.0);
        let j = w.joint(rotor, base, [0.0, 1.0, 0.0], Y).hinge();
        w.add_joint(j.with_motor(3.0, torque));
        run(&mut w, 2.0);
        near(w.state.rigid_bodies[rotor].omega[1], want, 0.02);
    }
}

fn a_servo_lifts_an_arm_and_sags_by_the_load(kind: SolverKind) {
    let mut w = world(kind);
    let post = w.add_anchor([0.0; 3]);
    let arm = w.add_box([0.5, 0.0, 0.0], [0.4, 0.05, 0.05], 1.0);
    let spring = Spring::Force {
        stiffness: 200.0,
        damping: 20.0,
    };
    let j = w.joint(arm, post, [0.0; 3], Z).hinge();
    let j = w.add_joint(j.with_servo(0.6, spring, 1000.0));
    run(&mut w, 4.0);
    let twist = place(&w, j)[3];
    // The spring holds the weight on its lever arm.
    near(200.0 * (0.6 - twist), 0.5 * G * twist.cos(), 0.15);
    // A weak motor cannot lift it at all.
    w.joint_mut(j).drive(Drive::Position {
        target: 0.6,
        spring,
        max: 1.0,
    });
    let lowest = (0..90).map(|_| {
        w.step(DT);
        place(&w, j)[3]
    });
    let lowest = lowest.fold(0.0, f32::min);
    assert!(lowest < -1.5, "{lowest}");
}

fn a_tuned_spring_swings_at_its_frequency(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.state.config.substeps = 16;
    let wall = w.add_anchor([0.0; 3]);
    let mass = w.add_sphere([1.0, 0.0, 0.0], 0.1, 3.0);
    let spring = Spring::Tuned {
        hertz: 1.0,
        ratio: 0.0,
    };
    let j = w.joint(mass, wall, [1.0, 0.0, 0.0], X).slider();
    let j = w.add_joint(j.with_servo(0.0, spring, f32::INFINITY));
    w.state.rigid_bodies[mass].x[0] = 1.3;
    run(&mut w, 0.5);
    near(place(&w, j)[0], -0.3, 0.03);
}

fn a_locked_joint_holds_like_glue_until_it_breaks(kind: SolverKind) {
    let mut w = world(kind);
    let wall = w.add_anchor([0.0; 3]);
    let shelf = w.add_box([0.5, 0.0, 0.0], [0.5, 0.05, 0.2], 2.0);
    let j = w.joint(shelf, wall, [0.0; 3], X);
    let j = w.add_joint(j.with_strength(1e4, 15.0));
    run(&mut w, 2.0);
    let p = place(&w, j);
    assert!(p.iter().all(|c| c.abs() < 3e-3), "{p:?}");
    near(length(w.joints()[j].torque()), 0.5 * 2.0 * G, 0.3);
    // A second one on top is too much.
    w.add_box([0.7, 0.2, 0.0], [0.1; 3], 3.0);
    run(&mut w, 1.0);
    assert!(w.joints()[j].disabled);
}

fn a_cone_and_a_twist_limit_hold(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [6.0, -4.0, 3.0];
    let hook = w.add_anchor([0.0; 3]);
    let arm = w.add_capsule([0.0, -0.5, 0.0], 0.1, 0.3, 1.0);
    let j = w.joint(arm, hook, [0.0; 3], [0.0, -1.0, 0.0]);
    let j = w.add_joint(j.swing_twist([0.5, 0.5], [-0.3, 0.2]));
    w.state.rigid_bodies[arm].omega = [0.0, 6.0, 0.0];
    let mut widest = 0.0_f32;
    for step in 0..300 {
        w.step(DT);
        let down = w.state.rigid_bodies[arm].to_world([0.0, 0.5 - 1.0, 0.0]);
        let center = w.state.rigid_bodies[arm].x;
        let axis = [0, 1, 2].map(|k| (down[k] - center[k]) / 0.5);
        let swing = (-axis[1]).clamp(-1.0, 1.0).acos();
        let twist = place(&w, j)[3];
        assert!(
            swing < 0.52 && (-0.32..0.22).contains(&twist),
            "step {step}: swing {swing}, twist {twist}"
        );
        widest = widest.max(swing);
    }
    assert!(widest > 0.48, "it never reached the cone: {widest}");
}

fn an_oval_cone_is_wider_one_way(kind: SolverKind) {
    for (pull, want) in [([20.0, -1.0, 0.0], 0.9), ([0.0, -1.0, 20.0], 0.3)] {
        let mut w = world(kind);
        w.state.config.gravity = pull;
        let hook = w.add_anchor([0.0; 3]);
        let arm = w.add_box([0.0, -0.5, 0.0], [0.1, 0.4, 0.1], 1.0);
        let j = w.joint(arm, hook, [0.0; 3], [0.0, -1.0, 0.0]);
        // Both frames look down, so the swing about y and z moves the arm along z or y of the
        // frame. Ask the joint which one is which.
        let y = {
            let q = j.frame_b.q;
            [
                2.0 * (q[1] * q[2] - q[0] * q[3]),
                1.0 - 2.0 * (q[1] * q[1] + q[3] * q[3]),
                2.0 * (q[2] * q[3] + q[0] * q[1]),
            ]
        };
        let along_x_is_y = y[0].abs() > 0.5;
        let swing = if along_x_is_y { [0.3, 0.9] } else { [0.9, 0.3] };
        w.add_joint(j.swing_twist(swing, [-0.1, 0.1]));
        for _ in 0..300 {
            w.step(DT);
            let b = &mut w.state.rigid_bodies[arm];
            (b.v, b.omega) = (b.v.map(|c| c * 0.95), b.omega.map(|c| c * 0.95));
        }
        let x = w.state.rigid_bodies[arm].x;
        near(x[0].hypot(x[2]).atan2(-x[1]), want, 0.03);
    }
}

fn a_rope_is_slack_and_then_holds(kind: SolverKind) {
    let mut w = world(kind);
    let hook = w.add_anchor([0.0; 3]);
    let ball = w.add_sphere([0.0, -0.5, 0.0], 0.1, 1.0);
    w.add_rope([ball, hook], [[0.0, -0.5, 0.0], [0.0; 3]], [0.0, 1.5], None);
    run(&mut w, 0.25);
    near(
        w.state.rigid_bodies[ball].x[1],
        -0.5 - 0.5 * G * 0.0625,
        0.03,
    );
    run(&mut w, 3.0);
    near(w.state.rigid_bodies[ball].x[1], -1.5, 5e-3);
}

fn a_pulley_accelerates_as_atwood_said(kind: SolverKind) {
    let mut w = world(kind);
    let light = w.add_sphere([-1.0, 0.0, 0.0], 0.1, 1.0);
    let heavy = w.add_sphere([1.0, 0.0, 0.0], 0.1, 3.0);
    let on = [[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let over = [[-1.0, 5.0, 0.0], [1.0, 5.0, 0.0]];
    let j = w.add_pulley([light, heavy], on, over, 1.0);
    run(&mut w, 0.5);
    let a = G * (3.0 - 1.0) / 4.0;
    near(w.state.rigid_bodies[light].v[1], 0.5 * a, 0.03);
    near(w.state.rigid_bodies[heavy].v[1], -0.5 * a, 0.03);
    near(length(w.joints()[j].force()), G + a, 0.3);
}

fn gears_and_a_rack_keep_their_ratio(kind: SolverKind) {
    let mut w = world(kind);
    let frame = w.add_anchor([0.0; 3]);
    let small = w.add_cylinder([0.0; 3], [0.2, 0.2], 0.05, 1.0);
    let large = w.add_cylinder([0.8, 0.0, 0.0], [0.6, 0.6], 0.05, 5.0);
    let rack = w.add_box([0.8, 0.0, 0.65], [2.0, 0.05, 0.05], 2.0);
    let motor = w.joint(small, frame, [0.0; 3], Y).hinge();
    w.add_joint(motor.with_motor(3.0, 500.0));
    let axle = w.joint(large, frame, [0.8, 0.0, 0.0], Y).hinge();
    w.add_joint(axle);
    let slide = w.joint(rack, frame, [0.8, 0.0, 0.65], X).slider();
    let slide = w.add_joint(slide);
    w.add_gear([small, large], [Y, Y], 0.2 / 0.6);
    w.add_rack([large, rack], Y, X, 0.6);
    run(&mut w, 3.0);
    let b = &w.state.rigid_bodies;
    near(b[small].omega[1], 3.0, 0.02);
    near(b[large].omega[1], -1.0, 0.02);
    near(b[rack].v[0], -0.6, 0.01);
    // The position counts too, so slip does not add up.
    let turned = -place(&w, slide)[0] / 0.6;
    assert!((turned - 3.0).abs() < 0.25, "{turned}");
}

fn a_cart_rides_a_loop_without_leaving_the_rail(kind: SolverKind) {
    let ring: Vec<[f32; 3]> = (0..24)
        .map(|i| (i as f32 / 24.0 * TAU).sin_cos())
        .map(|(s, c)| [2.0 * s, 2.0 - 2.0 * c, 0.0])
        .collect();
    let mut w = world(kind);
    w.state.config.substeps = 8;
    let track = w.add_anchor([0.0; 3]);
    let cart = w.add_box([0.0; 3], [0.1, 0.05, 0.05], 1.0);
    let path = Path::new(&ring, true).unwrap();
    let j = w.joint(cart, track, [0.0; 3], X);
    let j = w.add_joint(j.along(path, &w.state.rigid_bodies));
    // Enough for the whole loop: v² > 4 g r.
    let speed = (4.0 * G * 2.0 + 9.0_f32).sqrt();
    w.state.rigid_bodies[cart].v = [speed, 0.0, 0.0];
    w.state.rigid_bodies[cart].omega = [0.0, 0.0, speed / 2.0];
    let mut top = 0.0_f32;
    for step in 0..240 {
        w.step(DT);
        let x = w.state.rigid_bodies[cart].x;
        let r = x[0].hypot(x[1] - 2.0);
        assert!((r - 2.0).abs() < 0.02 && x[2].abs() < 1e-3, "{step}: {x:?}");
        let p = place(&w, j);
        assert!(p[1..].iter().all(|c| c.abs() < 0.05), "{step}: {p:?}");
        top = top.max(x[1]);
    }
    assert!(top > 3.95, "it did not get over the top: {top}");
}

fn a_wheel_rolls_and_its_suspension_carries_the_car(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let car = w.add_box([0.0, 0.7, 0.0], [1.0, 0.15, 0.5], 40.0);
    let mut joints = Vec::new();
    for (x, z) in [(-0.8, -0.6), (-0.8, 0.6), (0.8, -0.6), (0.8, 0.6)] {
        let at = [x, 0.4, z];
        let wheel = w.add_sphere(at, 0.3, 3.0);
        let spring = Spring::Force {
            stiffness: 2000.0,
            damping: 300.0,
        };
        let j = w.joint(wheel, car, at, Z).wheel(0.2, spring);
        joints.push(w.add_joint(j));
    }
    run(&mut w, 3.0);
    let sag = 40.0 * G / 4.0 / 2000.0;
    for &j in &joints {
        near(place(&w, j)[1], sag, 0.01);
    }
    for &j in &joints {
        w.joint_mut(j).drive(Drive::Speed {
            target: -4.0,
            max: 60.0,
        });
    }
    run(&mut w, 3.0);
    let car = &w.state.rigid_bodies[car];
    near(car.v[0], 1.2, 0.05);
    assert!(car.v[2].abs() < 0.05 && (car.x[1] - 0.7).abs() < 0.15);
}

fn a_pose_drive_turns_a_ball_joint_to_its_target(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    let base = w.add_anchor([0.0; 3]);
    let head = w.add_box([0.0, 0.3, 0.0], [0.1, 0.2, 0.15], 2.0);
    let mut j = w.joint(head, base, [0.0; 3], X).ball();
    // 1 rad about a slanted axis.
    let (s, c) = 0.5_f32.sin_cos();
    let target = [c, s * 0.6, 0.0, s * 0.8];
    j.drive_pose(Some(PoseDrive {
        target,
        spring: Spring::Tuned {
            hertz: 3.0,
            ratio: 1.0,
        },
        max: 200.0,
    }));
    w.add_joint(j);
    run(&mut w, 2.0);
    let q = w.state.rigid_bodies[head].q;
    let same: f32 = q.iter().zip(&target).map(|(a, b)| a * b).sum();
    assert!(same.abs() > 0.9999, "{q:?}");
}

macro_rules! with_every_solver {
    ($($scene:ident,)*) => {
        with_every_solver!(@module soft_step, SoftStep, $($scene,)*);
        with_every_solver!(@module xpbd, Xpbd, $($scene,)*);
        with_every_solver!(@module avbd, Avbd, $($scene,)*);
    };
    (@module $name:ident, $kind:ident, $($scene:ident,)*) => {
        mod $name {
            $(
                #[test]
                fn $scene() {
                    super::$scene(physics::SolverKind::$kind);
                }
            )*
        }
    };
}

with_every_solver! {
    a_slider_drops_onto_its_limit_and_feels_the_weight,
    a_hinge_motor_reaches_its_speed_and_respects_its_torque,
    a_servo_lifts_an_arm_and_sags_by_the_load,
    a_tuned_spring_swings_at_its_frequency,
    a_locked_joint_holds_like_glue_until_it_breaks,
    a_cone_and_a_twist_limit_hold,
    an_oval_cone_is_wider_one_way,
    a_rope_is_slack_and_then_holds,
    a_pulley_accelerates_as_atwood_said,
    gears_and_a_rack_keep_their_ratio,
    a_cart_rides_a_loop_without_leaving_the_rail,
    a_wheel_rolls_and_its_suspension_carries_the_car,
    a_pose_drive_turns_a_ball_joint_to_its_target,
}
