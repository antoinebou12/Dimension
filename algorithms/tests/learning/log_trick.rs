use algorithms::learning::log_trick::{exact, log_slope, throws};
use algorithms::more_statistic::Pcg32;

fn bumpy(place: f64) -> f64 {
    3.0 + (1.3 * place).sin() + 0.4 * (3.1 * place).cos()
}

fn mean_and_deviation(baseline: f64) -> (f64, f64) {
    let darts = throws(bumpy, 0.4, 0.6, baseline, 200_000, &mut Pcg32::new(3));
    let mean = darts.iter().map(|dart| dart.pull).sum::<f64>() / darts.len() as f64;
    let squares = darts.iter().map(|dart| (dart.pull - mean).powi(2));
    (mean, (squares.sum::<f64>() / darts.len() as f64).sqrt())
}

#[test]
fn the_exact_slope_is_the_slope_of_the_exact_mean() {
    for aim in [-1.0, 0.0, 0.4, 2.0] {
        let mean = |aim: f64| exact(bumpy, aim, 0.6).0;
        let measured = (mean(aim + 1e-4) - mean(aim - 1e-4)) / 2e-4;
        assert!((exact(bumpy, aim, 0.6).1 - measured).abs() < 1e-6);
    }
    // For a square, the mean is aim² + spread².
    let (mean, slope) = exact(|x| x * x, 1.5, 0.5);
    assert!((mean - 2.5).abs() < 1e-9 && (slope - 3.0).abs() < 1e-9);
}

#[test]
fn the_mean_pull_is_the_slope_with_any_baseline() {
    let (mean, slope) = exact(bumpy, 0.4, 0.6);
    let (plain, wide) = mean_and_deviation(0.0);
    let (better, narrow) = mean_and_deviation(mean);
    let error = wide / 200_000.0_f64.sqrt();
    assert!((plain - slope).abs() < 4.0 * error, "{plain} {slope}");
    assert!((better - slope).abs() < 4.0 * error, "{better} {slope}");
    // The pulls are several times smaller if only the difference to the mean counts.
    assert!(narrow < 0.4 * wide, "{narrow} {wide}");
}

#[test]
fn the_logarithm_of_the_bell_curve_changes_like_that() {
    let logarithm = |place: f64, aim: f64| -0.5 * ((place - aim) / 0.7_f64).powi(2);
    let measured = (logarithm(1.0, 0.2 + 1e-5) - logarithm(1.0, 0.2 - 1e-5)) / 2e-5;
    assert!((log_slope(1.0, 0.2, 0.7) - measured).abs() < 1e-8);
}
