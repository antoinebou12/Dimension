use algorithms::mechanics::bdf2::*;
use algorithms::mechanics::integrators::{DormandPrince, Method};

/// Temperature of a foil after 2 seconds, from a solver with a tiny error.
fn exact(foil: Foil, start: f64) -> f64 {
    let mut solver = DormandPrince::new(0.0, &[start], 1e-4, 1e-13);
    while solver.time() < 2.0 {
        let slope =
            |t: f64, y: &[f64], out: &mut [f64]| out.copy_from_slice(&foil.slope(t, &[y[0]]));
        solver.step(slope, 2.0).unwrap();
    }
    solver.state()[0]
}

fn end(foil: Foil, start: f64, rule: Rule, steps: usize) -> f64 {
    let mut solver = Solver::new(rule, 0.0, [start]);
    for _ in 0..steps {
        solver.step(&foil, 2.0 / steps as f64).unwrap();
    }
    solver.state[0]
}

#[test]
fn the_error_falls_with_the_promised_power_of_the_step() {
    let foil = Foil::new(10e-6);
    let right = exact(foil, 0.6);
    for (rule, least, most) in [
        (Rule::Bdf1, 0.9, 1.1),
        (Rule::Trapezoid, 1.8, 2.2),
        (Rule::Bdf2, 1.8, 2.2),
    ] {
        let counts = [40, 80, 160, 320];
        let steps = counts.map(|n| 2.0 / f64::from(n));
        let errors = counts.map(|n| (end(foil, 0.6, rule, n as usize) - right).abs());
        let found = order(&steps, &errors);
        assert!((least..most).contains(&found), "{rule:?}: {found}");
    }
}

#[test]
fn steps_of_changing_length_keep_the_order() {
    // y' = 2t. The parabola of BDF2 is exact here, whatever the steps are.
    struct Parabola;
    impl Law<1> for Parabola {
        fn slope(&self, time: f64, _: &[f64; 1]) -> [f64; 1] {
            [2.0 * time]
        }
    }
    let mut solver = Solver::new(Rule::Bdf2, 0.1, [0.01]);
    solver.before = Some(([0.0], 0.1));
    for step in [0.1, 0.2, 0.05, 0.05, 0.11] {
        solver.step(&Parabola, step).unwrap();
        assert!((solver.state[0] - solver.time.powi(2)).abs() < 1e-14);
    }
    let foil = Foil::new(10e-6);
    let right = exact(foil, 0.6);
    let error = |pairs: usize| {
        let mut solver = Solver::new(Rule::Bdf2, 0.0, [0.6]);
        for _ in 0..pairs {
            for part in [1.0, 2.0] {
                solver.step(&foil, part * 2.0 / 3.0 / pairs as f64).unwrap();
            }
        }
        (solver.state[0] - right).abs()
    };
    let found = (error(40) / error(80)).log2();
    assert!((1.8..2.2).contains(&found), "{found}");
}

#[test]
fn a_stiff_foil_explodes_with_explicit_steps_only() {
    // One micrometer: 90 per second against steps of 0.1 seconds.
    let foil = Foil::new(1e-6);
    let (mut explicit, mut scratch) = ([1.0], Vec::new());
    let slope = |t: f64, y: &[f64], out: &mut [f64]| out.copy_from_slice(&foil.slope(t, &[y[0]]));
    for i in 0..20 {
        Method::Euler.step(slope, 0.1 * f64::from(i), 0.1, &mut explicit, &mut scratch);
    }
    assert!(!explicit[0].is_finite() || explicit[0].abs() > 10.0);
    let right = exact(foil, 1.0);
    let [one, two] = [Rule::Bdf1, Rule::Bdf2].map(|rule| (end(foil, 1.0, rule, 20) - right).abs());
    assert!(one < 0.01 && two < 0.3 * one, "{one} {two}");
    // A jump at the start dies out with BDF2, and rings with the trapezoid rule.
    let foil = Foil::new(1e-8);
    let after = |rule| (end(foil, 0.9, rule, 40) - exact(foil, 0.9)).abs();
    assert!(after(Rule::Trapezoid) > 100.0 * after(Rule::Bdf2));
}

#[test]
fn bdf2_keeps_more_of_a_swing_than_bdf1() {
    let swing = Swing {
        stiffness: 1e4,
        length: 1.0,
    };
    let start = [0.8, -0.6, 0.0, 0.0, 0.0, 1.0];
    let left = |rule| {
        let mut solver = Solver::new(rule, 0.0, start);
        for _ in 0..300 {
            // 1/60 s, while the spring wants to swing 16 times per second.
            solver.step(&swing, 1.0 / 60.0).unwrap();
        }
        swing.energy(&solver.state) / swing.energy(&start)
    };
    let (one, two) = (left(Rule::Bdf1), left(Rule::Bdf2));
    assert!(one < 0.6 && two > 0.9 && two < 1.01, "{one} {two}");
}
