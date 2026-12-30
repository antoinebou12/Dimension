//! The matrix product in all loop orders, and the operators that use it.

use mathlib::linear::product::{LoopOrder, multiply, visit};
use mathlib::{Matrix, Storage, Vector};

const ORDERS: [LoopOrder; 4] = [
    LoopOrder::Ijk,
    LoopOrder::Ikj,
    LoopOrder::Jki,
    LoopOrder::Blocked,
];

fn matrix(rows: usize, cols: usize, storage: Storage) -> Matrix<f64> {
    let mut out = Matrix::with_storage(rows, cols, storage);
    for i in 0..rows {
        for j in 0..cols {
            out.set(i, j, ((7 * i + 3 * j) as f64).sin());
        }
    }
    out
}

/// The definition of the product, one entry after the other.
fn textbook(a: &Matrix<f64>, b: &Matrix<f64>) -> Vec<f64> {
    let entry = |i, j| (0..a.cols()).fold(0.0, |sum, k| sum + a.get(i, k) * b.get(k, j));
    (0..b.cols())
        .flat_map(|j| (0..a.rows()).map(move |i| (i, j)))
        .map(|(i, j)| entry(i, j))
        .collect()
}

#[test]
fn all_loop_orders_agree_to_the_last_bit() {
    // Sizes around the blocks of 256 × 64 and the four columns that are added at once.
    for [m, inner, n] in [[1, 1, 1], [3, 5, 2], [4, 4, 4], [300, 67, 5], [257, 130, 3]] {
        let (a, b) = (
            matrix(m, inner, Storage::Column),
            matrix(inner, n, Storage::Column),
        );
        let expected = textbook(&a, &b);
        for order in ORDERS {
            let mut c = vec![f64::NAN; m * n];
            multiply(order, [m, inner, n], a.data(), b.data(), &mut c);
            assert_eq!(c, expected, "{order:?} for {m} × {inner} × {n}");
        }
    }
}

#[test]
fn operators_respect_the_storage_order() {
    let orders = [Storage::Column, Storage::Row];
    for (left, right, target) in orders
        .iter()
        .flat_map(|&l| orders.iter().flat_map(move |&r| orders.map(|t| (l, r, t))))
    {
        let (a, b) = (matrix(35, 6, left), matrix(6, 40, right));
        let expected = textbook(&a, &b);
        let mut c = Matrix::with_storage(35, 40, target);
        a.mul_into(&b, &mut c);
        let same = matrix(35, 6, right);
        for i in 0..35 {
            for j in 0..40 {
                assert_eq!(c.get(i, j), expected[i + 35 * j]);
                assert_eq!((&a * &b).get(i, j), expected[i + 35 * j]);
            }
            for j in 0..6 {
                assert_eq!((&a + &same).get(i, j), 2.0 * a.get(i, j));
                assert_eq!((&a - &same).get(i, j), 0.0);
                assert_eq!(a.transpose().get(j, i), a.get(i, j));
            }
        }
        let x = Vector::from_slice(&[1.0, -2.0, 0.5, 3.0, 0.0, 4.0]);
        let column = Matrix::from_vec(x.data(), 6, 1, Storage::Column);
        assert_eq!((&a * &x).data(), textbook(&a, &column));
    }
}

#[test]
fn every_multiplication_is_visited_once() {
    for order in ORDERS {
        let mut seen = vec![0; 5 * 7 * 3];
        visit(order, [5, 7, 3], [2, 4], |i, j, k| {
            seen[i + 5 * (j + 3 * k)] += 1
        });
        assert!(seen.iter().all(|&count| count == 1), "{order:?}");
    }
}
