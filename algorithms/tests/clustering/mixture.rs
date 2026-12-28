use algorithms::clustering::kmeans::{self, BadInput, LARGEST, Rounds};
use algorithms::clustering::mixture::*;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use std::f64::consts::TAU;

/// Runs EM and checks after every step what must always hold.
fn climb(run: &mut Em, rounds: usize) -> f64 {
    let k = run.mixture().weights().len();
    let mut before = run.e_step();
    assert!(before.is_finite());
    for round in 0..rounds {
        run.m_step();
        let now = run.e_step();
        let slack = 1e-9 * (1.0 + before.abs());
        assert!(now >= before - slack, "round {round}: {before} to {now}");
        before = now;
        for shares in run.shares().chunks_exact(k) {
            assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            assert!(shares.iter().all(|s| (0.0..=1.0).contains(s)));
        }
        let bells = run.mixture();
        assert!((bells.weights().iter().sum::<f64>() - 1.0).abs() < 1e-12);
        let numbers = bells.means().iter().chain(bells.covariances());
        assert!(numbers.chain(bells.factors()).all(|v| v.is_finite()));
    }
    before
}

#[test]
fn the_likelihood_never_falls() {
    let mut random = Pcg32::new(10);
    for case in 0..60_usize {
        let (d, k) = (1 + case % 4, 1 + case % 5);
        let count = 8 + random.below(60) as usize;
        let points: Vec<f64> = (0..count * d)
            .map(|i| {
                let value = normal(&mut random, (i / d % 3) as f64 * 3.0, 1.0);
                // Rounding makes many equal points, and bells that would like to collapse.
                if case % 3 == 0 { value.round() } else { value }
            })
            .collect();
        let start = kmeans::random_points(&points, d, k, &mut random).unwrap();
        climb(&mut Em::from_centers(&points, d, start).unwrap(), 60);
    }
}

#[test]
fn finds_the_bells_that_made_the_points() {
    let weights = vec![0.35, 0.65];
    let means = vec![-2.5, -1.0, 2.5, 1.5];
    let covariances = vec![1.8, 1.2, 1.2, 1.1, 2.0, -1.3, -1.3, 1.2];
    let truth = Mixture::new(2, weights.clone(), means.clone(), covariances.clone()).unwrap();
    let mut random = Pcg32::new(20);
    let points: Vec<f64> = (0..4000).flat_map(|_| truth.sample(&mut random)).collect();
    let found = fit(&points, 2, 2, &mut random).unwrap();
    // The likelihood of the best bells is at least that of the true ones.
    let real: f64 = points.chunks(2).map(|p| truth.log_density(p)).sum();
    assert!(found.log_likelihood >= real);
    let bells = found.mixture;
    let first = usize::from(bells.means()[0] > bells.means()[2]);
    for slot in 0..2 {
        let bell = slot ^ first;
        assert!((bells.weights()[bell] - weights[slot]).abs() < 0.03);
        for i in 0..2 {
            assert!((bells.means()[2 * bell + i] - means[2 * slot + i]).abs() < 0.12);
        }
        for i in 0..4 {
            assert!((bells.covariances()[4 * bell + i] - covariances[4 * slot + i]).abs() < 0.2);
        }
    }
}

#[test]
fn the_density_is_that_of_the_textbook() {
    let bell = |x: f64, mean: f64, variance: f64| {
        (-(x - mean).powi(2) / (2.0 * variance)).exp() / (TAU * variance).sqrt()
    };
    let line = Mixture::new(1, vec![0.3, 0.7], vec![-1.5, 2.0], vec![0.5, 1.8]).unwrap();
    let mut area = 0.0;
    for i in 0..1200 {
        let x = -10.0 + 0.02 * f64::from(i);
        let known = 0.3 * bell(x, -1.5, 0.5) + 0.7 * bell(x, 2.0, 1.8);
        assert!((line.log_density(&[x]).exp() - known).abs() < 1e-12);
        area += 0.02 * known;
    }
    assert!((area - 1.0).abs() < 1e-6);

    // In 2D: exp(−½ xᵀ Σ⁻¹ x) / (2π √det Σ), with the inverse written out.
    let [a, b, c] = [2.0, 0.9, 1.0];
    let turned = Mixture::new(2, vec![1.0], vec![0.0, 0.0], vec![a, b, b, c]).unwrap();
    let determinant: f64 = a * c - b * b;
    let (x, y) = (1.3, -0.4);
    let squared = (c * x * x - 2.0 * b * x * y + a * y * y) / determinant;
    let known = (-0.5 * squared).exp() / (TAU * determinant.sqrt());
    assert!((turned.log_density(&[x, y]).exp() - known).abs() < 1e-14);
}

#[test]
fn narrow_equal_bells_are_kmeans() {
    let mut random = Pcg32::new(5);
    let points: Vec<f64> = (0..300).map(|_| 10.0 * random.unit()).collect();
    let start = kmeans::random_points(&points, 2, 4, &mut random).unwrap();
    let mut run = Rounds::new(&points, 2, start).unwrap();
    loop {
        run.assign();
        let narrow = [1e-6, 0.0, 0.0, 1e-6].repeat(4);
        let bells = Mixture::new(2, vec![0.25; 4], run.centers().to_vec(), narrow).unwrap();
        for (point, &label) in points.chunks(2).zip(run.labels()) {
            let mut shares = [0.0; 4];
            bells.share(point, &mut shares);
            assert!(shares[label as usize] > 0.999, "{shares:?}");
        }
        if !run.move_centers() {
            break;
        }
    }
}

#[test]
fn extreme_points_do_not_give_nan() {
    // So far away that the density itself is 0 for an f64.
    let bells = Mixture::new(1, vec![0.5, 0.5], vec![0.0, 1.0], vec![1e-4, 1e-4]).unwrap();
    let mut shares = [0.0; 2];
    for (x, near) in [(-1000.0, 0), (1000.0, 1), (1e50, 1)] {
        let density = bells.share(&[x], &mut shares);
        assert!(density.is_finite() && density < -1e6);
        assert!((shares[0] + shares[1] - 1.0).abs() < 1e-12);
        assert!(x > 1e40 || shares[near] > 0.999);
    }
    let needle = Mixture::new(1, vec![0.5, 0.5], vec![0.0, 1.0], vec![1e-200; 2]).unwrap();
    assert_eq!(needle.share(&[1e99], &mut shares), f64::NEG_INFINITY);
    assert_eq!(shares, [0.5, 0.5]);

    let mut random = Pcg32::new(7);
    for points in [
        // All points are the same, or all on a line.
        [3.5; 24].to_vec(),
        (0..24).map(|i| f64::from(i / 2)).collect(),
        // Two heaps of equal points, and one point alone.
        [[0.0, 0.0]; 6]
            .iter()
            .chain(&[[1.0, 1.0]; 6])
            .flatten()
            .copied()
            .collect(),
        // The largest and the smallest numbers.
        [-LARGEST, 0.0, 0.0, LARGEST].repeat(6),
        (0..24).map(|i| f64::from(i * i % 7) * 1e-120).collect(),
    ] {
        for k in 1..=5 {
            let found = fit(&points, 2, k, &mut random).unwrap();
            assert!(found.log_likelihood.is_finite());
            let start = kmeans::random_points(&points, 2, k, &mut random).unwrap();
            climb(&mut Em::from_centers(&points, 2, start).unwrap(), 40);
        }
    }

    // A bell without points keeps the weight 0.
    let mut run = Em::from_labels(&[0.0, 0.1, 10.0, 10.1], 1, 3, &[0, 0, 1, 1]).unwrap();
    climb(&mut run, 10);
    assert_eq!(run.mixture().weights()[2], 0.0);
}

#[test]
fn bad_input_is_an_error() {
    let one = |weights: &[f64], covariance: &[f64]| {
        Mixture::new(2, weights.to_vec(), vec![0.0; 2], covariance.to_vec()).map(|_| ())
    };
    let round = [1.0, 0.0, 0.0, 1.0];
    assert_eq!(one(&[1.0], &round), Ok(()));
    assert_eq!(one(&[0.5, 0.5], &round), Err(BadMixture::Size));
    assert_eq!(
        one(&[1.0], &[1.0, 0.0, 0.0, f64::NAN]),
        Err(BadMixture::Size)
    );
    assert_eq!(one(&[0.9], &round), Err(BadMixture::Weights));
    // Not symmetric, flat, and like a saddle.
    for bad in [[1.0, 0.5, 0.0, 1.0], [1.0; 4], [1.0, 2.0, 2.0, 1.0]] {
        assert_eq!(one(&[1.0], &bad), Err(BadMixture::Shape { bell: 0 }));
    }
    assert_eq!(
        Mixture::new(0, vec![1.0], vec![], vec![]),
        Err(BadMixture::Size)
    );

    let mut random = Pcg32::new(9);
    let mut error = |points: &[f64], d, k| fit(points, d, k, &mut random).unwrap_err();
    assert_eq!(error(&[1.0, 2.0], 1, 0), BadInput::NoGroups);
    assert!(matches!(
        error(&[1.0, 2.0], 1, 3),
        BadInput::TooManyGroups { .. }
    ));
    assert_eq!(
        error(&[1.0, f64::NAN], 1, 1),
        BadInput::BadValue { index: 1 }
    );
    assert!(matches!(
        error(&[1.0, 2.0, 3.0], 2, 1),
        BadInput::Incomplete { .. }
    ));
    assert!(Em::from_centers(&[1.0, 2.0], 1, vec![f64::INFINITY]).is_err());
    assert!(Em::from_centers(&[], 1, vec![0.0]).is_err());
}
