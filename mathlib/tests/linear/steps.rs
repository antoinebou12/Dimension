//! The traces for the pages must agree with the real decompositions of mathlib.

use mathlib::decomposition::svd_steps::{SvdStep, TooWide, svd_steps, turn_stretch_turn};
use mathlib::linear::chol_steps::{
    CholeskyAction, bowl_axes, cholesky_steps, cholesky_work, lu_work, normal_points,
};
use mathlib::linear::damped::{TwoLinkArm, damped_gain, damped_steps, directions, trade_off};
use mathlib::linear::householder::{householder_steps, least_squares_errors};
use mathlib::{
    CholError, Cholesky, Matrix, Qr, QrError, Storage, Vector, damped_least_squares, solve,
    svd_econ,
};

/// A matrix from its rows.
fn m<const R: usize, const C: usize>(rows: [[f64; C]; R]) -> Matrix<f64> {
    let mut out = Matrix::with_storage(R, C, Storage::Column);
    for (i, row) in rows.iter().enumerate() {
        for (j, &value) in row.iter().enumerate() {
            out.set(i, j, value);
        }
    }
    out
}

fn times(a: &Matrix<f64>, b: &Matrix<f64>) -> Matrix<f64> {
    let mut out = Matrix::with_storage(a.rows(), b.cols(), Storage::Column);
    a.mul_into(b, &mut out);
    out
}

#[track_caller]
fn close(a: &Matrix<f64>, b: &Matrix<f64>, tolerance: f64) {
    assert_eq!((a.rows(), a.cols()), (b.rows(), b.cols()));
    for i in 0..a.rows() {
        for j in 0..a.cols() {
            let (x, y) = (a.get(i, j), b.get(i, j));
            assert!((x - y).abs() <= tolerance, "[{i}, {j}]: {x} and {y}");
        }
    }
}

#[track_caller]
fn near(a: &[f64], b: &[f64], tolerance: f64) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() <= tolerance, "{a:?} and {b:?}");
    }
}

#[track_caller]
fn right_angles(q: &Matrix<f64>) {
    let mut one = Matrix::with_storage(q.cols(), q.cols(), Storage::Column);
    one.set_identity();
    close(&times(&q.transpose(), q), &one, 1e-12);
}

/// Numbers without a pattern, the same in every run.
fn random(rows: usize, cols: usize, seed: u32) -> Matrix<f64> {
    normal_points(rows, cols, seed)
}

#[test]
fn cholesky_trace_ends_with_the_factor_of_mathlib() {
    for n in 1..6 {
        let g = random(n, n + 2, 7 + n as u32);
        let a = times(&g, &g.transpose());
        let trace = cholesky_steps(&a).unwrap();
        close(&trace.last().l, Cholesky::new(&a).unwrap().l(), 1e-12);
        assert!(trace.downhill.is_none());
        for step in &trace.steps {
            if let CholeskyAction::Start | CholeskyAction::Subtract(_) = step.action {
                let mut sum = times(&step.l, &step.l.transpose());
                for (s, r) in sum.data_mut().iter_mut().zip(step.rest.data()) {
                    *s += r;
                }
                close(&sum, &a, 1e-12);
            }
        }
        let b: Vec<f64> = (0..n).map(|i| i as f64 - 1.5).collect();
        let (_, x) = trace.solve(&b).unwrap();
        let want = Cholesky::new(&a).unwrap().solve(&Vector::from_slice(&b));
        near(&x, want.data(), 1e-9);
    }
}

#[test]
fn cholesky_stops_at_a_saddle_and_finds_the_way_down() {
    let height = |a: &Matrix<f64>, x: &[f64]| -> f64 {
        let n = x.len();
        (0..n)
            .map(|i| (0..n).map(|j| x[i] * a.get(i, j) * x[j]).sum::<f64>())
            .sum()
    };
    for (a, column, pivot) in [
        (m([[1.0, 2.0], [2.0, 1.0]]), 1, -3.0),
        (m([[1.0, 1.0], [1.0, 1.0]]), 1, 0.0),
        (m([[-1.0, 0.0], [0.0, 1.0]]), 0, -1.0),
        (
            m([[4.0, 2.0, 2.0], [2.0, 5.0, 3.0], [2.0, 3.0, 1.0]]),
            2,
            -1.0,
        ),
    ] {
        let trace = cholesky_steps(&a).unwrap();
        assert_eq!(trace.last().action, CholeskyAction::Stop(column));
        assert_eq!(Cholesky::new(&a).unwrap_err(), CholError::NotSPD);
        let x = trace.downhill.as_ref().unwrap();
        assert!((height(&a, x) - pivot).abs() < 1e-12);
        assert!(trace.solve(&vec![1.0; a.rows()]).is_none());
        assert!(bowl_axes(&a).unwrap().0[0] < 1e-12);
    }
    let lopsided = m([[2.0, 1.0], [0.0, 2.0]]);
    assert_eq!(cholesky_steps(&lopsided).unwrap_err(), CholError::NotSPD);
    let wide = m([[2.0, 1.0]]);
    assert_eq!(cholesky_steps(&wide).unwrap_err(), CholError::NotSquare);
}

#[test]
fn axes_of_a_bowl_are_eigenvectors() {
    let a = m([[2.0, 1.0, 0.0], [1.0, -3.0, 2.0], [0.0, 2.0, 1.0]]);
    let (curvatures, axes) = bowl_axes(&a).unwrap();
    right_angles(&axes);
    let mut stretched = axes.clone();
    for (j, curvature) in curvatures.iter().enumerate() {
        for i in 0..3 {
            stretched.set(i, j, axes.get(i, j) * curvature);
        }
    }
    close(&times(&a, &axes), &stretched, 1e-12);
    assert!(curvatures[0] < curvatures[1] && curvatures[1] < curvatures[2]);
}

#[test]
fn cholesky_needs_half_the_work_of_lu() {
    // The numbers in the table of the page.
    let table = [(3, 7, 8), (10, 210, 330), (100, 171_600, 333_300)];
    for (n, chol, lu) in table {
        assert_eq!((cholesky_work(n), lu_work(n)), (chol, lu));
    }
    let share = cholesky_work(1000) as f64 / lu_work(1000) as f64;
    assert!((share - 0.5).abs() < 0.002);
}

#[test]
fn random_points_get_the_covariance_from_the_factor() {
    let a = m([[4.0, 2.0], [2.0, 3.0]]);
    let l = cholesky_steps(&a).unwrap().last().l.clone();
    let count = 40_000;
    let points = times(&l, &normal_points(2, count, 1));
    let mut covariance = times(&points, &points.transpose());
    for value in covariance.data_mut() {
        *value /= count as f64;
    }
    close(&covariance, &a, 0.1);
}

#[test]
fn mirrors_give_the_q_and_r_of_mathlib_up_to_signs() {
    for (rows, cols) in [(2, 2), (3, 2), (3, 3), (6, 4), (3, 1), (1, 1)] {
        let a = random(rows, cols, 40 + (rows * cols) as u32);
        let b = Vector::from_slice(random(rows, 1, 5).data());
        let trace = householder_steps(&a, &b).unwrap();
        for stage in &trace.stages {
            right_angles(&stage.q);
            close(&times(&stage.q, &stage.r), &a, 1e-12);
        }
        let (last, qr) = (trace.last(), Qr::new(&a).unwrap());
        for j in 0..cols {
            // Gram and Schmidt always make the diagonal positive.
            let sign = last.r.get(j, j).signum();
            for i in 0..cols {
                assert!((last.r.get(j, i) * sign - qr.r().get(j, i)).abs() < 1e-12);
            }
            for i in 0..rows {
                assert!((last.q.get(i, j) * sign - qr.q().get(i, j)).abs() < 1e-12);
            }
        }
        let x = trace.solve().unwrap();
        near(&x, qr.solve(&b).data(), 1e-10);
        let miss = (0..rows).map(|i| (0..cols).map(|j| a.get(i, j) * x[j]).sum::<f64>() - b.get(i));
        let miss = miss.map(|v| v * v).sum::<f64>().sqrt();
        assert!((miss - trace.distance()).abs() < 1e-12);
    }
}

#[test]
fn mirrors_handle_columns_that_need_none() {
    let ready = m([[2.0, 1.0], [0.0, 3.0], [0.0, 0.0]]);
    let b = Vector::from_slice(&[1.0, 1.0, 1.0]);
    let trace = householder_steps(&ready, &b).unwrap();
    assert!(trace.mirrors.iter().all(|k| k.normal == [0.0; 3]));
    close(&trace.last().r, &ready, 0.0);

    let parallel = m([[1.0, 2.0], [1.0, 2.0], [1.0, 2.0]]);
    let trace = householder_steps(&parallel, &b).unwrap();
    assert_eq!(trace.solve().unwrap_err(), QrError::RankDeficient);
    let wide = Matrix::with_storage(1, 2, Storage::Column);
    let one = Vector::from_slice(&[1.0]);
    assert_eq!(
        householder_steps(&wide, &one).unwrap_err(),
        QrError::RankDeficient
    );
}

#[test]
fn normal_equations_and_gram_schmidt_lose_digits_that_mirrors_keep() {
    for k in 1..=15 {
        let e = least_squares_errors(10.0_f64.powi(-k));
        println!("{k}: {e:?}");
        assert!(e.householder.unwrap() < 10.0 * f64::EPSILON * e.condition);
    }
    let e = least_squares_errors(1e-6);
    assert!(e.normal_equations.unwrap() > 1e4 * e.householder.unwrap());
    assert!(e.gram_schmidt.unwrap() > 1e4 * e.householder.unwrap());
    assert_eq!(least_squares_errors(1e-9).normal_equations, None);
}

#[track_caller]
fn check_svd_steps(a: &Matrix<f64>, steps: &[SvdStep]) {
    let size = a.data().iter().fold(1e-300, |s: f64, v| s.max(v.abs()));
    for step in steps {
        right_angles(&step.u);
        right_angles(&step.v);
        let back = times(&times(&step.u, &step.b), &step.v.transpose());
        close(&back, a, 1e-12 * size);
    }
}

#[test]
fn svd_trace_takes_the_way_of_mathlib() {
    for (rows, cols) in [(2, 2), (3, 3), (4, 3), (5, 5), (7, 4), (1, 1)] {
        let a = random(rows, cols, (rows * 10 + cols) as u32);
        let steps = svd_steps(&a).unwrap();
        check_svd_steps(&a, &steps);
        let (last, svd) = (steps.last().unwrap(), svd_econ(&a));
        for j in 0..cols {
            assert!((last.b.get(j, j) - svd.sigma().get(j)).abs() < 1e-12);
            // Even the signs agree, which are free. So the steps are the same too.
            for i in 0..rows {
                assert!((last.u.get(i, j) - svd.u().get(i, j)).abs() < 1e-10);
            }
            for i in 0..cols {
                assert!((last.v.get(i, j) - svd.v().get(i, j)).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn svd_trace_survives_special_matrices() {
    for a in [
        m([[0.0, 0.0], [0.0, 0.0]]),
        m([[1.0, 1.0], [1.0, 1.0]]),
        m([[0.0, 1.0], [0.0, 0.0]]),
        m([[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [3.0, 6.0, 9.0]]),
        m([[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]]),
        m([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        m([[2.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, 3.0]]),
    ] {
        let steps = svd_steps(&a).unwrap();
        check_svd_steps(&a, &steps);
        let (last, svd) = (steps.last().unwrap(), svd_econ(&a));
        for j in 0..a.cols() {
            assert!((last.b.get(j, j) - svd.sigma().get(j)).abs() < 1e-12);
        }
    }
    assert_eq!(svd_steps(&random(2, 3, 1)).unwrap_err(), TooWide);
}

#[test]
fn a_matrix_is_a_turn_a_stretch_and_a_turn() {
    let turn = |angle: f64| m([[angle.cos(), -angle.sin()], [angle.sin(), angle.cos()]]);
    for a in [
        m([[1.0, 1.0], [0.0, 1.0]]),
        m([[2.0, -1.0], [1.0, 1.0]]),
        m([[0.0, 1.0], [1.0, 0.0]]),
        m([[1.0, 2.0], [2.0, 4.0]]),
        m([[-1.0, 0.5], [0.25, 2.0]]),
        m([[1.0, 0.0], [0.0, 1.0]]),
        m([[0.0, 0.0], [0.0, 0.0]]),
    ] {
        let t = turn_stretch_turn(&a);
        assert!(t.angle_in.abs() <= std::f64::consts::FRAC_PI_2 + 1e-12);
        let flip = if t.mirrored { -1.0 } else { 1.0 };
        let stretch = m([[t.stretch[0], 0.0], [0.0, flip * t.stretch[1]]]);
        let back = times(&times(&turn(t.angle_out), &stretch), &turn(-t.angle_in));
        close(&back, &a, 1e-12);
    }
}

#[test]
fn damped_trace_is_the_answer_of_mathlib_and_of_the_singular_values() {
    for (rows, cols) in [(2, 2), (3, 2), (2, 3), (4, 4)] {
        let a = random(rows, cols, 90 + (rows * cols) as u32);
        let b = random(rows, 1, 8).data().to_vec();
        for lambda in [0.01, 0.3, 2.0] {
            let steps = damped_steps(&a, &b, lambda).unwrap();
            let want = damped_least_squares(&a, &Vector::from_slice(&b), lambda * lambda);
            near(&steps.x, want.unwrap().data(), 1e-12);
            let mut x = vec![0.0; cols];
            for d in directions(&a, &b) {
                for (x, v) in x.iter_mut().zip(&d.input) {
                    *x += d.share * damped_gain(d.sigma, lambda) * v;
                }
            }
            near(&steps.x, &x, 1e-8);
            let curve = trade_off(&a, &b, &[lambda]);
            near(&curve[0], &[steps.error, steps.size], 1e-8);
        }
    }
}

#[test]
fn more_damping_makes_x_smaller_and_the_error_larger() {
    let a = m([[1.0, 1.0], [0.0, 0.05]]);
    let b = [1.0, 0.5];
    let lambdas: Vec<f64> = (0..40)
        .map(|k| 10.0_f64.powf(-3.0 + 0.1 * f64::from(k)))
        .collect();
    for pair in trade_off(&a, &b, &lambdas).windows(2) {
        assert!(pair[1][0] >= pair[0][0] && pair[1][1] <= pair[0][1]);
    }
    // Without damping it is the exact answer.
    let exact = solve(&a, &Vector::from_slice(&b)).unwrap();
    near(&damped_steps(&a, &b, 0.0).unwrap().x, exact.data(), 1e-9);
    // No direction gets more than 1 / (2λ), and the largest factor is at σ = λ.
    assert!((damped_gain(0.2, 0.2) - 2.5).abs() < 1e-12);
    assert!((1..100).all(|k| damped_gain(0.01 * f64::from(k), 0.2) <= 2.5 + 1e-12));
    let flat = m([[1.0, 0.0], [1.0, 0.0]]);
    assert!(damped_steps(&flat, &b, 0.0).is_err());
}

#[test]
fn jacobian_of_the_arm_matches_small_moves() {
    let arm = TwoLinkArm {
        links: [1.2, 0.8],
        angles: [0.7, 0.4],
    };
    let jacobian = arm.jacobian();
    let h = 1e-6;
    for joint in 0..2 {
        let hand = |by: f64| {
            let mut moved = arm;
            moved.angles[joint] += by;
            moved.joints()[1]
        };
        let (after, before) = (hand(h), hand(-h));
        for i in 0..2 {
            let speed = (after[i] - before[i]) / (2.0 * h);
            assert!((speed - jacobian.get(i, joint)).abs() < 1e-9);
        }
    }
    // A stretched arm cannot move its hand along itself.
    let straight = TwoLinkArm {
        links: [1.0, 1.0],
        angles: [0.3, 0.0],
    };
    let j = straight.jacobian();
    assert!((j.get(0, 0) * j.get(1, 1) - j.get(0, 1) * j.get(1, 0)).abs() < 1e-15);
}
