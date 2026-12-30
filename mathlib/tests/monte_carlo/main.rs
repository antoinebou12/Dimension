//! Integration tests for Monte Carlo (estimate_pi, integrate_1d, MonteCarlo, integrate_grid).

use mathlib::monte_carlo::{MonteCarlo, in_ball, integrate_grid};
use mathlib::{estimate_pi, integrate_1d};
use std::cell::Cell;
use std::f64::consts::PI;

#[test]
fn estimate_pi_same_seed_same_result() {
    let a = estimate_pi(42, 10_000);
    let b = estimate_pi(42, 10_000);
    assert_eq!(a, b);
}

#[test]
fn estimate_pi_converges_toward_pi() {
    let pi_est = estimate_pi(123, 500_000);
    assert!(
        (pi_est - PI).abs() < 0.01,
        "estimate {} should be within 0.01 of π",
        pi_est
    );
}

#[test]
#[should_panic(expected = "n_samples must be positive")]
fn estimate_pi_panics_zero_samples() {
    let _ = estimate_pi(42, 0);
}

#[test]
fn integrate_1d_same_seed_same_result() {
    let f = |x: f64| x * x;
    let a = integrate_1d(f, 0.0, 1.0, 10_000, 456);
    let b = integrate_1d(f, 0.0, 1.0, 10_000, 456);
    assert_eq!(a, b);
}

#[test]
fn integrate_1d_x_squared() {
    // ∫₀¹ x² dx = 1/3
    let integral = integrate_1d(|x| x * x, 0.0, 1.0, 100_000, 789);
    let expected = 1.0 / 3.0;
    assert!(
        (integral - expected).abs() < 0.02,
        "integral {} should be within 0.02 of 1/3",
        integral
    );
}

#[test]
fn integrate_1d_constant_one() {
    // ∫₀¹ 1 dx = 1
    let integral = integrate_1d(|_| 1.0, 0.0, 1.0, 100_000, 111);
    assert!(
        (integral - 1.0).abs() < 0.02,
        "integral {} should be within 0.02 of 1",
        integral
    );
}

#[test]
#[should_panic(expected = "n_samples must be positive")]
fn integrate_1d_panics_zero_samples() {
    let _ = integrate_1d(|x| x, 0.0, 1.0, 0, 42);
}

/// Size of the ball with the radius 1, and its standard error.
fn ball<const D: usize>(seed: u64, points: usize) -> (f64, f64) {
    let inside = |p: &[f64; D]| f64::from(in_ball(p));
    let mut run = MonteCarlo::new(inside, [-1.0; D], [1.0; D], seed << 32 | 0x9E37);
    assert_eq!(run.by_ref().take(points).count(), points);
    (run.estimate(), run.error())
}

#[test]
fn disk_and_ball_have_their_size() {
    let (area, error) = ball::<2>(5, 200_000);
    assert!((area - PI).abs() < 4.0 * error && error < 0.004);
    let (volume, error) = ball::<3>(5, 200_000);
    assert!((volume - 4.0 * PI / 3.0).abs() < 4.0 * error && error < 0.01);
}

#[test]
fn the_error_is_honest_and_halves_with_four_times_the_points() {
    const RUNS: u64 = 400;
    let runs = |points| (1..=RUNS).map(move |seed| ball::<2>(seed, points));
    let caught = runs(1000).filter(|(area, error)| (area - PI).abs() < 2.0 * error);
    let share = caught.count() as f64 / RUNS as f64;
    assert!((0.92..0.98).contains(&share), "{share}");
    let spread = |points| {
        runs(points)
            .map(|(area, _)| (area - PI).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let ratio = spread(500) / spread(2000);
    assert!((1.8..2.2).contains(&ratio), "{ratio}");
}

#[test]
fn a_grid_looks_once_into_each_cell() {
    let looks = Cell::new(0);
    let plane = |p: &[f64; 3]| {
        looks.set(looks.get() + 1);
        1.0 + p[0] + 2.0 * p[1] - p[2]
    };
    // The middle of a cell is exact for a plane.
    let sum = integrate_grid(plane, [0.0, 0.0, 1.0], [1.0, 2.0, 3.0], 5);
    assert_eq!(looks.get(), 125);
    assert!((sum - 4.0 * (1.0 + 0.5 + 2.0 - 2.0)).abs() < 1e-12, "{sum}");
}

#[test]
fn chance_beats_the_grid_only_in_many_dimensions() {
    // The integral over the unit box is 1 in all dimensions.
    fn hill<const D: usize>(p: &[f64; D]) -> f64 {
        p.iter().map(|x| 0.5 * PI * (PI * x).sin()).product()
    }
    let mut line = MonteCarlo::new(hill::<1>, [0.0], [1.0], 77 << 32);
    line.by_ref().take(65_536).for_each(drop);
    let grid = integrate_grid(hill::<1>, [0.0], [1.0], 65_536);
    assert!((grid - 1.0).abs() < 1e-3 * line.error());
    let mut many = MonteCarlo::new(hill::<8>, [0.0; 8], [1.0; 8], 77 << 32);
    many.by_ref().take(65_536).for_each(drop);
    let grid = integrate_grid(hill::<8>, [0.0; 8], [1.0; 8], 4);
    assert!((grid - 1.0).abs() > 10.0 * (many.estimate() - 1.0).abs());
}
