//! Parallel execution backend: long rows are cut into blocks for the [`threads`]. Enabled with the
//! `parallel` feature (not available on wasm32).

use super::{sequential, threads};

/// How many numbers one block has.
const BLOCK: usize = 4096;

/// Parallel dot product (chunked then reduced).
#[inline]
pub fn par_dot_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    threads::sum(a.len(), |r| sequential::dot_f64(&a[r.clone()], &b[r]))
}

/// Parallel set slice to zero.
#[inline]
pub fn par_set_zero_f64(slice: &mut [f64]) {
    threads::for_each(slice.chunks_mut(BLOCK), sequential::set_zero_f64);
}

/// Parallel scalar multiply: out[i] = s * x[i].
#[inline]
pub fn par_scalar_mul_f64(s: f64, x: &[f64], out: &mut [f64]) {
    assert_eq!(x.len(), out.len());
    let blocks = out.chunks_mut(BLOCK).zip(x.chunks(BLOCK));
    threads::for_each(blocks, |(out, x)| sequential::scalar_mul_f64(s, x, out));
}

/// Parallel element-wise add: out[i] = a[i] + b[i].
#[inline]
pub fn par_add_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    each_block(a, b, out, sequential::add_f64);
}

/// Parallel element-wise subtract: out[i] = a[i] - b[i].
#[inline]
pub fn par_sub_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    each_block(a, b, out, sequential::sub_f64);
}

/// Parallel sum of squared differences: sum_i (a[i] - b[i])^2.
#[inline]
pub fn par_squared_diff_sum_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    threads::sum(a.len(), |r| {
        sequential::squared_diff_sum_f64(&a[r.clone()], &b[r])
    })
}

/// Parallel dot product for f32 slices.
#[inline]
pub fn par_dot_f32(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    threads::sum(a.len(), |r| sequential::dot_f32(&a[r.clone()], &b[r]))
}

/// Parallel sum of squared differences for f32: sum_i (a[i] - b[i])^2.
#[inline]
pub fn par_squared_diff_sum_f32(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    threads::sum(a.len(), |r| {
        sequential::squared_diff_sum_f32(&a[r.clone()], &b[r])
    })
}

/// Parallel scalar multiply for f32: out[i] = s * x[i].
#[inline]
pub fn par_scalar_mul_f32(s: f32, x: &[f32], out: &mut [f32]) {
    assert_eq!(x.len(), out.len());
    let blocks = out.chunks_mut(BLOCK).zip(x.chunks(BLOCK));
    threads::for_each(blocks, |(out, x)| sequential::scalar_mul_f32(s, x, out));
}

/// Parallel element-wise add for f32: out[i] = a[i] + b[i].
#[inline]
pub fn par_add_f32(a: &[f32], b: &[f32], out: &mut [f32]) {
    each_block(a, b, out, sequential::add_f32);
}

/// Parallel matrix-vector product for column-major f32: y = A * x. Parallelizes over rows.
#[inline]
pub fn par_matvec_col_major_f32(m: usize, n: usize, a: &[f32], x: &[f32], y: &mut [f32]) {
    const ROWS: usize = 256;
    assert_eq!(a.len(), m * n);
    assert_eq!(x.len(), n);
    assert_eq!(y.len(), m);
    threads::for_each(y.chunks_mut(ROWS).enumerate(), |(part, y)| {
        y.fill(0.0);
        for (column, x) in a.chunks(m).zip(x) {
            for (y, a) in y.iter_mut().zip(&column[part * ROWS..]) {
                *y += a * x;
            }
        }
    });
}

fn each_block<T: Sync + Send>(
    a: &[T],
    b: &[T],
    out: &mut [T],
    work: impl Fn(&[T], &[T], &mut [T]) + Sync,
) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    let blocks = a.chunks(BLOCK).zip(b.chunks(BLOCK));
    threads::for_each(out.chunks_mut(BLOCK).zip(blocks), |(out, (a, b))| {
        work(a, b, out);
    });
}

#[cfg(all(test, feature = "parallel", not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn test_par_dot_f64_length_one() {
        let a = [3.0];
        let b = [4.0];
        assert!((par_dot_f64(&a, &b) - 12.0).abs() < 1e-10);
    }

    #[test]
    fn test_par_dot_f64_length_five() {
        let a = [1.0, 2.0, 3.0, 4.0, 5.0];
        let b = [2.0, 3.0, 4.0, 5.0, 6.0];
        let expected: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        assert!((par_dot_f64(&a, &b) - expected).abs() < 1e-10);
    }

    #[test]
    fn test_par_set_zero_f64() {
        let mut slice = [1.0, 2.0, 3.0];
        par_set_zero_f64(&mut slice);
        assert!(slice.iter().all(|&x| x == 0.0));
    }

    #[test]
    fn test_par_scalar_mul_f64() {
        let x = [1.0, 2.0, 3.0];
        let mut out = [0.0; 3];
        par_scalar_mul_f64(2.0, &x, &mut out);
        assert!((out[0] - 2.0).abs() < 1e-10);
        assert!((out[1] - 4.0).abs() < 1e-10);
        assert!((out[2] - 6.0).abs() < 1e-10);
    }

    #[test]
    fn test_par_add_f64() {
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [0.5, 1.0, 1.5, 2.0];
        let mut out = [0.0; 4];
        par_add_f64(&a, &b, &mut out);
        assert!((out[0] - 1.5).abs() < 1e-10);
        assert!((out[1] - 3.0).abs() < 1e-10);
        assert!((out[2] - 4.5).abs() < 1e-10);
        assert!((out[3] - 6.0).abs() < 1e-10);
    }

    #[test]
    fn test_par_sub_f64() {
        let a = [5.0, 4.0, 3.0, 2.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        let mut out = [0.0; 4];
        par_sub_f64(&a, &b, &mut out);
        assert!((out[0] - 4.0).abs() < 1e-10);
        assert!((out[1] - 3.0).abs() < 1e-10);
        assert!((out[2] - 2.0).abs() < 1e-10);
        assert!((out[3] - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_par_squared_diff_sum_f64() {
        let a = [1.0, 2.0, 3.0];
        let b = [2.0, 1.0, 4.0];
        let expected: f64 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| {
                let d: f64 = x - y;
                d * d
            })
            .sum();
        assert!((par_squared_diff_sum_f64(&a, &b) - expected).abs() < 1e-10);
        assert!((par_squared_diff_sum_f64(&a, &b) - 3.0).abs() < 1e-10); // (1-2)²+(2-1)²+(3-4)² = 3
    }
}
