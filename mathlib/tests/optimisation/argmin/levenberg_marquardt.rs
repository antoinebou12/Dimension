//! Levenberg-Marquardt and its steps.

use mathlib::argmin::{LevenbergMarquardtOptions, levenberg_marquardt_steps};
use mathlib::{Matrix, Storage};

/// Points on y = 3 exp(−0.8 t), and a guess that is far off.
#[test]
fn steps_go_down_and_the_damping_follows_them() {
    let times: Vec<f64> = (0..9).map(|i| f64::from(i) * 0.5).collect();
    let residual = |p: &[f64]| -> Vec<f64> {
        let error = |t: &f64| p[0] * (-p[1] * t).exp() - 3.0 * (-0.8 * t).exp();
        times.iter().map(error).collect()
    };
    let jacobian = |p: &[f64]| {
        let row = |t: &f64| {
            let e = (-p[1] * t).exp();
            [e, -p[0] * t * e]
        };
        let rows: Vec<f64> = times.iter().flat_map(row).collect();
        Matrix::from_vec(&rows, times.len(), 2, Storage::Row)
    };
    let options = LevenbergMarquardtOptions::default();
    let (end, tries) =
        levenberg_marquardt_steps(&[0.5, 3.0], residual, jacobian, &options).unwrap();
    assert!((end.x[0] - 3.0).abs() < 1e-6 && (end.x[1] - 0.8).abs() < 1e-6);
    assert!(tries.iter().any(|t| !t.accepted()));
    for pair in tries.windows(2) {
        assert_eq!(pair[1].lambda > pair[0].lambda, !pair[0].accepted());
        assert_eq!(pair[1].x == pair[0].x, !pair[0].accepted());
        assert!(pair[1].residual_norm_sq <= pair[0].residual_norm_sq);
    }
}
