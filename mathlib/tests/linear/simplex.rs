//! Integration tests for the simplex (linear programming) solver.

use mathlib::simplex::{SimplexAction, simplex_steps};
use mathlib::{Matrix, SimplexError, SimplexStatus, Storage, Vector, simplex_solve};

#[test]
fn simplex_simple_optimal() {
    // min x1 + x2  s.t.  x1 + x2 = 1, x1, x2 >= 0  =>  x = [1,0] or [0,1], obj = 1
    let mut c = Vector::with_capacity(2);
    c.set(0, 1.0);
    c.set(1, 1.0);
    let mut a = Matrix::with_storage(1, 2, Storage::Row);
    a.set(0, 0, 1.0);
    a.set(0, 1, 1.0);
    let mut b = Vector::with_capacity(1);
    b.set(0, 1.0);

    let result = simplex_solve(&c, &a, &b).unwrap();
    assert_eq!(result.status, SimplexStatus::Optimal);
    assert!((result.objective - 1.0).abs() < 1e-8);
    assert!((result.x.get(0) + result.x.get(1) - 1.0).abs() < 1e-8);
    assert!(result.x.get(0) >= -1e-10);
    assert!(result.x.get(1) >= -1e-10);
}

#[test]
fn simplex_two_constraints() {
    // min -x1 - x2  s.t.  x1 <= 1, x2 <= 1, x1,x2 >= 0  =>  standard: x1 + s1 = 1, x2 + s2 = 1
    // So A = [[1,0,1,0],[0,1,0,1]], b = [1,1], c = [-1,-1,0,0].  Optimal x1=x2=1, obj = -2.
    // In our form we have Ax = b with x = [x1,x2,s1,s2]. So A is 2x4: row0 [1,0,1,0], row1 [0,1,0,1].
    let mut c = Vector::with_capacity(4);
    c.set(0, -1.0);
    c.set(1, -1.0);
    c.set(2, 0.0);
    c.set(3, 0.0);
    let mut a = Matrix::with_storage(2, 4, Storage::Row);
    a.set(0, 0, 1.0);
    a.set(0, 1, 0.0);
    a.set(0, 2, 1.0);
    a.set(0, 3, 0.0);
    a.set(1, 0, 0.0);
    a.set(1, 1, 1.0);
    a.set(1, 2, 0.0);
    a.set(1, 3, 1.0);
    let mut b = Vector::with_capacity(2);
    b.set(0, 1.0);
    b.set(1, 1.0);

    let result = simplex_solve(&c, &a, &b).unwrap();
    assert_eq!(result.status, SimplexStatus::Optimal);
    assert!(
        (result.objective + 2.0).abs() < 1e-9,
        "{}",
        result.objective
    );
    for (i, expected) in [1.0, 1.0, 0.0, 0.0].into_iter().enumerate() {
        assert!((result.x.get(i) - expected).abs() < 1e-9, "x{i}");
    }
}

/// Every vertex of a random problem is tried, which finds the smallest value for sure.
#[test]
fn simplex_finds_the_smallest_value() {
    let mut seed = 7_u64;
    let mut random = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((seed >> 40) % 19) as f64 - 9.0
    };
    for case in 0..200 {
        // min c·x with x1 + x2 + x3 + x4 = 10 and any second equation that goes through a point.
        let c: Vec<f64> = (0..4).map(|_| random()).collect();
        let second: Vec<f64> = (0..4).map(|_| random()).collect();
        let a = [vec![1.0; 4], second.clone()].concat();
        let b = [10.0, 2.5 * second.iter().sum::<f64>()];
        let result = simplex_solve(
            &Vector::from_slice(&c),
            &Matrix::from_vec(&a, 2, 4, Storage::Row),
            &Vector::from_slice(&b),
        )
        .unwrap();

        let mut best = f64::INFINITY;
        for i in 0..4 {
            for j in 0..4 {
                let size = second[j] - second[i];
                let (xi, xj) = if size == 0.0 {
                    // Both columns are equal, so x_i alone has to reach the point.
                    if (10.0 * second[i] - b[1]).abs() > 1e-9 {
                        continue;
                    }
                    (10.0, 0.0)
                } else {
                    let xj = (b[1] - 10.0 * second[i]) / size;
                    (10.0 - xj, xj)
                };
                if xi >= -1e-9 && xj >= -1e-9 {
                    best = f64::min(best, c[i] * xi + c[j] * xj);
                }
            }
        }
        let found: f64 = c.iter().zip(result.x.as_slice()).map(|(c, x)| c * x).sum();
        assert!(
            (result.objective - best).abs() < 1e-7,
            "case {case}: {} and {best}",
            result.objective
        );
        assert!(
            (found - best).abs() < 1e-7,
            "case {case}: x does not match the objective"
        );
    }
}

/// Walls a1·x + a2·y ≤ b with x, y ≥ 0. Every corner is tried, so that a program without any allowed
/// place is known for sure.
#[test]
fn simplex_knows_programs_without_a_solution() {
    let mut seed = 11_u64;
    let mut random = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((seed >> 40) % 11) as f64 - 5.0
    };
    let mut impossible = 0;
    for case in 0..400 {
        // The last wall keeps everything finite.
        let mut walls: Vec<[f64; 3]> = (0..3).map(|_| [random(), random(), random()]).collect();
        walls.push([1.0, 1.0, 10.0]);
        let money = [random(), random()];

        let mut a = Matrix::with_storage(4, 6, Storage::Row);
        a.set_zero();
        for (i, wall) in walls.iter().enumerate() {
            a.set(i, 0, wall[0]);
            a.set(i, 1, wall[1]);
            a.set(i, 2 + i, 1.0);
        }
        let b: Vec<f64> = walls.iter().map(|w| w[2]).collect();
        let c = Vector::from_slice(&[money[0], money[1], 0.0, 0.0, 0.0, 0.0]);
        let result = simplex_solve(&c, &a, &Vector::from_slice(&b));

        let mut lines = walls.clone();
        lines.extend([[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]]);
        let mut best = f64::INFINITY;
        for (i, p) in lines.iter().enumerate() {
            for q in &lines[..i] {
                let det = p[0] * q[1] - p[1] * q[0];
                if det == 0.0 {
                    continue;
                }
                let x = (p[2] * q[1] - p[1] * q[2]) / det;
                let y = (p[0] * q[2] - p[2] * q[0]) / det;
                if lines.iter().all(|w| w[0] * x + w[1] * y <= w[2] + 1e-9) {
                    best = best.min(money[0] * x + money[1] * y);
                }
            }
        }
        match result {
            Ok(found) => assert!(
                (found.objective - best).abs() < 1e-7,
                "case {case}: {} and {best}",
                found.objective
            ),
            Err(error) => {
                assert_eq!(error, SimplexError::Infeasible, "case {case}");
                assert_eq!(best, f64::INFINITY, "case {case} has a solution");
                impossible += 1;
            }
        }
    }
    assert!((100..300).contains(&impossible), "{impossible} impossible");
}

/// Two products, with walls for room, wood and hours: the walk goes over the corners.
#[test]
fn simplex_steps_walk_from_corner_to_corner() {
    let a = [
        [1.0, 0.0, 1.0, 0.0, 0.0],
        [2.0, 1.0, 0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0, 0.0, 1.0],
    ];
    let steps = simplex_steps(
        &Vector::from_slice(&[-5.0, -4.0, 0.0, 0.0, 0.0]),
        &Matrix::from_vec(&a.concat(), 3, 5, Storage::Row),
        &Vector::from_slice(&[5.0, 12.0, 8.0]),
    )
    .unwrap();
    let corners: Vec<[f64; 3]> = steps
        .iter()
        .map(|step| {
            let value = |variable| {
                let row = step.basis.iter().position(|&b| b == variable);
                row.map_or(0.0, |i| step.table.get(i, 8))
            };
            [value(0), value(1), step.table.get(3, 8)]
        })
        .collect();
    let expected = [
        [0.0, 0.0, 0.0],
        [5.0, 0.0, 25.0],
        [5.0, 2.0, 33.0],
        [4.0, 4.0, 36.0],
    ];
    assert_eq!(corners, expected);
    assert_eq!(steps[3].action, SimplexAction::Optimal);
    assert!(steps.iter().all(|step| !step.searching));
}

#[test]
fn simplex_inconsistent_dimensions() {
    let c = Vector::with_capacity(2);
    let mut a = Matrix::with_storage(1, 3, Storage::Row);
    a.set_zero();
    let b = Vector::with_capacity(1);
    let err = simplex_solve(&c, &a, &b).unwrap_err();
    assert!(matches!(err, SimplexError::InconsistentDimensions));
}

#[test]
fn simplex_infeasible() {
    // x1 + x2 = 1, x1 + x2 = 2  =>  no solution
    let mut c = Vector::with_capacity(2);
    c.set(0, 1.0);
    c.set(1, 1.0);
    let mut a = Matrix::with_storage(2, 2, Storage::Row);
    a.set(0, 0, 1.0);
    a.set(0, 1, 1.0);
    a.set(1, 0, 1.0);
    a.set(1, 1, 1.0);
    let mut b = Vector::with_capacity(2);
    b.set(0, 1.0);
    b.set(1, 2.0);

    let err = simplex_solve(&c, &a, &b).unwrap_err();
    assert!(matches!(err, SimplexError::Infeasible));
}

/// Website optimization page examples (row-major A: rows × cols).
#[test]
fn simplex_website_examples() {
    // Example 1: c=[1,1], A=[[1,1],[2,0]], b=[4,2] => x1+x2=4, 2*x1=2 => x1=1, x2=3, obj=4
    let (c1, a1, b1) = (
        Vector::from_slice(&[1.0, 1.0]),
        Matrix::from_vec(&[1.0, 1.0, 2.0, 0.0], 2, 2, Storage::Row),
        Vector::from_slice(&[4.0, 2.0]),
    );
    let r1 = simplex_solve(&c1, &a1, &b1).expect("example 1 should be optimal");
    assert_eq!(r1.status, SimplexStatus::Optimal, "example 1");
    assert!((r1.objective - 4.0).abs() < 1e-6, "example 1 objective");

    // Example 2: c=[2,1], A=[[1,1],[1,0]], b=[6,4] => x1+x2=6, x1=4 => x2=2, obj=10
    let (c2, a2, b2) = (
        Vector::from_slice(&[2.0, 1.0]),
        Matrix::from_vec(&[1.0, 1.0, 1.0, 0.0], 2, 2, Storage::Row),
        Vector::from_slice(&[6.0, 4.0]),
    );
    let r2 = simplex_solve(&c2, &a2, &b2).expect("example 2 should be optimal");
    assert_eq!(r2.status, SimplexStatus::Optimal, "example 2");
    assert!((r2.objective - 10.0).abs() < 1e-6, "example 2 objective");

    // Example 3: c=[2,1,1], A=[[1,2,1],[1,1,0]], b=[6,5]
    let (c3, a3, b3) = (
        Vector::from_slice(&[2.0, 1.0, 1.0]),
        Matrix::from_vec(&[1.0, 2.0, 1.0, 1.0, 1.0, 0.0], 2, 3, Storage::Row),
        Vector::from_slice(&[6.0, 5.0]),
    );
    let r3 = simplex_solve(&c3, &a3, &b3).expect("example 3 should be optimal");
    assert_eq!(r3.status, SimplexStatus::Optimal, "example 3");
    // x = (0, 5, -4) is not allowed, and between (5, 0, 1) and (4, 1, 0) the second is smaller.
    assert!((r3.objective - 9.0).abs() < 1e-6, "example 3 objective");

    // Same examples as the website: WasmMatrix.fromArray uses column-major storage.
    // Example 1: [1,1,2,0] 2x2 => col0=[1,1], col1=[2,0] => A=[[1,2],[1,0]], b=[4,2]
    let a1_col = Matrix::from_vec(&[1.0, 1.0, 2.0, 0.0], 2, 2, Storage::Column);
    let r1w = simplex_solve(&c1, &a1_col, &b1).expect("website example 1");
    assert_eq!(r1w.status, SimplexStatus::Optimal, "website ex1");
    // Example 2: [1,1,1,0] 2x2 => A=[[1,1],[1,0]]
    let a2_col = Matrix::from_vec(&[1.0, 1.0, 1.0, 0.0], 2, 2, Storage::Column);
    let r2w = simplex_solve(&c2, &a2_col, &b2).expect("website example 2");
    assert_eq!(r2w.status, SimplexStatus::Optimal, "website ex2");
    // Example 3: [1,2,1,1,1,0] 2x3 => col0=[1,2], col1=[1,1], col2=[1,0] => A=[[1,1,1],[2,1,0]]
    let a3_col = Matrix::from_vec(&[1.0, 2.0, 1.0, 1.0, 1.0, 0.0], 2, 3, Storage::Column);
    let r3w = simplex_solve(&c3, &a3_col, &b3).expect("website example 3");
    assert_eq!(r3w.status, SimplexStatus::Optimal, "website ex3");
}
