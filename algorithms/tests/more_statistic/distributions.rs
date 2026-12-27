use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::*;
use algorithms::more_statistic::statistics::Summary;
use std::f64::consts::PI;

fn close(value: f64, wanted: f64, relative: f64) {
    let error = (value - wanted).abs();
    assert!(error <= relative * wanted.abs(), "{value} is not {wanted}");
}

#[test]
fn normal_values_match_published_tables() {
    close(normal_cdf(1.0), 0.841_344_746_068_542_9, 1e-15);
    close(normal_cdf(-3.0), 1.349_898_031_630_094_5e-3, 1e-13);
    close(normal_cdf(-10.0), 7.619_853_024_160_527e-24, 1e-13);
    close(normal_quantile(0.95), 1.644_853_626_951_472_7, 1e-14);
    close(normal_quantile(0.995), 2.575_829_303_548_900_4, 1e-14);
    close(normal_quantile(1e-10), -6.361_340_902_404_056, 1e-13);
    assert_eq!(normal_quantile(0.0), f64::NEG_INFINITY);
    assert_eq!(normal_quantile(1.0), f64::INFINITY);
    assert!(normal_quantile(1.5).is_nan() && normal_quantile(-0.1).is_nan());
}

#[test]
fn student_quantiles_match_the_table_of_nist() {
    // NIST/SEMATECH e-Handbook of Statistical Methods, section 1.3.6.7.2.
    let columns = [0.90, 0.95, 0.975, 0.99, 0.995, 0.999];
    for (degrees, row) in [
        (1.0, [3.078, 6.314, 12.706, 31.821, 63.657, 318.309]),
        (2.0, [1.886, 2.920, 4.303, 6.965, 9.925, 22.327]),
        (5.0, [1.476, 2.015, 2.571, 3.365, 4.032, 5.893]),
        (10.0, [1.372, 1.812, 2.228, 2.764, 3.169, 4.144]),
        (30.0, [1.310, 1.697, 2.042, 2.457, 2.750, 3.385]),
        (100.0, [1.290, 1.660, 1.984, 2.364, 2.626, 3.174]),
        (1e9, [1.282, 1.645, 1.960, 2.326, 2.576, 3.090]),
    ] {
        for (chance, wanted) in columns.into_iter().zip(row) {
            let value = student_quantile(chance, degrees);
            assert!((value - wanted).abs() < 6e-4, "{degrees}: {value}");
        }
    }
}

#[test]
fn student_matches_its_exact_formulas_and_its_own_inverse() {
    for t in [-40.0, -3.0, -0.2, 0.0, 0.7, 2.0, 11.0] {
        // One and two degrees of freedom have simple formulas.
        let one = 0.5 + f64::atan(t) / PI;
        let two = 0.5 + t / (2.0 * (2.0 + t * t).sqrt());
        assert!((student_cdf(t, 1.0) - one).abs() < 1e-13);
        assert!((student_cdf(t, 2.0) - two).abs() < 1e-13);
    }
    let mut random = Pcg32::new(1);
    for _ in 0..500 {
        let degrees = uniform(&mut random, 0.5, 60.0);
        let chance = uniform(&mut random, 1e-5, 1.0 - 1e-5);
        let t = student_quantile(chance, degrees);
        assert!((student_cdf(t, degrees) - chance).abs() < 1e-12);
        assert!((normal_cdf(normal_quantile(chance)) - chance).abs() < 1e-15);
    }
}

#[test]
fn samplers_have_the_right_mean_and_variance() {
    const COUNT: usize = 40_000;
    let check = |seed, mean: f64, variance: f64, draw: &dyn Fn(&mut Pcg32) -> f64| {
        let mut random = Pcg32::new(seed);
        let mut sample = Summary::default();
        for _ in 0..COUNT {
            sample.add(draw(&mut random));
        }
        // Luck alone moves the mean by five standard errors once in two million runs.
        let error = (sample.mean() - mean).abs();
        assert!(error < 5.0 * (variance / COUNT as f64).sqrt(), "{seed}");
        assert!((sample.variance() / variance - 1.0).abs() < 0.05, "{seed}");
    };
    check(1, 3.0, 4.0 / 3.0, &|r| uniform(r, 1.0, 5.0));
    check(2, -2.0, 9.0, &|r| normal(r, -2.0, 3.0));
    check(3, 0.25, 0.0625, &|r| exponential(r, 4.0));
    for (seed, mean) in [(4, 0.3), (5, 4.0), (6, 60.0)] {
        check(seed, mean, mean, &|r| poisson(r, mean).into());
    }
    for (seed, tries, chance) in [(7, 1, 0.3), (8, 10, 0.5), (9, 50, 0.9), (10, 1000, 0.002)] {
        let mean = f64::from(tries) * chance;
        let draw = |r: &mut Pcg32| binomial(r, tries, chance).into();
        check(seed, mean, mean * (1.0 - chance), &draw);
    }
}

#[test]
fn samplers_handle_the_edges() {
    let mut random = Pcg32::new(6);
    assert_eq!(poisson(&mut random, 0.0), 0);
    assert_eq!(binomial(&mut random, 0, 0.4), 0);
    assert_eq!(binomial(&mut random, 9, 0.0), 0);
    assert_eq!(binomial(&mut random, 9, 1.0), 9);
    assert!((0..1000).all(|_| binomial(&mut random, 7, 0.6) <= 7));
}

#[test]
fn chi_square_matches_its_exact_formulas_and_the_table_of_nist() {
    for x in [1e-3, 0.3, 1.0, 2.5, 7.0, 40.0] {
        // The square of one normal number, and a formula for two, four and six of them.
        let one = 2.0 * normal_cdf(f64::sqrt(x)) - 1.0;
        let half = 0.5 * x;
        let rest = f64::exp(-half);
        assert!((chi_square_cdf(x, 1.0) - one).abs() < 1e-13);
        assert!((chi_square_cdf(x, 2.0) - (1.0 - rest)).abs() < 1e-13);
        let four = 1.0 - rest * (1.0 + half);
        assert!((chi_square_cdf(x, 4.0) - four).abs() < 1e-13);
        let six = 1.0 - rest * (1.0 + half + 0.5 * half * half);
        assert!((chi_square_cdf(x, 6.0) - six).abs() < 1e-13);
    }
    // NIST/SEMATECH e-Handbook of Statistical Methods, section 1.3.6.7.4.
    for (degrees, chance, x) in [
        (3.0, 0.95, 7.815),
        (10.0, 0.99, 23.209),
        (30.0, 0.05, 18.493),
        (100.0, 0.95, 124.342),
    ] {
        assert!((chi_square_cdf(x, degrees) - chance).abs() < 1e-4);
    }
    assert_eq!(chi_square_cdf(0.0, 3.0), 0.0);
    assert_eq!(chi_square_cdf(f64::INFINITY, 3.0), 1.0);
    assert!(chi_square_cdf(1.0, 0.0).is_nan());
}
