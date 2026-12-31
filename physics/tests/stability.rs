//! Strict checks that the simulation matches textbook physics and stays stable.
//!
//! Each test has a known answer: a resting height, a sliding distance, a conserved quantity.

use physics::{CollisionShape, PhysicsConfig, PhysicsWorld, RigidBody, SolverKind};

const DT: f32 = 1.0 / 60.0;

fn world(kind: SolverKind) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.state.config = PhysicsConfig::default().with_solver(kind);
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

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    length([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// Angle between the body's own Y axis and the world's.
fn tilt(b: &RigidBody) -> f32 {
    let up = b.to_world([0.0, 1.0, 0.0]);
    (up[1] - b.x[1]).clamp(-1.0, 1.0).acos()
}

fn every_shape_comes_to_rest_on_the_ground(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let ball = w.add_sphere([0.0, 1.0, 0.0], 0.5, 1.0);
    let cube = w.add_box([3.0, 1.0, 0.0], [0.5, 0.3, 0.4], 2.0);
    let pill = w.add_capsule([6.0, 1.5, 0.0], 0.3, 0.5, 1.0);
    w.state.rigid_bodies[pill] = w.state.rigid_bodies[pill].clone().with_orientation([
        0.6_f32.cos(),
        0.0,
        0.0,
        0.6_f32.sin(),
    ]);
    run(&mut w, 6.0);
    for (body, height) in [(ball, 0.5), (cube, 0.3), (pill, 0.3)] {
        let b = &w.state.rigid_bodies[body];
        assert!(
            (b.x[1] - height).abs() < 2e-3,
            "body {body} rests at {:?}",
            b.x
        );
        assert!(
            b.sleeping,
            "body {body} still moves: {:?} {:?}",
            b.v, b.omega
        );
    }
}

fn a_tall_stack_stands_still(kind: SolverKind) {
    // Computers round differently. If a tiny difference at the start grew, the stack would only
    // stand on some of them. With AVBD, one start in forty still sways by a few centimeters.
    let starts = [0.0, 1e-6, 1e-5, 3e-5, 1e-4];
    let sway: Vec<_> = starts
        .into_iter()
        .filter_map(|uneven| sway_of_a_tall_stack(kind, uneven))
        .collect();
    assert!(sway.len() < 2, "{sway:?}");
}

/// What is wrong with a stack after 10 s, if anything.
fn sway_of_a_tall_stack(kind: SolverKind, uneven: f32) -> Option<String> {
    let mut w = world(kind);
    w.add_ground(0.0);
    w.state.config.sleep_threshold = 0.0; // Sleeping would hide a slow collapse.
    // XPBD starts from zero force in every substep, so it supports fewer boxes.
    let count = if kind == SolverKind::Xpbd { 6 } else { 15 };
    let boxes: Vec<usize> = (0..count)
        .map(|i| {
            let at = i as f32;
            let (x, z) = (uneven * (1.7 * at).sin(), uneven * (2.3 * at).cos());
            w.add_box([x, 0.5 + at, z], [0.5; 3], 1.0)
        })
        .collect();
    run(&mut w, 10.0);
    let mut wrong = None;
    for (i, b) in boxes.iter().map(|&b| &w.state.rigid_bodies[b]).enumerate() {
        let far = distance(b.x, [0.0, 0.5 + i as f32, 0.0]);
        assert!(far < 0.1, "box {i} fell to {:?}", b.x);
        if far >= 0.03 || tilt(b) >= 0.01 || length(b.v) >= 0.04 {
            wrong = Some(format!("box {i} at {:?} moves at {:?}", b.x, b.v));
        }
    }
    wrong
}

fn a_pyramid_falls_asleep_and_stays_in_place(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let mut places = Vec::new();
    for row in 0..8 {
        for i in 0..8 - row {
            let x = i as f32 * 1.05 + row as f32 * 0.525;
            let at = [x, 0.5 + row as f32, 0.0];
            places.push((w.add_box(at, [0.5; 3], 1.0), at));
        }
    }
    run(&mut w, 5.0);
    for (body, at) in places {
        let b = &w.state.rigid_bodies[body];
        assert!(distance(b.x, at) < 0.03, "{at:?} moved to {:?}", b.x);
        assert!(b.sleeping, "box at {at:?} did not fall asleep");
    }
}

fn a_heavy_box_does_not_crush_a_light_one(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let light = w.add_box([0.0, 0.5, 0.0], [0.5; 3], 1.0);
    // Large mass ratios are the known weakness of XPBD.
    let mass = if kind == SolverKind::Xpbd { 5.0 } else { 100.0 };
    let heavy = w.add_box([0.0, 2.0, 0.0], [1.0; 3], mass);
    run(&mut w, 5.0);
    let (light, heavy) = (&w.state.rigid_bodies[light], &w.state.rigid_bodies[heavy]);
    assert!((light.x[1] - 0.5).abs() < 0.03, "light at {:?}", light.x);
    assert!((heavy.x[1] - 2.0).abs() < 0.08, "heavy at {:?}", heavy.x);
}

/// A box on a slope of angle `θ` slides if and only if `tan θ > μ`, with `a = g (sin θ − μ cos θ)`.
fn friction_holds_below_the_critical_angle_and_slides_above(kind: SolverKind) {
    let friction = 0.5_f32;
    for degrees in [15.0_f32, 24.0, 30.0, 40.0] {
        let angle = degrees.to_radians();
        let mut w = world(kind);
        w.state.config.contact_friction = friction;
        w.state.config.contact_restitution = 0.0;
        w.state.config.sleep_threshold = 0.0;
        let q = [(0.5 * angle).cos(), 0.0, 0.0, (0.5 * angle).sin()];
        w.add_body(RigidBody::kinematic([0.0; 3], CollisionShape::HalfSpace).with_orientation(q));
        let (sin, cos) = angle.sin_cos();
        let start = [-0.25 * sin, 0.25 * cos, 0.0];
        let body = w.add_body(
            RigidBody::new(
                start,
                1.0,
                CollisionShape::Box {
                    half_extents: [0.5, 0.25, 0.5],
                },
            )
            .with_orientation(q),
        );
        run(&mut w, 2.0);
        let moved = distance(w.state.rigid_bodies[body].x, start);
        let want = 0.5 * 9.81 * (sin - friction * cos).max(0.0) * 4.0;
        assert!(
            (moved - want).abs() < 0.01 + 0.02 * want,
            "{degrees}°: moved {moved}, want {want}"
        );
    }
}

fn a_bouncing_ball_reaches_the_predicted_height(kind: SolverKind) {
    for restitution in [0.0_f32, 0.5, 0.8, 1.0] {
        let mut w = world(kind);
        w.state.config.contact_restitution = restitution;
        w.add_ground(0.0);
        let ball = w.add_sphere([0.0, 4.5, 0.0], 0.5, 1.0);
        let (mut landed, mut top) = (false, 0.0_f32);
        for _ in 0..150 {
            w.step(DT);
            let b = &w.state.rigid_bodies[ball];
            landed |= b.x[1] < 0.6;
            if landed && b.v[1] > -0.1 {
                top = top.max(b.x[1] - 0.5);
            }
        }
        // Dropped from 4 m, a ball returns to e² of that height.
        let want = 4.0 * restitution * restitution;
        assert!(
            (top - want).abs() < 0.25,
            "e={restitution}: {top} m, want {want} m"
        );
    }
}

fn a_rolling_ball_does_not_slip(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.contact_rolling_friction = 0.0;
    w.add_ground(0.0);
    let ball = w.add_body(
        RigidBody::new([0.0, 0.5, 0.0], 1.0, CollisionShape::Sphere { radius: 0.5 })
            .with_velocity([5.0, 0.0, 0.0], [0.0; 3]),
    );
    run(&mut w, 3.0);
    let b = &w.state.rigid_bodies[ball];
    // Sliding turns into rolling at 5/7 of the starting speed.
    assert!((b.v[0] - 25.0 / 7.0).abs() < 0.05, "v = {:?}", b.v);
    assert!(
        (b.omega[2] + b.v[0] / 0.5).abs() < 0.05,
        "ω = {:?}",
        b.omega
    );
    assert!((b.x[1] - 0.5).abs() < 2e-3, "sank to {:?}", b.x);
}

fn rolling_friction_stops_a_ball(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let ball = w.add_body(
        RigidBody::new([0.0, 0.5, 0.0], 1.0, CollisionShape::Sphere { radius: 0.5 })
            .with_velocity([1.0, 0.0, 0.0], [0.0, 0.0, -2.0]),
    );
    run(&mut w, 12.0);
    assert!(w.state.rigid_bodies[ball].sleeping);
}

fn a_moving_platform_wakes_and_pushes_a_sleeping_box(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let sleeper = w.add_box([0.0, 0.5, 0.0], [0.5; 3], 1.0);
    let platform = w.add_box([-3.0, 0.51, 0.0], [0.5; 3], 0.0);
    run(&mut w, 3.0);
    assert!(w.state.rigid_bodies[sleeper].sleeping);
    w.state.rigid_bodies[platform].v = [2.0, 0.0, 0.0];
    run(&mut w, 2.0);
    let [there, pushed] = [platform, sleeper].map(|b| w.state.rigid_bodies[b].x[0]);
    assert!((there - 1.0).abs() < 1e-3, "platform at {there}");
    assert!(
        pushed - there > 0.97,
        "box at {pushed}, platform at {there}"
    );
}

fn a_fast_ball_does_not_tunnel_through_a_thin_wall(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.add_box([5.0, 0.0, 0.0], [0.01, 2.0, 2.0], 0.0);
    let ball = w.add_body(
        RigidBody::new([0.0; 3], 1.0, CollisionShape::Sphere { radius: 0.1 })
            .with_velocity([200.0, 0.0, 0.0], [0.0; 3]),
    );
    run(&mut w, 1.0);
    let x = w.state.rigid_bodies[ball].x[0];
    assert!(x < 4.9 + 1e-2, "ball ended at x = {x}");
}

fn a_pendulum_keeps_its_length_and_energy(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.sleep_threshold = 0.0;
    let pivot = w.add_sphere([0.0, 3.0, 0.0], 0.05, 0.0);
    let bob = w.add_sphere([2.0, 3.0, 0.0], 0.1, 1.0);
    w.add_ball_joint(pivot, bob, [0.0, 3.0, 0.0]);
    let energy = |w: &PhysicsWorld| w.state.kinetic_energy() + w.state.potential_energy();
    let start = energy(&w);
    for _ in 0..600 {
        w.step(DT);
        let r = distance(w.state.rigid_bodies[bob].x, [0.0, 3.0, 0.0]);
        assert!((r - 2.0).abs() < 0.01, "length {r}");
        // The swing converts 2 m · g into speed and back.
        let lost = (energy(&w) - start) / (2.0 * 9.81);
        assert!(lost < 0.01, "energy grew by {lost}");
        // Reading velocities from positions damps the swing; impulses do not.
        let limit = if kind == SolverKind::SoftStep {
            0.05
        } else {
            1.1
        };
        assert!(-lost < limit, "energy fell by {}", -lost);
    }
}

/// A ball of 300 kg swings on links of 0.3 kg each. The chain keeps its length, and the swing
/// gains nothing.
fn a_heavy_ball_does_not_stretch_a_light_chain(kind: SolverKind) {
    const LINKS: usize = 12;
    let mut w = world(kind);
    let pivot = w.add_sphere([0.0; 3], 0.05, 0.0);
    let (sin, cos) = 0.9_f32.sin_cos();
    let along = |d: f32| [d * sin, -d * cos, 0.0];
    let mut last = pivot;
    for i in 0..LINKS {
        let link = RigidBody::new(
            along(0.2 * i as f32 + 0.1),
            0.3,
            CollisionShape::Capsule {
                radius: 0.04,
                half_height: 0.06,
            },
        );
        let turn = [(0.45_f32).cos(), 0.0, 0.0, (0.45_f32).sin()];
        let link = w.add_body(link.with_orientation(turn));
        w.add_ball_joint(last, link, along(0.2 * i as f32));
        last = link;
    }
    let long = 0.2 * LINKS as f32;
    let ball = w.add_sphere(along(long + 0.4), 0.4, 300.0);
    w.add_ball_joint(last, ball, along(long));
    let energy = |w: &PhysicsWorld| w.state.kinetic_energy() + w.state.potential_energy();
    let start = energy(&w);
    for step in 0..900 {
        w.step(DT);
        let far = length(w.state.rigid_bodies[ball].x);
        assert!(far < 1.01 * (long + 0.4), "{far} m long at step {step}");
        let gap = w.joint_error();
        assert!(gap < 0.01, "a joint is open by {gap} m at step {step}");
        let gain = (energy(&w) - start) / (300.0 * 9.81 * long);
        assert!(gain < 0.01, "energy grew by {gain} at step {step}");
    }
}

/// A fixed body in the middle of a chain is let go. From then on, its two joints act on each other,
/// and the upper ones carry the ball.
fn a_chain_holds_when_its_fixed_middle_is_let_go(kind: SolverKind) {
    let mut w = world(kind);
    let link = |w: &mut PhysicsWorld, i: usize, mass: f32| {
        w.add_capsule([0.0, -0.4 * i as f32 - 0.2, 0.0], 0.04, 0.16, mass)
    };
    let mut links = vec![w.add_sphere([0.0, 0.1, 0.0], 0.05, 0.0)];
    links.extend(
        [0.3, 0.0, 0.3]
            .iter()
            .enumerate()
            .map(|(i, &m)| link(&mut w, i, m)),
    );
    links.push(w.add_sphere([0.0, -1.6, 0.0], 0.4, 300.0));
    for (i, pair) in links.windows(2).enumerate() {
        w.add_ball_joint(pair[0], pair[1], [0.0, -0.4 * i as f32, 0.0]);
    }
    for _ in 0..10 {
        w.step(DT);
    }
    let free = w.state.rigid_bodies[links[1]].clone();
    let middle = &mut w.state.rigid_bodies[links[2]];
    (middle.inv_mass, middle.inv_inertia) = (free.inv_mass, free.inv_inertia);
    middle.wake();
    for step in 0..120 {
        w.step(DT);
        let gap = w.joint_error();
        assert!(gap < 0.002, "a joint is open by {gap} m at step {step}");
    }
}

/// Four rods in a closed loop. In a plane, some of their equations repeat each other.
fn a_closed_loop_of_hinges_swings_in_its_plane(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.sleep_threshold = 0.0;
    let base = w.add_box([0.0; 3], [0.5, 0.05, 0.05], 0.0);
    let left = w.add_box([-0.5, -0.5, 0.0], [0.05, 0.5, 0.05], 1.0);
    let right = w.add_box([0.5, -0.5, 0.0], [0.05, 0.5, 0.05], 1.0);
    let low = w.add_box([0.0, -1.0, 0.0], [0.5, 0.05, 0.05], 1.0);
    for (a, b, at) in [
        (base, left, [-0.5, 0.0, 0.0]),
        (base, right, [0.5, 0.0, 0.0]),
        (left, low, [-0.5, -1.0, 0.0]),
        (right, low, [0.5, -1.0, 0.0]),
    ] {
        w.add_hinge(a, b, at, [0.0, 0.0, 1.0]);
    }
    w.state.rigid_bodies[low].v = [2.0, 0.0, 0.0];
    let mut widest = 0.0_f32;
    for step in 0..600 {
        w.step(DT);
        let gap = w.joint_error();
        assert!(gap < 0.01, "a joint is open by {gap} m at step {step}");
        for b in &w.state.rigid_bodies[1..] {
            assert!(
                b.x[2].abs() < 0.01 && length(b.v) < 4.0,
                "{:?} {:?}",
                b.x,
                b.v
            );
        }
        widest = widest.max(w.state.rigid_bodies[low].x[0]);
    }
    assert!((0.2..0.7).contains(&widest), "swung by {widest} m");
}

fn a_hinge_turns_only_about_its_axis(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [3.0, -9.81, 5.0];
    w.state.config.sleep_threshold = 0.0;
    let post = w.add_box([0.0; 3], [0.1; 3], 0.0);
    let door = w.add_box([1.0, 0.0, 0.0], [0.9, 1.0, 0.05], 5.0);
    w.add_hinge(door, post, [0.0; 3], [0.0, 1.0, 0.0]);
    for _ in 0..600 {
        w.step(DT);
        let d = &w.state.rigid_bodies[door];
        assert!(tilt(d) < 0.01, "door leans by {}", tilt(d));
        assert!(
            length(d.to_world([-1.0, 0.0, 0.0])) < 0.01,
            "door left the post"
        );
    }
}

fn hinge_limits_and_welds_hold(kind: SolverKind) {
    let mut w = world(kind);
    let wall = w.add_box([0.0; 3], [0.1; 3], 0.0);
    let flap = w.add_box([1.0, 0.0, 0.0], [0.5, 0.05, 0.5], 1.0);
    let hinge = w.add_hinge(flap, wall, [0.5, 0.0, 0.0], [0.0, 0.0, 1.0]);
    let joint = &mut w.integrator.revolute_constraints[hinge];
    *joint = joint.clone().with_limits(-0.5, 0.2);
    let shelf = w.add_box([-1.0, 0.0, 0.0], [0.5, 0.05, 0.5], 1.0);
    w.add_weld(shelf, wall, [-0.5, 0.0, 0.0]);
    run(&mut w, 4.0);
    let b = &w.state.rigid_bodies;
    assert!(
        (tilt(&b[flap]) - 0.5).abs() < 0.01,
        "flap at {}",
        tilt(&b[flap])
    );
    assert!(tilt(&b[shelf]) < 0.01, "shelf at {}", tilt(&b[shelf]));
}

fn a_motor_reaches_its_speed_and_respects_its_torque(kind: SolverKind) {
    for (torque, want) in [(100.0, 3.0), (0.1, 0.1 / 0.5 * 2.0)] {
        let mut w = world(kind);
        w.state.config.gravity = [0.0; 3];
        let base = w.add_box([0.0; 3], [0.1; 3], 0.0);
        // Moment of inertia about y: 3/3 · (0.5² + 0.5²) = 0.5 kg·m².
        let rotor = w.add_box([0.0, 1.0, 0.0], [0.5; 3], 3.0);
        w.add_hinge(rotor, base, [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
        w.add_motor(rotor, base, [0.0, 1.0, 0.0], 3.0, torque);
        run(&mut w, 2.0);
        let speed = w.state.rigid_bodies[rotor].omega[1];
        assert!(
            (speed - want).abs() < 0.02,
            "torque {torque}: {speed} rad/s, want {want}"
        );
    }
}

fn a_spring_swings_with_the_right_period(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.state.config.sleep_threshold = 0.0;
    w.state.config.substeps = 16;
    let anchor = w.add_sphere([0.0; 3], 0.1, 0.0);
    let mass = w.add_sphere([2.0, 0.0, 0.0], 0.1, 1.0);
    w.add_spring(mass, anchor, [2.0, 0.0, 0.0], [0.0; 3], 25.0, 0.0);
    w.step(DT);
    w.state.rigid_bodies[mass].x[0] = 2.3;
    // √(k/m) = 5 rad/s, so half a period is 0.628 s: from +0.3 to −0.3.
    run(&mut w, 0.628);
    let x = w.state.rigid_bodies[mass].x[0];
    assert!((x - 1.7).abs() < 0.03, "after half a period x = {x}");
}

fn an_overloaded_joint_breaks(kind: SolverKind) {
    for (limit, breaks) in [(5.0, true), (50.0, false)] {
        let mut w = world(kind);
        let hook = w.add_box([0.0, 5.0, 0.0], [0.1; 3], 0.0);
        let load = w.add_box([0.0, 4.0, 0.0], [0.2; 3], 1.0);
        let joint = w.add_weld(load, hook, [0.0, 4.5, 0.0]);
        w.integrator.revolute_constraints[joint].fracture = Some(limit);
        run(&mut w, 0.5);
        assert_eq!(w.integrator.revolute_constraints[joint].disabled, breaks);
        assert_eq!(w.state.rigid_bodies[load].x[1] < 3.5, breaks);
    }
}

fn a_free_tumbling_body_conserves_angular_momentum(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.state.config.sleep_threshold = 0.0;
    // Spinning about the middle axis is unstable, so this body flips over and over.
    let body = w.add_body(
        RigidBody::new(
            [0.0; 3],
            1.0,
            CollisionShape::Box {
                half_extents: [0.5, 0.2, 0.05],
            },
        )
        .with_velocity([0.0; 3], [0.02, 5.0, 0.01]),
    );
    let start = w.state.rigid_bodies[body].angular_momentum();
    let energy = w.state.kinetic_energy();
    let mut flipped = false;
    for _ in 0..600 {
        w.step(DT);
        let b = &w.state.rigid_bodies[body];
        flipped |= b.to_world([0.0, 1.0, 0.0])[1] < -0.9;
        let drift = distance(b.angular_momentum(), start) / length(start);
        assert!(drift < 0.15, "angular momentum drifted by {drift}");
        assert!(b.kinetic_energy() < 1.01 * energy, "energy grew");
    }
    assert!(flipped, "the body never flipped");
}

/// Splinters of a cut body can turn by several radians in one step.
fn a_fast_thin_body_gains_no_energy(kind: SolverKind) {
    for (i, half_extents) in [[0.5, 0.01, 0.02], [0.05, 0.001, 0.03], [0.3, 0.29, 0.002]]
        .into_iter()
        .enumerate()
    {
        for speed in [100.0, 500.0, 3000.0] {
            let mut w = world(kind);
            w.state.config.gravity = [0.0; 3];
            w.state.config.sleep_threshold = 0.0;
            let spin = [0.6, 0.5, 0.62].map(|part| speed * part);
            let body = RigidBody::new([0.0; 3], 0.01, CollisionShape::Box { half_extents });
            w.add_body(body.with_velocity([0.0; 3], spin));
            let start = w.state.kinetic_energy();
            for _ in 0..300 {
                w.step(DT);
                let now = w.state.kinetic_energy();
                assert!(
                    now <= 1.01 * start,
                    "shape {i} at {speed}: {start} J to {now} J"
                );
            }
        }
    }
}

fn a_collision_conserves_momentum(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.state.config.contact_restitution = 1.0;
    w.state.config.contact_friction = 0.0;
    let a = w.add_sphere([0.0; 3], 0.5, 1.0);
    let b = w.add_sphere([2.0, 0.0, 0.0], 0.5, 3.0);
    w.state.rigid_bodies[a].v = [4.0, 0.0, 0.0];
    run(&mut w, 1.0);
    let v = [a, b].map(|i| w.state.rigid_bodies[i].v[0]);
    // Elastic collision: v₁ = (m₁ − m₂)/(m₁ + m₂) v, v₂ = 2 m₁/(m₁ + m₂) v.
    assert!(
        (v[0] + 2.0).abs() < 0.01 && (v[1] - 2.0).abs() < 0.01,
        "{v:?}"
    );
}

fn a_sleeping_island_wakes_when_hit(kind: SolverKind) {
    let mut w = world(kind);
    w.add_ground(0.0);
    let bottom = w.add_box([0.0, 0.5, 0.0], [0.5; 3], 1.0);
    let top = w.add_box([0.0, 1.5, 0.0], [0.5; 3], 1.0);
    run(&mut w, 2.0);
    assert!(w.state.rigid_bodies[top].sleeping);
    w.add_body(
        RigidBody::new(
            [-4.0, 0.5, 0.0],
            5.0,
            CollisionShape::Sphere { radius: 0.4 },
        )
        .with_velocity([10.0, 0.0, 0.0], [0.0; 3]),
    );
    run(&mut w, 1.0);
    assert!(
        w.state.rigid_bodies[bottom].x[0] > 0.3,
        "the stack was not hit"
    );
}

fn a_moving_platform_carries_its_load(kind: SolverKind) {
    let mut w = world(kind);
    let platform = w.add_box([0.0; 3], [2.0, 0.1, 2.0], 0.0);
    w.state.rigid_bodies[platform].v = [1.0, 0.0, 0.0];
    let load = w.add_box([0.0, 0.35, 0.0], [0.25; 3], 1.0);
    run(&mut w, 3.0);
    let b = &w.state.rigid_bodies;
    assert!((b[platform].x[0] - 3.0).abs() < 1e-3);
    // The load slips until friction has brought it up to speed: v² / (2 μ g).
    let slip = 1.0 / (2.0 * 0.5 * 9.81);
    assert!(
        (b[load].x[0] - (3.0 - slip)).abs() < 0.01,
        "load at {:?}",
        b[load].x
    );
}

fn deep_overlap_is_resolved_gently(kind: SolverKind) {
    let mut w = world(kind);
    w.state.config.gravity = [0.0; 3];
    w.add_box([0.0; 3], [0.5; 3], 1.0);
    w.add_box([0.3, 0.1, 0.0], [0.5; 3], 1.0);
    for _ in 0..120 {
        w.step(DT);
        for b in &w.state.rigid_bodies {
            assert!(length(b.v) < 4.0, "explosive push-out: {:?}", b.v);
        }
    }
    let gap = w.state.rigid_bodies[1].x[0] - w.state.rigid_bodies[0].x[0];
    assert!(gap > 0.98, "still overlapping: {gap}");
}

fn a_crowd_of_mixed_shapes_settles_above_the_ground(kind: SolverKind) {
    // Slightly different starts, because a single pile may just be lucky.
    let awake: usize = (0..4).map(|start| crowd(kind, 0.01 * start as f32)).sum();
    assert!(
        awake < 4 * 10,
        "{awake} bodies in four piles are still awake"
    );
}

/// Drops 60 bodies and returns how many of them are still awake after 15 seconds.
fn crowd(kind: SolverKind, uneven: f32) -> usize {
    let mut w = world(kind);
    w.add_ground(0.0);
    for i in 0..60_usize {
        let at = [
            (i % 4) as f32 * 0.9 - 1.3,
            1.0 + (i / 8) as f32 * 1.1,
            ((i / 4) % 2) as f32 * 0.9 + 0.05 * (i % 3) as f32,
        ];
        let at = at.map(|v| v + uneven * (7.0 * v + i as f32).sin());
        match i % 3 {
            0 => w.add_box(at, [0.3, 0.25, 0.35], 1.0),
            1 => w.add_sphere(at, 0.3, 1.0),
            _ => w.add_capsule(at, 0.2, 0.25, 1.0),
        };
    }
    let energy = |w: &PhysicsWorld| w.state.kinetic_energy() + w.state.potential_energy();
    let mut last = energy(&w);
    for _ in 0..900 {
        w.step(DT);
        let now = energy(&w);
        // Only the push-out of overlaps may add a little; a joule is 10 cm for one body.
        assert!(now < last + 2.0, "energy jumped from {last} to {now}");
        last = now;
    }
    for (i, b) in w.state.rigid_bodies.iter().enumerate().skip(1) {
        assert!(b.x[1] > 0.19, "body {i} sank to {:?}", b.x);
    }
    w.state.rigid_bodies.iter().filter(|b| !b.sleeping).count()
}

fn the_same_scene_gives_the_same_result_twice(kind: SolverKind) {
    let run_once = || {
        let mut w = world(kind);
        w.add_ground(0.0);
        for i in 0..20 {
            let x = (i as f32 * 1.7).sin();
            w.add_box([x, 1.0 + 0.7 * i as f32, 0.3 * x], [0.3; 3], 1.0);
        }
        run(&mut w, 3.0);
        w.state
            .rigid_bodies
            .iter()
            .map(|b| (b.x, b.q))
            .collect::<Vec<_>>()
    };
    assert_eq!(run_once(), run_once());
}

fn advance_does_not_depend_on_the_frame_rate(kind: SolverKind) {
    let height = |frame: f32, count: usize| {
        let mut w = world(kind);
        let ball = w.add_sphere([0.0, 10.0, 0.0], 0.5, 1.0);
        let steps: u32 = (0..count).map(|_| w.advance(frame)).sum();
        (steps, w.state.rigid_bodies[ball].x[1])
    };
    assert_eq!(height(1.0 / 30.0, 30), height(1.0 / 60.0, 60));
    assert_eq!(height(1.0 / 120.0, 120), height(1.0 / 60.0, 60));
}

/// Runs every scene with every solver, each as a test of its own.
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
    every_shape_comes_to_rest_on_the_ground,
    a_tall_stack_stands_still,
    a_pyramid_falls_asleep_and_stays_in_place,
    a_heavy_box_does_not_crush_a_light_one,
    friction_holds_below_the_critical_angle_and_slides_above,
    a_bouncing_ball_reaches_the_predicted_height,
    a_rolling_ball_does_not_slip,
    rolling_friction_stops_a_ball,
    a_moving_platform_wakes_and_pushes_a_sleeping_box,
    a_fast_ball_does_not_tunnel_through_a_thin_wall,
    a_pendulum_keeps_its_length_and_energy,
    a_heavy_ball_does_not_stretch_a_light_chain,
    a_chain_holds_when_its_fixed_middle_is_let_go,
    a_closed_loop_of_hinges_swings_in_its_plane,
    a_hinge_turns_only_about_its_axis,
    hinge_limits_and_welds_hold,
    a_motor_reaches_its_speed_and_respects_its_torque,
    a_spring_swings_with_the_right_period,
    an_overloaded_joint_breaks,
    a_free_tumbling_body_conserves_angular_momentum,
    a_fast_thin_body_gains_no_energy,
    a_collision_conserves_momentum,
    a_sleeping_island_wakes_when_hit,
    a_moving_platform_carries_its_load,
    deep_overlap_is_resolved_gently,
    a_crowd_of_mixed_shapes_settles_above_the_ground,
    the_same_scene_gives_the_same_result_twice,
    advance_does_not_depend_on_the_frame_rate,
}
