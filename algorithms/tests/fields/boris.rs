use algorithms::fields::boris::Particle;
use algorithms::fields::magnetic::{Wire, coil, field};
use std::f64::consts::TAU;

const PROTON: f64 = 9.578_833e7;

fn particle(velocity: [f64; 3]) -> Particle {
    Particle {
        place: [0.0; 3],
        velocity,
    }
}

#[test]
fn a_magnetic_field_bends_the_path_into_a_circle() {
    let (strength, speed) = (0.02, 1e5);
    let radius = speed / (PROTON * strength);
    let period = TAU / (PROTON * strength);
    let mut proton = particle([0.0, speed, 0.0]);
    // The field points to −z, so the center of the circle is at −x.
    let mut far = 0.0_f64;
    for _ in 0..400 {
        proton.boris_step(PROTON, period / 400.0, |_| {
            ([0.0; 3], [0.0, 0.0, -strength])
        });
        far = far.max(proton.place[0].hypot(proton.place[1]));
        let from_center = (proton.place[0] + radius).hypot(proton.place[1]);
        assert!((from_center / radius - 1.0).abs() < 1e-3);
    }
    assert!((far / (2.0 * radius) - 1.0).abs() < 1e-3);
    assert!(proton.place[0].hypot(proton.place[1]) < 1e-3 * radius);
}

#[test]
fn the_speed_never_changes_but_euler_makes_it_grow() {
    let twisted = |[x, y, z]: [f64; 3]| ([0.0; 3], [0.01 + y, 0.02 - z, 0.02 + x * y]);
    let start = particle([3e4, -5e4, 2e4]);
    let (mut boris, mut euler) = (start, start);
    for _ in 0..50_000 {
        boris.boris_step(PROTON, 2e-8, twisted);
    }
    assert!((boris.speed() / start.speed() - 1.0).abs() < 1e-11);
    for _ in 0..500 {
        euler.euler_step(PROTON, 2e-8, twisted);
    }
    assert!(euler.speed() > 1.2 * start.speed());
}

#[test]
fn an_electric_field_across_makes_it_drift() {
    // The particle circles, and its center moves with E × B / B², here to −y.
    let (electric, magnetic) = (500.0, 0.05);
    let mut proton = particle([4e4, 0.0, 0.0]);
    let period = TAU / (PROTON * magnetic);
    for _ in 0..40 * 100 {
        proton.boris_step(PROTON, period / 100.0, |_| {
            ([electric, 0.0, 0.0], [0.0, 0.0, magnetic])
        });
    }
    let drift = proton.place[1] / (40.0 * period);
    assert!(
        (drift / (-electric / magnetic) - 1.0).abs() < 2e-3,
        "{drift}"
    );
}

#[test]
fn a_magnetic_bottle_holds_what_flies_across() {
    let bottle = [-0.3, 0.3].map(|x| Wire {
        path: coil(x, 0.15, 0.0, 1, 32),
        current: 40_000.0,
    });
    let strength = |x: f64| field(&bottle, [x, 0.0, 0.0])[0];
    // Particles with a small angle to the axis get through: sin² < weakest / strongest field.
    let limit = (strength(0.0) / strength(0.3)).sqrt().asin();
    let farthest = |angle: f64| {
        let mut proton = particle([1e5 * angle.cos(), 1e5 * angle.sin(), 0.0]);
        let mut far = 0.0_f64;
        for _ in 0..30_000 {
            proton.boris_step(PROTON, 2e-9, |at| ([0.0; 3], field(&bottle, at)));
            far = far.max(proton.place[0].abs());
        }
        far
    };
    assert!(farthest(limit + 0.15) < 0.3);
    assert!(farthest(limit - 0.15) > 0.5);
}
