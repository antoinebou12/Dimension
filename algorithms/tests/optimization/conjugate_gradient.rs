use algorithms::linear::solve_in_place;
use algorithms::optimization::conjugate_gradient::*;
use algorithms::statistic::distributions::normal;
use algorithms::statistic::random::Pcg32;

/// `A x` for a table that is stored row by row.
fn times(table: &[f64]) -> impl Fn(&[f64], &mut [f64]) + Copy {
    move |x, out| {
        for (out, row) in out.iter_mut().zip(table.chunks_exact(x.len())) {
            *out = row.iter().zip(x).map(|(a, b)| a * b).sum();
        }
    }
}

/// `A x` for a table with these numbers on the diagonal, and zeros elsewhere.
fn stretched(curvatures: &[f64]) -> impl Fn(&[f64], &mut [f64]) + Copy {
    move |x, out| {
        for ((out, x), c) in out.iter_mut().zip(x).zip(curvatures) {
            *out = c * x;
        }
    }
}

/// A random table that curves upwards in each direction.
fn random_bowl(n: usize, random: &mut Pcg32) -> Vec<f64> {
    let half: Vec<f64> = (0..n * n).map(|_| normal(random, 0.0, 1.0)).collect();
    let entry = |i: usize| -> f64 {
        let (row, column) = (i / n, i % n);
        let sum: f64 = (0..n)
            .map(|k| half[k * n + row] * half[k * n + column])
            .sum();
        sum + if row == column { 0.5 } else { 0.0 }
    };
    (0..n * n).map(entry).collect()
}

fn height(table: &[f64], goal: &[f64], x: &[f64]) -> f64 {
    let mut image = vec![0.0; x.len()];
    times(table)(x, &mut image);
    (0..x.len())
        .map(|i| x[i] * (0.5 * image[i] - goal[i]))
        .sum()
}

#[test]
fn it_agrees_with_elimination() {
    let mut random = Pcg32::new(3);
    for n in [1, 2, 5, 12] {
        let table = random_bowl(n, &mut random);
        let goal: Vec<f64> = (0..n).map(|_| normal(&mut random, 0.0, 1.0)).collect();
        let mut expected = goal.clone();
        solve_in_place(&mut table.clone(), &mut expected).unwrap();
        let (found, steps) = solve(times(&table), &goal, 1e-10, 4 * n).unwrap();
        assert!(steps <= 2 * n, "{steps} steps for {n} unknowns");
        for (a, b) in found.iter().zip(&expected) {
            assert!((a - b).abs() < 1e-7, "{a} and {b}");
        }
    }
}

#[test]
fn as_many_steps_as_there_are_groups_of_curvatures() {
    let mut random = Pcg32::new(5);
    let curvatures: Vec<f64> = (0..300).map(|i| [1.0, 4.0, 25.0][i % 3]).collect();
    let goal: Vec<f64> = (0..300).map(|_| normal(&mut random, 0.0, 1.0)).collect();
    let map = stretched(&curvatures);
    let mut search = ConjugateGradient::new(map, &goal, vec![0.0; 300]);
    let start = search.error();
    for _ in 0..2 {
        search.step(map).unwrap();
    }
    assert!(search.error() > 1e-3 * start);
    search.step(map).unwrap();
    assert!(search.error() < 1e-12 * start);
}

#[test]
fn directions_do_not_spoil_each_other() {
    let mut random = Pcg32::new(8);
    let table = random_bowl(8, &mut random);
    let map = times(&table);
    let goal: Vec<f64> = (0..8).map(|_| normal(&mut random, 0.0, 1.0)).collect();
    let mut search = ConjugateGradient::new(map, &goal, vec![0.0; 8]);
    let mut directions: Vec<Vec<f64>> = Vec::new();
    for _ in 0..5 {
        let direction = search.direction().to_vec();
        let mut image = vec![0.0; 8];
        map(&direction, &mut image);
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let own = dot(&direction, &image);
        for old in &directions {
            assert!(dot(old, &image).abs() < 1e-7 * own);
        }
        directions.push(direction);
        search.step(map).unwrap();
    }
}

#[test]
fn it_beats_walking_downhill_and_keeps_its_promise() {
    let curvatures: Vec<f64> = (0..100).map(|i| 1.0 + f64::from(i)).collect();
    let map = stretched(&curvatures);
    // The bottom is at 1 everywhere.
    let above = |x: &[f64]| -> f64 {
        let parts = x.iter().zip(&curvatures);
        parts.map(|(x, c)| 0.5 * c * (x - 1.0) * (x - 1.0)).sum()
    };
    let mut search = ConjugateGradient::new(map, &curvatures, vec![0.0; 100]);
    let mut downhill = vec![0.0; 100];
    let start = above(&downhill);
    for steps in 1..=40 {
        search.step(map).unwrap();
        steepest_step(map, &curvatures, &mut downhill).unwrap();
        let (own, other) = (above(search.place()), above(&downhill));
        assert!(own <= other * (1.0 + 1e-12));
        assert!(own <= start * promise(100.0, steps) * (1.0 + 1e-9));
    }
    assert!(above(search.place()) < 1e-4 * above(&downhill));
    assert_eq!(promise(100.0, 0), 1.0);
    assert_eq!(promise(1.0, 1), 0.0);
}

#[test]
fn the_polynomial_tells_what_is_left_along_each_direction() {
    let curvatures = [0.5, 1.0, 3.0, 7.0, 20.0];
    let map = stretched(&curvatures);
    let goal = [1.0, -2.0, 0.5, 3.0, 1.5];
    let mut search = ConjugateGradient::new(map, &goal, vec![0.0; 5]);
    let mut steps = Vec::new();
    for _ in 0..4 {
        steps.push(search.step(map).unwrap());
        for i in 0..5 {
            let bottom = goal[i] / curvatures[i];
            let left = (bottom - search.place()[i]) / bottom;
            assert!((left - leftover(&steps, curvatures[i])).abs() < 1e-10);
        }
        assert_eq!(leftover(&steps, 0.0), 1.0);
    }
}

#[test]
fn each_step_goes_to_the_lowest_point_of_its_line() {
    let mut random = Pcg32::new(21);
    let table = random_bowl(4, &mut random);
    let goal: Vec<f64> = (0..4).map(|_| normal(&mut random, 0.0, 1.0)).collect();
    let mut x = vec![1.0, -1.0, 2.0, 0.5];
    let before = x.clone();
    steepest_step(times(&table), &goal, &mut x).unwrap();
    let lowest = height(&table, &goal, &x);
    for part in [0.8, 0.99, 1.01, 1.2] {
        let near: Vec<f64> = before
            .iter()
            .zip(&x)
            .map(|(a, b)| a + part * (b - a))
            .collect();
        assert!(height(&table, &goal, &near) > lowest);
    }
}

#[test]
fn a_good_scale_makes_a_stretched_bowl_round() {
    let curvatures: Vec<f64> = (0..50).map(|i| 1.5_f64.powi(i % 20)).collect();
    let map = stretched(&curvatures);
    let goal = vec![1.0; 50];
    let mut search = ConjugateGradient::scaled(map, &goal, vec![0.0; 50], &curvatures);
    search.step(map).unwrap();
    assert!(search.error() < 1e-12);

    let mut plain = ConjugateGradient::new(map, &goal, vec![0.0; 50]);
    plain.step(map).unwrap();
    assert!(plain.error() > 0.1);
}

#[test]
fn it_notices_a_missing_bottom() {
    let saddle = stretched(&[1.0, -1.0]);
    let goal = [0.0, 1.0];
    assert_eq!(solve(saddle, &goal, 1e-9, 10), Err(NoBottom));
    let flat = stretched(&[1.0, 0.0]);
    assert_eq!(steepest_step(flat, &goal, &mut [0.0; 2]), Err(NoBottom));
    // At the bottom already, there is nothing to do.
    let map = stretched(&[1.0, 2.0]);
    let mut search = ConjugateGradient::new(map, &[1.0, 2.0], vec![1.0, 1.0]);
    let (length, keep) = (0.0, 0.0);
    assert_eq!(search.step(map), Ok(Step { length, keep }));
    assert_eq!(steepest_step(map, &[1.0, 2.0], &mut [1.0, 1.0]), Ok(0.0));
}

#[test]
fn conjugate_residual_solves_indefinite_saddle_point_system() {
    // Symmetric indefinite 4x4 saddle-point KKT matrix where CG hits negative curvature.
    let a: [f64; 16] = [
        3.0, 0.2, 1.0, 0.0, //
        0.2, 2.5, 0.0, 1.0, //
        1.0, 0.0, -0.5, 0.0, //
        0.0, 1.0, 0.0, -0.4,
    ];
    let b = [1.0, -0.5, 0.8, -0.3];
    let map = times(&a);

    // CG fails on negative curvature.
    assert_eq!(solve(map, &b, 1e-10, 12), Err(NoBottom));

    // CR solves monotonically in <= n iterations.
    let mut cr = ConjugateResidual::new(map, &b, vec![0.0; 4]);
    let mut prev_res = cr.residual_norm();
    for _ in 0..8 {
        let res = cr.step(map).unwrap();
        assert!(
            res <= prev_res + 1e-12,
            "CR residual grew: {prev_res} -> {res}"
        );
        prev_res = res;
        if res < 1e-11 {
            break;
        }
    }
    assert!(
        cr.residual_norm() < 1e-10,
        "CR residual = {}",
        cr.residual_norm()
    );

    let mut ax = [0.0; 4];
    map(cr.place(), &mut ax);
    for (lhs, rhs) in ax.iter().zip(b) {
        assert!((lhs - rhs).abs() < 1e-10, "{lhs} != {rhs}");
    }
}

#[test]
fn compare_linear_solvers_reports_all_four_methods() {
    let spd = compare_linear_solvers("spd-stretched", 16, 40);
    assert_eq!(spd.traces.len(), 4);
    let cg = spd
        .traces
        .iter()
        .find(|t| t.name == "Conjugate Gradient")
        .unwrap();
    let pcg = spd.traces.iter().find(|t| t.name == "Jacobi PCG").unwrap();
    assert!(!cg.diverged && !pcg.diverged);
    assert!(pcg.iters <= cg.iters);
    assert!(*pcg.residuals.last().unwrap() < 1e-7);

    let saddle = compare_linear_solvers("saddle-indefinite", 12, 40);
    assert_eq!(saddle.traces.len(), 4);
    let cg_s = saddle
        .traces
        .iter()
        .find(|t| t.name == "Conjugate Gradient")
        .unwrap();
    let cr_s = saddle
        .traces
        .iter()
        .find(|t| t.name == "Conjugate Residual")
        .unwrap();
    assert!(
        cg_s.diverged,
        "CG should reject indefinite saddle-point system"
    );
    assert!(
        !cr_s.diverged,
        "CR should converge on indefinite saddle-point system"
    );
    assert!(*cr_s.residuals.last().unwrap() < 1e-6);
}
