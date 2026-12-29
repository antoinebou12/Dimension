use algorithms::mechanics::integrators::*;
use std::f64::consts::TAU;

const METHODS: [(Method, i32); 4] = [
    (Method::Euler, 1),
    (Method::SymplecticEuler, 1),
    (Method::Leapfrog, 2),
    (Method::RungeKutta4, 4),
];

/// A planet around a sun with the mass 1 / G.
fn gravity(_t: f64, s: &[f64], out: &mut [f64]) {
    let pull = -1.0 / s[0].hypot(s[1]).powi(3);
    out.copy_from_slice(&[s[2], s[3], pull * s[0], pull * s[1]]);
}

fn energy(s: &[f64]) -> f64 {
    0.5 * (s[2] * s[2] + s[3] * s[3]) - 1.0 / s[0].hypot(s[1])
}

/// The planet at its nearest point to the sun, on an orbit with the size 1 and the period 2π.
fn nearest_point(eccentricity: f64) -> [f64; 4] {
    let e = eccentricity;
    [1.0 - e, 0.0, 0.0, ((1.0 + e) / (1.0 - e)).sqrt()]
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    let squares = a.iter().zip(b).map(|(x, y)| (x - y).powi(2));
    squares.sum::<f64>().sqrt()
}

#[test]
fn half_the_step_gives_the_promised_part_of_the_error() {
    let start = nearest_point(0.1);
    for (method, order) in METHODS {
        // One tenth of an orbit, compared with a much better solution.
        let end = |method: Method, steps: usize| {
            let (mut state, mut scratch) = (start, Vec::new());
            let step = 0.1 * TAU / steps as f64;
            for i in 0..steps {
                method.step(gravity, i as f64 * step, step, &mut state, &mut scratch);
            }
            state
        };
        let exact = end(Method::RungeKutta4, 2000);
        let error = |steps| distance(&end(method, steps), &exact);
        let found = (error(40) / error(80)).log2();
        assert!(
            (found - f64::from(order)).abs() < 0.1,
            "{method:?}: {found}"
        );
    }
}

#[test]
fn only_symplectic_methods_keep_the_energy_for_a_long_time() {
    let start = nearest_point(0.3);
    let worst = |method: Method, orbits: usize| {
        let (mut state, mut scratch, mut worst) = (start, Vec::new(), 0.0_f64);
        for _ in 0..100 * orbits {
            method.step(gravity, 0.0, TAU / 100.0, &mut state, &mut scratch);
            worst = worst.max((energy(&state) / energy(&start) - 1.0).abs());
        }
        worst
    };
    for method in [Method::SymplecticEuler, Method::Leapfrog] {
        let (early, late) = (worst(method, 5), worst(method, 500));
        assert!(late < 1.2 * early, "{method:?}: {early} {late}");
    }
    assert!(worst(Method::Euler, 5) > 0.4);
    // The error of Runge-Kutta is tiny at first, but it grows with the time.
    let growth = worst(Method::RungeKutta4, 500) / worst(Method::RungeKutta4, 50);
    assert!((8.0..12.0).contains(&growth), "{growth}");
}

#[test]
fn symplectic_methods_keep_areas() {
    let pendulum = |_t: f64, s: &[f64], out: &mut [f64]| {
        out[0] = s[1];
        out[1] = -s[0].sin();
    };
    // How much larger one step makes a tiny square of start states.
    let growth = |method: Method| {
        let end = |angle: f64, speed: f64| {
            let (mut state, mut scratch) = ([angle, speed], Vec::new());
            method.step(pendulum, 0.0, 0.3, &mut state, &mut scratch);
            state
        };
        let d = 1e-5;
        let [a, b] = [0, 1].map(|i| (end(0.4 + d, 0.9)[i] - end(0.4 - d, 0.9)[i]) / (2.0 * d));
        let [p, q] = [0, 1].map(|i| (end(0.4, 0.9 + d)[i] - end(0.4, 0.9 - d)[i]) / (2.0 * d));
        a * q - b * p
    };
    assert!((growth(Method::SymplecticEuler) - 1.0).abs() < 1e-8);
    assert!((growth(Method::Leapfrog) - 1.0).abs() < 1e-8);
    assert!((growth(Method::Euler) - 1.0 - 0.09 * 0.4_f64.cos()).abs() < 1e-8);
}

#[test]
fn scratch_memory_of_another_run_does_not_matter() {
    let mut clean = nearest_point(0.5);
    let mut dirty = clean;
    let mut old = vec![f64::NAN; 40];
    for (method, _) in METHODS {
        method.step(gravity, 0.0, 0.1, &mut clean, &mut Vec::new());
        method.step(gravity, 0.0, 0.1, &mut dirty, &mut old);
    }
    assert_eq!(clean, dirty);
}

#[test]
fn the_adaptive_solver_follows_a_comet_with_few_steps() {
    // An orbit like the one of Halley's comet: 60 times farther from the sun at the far end.
    let start = nearest_point(0.967);
    let run = |tolerance: f64| {
        let mut solver = DormandPrince::new(0.0, &start, 1e-3, tolerance);
        let mut steps = Vec::new();
        while solver.time() < TAU {
            steps.push(solver.step(gravity, TAU).unwrap());
        }
        assert_eq!(solver.time(), TAU);
        (distance(&solver.state()[..2], &start[..2]), steps)
    };
    let (error, steps) = run(1e-9);
    assert!(error < 1e-3, "{error}");
    let longest = steps.iter().copied().fold(0.0, f64::max);
    let shortest = steps[1..steps.len() - 1]
        .iter()
        .copied()
        .fold(1.0, f64::min);
    assert!(longest / shortest > 100.0, "{shortest} {longest}");
    // A smaller tolerance costs more steps, and gives a smaller error.
    let (better, more) = run(1e-12);
    assert!(better < 0.01 * error && more.len() > steps.len());

    // With the same number of evaluations and equal steps, the comet gets lost.
    let count = 6 * steps.len() / 4;
    let (mut state, mut scratch) = (start, Vec::new());
    for _ in 0..count {
        let step = TAU / count as f64;
        Method::RungeKutta4.step(gravity, 0.0, step, &mut state, &mut scratch);
    }
    assert!(distance(&state[..2], &start[..2]) > 0.1);
}

#[test]
fn bdf2_tracks_stiff_equation_while_explicit_methods_explode() {
    let cmp = compare_stiff_integrators(50.0, 0.08, 40);
    assert!(
        cmp.euler.exploded,
        "explicit Euler must explode at h*lambda=4"
    );
    assert!(cmp.rk4.exploded, "RK4 must explode at h*lambda=4");
    assert!(!cmp.bdf1.exploded);
    assert!(!cmp.trapezoidal.exploded);
    assert!(!cmp.bdf2.exploded);
    assert!(
        cmp.bdf2.max_error < cmp.bdf1.max_error,
        "BDF2 ({}) should beat BDF1 ({}) across the full run including the stiff transient",
        cmp.bdf2.max_error,
        cmp.bdf1.max_error
    );
    let post_transient = |vals: &[f64]| {
        vals.iter()
            .zip(&cmp.exact)
            .skip(10)
            .map(|(v, ex)| (v - ex).abs())
            .fold(0.0_f64, f64::max)
    };
    let b1_post = post_transient(&cmp.bdf1.values);
    let b2_post = post_transient(&cmp.bdf2.values);
    assert!(
        b2_post * 5.0 < b1_post,
        "BDF2 ({b2_post}) should beat BDF1 ({b1_post}) by >5x after the initial transient"
    );

    let mut solver = Bdf2Solver::new(0.0, &[1.5]);
    let dt = 0.05;
    let lam = 20.0;
    for _ in 0..40 {
        solver.step(|t, y, out| out[0] = -lam * (y[0] - t.cos()) - t.sin(), dt);
    }
    let exact = solver.time().cos() + 0.5 * (-lam * solver.time()).exp();
    assert!(
        (solver.state()[0] - exact).abs() < 0.02,
        "Bdf2Solver drifted: got {}, exact {}",
        solver.state()[0],
        exact
    );
}

#[test]
fn the_adaptive_solver_says_when_it_is_stuck() {
    // y' = y² goes to infinity at t = 1.
    let mut solver = DormandPrince::new(0.0, &[1.0], 0.1, 1e-6);
    let explosion = |_t: f64, y: &[f64], out: &mut [f64]| out[0] = y[0] * y[0];
    let stuck = loop {
        match solver.step(explosion, 2.0) {
            Ok(_) => assert!(solver.time() < 2.0),
            Err(stuck) => break stuck,
        }
    };
    assert!((stuck.time - 1.0).abs() < 1e-3, "{stuck}");
    assert!(solver.rejected() > 0);
}
