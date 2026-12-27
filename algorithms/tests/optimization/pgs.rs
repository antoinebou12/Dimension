use algorithms::linear::solve_in_place;
use algorithms::more_statistic::distributions::normal;
use algorithms::more_statistic::random::Pcg32;
use algorithms::optimization::pgs::*;

const FREE: f64 = f64::INFINITY;

/// A random bowl that curves upwards in each direction: its table, its goal and both limits.
fn random_bowl(n: usize, random: &mut Pcg32) -> [Vec<f64>; 4] {
    let half: Vec<f64> = (0..n * n).map(|_| normal(random, 0.0, 1.0)).collect();
    let entry = |i: usize| -> f64 {
        let (row, column) = (i / n, i % n);
        let sum: f64 = (0..n)
            .map(|k| half[k * n + row] * half[k * n + column])
            .sum();
        sum + if row == column { 0.3 } else { 0.0 }
    };
    let table = (0..n * n).map(entry).collect();
    let goal = (0..n).map(|_| normal(random, 0.0, 2.0)).collect();
    let low = (0..n).map(|_| -random.unit()).collect();
    let high = (0..n).map(|_| random.unit()).collect();
    [table, goal, low, high]
}

/// The lowest point by trying all ways in which each unknown is free or at a limit.
fn try_all(table: &[f64], goal: &[f64], low: &[f64], high: &[f64]) -> Vec<f64> {
    let n = goal.len();
    let height = |x: &[f64]| -> f64 {
        let row = |i: usize| (0..n).map(|k| table[i * n + k] * x[k]).sum::<f64>();
        (0..n).map(|i| x[i] * (0.5 * row(i) - goal[i])).sum()
    };
    let mut best = low.to_vec();
    for choice in 0..3_usize.pow(n as u32) {
        let kind = |i: usize| choice / 3_usize.pow(i as u32) % 3;
        // An unknown at a limit gets the equation "x = limit".
        let (mut a, mut x) = (vec![0.0; n * n], vec![0.0; n]);
        for i in 0..n {
            if kind(i) == 0 {
                a[i * n..][..n].copy_from_slice(&table[i * n..][..n]);
                x[i] = goal[i];
            } else {
                a[i * n + i] = 1.0;
                x[i] = if kind(i) == 1 { low[i] } else { high[i] };
            }
        }
        solve_in_place(&mut a, &mut x).unwrap();
        let allowed = (0..n).all(|i| x[i] >= low[i] - 1e-12 && x[i] <= high[i] + 1e-12);
        if allowed && height(&x) < height(&best) {
            best = x;
        }
    }
    best
}

#[test]
fn it_agrees_with_trying_everything() {
    let mut random = Pcg32::new(17);
    for _ in 0..20 {
        let [table, goal, low, high] = random_bowl(5, &mut random);
        let expected = try_all(&table, &goal, &low, &high);
        let bowl = Bounded::new(table, goal, low, high).unwrap();
        let mut found = [0.0; 5];
        assert!(bowl.solve(&mut found, 1e-11, 20_000) < 20_000);
        for (a, b) in found.iter().zip(&expected) {
            assert!((a - b).abs() < 1e-8, "{found:?} and {expected:?}");
        }
    }
}

#[test]
fn each_sweep_makes_it_better() {
    let mut random = Pcg32::new(2);
    for overshoot in [0.5, 1.0, 1.5, 1.95] {
        let [table, goal, low, high] = random_bowl(8, &mut random);
        let bowl = Bounded::new(table, goal, low, high).unwrap();
        let mut x = vec![0.0; 8];
        let mut last = bowl.value(&x);
        for _ in 0..50 {
            bowl.sweep(&mut x, 0..8, overshoot);
            let value = bowl.value(&x);
            assert!(value <= last + 1e-12);
            last = value;
        }
    }
}

#[test]
fn limiting_the_free_answer_is_not_enough() {
    // Without limits, the bottom is at (2, −3), and the closest allowed point is (2, 0).
    let table = vec![2.0, 1.0, 1.0, 2.0];
    let goal = vec![1.0, -4.0];
    let bowl = Bounded::new(table, goal, vec![0.0; 2], vec![FREE; 2]).unwrap();
    let mut x = vec![0.0; 2];
    bowl.solve(&mut x, 1e-12, 100);
    assert_eq!(x, [0.5, 0.0]);
    assert!(bowl.value(&x) < bowl.value(&[2.0, 0.0]));
}

#[test]
fn moving_all_at_once_can_fail() {
    let table = vec![1.0, 0.9, 0.9, 0.9, 1.0, 0.9, 0.9, 0.9, 1.0];
    let far = vec![1e9; 3];
    let bowl = Bounded::new(table, vec![1.0; 3], vec![-1e9; 3], far).unwrap();
    let (mut one_by_one, mut together) = (vec![0.0; 3], vec![0.0; 3]);
    for _ in 0..200 {
        bowl.sweep(&mut one_by_one, 0..3, 1.0);
        bowl.move_all(&mut together);
    }
    assert!(bowl.error(&one_by_one) < 1e-9);
    assert!(bowl.error(&together) > 1e6);
}

#[test]
fn each_box_carries_the_weight_above_it() {
    let masses = [3.0, 1.0, 2.0, 0.5, 1.5];
    let bowl = stack(&masses, &[0.0; 5]).unwrap();
    let mut forces = vec![0.0; 5];
    bowl.solve(&mut forces, 1e-12, 100_000);
    for (i, force) in forces.iter().enumerate() {
        let above: f64 = masses[i..].iter().sum();
        assert!(
            (force - above).abs() < 1e-8,
            "force {i}: {force}, not {above}"
        );
    }
}

#[test]
fn boxes_that_are_pulled_up_come_apart() {
    // The upper two boxes weigh 2 together, and a rope pulls the lower one of them up with 5.
    let bowl = stack(&[1.0, 1.0, 1.0], &[0.0, 5.0, 0.0]).unwrap();
    let mut forces = vec![0.0; 3];
    bowl.solve(&mut forces, 1e-13, 10_000);
    // The lowest box stays on the ground. The others speed up with 5 / 2 − 1 = 1.5, so the top
    // one feels 1 + 1.5.
    for (force, expected) in forces.iter().zip([1.0, 0.0, 2.5]) {
        assert!((force - expected).abs() < 1e-9, "{forces:?}");
    }
}

#[test]
fn order_and_a_good_start_save_sweeps() {
    let bowl = stack(&[1.0; 10], &[0.0; 10]).unwrap();
    // At first, only the ground pushes. This travels up in one sweep, or by one box per sweep.
    let (mut up, mut down) = (vec![0.0; 10], vec![0.0; 10]);
    bowl.sweep(&mut up, 0..10, 1.0);
    bowl.sweep(&mut down, (0..10).rev(), 1.0);
    assert!(up.iter().all(|force| *force > 0.0));
    assert_eq!(down.iter().filter(|force| **force > 0.0).count(), 1);

    let cold = bowl.solve(&mut [0.0; 10], 1e-3, 10_000);
    let mut warm: Vec<f64> = (0..10).map(|i| 1.05 * f64::from(10 - i)).collect();
    assert!(bowl.solve(&mut warm, 1e-3, 10_000) < cold);

    // A heavy box on top of light ones is the hard case.
    let mut masses = [1.0; 10];
    masses[9] = 50.0;
    let hard = stack(&masses, &[0.0; 10]).unwrap();
    assert!(hard.solve(&mut [0.0; 10], 1e-3, 100_000) > 2 * cold);
}

#[test]
fn wrong_input_is_refused() {
    let one = |table, goal, low, high| Bounded::new(table, goal, low, high).unwrap_err();
    assert_eq!(
        one(vec![1.0; 3], vec![1.0; 2], vec![0.0; 2], vec![1.0; 2]),
        BoundedError::Size
    );
    let skew = vec![1.0, 0.5, 0.2, 1.0];
    assert_eq!(
        one(skew, vec![1.0; 2], vec![0.0; 2], vec![1.0; 2]),
        BoundedError::NotSymmetric(1)
    );
    assert_eq!(
        one(vec![0.0], vec![1.0], vec![0.0], vec![1.0]),
        BoundedError::Flat(0)
    );
    assert_eq!(
        one(vec![1.0], vec![1.0], vec![2.0], vec![1.0]),
        BoundedError::Limits(0)
    );
    assert_eq!(stack(&[1.0], &[]), Err(BoundedError::Size));
    assert_eq!(stack(&[1.0, 0.0], &[0.0; 2]), Err(BoundedError::Flat(1)));
}
