//! Soft bodies and particles, alone and together with rigid bodies.

use physics::{
    CollisionShape, DistanceConstraint, Particle, PhysicsWorld, RigidBody, ShapeMatchingConstraint,
};

const DT: f32 = 1.0 / 60.0;

fn run(world: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

fn positions(w: &PhysicsWorld) -> Vec<[f32; 3]> {
    w.state.particles.iter().map(|p| p.x).collect()
}

/// Volume of soft body `i` relative to its rest volume.
fn volume_ratio(w: &PhysicsWorld, i: usize) -> f32 {
    let body = &w.state.soft_bodies[i];
    let x = &positions(w)[body.particle_offset..][..body.num_vertices];
    body.mesh.volume(x) / body.mesh.rest_volumes.iter().sum::<f32>()
}

fn lowest(w: &PhysicsWorld) -> f32 {
    positions(w)
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min)
}

#[test]
fn a_rotated_jelly_keeps_its_shape() {
    let mut w = PhysicsWorld::new();
    w.state.config.gravity = [0.0; 3];
    w.add_soft_box([0.0; 3], [3, 3, 3], 0.2, 1000.0, 5e4, 0.4);
    let (sin, cos) = 0.9_f32.sin_cos();
    for p in &mut w.state.particles {
        let [x, y, z] = p.x;
        p.x = [cos * x - sin * y, sin * x + cos * y, z];
    }
    let start = positions(&w);
    run(&mut w, 2.0);
    for (a, b) in start.iter().zip(positions(&w)) {
        assert!(
            (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3),
            "{a:?} moved to {b:?}"
        );
    }
}

#[test]
fn a_squashed_and_inverted_jelly_recovers() {
    let mut w = PhysicsWorld::new();
    w.state.config.gravity = [0.0; 3];
    w.state.config.solver_iterations = 8;
    w.add_soft_box([0.0; 3], [2, 2, 2], 0.25, 1000.0, 1e5, 0.4);
    // Turn it inside out along x and flatten it along y.
    for p in &mut w.state.particles {
        p.x = [-0.3 * p.x[0], 0.05 * p.x[1], p.x[2]];
    }
    run(&mut w, 5.0);
    let ratio = volume_ratio(&w, 0);
    assert!((ratio - 1.0).abs() < 0.02, "volume ratio {ratio}");
}

#[test]
fn a_hanging_bar_stretches_as_much_as_theory_says() {
    // A bar under its own weight stretches by ρ g L² / (2 E).
    let (density, young, length) = (1000.0, 2e5, 1.0);
    let mut w = PhysicsWorld::new();
    w.state.config.solver_iterations = 20;
    w.state.config.damping = 3.0;
    w.add_soft_box([0.0; 3], [2, 10, 2], 0.1, density, young, 0.0);
    for p in &mut w.state.particles {
        if p.x[1] > 0.499 {
            p.inv_mass = 0.0;
        }
    }
    let before = lowest(&w);
    run(&mut w, 6.0);
    let stretch = before - lowest(&w);
    let want = density * 9.81 * length * length / (2.0 * young);
    assert!(
        (stretch / want - 1.0).abs() < 0.1,
        "stretched {stretch} m, theory {want} m"
    );
}

#[test]
fn a_jelly_lands_and_rests_on_the_ground() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w.state.config.damping = 0.5;
    w.add_soft_box([0.0, 1.0, 0.0], [4, 4, 4], 0.125, 1000.0, 5e4, 0.45);
    run(&mut w, 5.0);
    let radius = w.state.particles[0].radius;
    assert!(
        (lowest(&w) - radius).abs() < 5e-3,
        "lowest vertex at {}",
        lowest(&w)
    );
    assert!(
        (volume_ratio(&w, 0) - 1.0).abs() < 0.05,
        "volume {}",
        volume_ratio(&w, 0)
    );
    let speed = w.state.kinetic_energy();
    assert!(speed < 0.05, "still {speed} J of motion");
}

#[test]
fn a_box_rests_on_a_jelly() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w.state.config.damping = 0.5;
    w.add_soft_box([0.0, 0.3, 0.0], [5, 3, 5], 0.2, 500.0, 1e5, 0.4);
    let crate_ = w.add_box([0.0, 1.2, 0.0], [0.3, 0.2, 0.3], 10.0);
    run(&mut w, 6.0);
    let b = &w.state.rigid_bodies[crate_];
    // On top of 0.6 m of jelly that gives way a little.
    assert!(b.x[1] > 0.7 && b.x[1] < 0.95, "box at {:?}", b.x);
    assert!(
        b.x[0].abs() < 0.1 && b.x[2].abs() < 0.1,
        "box slid to {:?}",
        b.x
    );
}

/// A load pushes after the ground has answered, so the ground has to answer once more.
#[test]
fn a_light_box_under_a_heavy_load_is_at_rest() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    let light = w.add_box([0.0, 0.2, 0.0], [0.2; 3], 1.0);
    for [x, z] in [[-0.1, -0.1], [0.1, -0.1], [-0.1, 0.1], [0.1, 0.1]] {
        let load = Particle::new([x, 0.45, z], 1.25).with_radius(0.05);
        w.state.particles.push(load);
    }
    run(&mut w, 0.5);
    let light = &w.state.rigid_bodies[light];
    assert!((light.x[1] - 0.2).abs() < 0.01, "{:?}", light.x);
    assert!(light.v[1].abs() < 0.03, "{:?}", light.v);
}

#[test]
fn soft_and_rigid_bodies_exchange_momentum() {
    let mut w = PhysicsWorld::new();
    w.state.config.gravity = [0.0; 3];
    w.add_soft_box([0.0; 3], [3, 3, 3], 0.2, 1000.0, 1e5, 0.3);
    w.add_body(
        RigidBody::new(
            [-1.5, 0.0, 0.0],
            50.0,
            CollisionShape::Sphere { radius: 0.4 },
        )
        .with_velocity([4.0, 0.0, 0.0], [0.0; 3]),
    );
    let before = w.state.linear_momentum();
    run(&mut w, 1.0);
    let after = w.state.linear_momentum();
    assert!(
        w.state.rigid_bodies[0].v[0] < 3.0,
        "the ball did not hit the jelly"
    );
    for k in 0..3 {
        assert!(
            (after[k] - before[k]).abs() < 0.02 * before[0],
            "{before:?} became {after:?}"
        );
    }
}

#[test]
fn two_jellies_do_not_pass_through_each_other() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w.state.config.damping = 0.5;
    w.add_soft_box([0.0, 0.35, 0.0], [3, 3, 3], 0.2, 1000.0, 1e5, 0.4);
    w.add_soft_box([0.0, 1.2, 0.0], [3, 3, 3], 0.2, 1000.0, 1e5, 0.4);
    run(&mut w, 4.0);
    let half = w.state.soft_bodies[1].particle_offset;
    let center = |r: std::ops::Range<usize>| {
        let n = r.len() as f32;
        w.state.particles[r].iter().map(|p| p.x[1]).sum::<f32>() / n
    };
    let gap = center(half..2 * half) - center(0..half);
    assert!(gap > 0.45, "centers are only {gap} m apart");
}

#[test]
fn a_rope_hangs_with_its_full_length() {
    let mut w = PhysicsWorld::new();
    w.state.config.damping = 1.0;
    w.state.config.solver_iterations = 10;
    for i in 0..20 {
        let inv_mass = if i == 0 { 0.0 } else { 10.0 };
        w.state
            .particles
            .push(Particle::new([0.1 * i as f32, 0.0, 0.0], inv_mass));
    }
    for i in 0..19 {
        let link = DistanceConstraint::new(i, i + 1, 0.1);
        w.integrator.add_particle_constraint(Box::new(link));
    }
    run(&mut w, 12.0);
    let end = w.state.particles[19].x;
    assert!(
        (end[1] + 1.9).abs() < 0.03 && end[0].abs() < 0.05,
        "rope ends at {end:?}"
    );
}

#[test]
fn shape_matching_keeps_a_cluster_rigid() {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    let corners: Vec<[f32; 3]> = (0..8)
        .map(|i| [(i & 1) as f32, 1.0 + ((i >> 1) & 1) as f32, (i >> 2) as f32])
        .collect();
    for (i, c) in corners.iter().enumerate() {
        let mut p = Particle::new(*c, 1.0).with_radius(0.05);
        p.v = [0.0, 0.0, if i < 4 { 2.0 } else { 0.0 }];
        w.state.particles.push(p);
    }
    let shape = ShapeMatchingConstraint::from_positions((0..8).collect(), &corners);
    w.integrator.add_particle_constraint(Box::new(shape));
    run(&mut w, 4.0);
    let x = positions(&w);
    for i in 0..8 {
        for j in 0..i {
            let length = |p: &[[f32; 3]]| {
                (0..3)
                    .map(|k| (p[i][k] - p[j][k]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            };
            let (now, rest) = (length(&x), length(&corners));
            assert!(
                (now - rest).abs() < 0.05,
                "edge {i}-{j}: {rest} became {now}"
            );
        }
    }
}
