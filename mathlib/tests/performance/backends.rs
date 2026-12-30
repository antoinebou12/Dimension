//! The fast backends give the same numbers as the plain loops: bit by bit in rows, and up to
//! rounding in sums.

#![cfg(any(feature = "simd", feature = "parallel"))]

use mathlib::cpu::sequential;
use mathlib::monte_carlo::XorShift64;

type Sum<T> = fn(&[T], &[T]) -> T;
type Row<T> = fn(&[T], &[T], &mut [T]);
type Matvec = fn(usize, usize, &[f32], &[f32], &mut [f32]);

fn numbers(count: usize, seed: u64) -> Vec<f64> {
    let mut random = XorShift64::new(seed);
    (0..count)
        .map(|_| random.uniform_in_range(-3.0, 3.0))
        .collect()
}

fn compare<T>(
    count: usize,
    sums: &[(Sum<T>, Sum<T>)],
    rows: &[(Row<T>, Row<T>)],
    cast: fn(f64) -> T,
) where
    T: Copy + Default + PartialEq + Into<f64> + std::fmt::Debug,
{
    let [a, b] = [1, 2].map(|seed| -> Vec<T> {
        let row = numbers(count, seed);
        row.into_iter().map(cast).collect()
    });
    for (fast, plain) in sums {
        let (fast, plain): (f64, f64) = (fast(&a, &b).into(), plain(&a, &b).into());
        let tolerance = 1e-5 * (1.0 + count as f64);
        assert!((fast - plain).abs() <= tolerance, "{count}: {fast} {plain}");
    }
    for (fast, plain) in rows {
        let (mut left, mut right) = (vec![T::default(); count], vec![T::default(); count]);
        fast(&a, &b, &mut left);
        plain(&a, &b, &mut right);
        assert_eq!(left, right);
    }
}

fn compare_matvec(rows: usize, columns: usize, fast: Matvec) {
    let [a, x] = [(rows * columns, 3), (columns, 4)].map(|(count, seed)| -> Vec<f32> {
        numbers(count, seed).iter().map(|&x| x as f32).collect()
    });
    let (mut left, mut right) = (vec![1.0; rows], vec![2.0; rows]);
    fast(rows, columns, &a, &x, &mut left);
    sequential::matvec_col_major_f32(rows, columns, &a, &x, &mut right);
    assert_eq!(left, right, "{rows} x {columns}");
}

#[cfg(feature = "simd")]
#[test]
fn simd_agrees_with_the_plain_loops() {
    use mathlib::cpu::simd;
    for count in 0..=17 {
        compare(
            count,
            &[
                (simd::dot_f64, sequential::dot_f64),
                (simd::squared_diff_sum_f64, sequential::squared_diff_sum_f64),
                (simd::abs_diff_sum_f64, sequential::abs_diff_sum_f64),
                (simd::max_abs_diff_f64, sequential::max_abs_diff_f64),
            ],
            &[
                (simd::add_f64, sequential::add_f64),
                (simd::sub_f64, sequential::sub_f64),
                (
                    |a, _, out| simd::scalar_mul_f64(1.7, a, out),
                    |a, _, out| sequential::scalar_mul_f64(1.7, a, out),
                ),
            ],
            |x| x,
        );
        compare(
            count,
            &[
                (simd::dot_f32, sequential::dot_f32),
                (simd::squared_diff_sum_f32, sequential::squared_diff_sum_f32),
            ],
            &[(simd::add_f32, sequential::add_f32)],
            |x| x as f32,
        );
        compare_matvec(count, 5, simd::matvec_col_major_f32);
    }
}

#[cfg(feature = "parallel")]
#[test]
fn threads_agree_with_the_plain_loops() {
    use mathlib::cpu::parallel;
    for count in [0, 1, 4096, 4097, 300_000] {
        compare(
            count,
            &[
                (parallel::par_dot_f64, sequential::dot_f64),
                (
                    parallel::par_squared_diff_sum_f64,
                    sequential::squared_diff_sum_f64,
                ),
            ],
            &[
                (parallel::par_add_f64, sequential::add_f64),
                (parallel::par_sub_f64, sequential::sub_f64),
                (
                    |a, _, out| parallel::par_scalar_mul_f64(1.7, a, out),
                    |a, _, out| sequential::scalar_mul_f64(1.7, a, out),
                ),
            ],
            |x| x,
        );
    }
    for (rows, columns) in [(0, 3), (3, 0), (1, 1), (5000, 60)] {
        compare_matvec(rows, columns, parallel::par_matvec_col_major_f32);
    }
}
