use mathlib::interpolation::{InterpolationError, linear, solve_tridiagonal};
use mathlib::{Polynomial, Spline};

#[test]
fn a_spline_is_smooth_and_goes_through_its_points() {
    let x = [0.0, 1.0, 1.5, 4.0, 5.0];
    let y = [2.0, -1.0, 0.5, 3.0, 2.0];
    let spline = Spline::new(&x, &y).unwrap();
    for (&x, &y) in x.iter().zip(&y) {
        assert!((spline.value(x) - y).abs() < 1e-14);
        assert!((spline.slope(x - 1e-7) - spline.slope(x + 1e-7)).abs() < 1e-5);
    }
    // Straight at both ends, and the area agrees with a fine sum.
    assert_eq!((spline.bends()[0], spline.bends()[4]), (0.0, 0.0));
    let sum: f64 = (0..5000)
        .map(|i| spline.value((f64::from(i) + 0.5) / 1000.0))
        .sum();
    assert!((spline.integral() - sum / 1000.0).abs() < 1e-6);
}

#[test]
fn a_polynomial_swings_where_a_spline_stays_calm() {
    let runge = |x: f64| 1.0 / (1.0 + 25.0 * x * x);
    let x: Vec<f64> = (0..15).map(|i| f64::from(i) / 7.0 - 1.0).collect();
    let y: Vec<f64> = x.iter().map(|&x| runge(x)).collect();
    let (spline, polynomial) = (
        Spline::new(&x, &y).unwrap(),
        Polynomial::new(&x, &y).unwrap(),
    );
    let worst = |curve: &dyn Fn(f64) -> f64| {
        let error = |i: i32| (curve(f64::from(i) / 100.0) - runge(f64::from(i) / 100.0)).abs();
        (-100..=100).map(error).fold(0.0, f64::max)
    };
    assert!(worst(&|x| polynomial.value(x)) > 5.0);
    assert!(worst(&|x| spline.value(x)) < 0.02);
    // Points of a cubic give back the cubic.
    let cubic = |x: f64| x * x * x - x;
    let four = Polynomial::new(&[0.0, 1.0, 3.0, 4.0], &[0.0, 1.0, 3.0, 4.0].map(cubic)).unwrap();
    assert!((four.value(2.5) - cubic(2.5)).abs() < 1e-12);
}

#[test]
fn a_rod_between_two_temperatures_is_a_straight_line() {
    // Inner cells of a rod with 0 °C on the left and 100 °C on the right.
    let mut heat = [0.0, 0.0, 0.0, 100.0];
    solve_tridiagonal(&[-1.0; 4], &[2.0; 4], &[-1.0; 4], &mut heat);
    for (i, t) in heat.iter().enumerate() {
        assert!((t - 20.0 * (i + 1) as f64).abs() < 1e-12);
    }
    assert_eq!(linear(&[0.0, 2.0], &[0.0, 1.0], 0.5), Ok(0.25));
    assert_eq!(
        linear(&[0.0, 0.0], &[0.0, 1.0], 0.5),
        Err(InterpolationError::NotSorted)
    );
    assert!(matches!(
        Spline::new(&[1.0], &[1.0]),
        Err(InterpolationError::TooFew)
    ));
}
