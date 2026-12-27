use algorithms::more_statistic::distributions::normal;
use algorithms::more_statistic::random::Pcg32;
use algorithms::optimization::proximal::*;

/// Measurements that only 3 of 40 columns explain, with a bit of noise.
fn few_causes(rows: usize) -> (Fit, Vec<f64>) {
    let mut random = Pcg32::new(12);
    let table: Vec<f64> = (0..rows * 40)
        .map(|_| normal(&mut random, 0.0, 1.0) / (rows as f64).sqrt())
        .collect();
    let mut truth = vec![0.0; 40];
    (truth[4], truth[17], truth[30]) = (3.0, -2.0, 1.5);
    let goal = table.as_chunks::<40>().0.iter().map(|row| {
        let exact: f64 = row.iter().zip(&truth).map(|(a, b)| a * b).sum();
        exact + 0.01 * normal(&mut random, 0.0, 1.0)
    });
    let goal = goal.collect();
    (Fit::new(table, 40, goal, 0.1), truth)
}

/// How far `x` is from the rules that hold at the lowest point: where a number is used, the slope
/// balances the price, and elsewhere it is not steeper than the price.
fn broken_rules(fit: &Fit, x: &[f64]) -> f64 {
    let mut slope = vec![0.0; x.len()];
    fit.slope(x, &mut slope);
    let miss = |(x, slope): (&f64, &f64)| {
        if *x == 0.0 {
            (slope.abs() - fit.price).max(0.0)
        } else {
            (slope + fit.price * x.signum()).abs()
        }
    };
    x.iter().zip(&slope).map(miss).fold(0.0, f64::max)
}

fn search(fit: &Fit, columns: usize, fast: bool, steps: usize) -> ProximalGradient {
    let mut search = ProximalGradient::new(vec![0.0; columns], fast);
    let length = 1.0 / fit.curvature();
    for _ in 0..steps {
        fit.improve(&mut search, length);
    }
    search
}

#[test]
fn shrink_finds_the_best_place_nearby() {
    for i in -40..=40 {
        let value = f64::from(i) / 10.0;
        for by in [0.0, 0.5, 1.3] {
            let cost = |x: f64| by * x.abs() + 0.5 * (x - value) * (x - value);
            let best = cost(shrink(value, by));
            for k in -500..=500 {
                assert!(best <= cost(f64::from(k) / 100.0) + 1e-12);
            }
        }
    }
}

#[test]
fn into_ball_only_moves_points_outside() {
    let mut inside = [0.3, -0.4];
    into_ball(&mut inside, 1.0);
    assert_eq!(inside, [0.3, -0.4]);
    let mut outside = [3.0, -4.0];
    into_ball(&mut outside, 1.0);
    assert!((outside[0] - 0.6).abs() < 1e-15 && (outside[1] + 0.8).abs() < 1e-15);
}

#[test]
fn columns_at_right_angles_have_a_formula() {
    // Then the best answer is the plain fit, shrunk by the price.
    let table = vec![2.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5];
    let fit = Fit::new(table, 3, vec![3.0, -0.4, 4.0], 0.7);
    let found = search(&fit, 3, false, 400);
    let expected = [
        shrink(6.0, 0.7) / 4.0,
        shrink(-0.4, 0.7),
        shrink(2.0, 0.7) / 0.25,
    ];
    for (a, b) in found.place().iter().zip(expected) {
        assert!((a - b).abs() < 1e-9, "{a} and {b}");
    }
}

#[test]
fn it_finds_the_few_causes() {
    // Fewer measurements than columns, so a plain fit has no single answer.
    let (fit, truth) = few_causes(30);
    for fast in [false, true] {
        let found = search(&fit, 40, fast, 3000);
        assert!(broken_rules(&fit, found.place()) < 1e-9, "fast: {fast}");
        for (i, (x, truth)) in found.place().iter().zip(&truth).enumerate() {
            assert_eq!(*x == 0.0, *truth == 0.0, "column {i}: {x}");
            assert!((x - truth).abs() < 0.4);
        }
    }
}

#[test]
fn best_stops_by_itself() {
    let (fit, _) = few_causes(60);
    let (x, steps) = fit.best(1e-12, 100_000);
    assert!(steps < 1000, "{steps} steps");
    assert!(broken_rules(&fit, &x) < 1e-10);
    assert_eq!(fit.best(1e-12, 3).1, 3);
    // A table of zeros has no slope, and no reason to use any column.
    let empty = Fit::new(vec![0.0; 6], 3, vec![1.0; 2], 0.0);
    assert_eq!(empty.best(1e-12, 10), (vec![0.0; 3], 0));
}

#[test]
fn a_high_price_leaves_everything_out() {
    let (mut fit, _) = few_causes(30);
    let highest = fit.highest_price();
    fit.price = 1.001 * highest;
    assert!(search(&fit, 40, true, 50).place().iter().all(|x| *x == 0.0));
    fit.price = 0.99 * highest;
    let found = search(&fit, 40, true, 500);
    assert_eq!(found.place().iter().filter(|x| **x != 0.0).count(), 1);
}

#[test]
fn the_curvature_is_the_largest_one() {
    // For a table with numbers only on the diagonal, it is the square of the largest one.
    for scale in [1.0, 0.01] {
        let table = vec![3.0 * scale, 0.0, 0.0, scale];
        let fit = Fit::new(table, 2, vec![5.0, 5.0], 0.0);
        let part = fit.curvature() / (9.0 * scale * scale);
        assert!((part - 1.0).abs() < 1e-9, "{part}");
    }
    let (fit, _) = few_causes(30);
    let most = fit.curvature();
    let mut random = Pcg32::new(4);
    let plain = Fit::new(vec![0.0; 40], 40, vec![0.0], 0.0);
    assert_eq!(plain.curvature(), 0.0);
    for _ in 0..100 {
        let mut x: Vec<f64> = (0..40).map(|_| normal(&mut random, 0.0, 1.0)).collect();
        into_ball(&mut x, 1.0);
        // Along x, the slope changes by at most the curvature.
        let (mut here, mut there) = (vec![0.0; 40], vec![0.0; 40]);
        fit.slope(&vec![0.0; 40], &mut here);
        fit.slope(&x, &mut there);
        let change: f64 = here
            .iter()
            .zip(&there)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        assert!(change.sqrt() <= most * (1.0 + 1e-9));
    }
}

#[test]
fn the_fast_version_keeps_its_promise() {
    // After k steps, the height above the bottom is at most 2 · curvature · |start − best|² / k².
    let (fit, _) = few_causes(60);
    let best = search(&fit, 40, true, 5000).place().to_vec();
    let bottom = fit.value(&best);
    let far: f64 = best.iter().map(|x| x * x).sum();
    let most = fit.curvature();
    let mut plain = ProximalGradient::new(vec![0.0; 40], false);
    let mut fast = ProximalGradient::new(vec![0.0; 40], true);
    let mut last = f64::INFINITY;
    for k in 1..=60 {
        fit.improve(&mut plain, 1.0 / most);
        fit.improve(&mut fast, 1.0 / most);
        let k = f64::from(k);
        let (slow, quick) = (fit.value(plain.place()), fit.value(fast.place()));
        assert!(slow <= last + 1e-12, "the plain version never goes up");
        assert!(slow - bottom <= most * far / (2.0 * k) + 1e-12);
        assert!(quick - bottom <= 2.0 * most * far / ((k + 1.0) * (k + 1.0)) + 1e-12);
        last = slow;
    }
}

#[test]
fn it_stops_at_walls() {
    // The lowest point of (x − 3)² + (y − 1)² in the box from 0 to 2, and in a circle.
    let slope = |at: &[f64], out: &mut [f64]| {
        (out[0], out[1]) = (2.0 * (at[0] - 3.0), 2.0 * (at[1] - 1.0));
    };
    let mut walled = ProximalGradient::new(vec![0.5, 2.0], true);
    let mut round = walled.clone();
    for _ in 0..200 {
        walled.step(0.3, slope, |x, _| {
            x.iter_mut().for_each(|x| *x = x.clamp(0.0, 2.0))
        });
        round.step(0.3, slope, |x, _| into_ball(x, 1.0));
    }
    assert_eq!(walled.place()[0], 2.0);
    assert!((walled.place()[1] - 1.0).abs() < 1e-9);
    let size = 10.0_f64.sqrt();
    assert!((round.place()[0] - 3.0 / size).abs() < 1e-9);
    assert!((round.place()[1] - 1.0 / size).abs() < 1e-9);
}

#[test]
fn walking_over_the_kink_gives_no_zeros() {
    let (fit, _) = few_causes(60);
    let bottom = fit.value(search(&fit, 40, true, 3000).place());
    let most = fit.curvature();
    let mut x = vec![0.0; 40];
    for k in 1..=300 {
        fit.walk(&mut x, 1.0 / (most * f64::from(k).sqrt()));
    }
    let walked = fit.value(&x) - bottom;
    let proximal = fit.value(search(&fit, 40, false, 300).place()) - bottom;
    assert!(
        walked > 100.0 * proximal.max(1e-12),
        "{walked} and {proximal}"
    );
    assert!(x.iter().all(|x| *x != 0.0));
}
