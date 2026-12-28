use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::more_statistic::gaussian::{Ellipse, Gaussian};
use algorithms::more_statistic::kalman::{
    Estimate, Motion, Sensor, place_sensor, steady_gain, straight_on,
};

/// One number that is measured directly.
fn ruler(error: f64) -> Sensor<1, 1> {
    Sensor {
        view: [[1.0]],
        noise: [[error * error]],
    }
}

/// One number that drifts by chance.
fn drifting(drift: f64) -> Motion<1> {
    Motion {
        step: [[1.0]],
        push: [0.0],
        noise: [[drift * drift]],
    }
}

fn close(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit, "{a} and {b}");
}

/// The ellipse of the place in the plane.
fn ellipse(estimate: &Estimate<4>) -> Ellipse {
    let p = &estimate.covariance;
    Ellipse::of([[p[0][0], p[0][1]], [p[1][0], p[1][1]]])
}

#[test]
fn a_constant_value_gets_the_weighted_mean() {
    let mut random = Pcg32::new(4);
    let mut estimate = Estimate {
        mean: [3.0],
        covariance: [[25.0]],
    };
    // Each measurement counts by one divided by its variance.
    let (mut sum, mut weights) = (3.0 / 25.0, 1.0 / 25.0);
    for _ in 0..200 {
        let error = 0.2 + 3.0 * random.unit();
        let measured = normal(&mut random, 7.0, error);
        estimate.correct(&ruler(error), [measured]).unwrap();
        sum += measured / (error * error);
        weights += 1.0 / (error * error);
        close(estimate.mean[0], sum / weights, 1e-10);
        close(estimate.covariance[0][0], 1.0 / weights, 1e-12);
    }
}

#[test]
fn one_correction_is_the_product_of_two_gaussians() {
    let guess = Gaussian::new([1.0, 2.0], [[3.0, 1.0], [1.0, 2.0]]).unwrap();
    let noise = [[0.5, -0.2], [-0.2, 1.5]];
    let measured = Gaussian::new([4.0, -1.0], noise).unwrap();
    let (_, both) = guess.times(&measured).unwrap();
    let mut estimate = Estimate {
        mean: guess.mean(),
        covariance: guess.covariance(),
    };
    let sensor = Sensor {
        view: [[1.0, 0.0], [0.0, 1.0]],
        noise,
    };
    estimate.correct(&sensor, measured.mean()).unwrap();
    for i in 0..2 {
        close(estimate.mean[i], both.mean()[i], 1e-12);
        let rows = estimate.covariance[i].iter().zip(both.covariance()[i]);
        rows.for_each(|(a, b)| close(*a, b, 1e-12));
    }
}

#[test]
fn the_gain_settles_to_the_solution_of_the_riccati_equation() {
    for (drift, error) in [(1.0, 1.0), (0.1, 2.0), (3.0, 0.5)] {
        for start in [1e-6, 1.0, 1e6] {
            let mut estimate = Estimate {
                mean: [0.0],
                covariance: [[start]],
            };
            let mut gain = 0.0;
            for _ in 0..500 {
                estimate.predict(&drifting(drift));
                let before = estimate.covariance[0][0];
                gain = estimate.correct(&ruler(error), [1.0]).unwrap().gain[0][0];
                close(
                    estimate.covariance[0][0],
                    (1.0 - gain) * before,
                    1e-9 * before,
                );
            }
            close(gain, steady_gain(drift, error), 1e-12);
            // The gain times the variance of the measurement is what stays unknown.
            close(estimate.covariance[0][0], gain * error * error, 1e-12);
        }
    }
}

#[test]
fn the_covariance_stays_symmetric_and_positive_for_a_long_time() {
    // From a very wide start and with a sharp sensor, where rounding hurts the most.
    for (unrest, error, steps) in [
        (5.0, 0.4, 100_000),
        (1e-3, 1e-5, 20_000),
        (30.0, 3.0, 20_000),
    ] {
        let (motion, sensor) = (straight_on(0.1, unrest), place_sensor([error, 2.0 * error]));
        let mut random = Pcg32::new(9);
        let mut estimate = Estimate {
            mean: [0.0; 4],
            covariance: std::array::from_fn(|i| {
                std::array::from_fn(|j| if i == j { 1e8 } else { 0.0 })
            }),
        };
        for step in 0..steps {
            estimate.predict(&motion);
            // Every now and then, measurements fail for a while.
            if step % 1000 > 50 {
                let noise = [1.0, 2.0].map(|k| normal(&mut random, 0.0, k * error));
                estimate.correct(&sensor, noise).unwrap();
            }
            let p = &estimate.covariance;
            for i in 0..4 {
                assert!(p[i][i] > 0.0 && p[i][i].is_finite());
                for j in 0..i {
                    assert_eq!(p[i][j].to_bits(), p[j][i].to_bits(), "step {step}");
                }
            }
            if step % 100 == 0 {
                // Fails if some direction has no width.
                Gaussian::new(estimate.mean, *p).unwrap();
            }
        }
    }
}

#[test]
fn the_formula_of_joseph_survives_where_the_short_one_does_not() {
    let (before, noise): (f64, f64) = (1e12, 1e-6);
    let gain = before / (before + noise);
    assert_eq!((1.0 - gain) * before, 0.0, "the short formula says exact");
    let mut estimate = Estimate {
        mean: [0.0],
        covariance: [[before]],
    };
    estimate.correct(&ruler(1e-3), [5.0]).unwrap();
    close(estimate.covariance[0][0], noise, 1e-12);
}

#[test]
fn the_errors_are_as_large_as_the_filter_says() {
    let errors = [0.5, 0.2];
    let (motion, sensor) = (straight_on(0.1, 4.0), place_sensor(errors));
    let mut random = Pcg32::new(21);
    let runs = 1500;
    let steps = 40;
    let (mut state_errors, mut surprises, mut inside) = (0.0, 0.0, 0);
    let mut together = 0.0;
    for _ in 0..runs {
        // The true start comes from the first guess, and the truth moves as the filter thinks.
        let start = Gaussian::new(
            [1.0, -2.0, 0.5, 0.0],
            std::array::from_fn(|i| std::array::from_fn(|j| if i == j { 2.0 } else { 0.0 })),
        )
        .unwrap();
        let mut truth = start.sample(&mut random);
        let mut estimate = Estimate {
            mean: start.mean(),
            covariance: start.covariance(),
        };
        let mut last = [0.0; 2];
        for _ in 0..steps {
            let push = [0, 1].map(|_| normal(&mut random, 0.0, 4.0));
            for i in 0..2 {
                truth[i] += 0.1 * truth[i + 2] + 0.005 * push[i];
                truth[i + 2] += 0.1 * push[i];
            }
            estimate.predict(&motion);
            let measured = [0, 1].map(|i| normal(&mut random, truth[i], errors[i]));
            let correction = estimate.correct(&sensor, measured).unwrap();
            surprises += correction.distance;
            together += correction.surprise[0] * last[0] + correction.surprise[1] * last[1];
            last = correction.surprise;
        }
        let off = Gaussian::new(estimate.mean, estimate.covariance).unwrap();
        state_errors += off.squared_distance(truth);
        let p = &estimate.covariance;
        let near = Gaussian::new(
            [estimate.mean[0], estimate.mean[1]],
            [[p[0][0], p[0][1]], [p[1][0], p[1][1]]],
        );
        inside += usize::from(near.unwrap().squared_distance([truth[0], truth[1]]) <= 4.0);
    }
    let runs = f64::from(runs);
    let all = runs * f64::from(steps);
    // The squared distance follows a chi-squared distribution: its mean is the number of unknowns,
    // and its variance twice that. The limits are four standard deviations of the average.
    close(state_errors / runs, 4.0, 4.0 * (8.0 / runs).sqrt());
    close(surprises / all, 2.0, 4.0 * (4.0 / all).sqrt());
    // The ellipse of two standard deviations holds 1 − e⁻² of all places.
    close(
        inside as f64 / runs,
        0.8647,
        4.0 * (0.8647 * 0.1353 / runs).sqrt(),
    );
    // A surprise tells nothing about the next one. If it did, the filter would have missed it.
    close(together / all, 0.0, 0.01);
}

#[test]
fn a_missing_measurement_only_widens_the_ellipse() {
    let (motion, sensor) = (straight_on(0.1, 3.0), place_sensor([0.5, 0.5]));
    let mut estimate = Estimate {
        mean: [0.0, 0.0, 2.0, 1.0],
        covariance: straight_on(1.0, 1.0).noise,
    };
    for i in 1..=50 {
        estimate.predict(&motion);
        let t = 0.1 * f64::from(i);
        estimate.correct(&sensor, [2.0 * t, t]).unwrap();
    }
    let settled = ellipse(&estimate);
    let mut before = settled;
    let start = estimate.mean;
    for i in 1..=20 {
        estimate.predict(&motion);
        let now = ellipse(&estimate);
        assert!(now.radii[0] > before.radii[0] && now.radii[1] > before.radii[1]);
        before = now;
        // The guess goes on straight at the same speed.
        for k in 0..2 {
            close(
                estimate.mean[k],
                start[k] + 0.1 * f64::from(i) * start[k + 2],
                1e-9,
            );
        }
    }
    assert!(before.radii[0] > 5.0 * settled.radii[0]);
    // The first measurement after the gap makes it narrow again.
    estimate.correct(&sensor, [0.0, 0.0]).unwrap();
    assert!(ellipse(&estimate).radii[0] < 0.5);
}

#[test]
fn two_exact_sources_that_disagree_are_an_error() {
    let mut estimate = Estimate {
        mean: [1.0],
        covariance: [[0.0]],
    };
    assert!(estimate.correct(&ruler(0.0), [2.0]).is_err());
    assert_eq!(estimate.mean, [1.0]);
}
