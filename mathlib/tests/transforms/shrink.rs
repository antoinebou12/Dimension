//! Dropping small coefficients: what stays, and that it takes noise away.

use mathlib::transforms::{
    drop_small_details, dwt_db4_multilevel_forward, dwt_db4_multilevel_inverse,
    dwt_haar_multilevel_forward, dwt_haar_multilevel_inverse, keep_largest, noise_limit,
};

/// Random numbers with a bell curve and σ = 1 (Box and Muller), the same on every run.
fn bell(count: usize) -> Vec<f64> {
    let mut state = 12_345_u64;
    let mut uniform = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64
    };
    (0..count)
        .map(|_| (-2.0 * uniform().ln()).sqrt() * (std::f64::consts::TAU * uniform()).cos())
        .collect()
}

fn mean_square(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>() / a.len() as f64
}

#[test]
fn the_largest_stay_where_they_are() {
    let c = [0.5, -3.0, 1.0, 2.0, -0.1];
    assert_eq!(keep_largest(&c, 2), [0.0, -3.0, 0.0, 2.0, 0.0]);
    assert_eq!(keep_largest(&c, 0), [0.0; 5]);
    assert_eq!(keep_largest(&c, 9), c);
}

#[test]
fn averages_are_never_dropped() {
    let c = [0.1, 0.2, 3.0, -0.5, 0.5, 0.6];
    assert_eq!(
        drop_small_details(&c, 2, 0.5),
        [0.1, 0.2, 3.0, 0.0, 0.0, 0.6]
    );
}

#[test]
fn the_noise_limit_finds_the_strength_of_a_bell_curve() {
    let n = 4096;
    let noise: Vec<f64> = bell(n).iter().map(|x| 0.3 * x).collect();
    let limit = noise_limit(&noise, n);
    let known = 0.3 * (2.0 * (n as f64).ln()).sqrt();
    assert!((limit / known - 1.0).abs() < 0.05, "{limit} and {known}");
    assert_eq!(noise_limit(&[], 8), 0.0);
}

#[test]
fn db4_with_many_levels_keeps_everything() {
    let x = bell(64);
    for levels in 0..=8 {
        let c = dwt_db4_multilevel_forward(&x, levels);
        let energy = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>();
        assert!((energy(&x) - energy(&c)).abs() < 1e-9, "{levels} levels");
        let back = dwt_db4_multilevel_inverse(&c, levels);
        assert!(mean_square(&x, &back) < 1e-20, "{levels} levels");
    }
}

#[test]
fn wavelets_take_most_of_the_noise_out_of_steps() {
    let n = 256;
    let clean: Vec<f64> = (0..n)
        .map(|i| match i {
            0..64 => 0.0,
            64..100 => 2.0,
            100..180 => -1.0,
            _ => 1.0,
        })
        .collect();
    let noisy: Vec<f64> = clean
        .iter()
        .zip(bell(n))
        .map(|(x, e)| x + 0.25 * e)
        .collect();
    let levels = 5;
    let c = dwt_haar_multilevel_forward(&noisy, levels);
    let limit = noise_limit(&c[n / 2..], n);
    let kept = drop_small_details(&c, n >> levels, limit);
    let result = dwt_haar_multilevel_inverse(&kept, levels);
    let (before, after) = (mean_square(&noisy, &clean), mean_square(&result, &clean));
    assert!(
        after < 0.3 * before,
        "{after} is not much less than {before}"
    );
}
