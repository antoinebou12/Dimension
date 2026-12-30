//! The steps of Gaussian elimination and LU against the real solver.

use mathlib::linear::elimination::{
    Action, Answer, LuOptions, condition_number, corners, lu_steps, lu_work, solve_steps,
};
use mathlib::{Lu, Matrix, Storage, Vector, solve};

fn square(n: usize, rows: &[f64]) -> Matrix<f64> {
    Matrix::from_vec(rows, n, n, Storage::Row)
}

/// Systems with whole numbers from −9 to 9, always the same ones.
fn samples(n: usize) -> Vec<(Matrix<f64>, Vector<f64>)> {
    let mut seed = 7_u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((seed >> 33) % 19) as f64 - 9.0
    };
    let mut numbers = |count| (0..count).map(|_| next()).collect::<Vec<_>>();
    (0..200)
        .map(|_| (square(n, &numbers(n * n)), Vector::from_slice(&numbers(n))))
        .collect()
}

fn close(a: &[f64], b: &[f64]) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| (a - b).abs() < 1e-9 * (1.0 + b.abs()))
}

fn product(a: &Matrix<f64>, x: &[f64]) -> Vec<f64> {
    (0..a.rows())
        .map(|i| (0..a.cols()).map(|j| a.get(i, j) * x[j]).sum())
        .collect()
}

#[test]
fn elimination_finds_the_x_of_the_solver_and_keeps_it_in_every_step() {
    let mut seen = 0;
    for (a, b) in (2..=4).flat_map(samples) {
        let Ok(x) = solve(&a, &b) else { continue };
        if condition_number(&a) > 1e6 {
            continue;
        }
        let trace = solve_steps(&a, &b).unwrap();
        let Answer::One(found) = &trace.answer else {
            panic!("{:?}", trace.answer)
        };
        assert!(close(found, x.data()), "{found:?} {x:?}");
        // No step may change what the equations say.
        for step in &trace.steps {
            assert!(close(&product(&step.a, x.data()), &step.b), "{step:?}");
        }
        seen += 1;
    }
    assert!(seen > 500);
}

#[test]
fn factors_are_exactly_those_of_the_library() {
    for (a, b) in (2..=4).flat_map(samples) {
        let steps = lu_steps(&a, &b, LuOptions::default()).unwrap();
        let last = steps.last().unwrap();
        let Ok(real) = Lu::new(&a) else {
            assert!(matches!(last.action, Action::NoPivot { .. }));
            continue;
        };
        assert_eq!(last.order, real.pivot());
        assert_eq!(last.x, real.solve(&b).data());
        for i in 0..a.rows() {
            for j in 0..a.rows() {
                assert_eq!(last.lu.get(i, j), real.lu().get(i, j));
            }
        }
    }
}

#[test]
fn planes_can_share_a_line_or_form_a_tent() {
    // On the left, the third equation is the sum of the first two.
    let a = square(3, &[1.0, 1.0, 1.0, 1.0, -1.0, 2.0, 2.0, 0.0, 3.0]);
    let shared = solve_steps(&a, &Vector::from_slice(&[3.0, 1.0, 4.0])).unwrap();
    let Answer::Many { point, directions } = shared.answer else {
        panic!("the planes share a line");
    };
    assert!(close(&product(&a, &point), &[3.0, 1.0, 4.0]));
    assert_eq!(directions.len(), 1);
    assert!(close(&product(&a, &directions[0]), &[0.0; 3]));
    let tent = solve_steps(&a, &Vector::from_slice(&[3.0, 1.0, 6.0])).unwrap();
    assert_eq!(tent.answer, Answer::None { row: 2 });
}

#[test]
fn rounding_does_not_hide_that_a_matrix_is_singular() {
    let a = square(3, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]);
    let trace = solve_steps(&a, &Vector::from_slice(&[0.6, 1.5, 2.4])).unwrap();
    assert!(matches!(trace.answer, Answer::Many { .. }), "{trace:?}");
}

#[test]
fn a_tiny_pivot_ruins_the_answer_without_swaps() {
    let a = square(2, &[1e-8, 1.0, 1.0, 1.0]);
    let b = Vector::from_slice(&[1.0, 2.0]);
    let x = |swaps, single| {
        let steps = lu_steps(&a, &b, LuOptions { swaps, single }).unwrap();
        steps.last().unwrap().x.clone()
    };
    assert_eq!(x(false, true), [0.0, 1.0]);
    assert_eq!(x(true, true), [1.0, 1.0]);
    // From Cramer's rule.
    let exact = [1.0 / (1.0 - 1e-8), (1.0 - 2e-8) / (1.0 - 1e-8)];
    assert!(close(&x(true, false), &exact));
}

#[test]
fn without_swaps_a_zero_pivot_stops_the_work() {
    let a = square(2, &[0.0, 1.0, 1.0, 0.0]);
    let b = Vector::from_slice(&[2.0, 3.0]);
    let last = |swaps| {
        let options = LuOptions {
            swaps,
            ..LuOptions::default()
        };
        lu_steps(&a, &b, options).unwrap().pop().unwrap()
    };
    assert_eq!(last(false).action, Action::NoPivot { column: 0 });
    assert_eq!(last(true).x, [3.0, 2.0]);
}

#[test]
fn the_formula_for_the_work_counts_every_operation() {
    for n in 1..40_u64 {
        // A row below the pivot needs one division and one product for each number to its right.
        let factor: u64 = (0..n).map(|below| below * (1 + below)).sum();
        let solve: u64 = (0..n).map(|known| known + (known + 1)).sum();
        assert_eq!(lu_work(n), (factor, solve));
    }
}

#[test]
fn the_condition_number_limits_how_far_the_corners_go() {
    let stretch = square(2, &[3.0, 0.0, 0.0, 0.5]);
    assert!((condition_number(&stretch) - 6.0).abs() < 1e-9);
    let flat = square(2, &[1.0, 2.0, 2.0, 4.0]);
    assert!(condition_number(&flat).is_infinite());

    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    for (a, b) in samples(3) {
        let condition = condition_number(&a);
        if condition > 1e6 || norm(b.data()) == 0.0 {
            continue;
        }
        let x = solve(&a, &b).unwrap();
        let all = corners(&a, &b, 0.01).unwrap();
        assert_eq!(all.len(), 8);
        for (bits, corner) in all.iter().enumerate() {
            let off = |i: usize| if bits >> i & 1 == 1 { 0.01 } else { -0.01 };
            let moved: Vec<f64> = (0..3).map(|i| b.get(i) + off(i)).collect();
            assert!(close(&product(&a, corner.data()), &moved));
            let step: Vec<f64> = (0..3).map(|i| corner.get(i) - x.get(i)).collect();
            let limit = condition * (0.01 * 3.0_f64.sqrt()) / norm(b.data());
            assert!(norm(&step) <= norm(x.data()) * limit * (1.0 + 1e-9));
        }
    }
}
