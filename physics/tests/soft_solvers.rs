//! The three soft-body solvers work on the same energy, so they must agree on the answer.

use physics::{PhysicsWorld, SoftSolverKind, SoftStep, TetMesh};

/// A jelly cube that is twisted and squeezed, with its lower face held.
fn deformed(young: f32) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 1000.0, young, 0.35);
    for p in &mut w.state.particles {
        let [x, y, z] = p.x;
        let (sin, cos) = (0.4 * (y + 0.5)).sin_cos();
        if y < -0.49 {
            p.inv_mass = 0.0;
        }
        p.x = [cos * x - sin * z, 0.9 * y - 0.05, sin * x + cos * z];
    }
    w
}

/// A curtain of 1.4 m and 1 cm thick that is held at one edge and stands out at 50 degrees.
fn curtain() -> PhysicsWorld {
    let (mut points, mesh) = TetMesh::cells([14, 1, 14], 0.1, |_| true);
    for p in &mut points {
        p[1] *= 0.1;
    }
    let mesh = TetMesh::from_vertices_and_tets(&points, mesh.tets);
    let (sin, cos) = 40_f32.to_radians().sin_cos();
    let turned: Vec<[f32; 3]> = points
        .iter()
        .map(|[x, y, z]| [*x, cos * y - sin * z, sin * y + cos * z])
        .collect();
    let mut w = PhysicsWorld::new();
    w.add_soft_mesh(&turned, mesh, 0.005, 400.0, 6e4, 0.35);
    for (p, rest) in w.state.particles.iter_mut().zip(&points) {
        if rest[2] < 0.001 {
            p.inv_mass = 0.0;
        }
    }
    w
}

/// Two sweeps have to solve a sheet well enough. An error that is left adds energy.
#[test]
fn a_hanging_sheet_never_gains_energy() {
    let mut w = curtain();
    w.state.soft_bodies[0].damping = 0.3;
    // For a short step, the energy of the solver is that of the motion and of the deformation.
    let energy =
        |w: &PhysicsWorld| SoftStep::new(&w.state, 0, 1e-3).energy() + w.state.potential_energy();
    let mut last = energy(&w);
    for second in 1..=60 {
        for _ in 0..60 {
            w.step(1.0 / 60.0);
        }
        let now = energy(&w);
        assert!(
            now < last + 0.1,
            "{last} J became {now} J in second {second}"
        );
        last = now;
    }
    let speed = (2.0 * w.state.kinetic_energy() / 8.0).sqrt();
    assert!(speed < 0.5, "still swings at {speed} m/s");
}

#[test]
fn the_gradient_is_the_derivative_of_the_energy() {
    let w = deformed(1e4);
    let is_inside = |p: &physics::Particle| p.x.iter().all(|c| c.abs() < 0.3);
    let vertex = w.state.particles.iter().position(is_inside).unwrap();
    let direction = [0.3_f32, -0.8, 0.5];
    let mut step = SoftStep::new(&w.state, 0, 1.0 / 60.0);
    let gradient = step.gradient()[vertex];
    let slope: f32 = (0..3).map(|k| gradient[k] * direction[k]).sum();
    // Central difference. The goal must not move, so the velocity makes up for the shift.
    let energy = |eps: f32| {
        let mut w = w.state.clone();
        for k in 0..3 {
            w.particles[vertex].x[k] += eps * direction[k];
            w.particles[vertex].v[k] -= 60.0 * eps * direction[k];
        }
        f64::from(SoftStep::new(&w, 0, 1.0 / 60.0).energy())
    };
    let eps = 4e-3;
    let measured = (energy(eps) - energy(-eps)) / (2.0 * f64::from(eps));
    let error = (measured as f32 - slope).abs() / slope.abs();
    assert!(
        error < 0.02,
        "gradient {slope}, difference quotient {measured}"
    );
}

#[test]
fn vertex_block_descent_never_raises_the_energy() {
    let mut seed = 7_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 2_f32.powi(23) - 1.0
    };
    let moved = |mut w: PhysicsWorld, to: &mut dyn FnMut([f32; 3]) -> [f32; 3]| {
        for p in w.state.particles.iter_mut().filter(|p| p.inv_mass > 0.0) {
            p.x = to(p.x);
        }
        w
    };
    // Along the normal of the sheet, from its middle.
    let (sin, cos) = 40_f32.to_radians().sin_cos();
    let across = |[x, y, z]: [f32; 3], share: f32| {
        let off = share * (cos * y + sin * z - 0.005);
        [x, y - off * cos, z - off * sin]
    };
    let mut splinters = deformed(1e5);
    for (normal, offset) in [
        ([1.0, 0.2, 0.1], 0.03),
        ([0.1, 1.0, 0.3], 0.02),
        ([0.3, 0.1, 1.0], 0.01),
    ] {
        for body in 0..splinters.state.soft_bodies.len() {
            splinters.cut_soft_body(body, normal, offset).unwrap();
        }
    }
    let cases = [
        ("jelly", deformed(1e5)),
        (
            "bent sheet",
            moved(curtain(), &mut |[x, y, z]| {
                [0.95 * x, y + 0.02 * (9.0 * x).sin() * z, z]
            }),
        ),
        ("flat sheet", moved(curtain(), &mut |x| across(x, 0.99))),
        (
            "sheet with places inside out",
            moved(curtain(), &mut |x| {
                across(x, if (5.0 * x[0]).fract() < 0.5 { 2.0 } else { 0.0 })
            }),
        ),
        (
            "torn sheet",
            moved(curtain(), &mut |x| x.map(|c| c + 0.05 * random())),
        ),
        (
            "splinters",
            moved(splinters, &mut |x| x.map(|c| c + 0.1 * random())),
        ),
    ];
    for (name, w) in cases {
        for body in 0..w.state.soft_bodies.len() {
            let mut step = SoftStep::new(&w.state, body, 1.0 / 60.0);
            let mut last = step.energy();
            for i in 0..40 {
                step.iterate(SoftSolverKind::Vbd);
                let now = step.energy();
                assert!(
                    now <= last + 1e-4 * last.abs(),
                    "{name} {body}, iteration {i}: {last} became {now}"
                );
                last = now;
            }
        }
    }
}

#[test]
fn all_solvers_reduce_the_same_residual() {
    for (kind, iterations, limit) in [
        (SoftSolverKind::Vbd, 30, 0.02),
        // XPBD adds up corrections along outdated directions and stops near the solution.
        (SoftSolverKind::Xpbd, 30, 0.4),
        (SoftSolverKind::Neural, 30, 0.02),
    ] {
        let w = deformed(3e4);
        let mut step = SoftStep::new(&w.state, 0, 1.0 / 60.0);
        let start = step.residual();
        let mut curve = vec![1.0];
        for _ in 0..iterations {
            step.iterate(kind);
            curve.push(step.residual() / start);
        }
        println!("{kind:?}: {curve:.4?}");
        assert!(
            curve[iterations] < limit,
            "{kind:?} left {}",
            curve[iterations]
        );
    }
}

#[test]
fn all_solvers_find_the_same_shape() {
    let solve = |kind| {
        let w = deformed(3e4);
        let mut step = SoftStep::new(&w.state, 0, 1.0 / 60.0);
        for _ in 0..200 {
            step.iterate(kind);
        }
        step.positions().to_vec()
    };
    let want = solve(SoftSolverKind::Vbd);
    for kind in [SoftSolverKind::Xpbd, SoftSolverKind::Neural] {
        let farthest = solve(kind)
            .iter()
            .zip(&want)
            .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt())
            .fold(0.0, f32::max);
        assert!(farthest < 0.01, "{kind:?} is off by {farthest} m");
    }
}

#[test]
fn a_jelly_lands_and_rests_with_every_solver() {
    for kind in SoftSolverKind::ALL {
        let mut w = PhysicsWorld::new();
        w.add_ground(0.0);
        w.state.config.soft_solver = kind;
        w.state.config.damping = 0.5;
        if kind == SoftSolverKind::Neural {
            w.state.config.substeps = 2;
            w.state.config.solver_iterations = 8;
        }
        w.add_soft_box([0.0, 1.0, 0.0], [4, 4, 4], 0.25, 1000.0, 6e4, 0.4);
        for _ in 0..300 {
            w.step(1.0 / 60.0);
        }
        let x: Vec<[f32; 3]> = w.state.particles.iter().map(|p| p.x).collect();
        let mesh = &w.state.soft_bodies[0].mesh;
        let volume = mesh.volume(&x) / mesh.rest_volumes.iter().sum::<f32>();
        assert!((volume - 1.0).abs() < 0.1, "{kind:?}: volume {volume}");
        let top = x.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!((0.8..1.15).contains(&top), "{kind:?}: top at {top}");
        let speed = (w.state.kinetic_energy() / 500.0).sqrt();
        assert!(speed < 0.1, "{kind:?}: still moving at {speed} m/s");
    }
}

#[test]
fn a_crate_lands_on_soft_jelly_with_every_solver() {
    for kind in SoftSolverKind::ALL {
        for (young, mass) in [(2e4, 4.0), (2e4, 40.0), (1e5, 40.0)] {
            let mut w = PhysicsWorld::new();
            w.add_ground(0.0);
            w.state.config.soft_solver = kind;
            if kind == SoftSolverKind::Neural {
                w.state.config.substeps = 2;
                w.state.config.solver_iterations = 8;
            }
            w.add_soft_box([0.0, 1.2, 0.0], [4, 4, 4], 0.2, 200.0, young, 0.35);
            let weight = w.add_box([0.0, 2.6, 0.0], [0.25; 3], mass);
            let case = format!("{kind:?}, {young} Pa, {mass} kg");
            for step in 0..240 {
                w.step(1.0 / 60.0);
                for p in &w.state.particles {
                    let far = p.x.iter().fold(0.0_f32, |m, c| m.max(c.abs()));
                    assert!(far < 4.0, "{case}, step {step}: a vertex is at {:?}", p.x);
                }
            }
            let y = w.state.rigid_bodies[weight].x[1];
            assert!(
                (0.1..2.0).contains(&y),
                "{case}: the crate is at height {y}"
            );
        }
    }
}

#[test]
fn the_network_is_replaced_only_when_it_makes_things_worse() {
    // Without contacts, the network knows what to do.
    let w = deformed(3e4);
    let mut step = SoftStep::new(&w.state, 0, 1.0 / 60.0);
    let mut last = step.energy();
    for i in 0..40 {
        step.iterate(SoftSolverKind::Neural);
        let now = step.energy();
        assert!(
            now <= last + 1e-4 * last.abs(),
            "iteration {i}: {last} became {now}"
        );
        last = now;
    }
    println!("replaced {} of 40", step.neural_rejected());
    assert!(
        step.neural_rejected() < 20,
        "{} of 40",
        step.neural_rejected()
    );
}

#[test]
fn air_holds_a_flat_sheet_and_lets_one_on_its_edge_through() {
    let fall = |angle: f32, drag: f32| {
        let mut w = curtain();
        w.state.soft_bodies[0].drag = drag;
        let (sin, cos) = (angle - 40.0).to_radians().sin_cos();
        for p in &mut w.state.particles {
            let [x, y, z] = p.x;
            p.x = [x, cos * y - sin * z, sin * y + cos * z];
            p.inv_mass = 1.0 / 0.02;
        }
        for _ in 0..60 {
            w.step(1.0 / 60.0);
        }
        let v = w.state.particles.iter().map(|p| p.v[1]);
        -v.sum::<f32>() / w.state.particles.len() as f32
    };
    let free = fall(0.0, 0.0);
    let (flat, edge) = (fall(0.0, 1.0), fall(90.0, 1.0));
    assert!(flat < 0.4 * free, "flat {flat} m/s, free {free} m/s");
    assert!(edge > 0.9 * free, "on its edge {edge} m/s, free {free} m/s");
}
