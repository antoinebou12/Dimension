//! SIMD execution backend with the types of [`x4`](super::x4). Enabled with the `simd` feature.

use super::x4::{f32x4, f64x4};
use crate::linear::product::{LoopOrder, multiply};

#[inline]
fn load_f64x4(slice: &[f64], i: usize) -> f64x4 {
    f64x4::new([slice[i], slice[i + 1], slice[i + 2], slice[i + 3]])
}

#[inline]
fn store_f64x4(slice: &mut [f64], i: usize, v: f64x4) {
    let arr = v.to_array();
    slice[i] = arr[0];
    slice[i + 1] = arr[1];
    slice[i + 2] = arr[2];
    slice[i + 3] = arr[3];
}

/// Adds up `lanes(a[i], b[i])` for all i, and `one(a[i], b[i])` for the last few numbers.
///
/// From 16 numbers on, four registers collect four lanes each: an addition takes several clock cycles,
/// but a new one can start in each cycle, so a single register would have to wait. That part is a
/// function of its own, because short lists should not pay for saving so many registers.
macro_rules! reduce_pairs {
    ($name:ident, $wide:ident, $number:ty, $lanes:ty) => {
        #[inline]
        fn $name(
            a: &[$number],
            b: &[$number],
            lanes: impl Fn($lanes, $lanes) -> $lanes,
            one: impl Fn($number, $number) -> $number,
        ) -> $number {
            let load =
                |x: &[$number], i: usize| <$lanes>::new([x[i], x[i + 1], x[i + 2], x[i + 3]]);
            let (mut sum, mut done) = (0.0, 0);
            if a.len() >= 16 {
                done = a.len() / 16 * 16;
                sum = $wide(&a[..done], &b[..done], &lanes);
            }
            while done + 4 <= a.len() {
                sum += lanes(load(a, done), load(b, done)).reduce_add();
                done += 4;
            }
            for i in done..a.len() {
                sum += one(a[i], b[i]);
            }
            sum
        }

        #[inline(never)]
        fn $wide(
            a: &[$number],
            b: &[$number],
            lanes: impl Fn($lanes, $lanes) -> $lanes,
        ) -> $number {
            let mut sums = [<$lanes>::ZERO; 4];
            for (x, y) in a.as_chunks::<16>().0.iter().zip(b.as_chunks::<16>().0) {
                let (x, y) = (x.as_chunks::<4>().0, y.as_chunks::<4>().0);
                for (sum, (&x, &y)) in sums.iter_mut().zip(x.iter().zip(y)) {
                    *sum = *sum + lanes(<$lanes>::new(x), <$lanes>::new(y));
                }
            }
            let [p, q, r, s] = sums;
            ((p + q) + (r + s)).reduce_add()
        }
    };
}

reduce_pairs!(reduce_pairs_f64, reduce_wide_f64, f64, f64x4);
reduce_pairs!(reduce_pairs_f32, reduce_wide_f32, f32, f32x4);

/// Sum of all numbers, in 16 partial sums. The rounding errors differ from those of a sum from left
/// to right, and are smaller on average, because each partial sum is shorter.
#[inline]
pub fn sum_f64(x: &[f64]) -> f64 {
    reduce_pairs_f64(x, x, |v, _| v, |v, _| v)
}

/// Sum of all numbers, see [`sum_f64`].
#[inline]
pub fn sum_f32(x: &[f32]) -> f32 {
    reduce_pairs_f32(x, x, |v, _| v, |v, _| v)
}

/// SIMD-assisted dot product for f64 slices (16 numbers at a time).
#[inline]
pub fn dot_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    reduce_pairs_f64(a, b, |x, y| x * y, |x, y| x * y)
}

/// SIMD set slice to zero (4 lanes at a time).
#[inline]
pub fn set_zero_f64(slice: &mut [f64]) {
    let zero = f64x4::ZERO;
    let n = slice.len();
    let chunks = n / 4;
    for i in 0..chunks {
        store_f64x4(slice, i * 4, zero);
    }
    for i in (chunks * 4)..n {
        slice[i] = 0.0;
    }
}

/// SIMD scalar multiply: out[i] = s * x[i].
#[inline]
pub fn scalar_mul_f64(s: f64, x: &[f64], out: &mut [f64]) {
    assert_eq!(x.len(), out.len());
    let n = x.len();
    let vs = f64x4::splat(s);
    let chunks = n / 4;
    for i in 0..chunks {
        let vx = load_f64x4(x, i * 4);
        store_f64x4(out, i * 4, vs * vx);
    }
    for i in (chunks * 4)..n {
        out[i] = s * x[i];
    }
}

/// SIMD element-wise add: out[i] = a[i] + b[i].
#[inline]
pub fn add_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    let n = a.len();
    let chunks = n / 4;
    for i in 0..chunks {
        let va = load_f64x4(a, i * 4);
        let vb = load_f64x4(b, i * 4);
        store_f64x4(out, i * 4, va + vb);
    }
    for i in (chunks * 4)..n {
        out[i] = a[i] + b[i];
    }
}

/// SIMD element-wise subtract: out[i] = a[i] - b[i].
#[inline]
pub fn sub_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    let n = a.len();
    let chunks = n / 4;
    for i in 0..chunks {
        let va = load_f64x4(a, i * 4);
        let vb = load_f64x4(b, i * 4);
        store_f64x4(out, i * 4, va - vb);
    }
    for i in (chunks * 4)..n {
        out[i] = a[i] - b[i];
    }
}

/// SIMD sum of squared differences: sum_i (a[i] - b[i])^2.
#[inline]
pub fn squared_diff_sum_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    reduce_pairs_f64(a, b, |x, y| (x - y) * (x - y), |x, y| (x - y) * (x - y))
}

/// SIMD sum of squares: sum_i x[i]².
#[inline]
pub fn squared_sum_f64(x: &[f64]) -> f64 {
    reduce_pairs_f64(x, x, |v, _| v * v, |v, _| v * v)
}

/// SIMD sum of absolute differences: sum_i |a[i] - b[i]|.
#[inline]
pub fn abs_diff_sum_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    reduce_pairs_f64(a, b, |x, y| (x - y).abs(), |x, y| (x - y).abs())
}

/// SIMD max of absolute differences: max_i |a[i] - b[i]|.
#[inline]
pub fn max_abs_diff_f64(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    let n = a.len();
    let mut max_val = 0.0_f64;
    let chunks = n / 4;
    for i in 0..chunks {
        let va = load_f64x4(a, i * 4);
        let vb = load_f64x4(b, i * 4);
        let diff = (va - vb).abs();
        let arr = diff.to_array();
        for &v in &arr {
            if v > max_val {
                max_val = v;
            }
        }
    }
    for i in (chunks * 4)..n {
        let d = (a[i] - b[i]).abs();
        if d > max_val {
            max_val = d;
        }
    }
    max_val
}

/// Batch RBF kernel: out[i] = exp(-gamma * dist_sq[i]). Uses scalar exp per element
/// (there is no f64x4::exp); keeps batch API ready for future vectorized exp.
#[inline]
pub fn rbf_kernel_batch_f64(gamma: f64, dist_sq: &[f64], out: &mut [f64]) {
    assert_eq!(dist_sq.len(), out.len());
    for (i, &d) in dist_sq.iter().enumerate() {
        out[i] = (-gamma * d).exp();
    }
}

// --- f32 SIMD ---

#[inline]
fn load_f32x4(slice: &[f32], i: usize) -> f32x4 {
    f32x4::new([slice[i], slice[i + 1], slice[i + 2], slice[i + 3]])
}

#[inline]
fn store_f32x4(slice: &mut [f32], i: usize, v: f32x4) {
    let arr = v.to_array();
    slice[i] = arr[0];
    slice[i + 1] = arr[1];
    slice[i + 2] = arr[2];
    slice[i + 3] = arr[3];
}

/// SIMD-assisted dot product for f32 slices (16 numbers at a time).
#[inline]
pub fn dot_f32(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    reduce_pairs_f32(a, b, |x, y| x * y, |x, y| x * y)
}

/// SIMD set slice to zero for f32 (4 lanes at a time).
#[inline]
pub fn set_zero_f32(slice: &mut [f32]) {
    let zero = f32x4::ZERO;
    let n = slice.len();
    let chunks = n / 4;
    for i in 0..chunks {
        store_f32x4(slice, i * 4, zero);
    }
    for i in (chunks * 4)..n {
        slice[i] = 0.0;
    }
}

/// SIMD scalar multiply for f32: out[i] = s * x[i].
#[inline]
pub fn scalar_mul_f32(s: f32, x: &[f32], out: &mut [f32]) {
    assert_eq!(x.len(), out.len());
    let n = x.len();
    let vs = f32x4::splat(s);
    let chunks = n / 4;
    for i in 0..chunks {
        let vx = load_f32x4(x, i * 4);
        store_f32x4(out, i * 4, vs * vx);
    }
    for i in (chunks * 4)..n {
        out[i] = s * x[i];
    }
}

/// SIMD element-wise add for f32: out[i] = a[i] + b[i].
#[inline]
pub fn add_f32(a: &[f32], b: &[f32], out: &mut [f32]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    let n = a.len();
    let chunks = n / 4;
    for i in 0..chunks {
        let va = load_f32x4(a, i * 4);
        let vb = load_f32x4(b, i * 4);
        store_f32x4(out, i * 4, va + vb);
    }
    for i in (chunks * 4)..n {
        out[i] = a[i] + b[i];
    }
}

/// SIMD element-wise subtract for f32: out[i] = a[i] - b[i].
#[inline]
pub fn sub_f32(a: &[f32], b: &[f32], out: &mut [f32]) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    let n = a.len();
    let chunks = n / 4;
    for i in 0..chunks {
        let va = load_f32x4(a, i * 4);
        let vb = load_f32x4(b, i * 4);
        store_f32x4(out, i * 4, va - vb);
    }
    for i in (chunks * 4)..n {
        out[i] = a[i] - b[i];
    }
}

/// SIMD sum of squared differences for f32: sum_i (a[i] - b[i])^2.
#[inline]
pub fn squared_diff_sum_f32(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    reduce_pairs_f32(a, b, |x, y| (x - y) * (x - y), |x, y| (x - y) * (x - y))
}

/// SIMD sum of squares for f32: sum_i x[i]².
#[inline]
pub fn squared_sum_f32(x: &[f32]) -> f32 {
    reduce_pairs_f32(x, x, |v, _| v * v, |v, _| v * v)
}

/// SIMD matrix-vector product for column-major f64: y = A * x.
/// A is m×n column-major (A(i,j) at j*m + i), x length n, y length m.
#[inline]
pub fn matvec_col_major_f64(m: usize, n: usize, a: &[f64], x: &[f64], y: &mut [f64]) {
    multiply(LoopOrder::Blocked, [m, n, 1], a, x, y);
}

/// SIMD matrix-vector product for column-major f32: y = A * x.
/// A is m×n column-major (A(i,j) at j*m + i), x length n, y length m.
#[inline]
pub fn matvec_col_major_f32(m: usize, n: usize, a: &[f32], x: &[f32], y: &mut [f32]) {
    multiply(LoopOrder::Blocked, [m, n, 1], a, x, y);
}
