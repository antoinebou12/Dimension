use mathlib::models::{Cable, Ellipse, Pump, Sprint, errors};
use mathlib::{
    adaptive_simpson, diff_central, diff_forward, diff_richardson, fitted_slopes, gauss_legendre,
    simpson, trapezoidal, trapezoidal_samples,
};
use std::f64::consts::TAU;

#[test]
fn rules_are_exact_for_their_polynomials() {
    let power = |p: i32| move |x: f64| x.powi(p);
    assert!((trapezoidal(power(1), 0.0, 2.0, 2) - 2.0).abs() < 1e-14);
    assert!((simpson(power(3), 0.0, 2.0, 2) - 4.0).abs() < 1e-14);
    // Gauss with n places is exact up to the power 2n - 1.
    for n in 1..=20 {
        let p = 2 * n as i32 - 1;
        assert!((gauss_legendre(power(p), 0.0, 1.0, n) - 1.0 / f64::from(p + 1)).abs() < 1e-14);
    }
}

#[test]
fn halving_the_step_divides_the_error() {
    let pump = Pump {
        area: 7e-4,
        length: 0.5,
    };
    let work = pump.work(0.4);
    let error = |value: f64| (value - work).abs();
    let force = |x: f64| pump.force(x);
    let ratio = error(trapezoidal(force, 0.0, 0.4, 65)) / error(trapezoidal(force, 0.0, 0.4, 129));
    assert!((ratio - 4.0).abs() < 0.1, "{ratio}");
    let ratio = error(simpson(force, 0.0, 0.4, 128)) / error(simpson(force, 0.0, 0.4, 256));
    assert!((ratio - 16.0).abs() < 1.0, "{ratio}");
}

#[test]
fn adaptive_pieces_are_small_where_the_curve_bends() {
    let peak = |x: f64| 1.0 / (1e-4 + (x - 0.3).powi(2));
    let exact = 100.0 * ((0.7 / 0.01_f64).atan() + (0.3 / 0.01_f64).atan());
    let area = adaptive_simpson(peak, 0.0, 1.0, 1e-6, 100_000);
    assert!(area.converged && (area.value - exact).abs() < 1e-6);
    assert!(area.evaluations < 1500);
    let width = |x: f64| {
        let piece = area.pieces.iter().find(|p| p[0] <= x && x < p[1]).unwrap();
        piece[1] - piece[0]
    };
    assert!(width(0.9) > 8.0 * width(0.3));
    assert!(!adaptive_simpson(peak, 0.0, 1.0, 1e-8, 50).converged);
}

#[test]
fn lengths_of_curves() {
    let cable = Cable {
        span: 100.0,
        tightness: 80.0,
    };
    let length = gauss_legendre(|x| cable.stretch(x), -50.0, 50.0, 12);
    assert!((length - cable.length()).abs() < 1e-9);
    for sag in [0.5, 40.0, 900.0] {
        let cable = Cable::with_sag(100.0, sag);
        assert!((cable.height(50.0) / sag - 1.0).abs() < 1e-9);
    }
    // Over a full turn, the trapezoid rule is excellent: 40 places give 11 digits.
    let ellipse = Ellipse { a: 2.0, b: 1.0 };
    let around = trapezoidal(|t| ellipse.stretch(t), 0.0, TAU, 41);
    assert!((around - 9.688_448_220_547_675).abs() < 1e-10);
}

#[test]
fn smaller_steps_help_until_rounding_wins() {
    let error = |slope: f64| (slope - 1_f64.exp()).abs();
    let forward = [1e-3, 1e-8, 1e-14].map(|h| error(diff_forward(f64::exp, 1.0, h)));
    assert!(forward[1] < 1e-3 * forward[0] && forward[1] < 1e-3 * forward[2]);
    assert!(error(diff_central(f64::exp, 1.0, 1e-3)) < 1e-6);
    assert!(error(diff_richardson(f64::exp, 1.0, 1e-3)) < 1e-11);
}

#[test]
fn more_neighbors_calm_noisy_positions() {
    let run = Sprint {
        top_speed: 10.0,
        rise_time: 1.3,
    };
    let t: Vec<f64> = (0..100).map(|i| 0.1 * f64::from(i)).collect();
    let noise = errors(100, 0.1, 5);
    let x: Vec<f64> = t
        .iter()
        .zip(&noise)
        .map(|(&t, e)| run.position(t) + e)
        .collect();
    let spread = |reach| {
        let slopes = fitted_slopes(&t, &x, reach);
        let worst = (20..80).map(|i| (slopes[i] - run.speed(t[i])).powi(2));
        (worst.sum::<f64>() / 60.0).sqrt()
    };
    assert!(spread(1) > 0.4 && spread(8) < 0.1);
    let area = trapezoidal_samples(&t, &t.iter().map(|&t| run.speed(t)).collect::<Vec<_>>());
    assert!((area - run.position(9.9)).abs() < 0.01);
}
