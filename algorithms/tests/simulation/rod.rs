use algorithms::simulation::rod::{Material, Rod};
use std::f64::consts::{PI, TAU};

fn highest(rod: &Rod) -> f64 {
    let away = |p: &[f64; 3]| p[1].hypot(p[2]);
    rod.points.iter().map(away).fold(0.0, f64::max)
}

/// Gives the rod a small push to the side, as every real rod has one.
fn nudge(rod: &mut Rod) {
    let count = rod.points.len() as f64;
    for (i, v) in rod.velocities.iter_mut().enumerate() {
        v[1] += 0.02 * (PI * i as f64 / count).sin();
    }
}

#[test]
fn a_rod_hangs_down_as_far_as_the_beam_formula_says() {
    // Short enough that it stays almost flat, as the formula wants it.
    let (long, radius) = (0.08, 0.005);
    let material = Material::RUBBER;
    let mut rod = Rod::straight(long, 30, radius, material);
    rod.gravity = [0.0, -9.81, 0.0];
    rod.drag = 15.0;
    rod.held[0] = Some([0.0; 3]);
    rod.grips[0] = Some([0.0; 3]);
    rod.step(2.0);
    let load = 9.81 * material.density * PI * radius * radius;
    let stiffness = material.young * PI * radius.powi(4) / 4.0;
    // The first piece can not turn, so the free part is half a piece shorter.
    let free = long * (1.0 - 0.5 / 30.0);
    let expected = load * free.powi(4) / (8.0 * stiffness);
    let found = -rod.points[30][1];
    assert!(
        (found - expected).abs() < 0.05 * expected,
        "{found} instead of {expected}"
    );
}

#[test]
fn a_twisted_rod_jumps_out_of_line_at_the_known_angle() {
    // With clamped ends, a round rod stays straight up to the angle 8.987 (1 + ν).
    let critical = 2.0 * 4.4934 * (1.0 + Material::RUBBER.poisson);
    let after = |part: f64| {
        let mut rod = Rod::straight(0.3, 30, 0.004, Material::RUBBER);
        rod.clamp_ends();
        rod.drag = 3.0;
        // Turn one end within a second, and wait.
        *rod.grips.last_mut().unwrap() = Some([part * critical, 0.0, 0.0]);
        rod.step(1.0);
        *rod.grips.last_mut().unwrap() = Some([0.0; 3]);
        nudge(&mut rod);
        rod.step(4.0);
        highest(&rod)
    };
    // The ends can not come closer, so it can only leave the line as far as the rubber stretches.
    let [below, above] = [after(0.85), after(1.2)];
    assert!(below < 2e-4, "{below}");
    assert!(above > 2e-3, "{above}");
}

#[test]
fn turns_go_into_twist_or_into_loops_but_never_away() {
    let mut rod = Rod::straight(0.4, 50, 0.003, Material::RUBBER);
    rod.clamp_ends();
    rod.drag = 5.0;
    *rod.grips.last_mut().unwrap() = Some([3.0 * TAU, 0.0, 0.0]);
    // Bring the ends together, so that there is place for loops.
    for i in [49, 50] {
        rod.held[i] = Some([-0.05, 0.0, 0.0]);
    }
    nudge(&mut rod);
    for second in 1..=2 {
        rod.step(1.0);
        let turns = 3.0 * f64::from(second);
        let found = rod.twist() + rod.writhe();
        assert!((found - turns).abs() < 0.1, "{found} instead of {turns}");
    }
    assert!(rod.writhe() > 1.0);
    // It winds around itself, but it does not go through itself.
    assert!(rod.deepest_overlap() < 0.3 * rod.radius);
}

#[test]
fn a_coil_is_as_stiff_as_the_spring_formula_says() {
    let (wide, radius, rounds) = (0.04, 0.0025, 6);
    let material = Material::RUBBER;
    let long = |weight: f64| {
        let mut coil = Rod::coil([wide, 0.012], [rounds, 24], radius, material);
        coil.drag = 6.0;
        coil.held[0] = Some([0.0; 3]);
        coil.grips[0] = Some([0.0; 3]);
        // A weight without inertia: a pull along the axis of the coil, on an arm to the last piece.
        let last = coil.points.len() - 1;
        coil.pulls = vec![(last, [0.0, -weight, 0.0])];
        coil.grips[last - 1] = Some([0.0; 3]);
        coil.step(4.0);
        -coil.points[last][1]
    };
    let weight = 0.004;
    let stretch = long(weight) - long(0.0);
    // k = G d⁴ / (8 D³ n)
    let stiffness =
        material.shear() * (2.0 * radius).powi(4) / (8.0 * wide.powi(3) * rounds as f64);
    let expected = weight / stiffness;
    assert!(
        (stretch - expected).abs() < 0.1 * expected,
        "{stretch} instead of {expected}"
    );
}

#[test]
fn a_free_rod_keeps_its_momentum_and_energy() {
    let mut rod = Rod::straight(0.2, 20, 0.005, Material::RUBBER);
    rod.self_collision = false;
    for (i, v) in rod.velocities.iter_mut().enumerate() {
        let x = i as f64 / 20.0;
        *v = [0.1, 0.8 * (PI * x).sin(), 0.5 * (x - 0.5)];
    }
    for (i, spin) in rod.spins.iter_mut().enumerate() {
        *spin = [1e-8 * i as f64, 0.0, 0.0];
    }
    let (momentum, energy) = (rod.momentum(), rod.energy());
    rod.step(0.5);
    for (before, after) in momentum.iter().zip(rod.momentum()) {
        for k in 0..3 {
            assert!((before[k] - after[k]).abs() < 1e-10);
        }
    }
    assert!((rod.energy() / energy - 1.0).abs() < 0.01);
}

#[test]
fn a_rod_that_unwinds_never_gains_energy() {
    // The free end spins hundreds of times in a second, and wobbles like a top.
    let mut rod = Rod::straight(0.4, 72, 0.004, Material::RUBBER);
    rod.clamp_ends();
    rod.drag = 4.0;
    *rod.grips.last_mut().unwrap() = Some([5.0 * TAU, 0.0, 0.0]);
    nudge(&mut rod);
    rod.step(1.0);
    for i in [71, 72] {
        rod.held[i] = None;
    }
    *rod.grips.last_mut().unwrap() = None;
    let start = rod.energy();
    for tick in 1..=20 {
        rod.step(0.05);
        let part = rod.energy() / start;
        assert!(part < 1.0, "{part} after {tick} steps");
    }
    assert!(rod.energy() < 0.05 * start);
    assert!(rod.twist().abs() < 0.5);
}

#[test]
fn a_soft_wire_stays_bent_and_rubber_does_not() {
    let (radius, pieces, piece) = (0.004, 20, 0.01);
    let bent = |yield_stress: f64| {
        let material = Material {
            yield_stress,
            ..Material::RUBBER
        };
        let long = pieces as f64 * piece;
        let mut rod = Rod::straight(long, pieces, radius, material);
        rod.drag = 2.0;
        rod.held[0] = Some([0.0; 3]);
        rod.grips[0] = Some([0.0; 3]);
        // Bend it slowly to a half circle.
        *rod.grips.last_mut().unwrap() = Some([0.0, 0.0, PI / 4.0]);
        rod.step(4.0);
        rod
    };
    let at_rest = |rod: &Rod| rod.rest.iter().map(|bend| bend[2] * piece).sum::<f64>();
    let rubber = bent(f64::INFINITY);
    assert!(at_rest(&rubber).abs() < 1e-12);
    // All of the wire bends with the moment M at which it yields. When it is free again, it springs
    // back by M / (E I) for each length.
    let yield_stress = 4e4;
    let elastic = 16.0 * yield_stress / (3.0 * PI * Material::RUBBER.young * radius);
    let expected = PI - elastic * piece * (pieces - 1) as f64;
    let mut wire = bent(yield_stress);
    let found = at_rest(&wire);
    assert!(
        (found - expected).abs() < 0.05 * expected,
        "{found} instead of {expected}"
    );
    *wire.grips.last_mut().unwrap() = None;
    wire.drag = 20.0;
    wire.step(3.0);
    let [w, .., z] = wire.turns[pieces - 1];
    let angle = 2.0 * z.atan2(w);
    assert!(
        (angle - at_rest(&wire)).abs() < 0.05,
        "{angle} instead of {}",
        at_rest(&wire)
    );
}
