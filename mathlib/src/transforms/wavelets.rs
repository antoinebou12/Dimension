//! Discrete wavelet transforms: Haar and Daubechies-4 (db4), each with one or several levels.
//!
//! The db4 filter here has 4 factors and 2 vanishing moments. Many other programs call it D4 or
//! db2, and use the name db4 for a filter with 8 factors.
//!
//! All transforms are orthonormal with periodic wraparound on even-length inputs, so they preserve
//! signal energy (Parseval's theorem) and reconstruct the input to machine precision.

use std::f64::consts::FRAC_1_SQRT_2;

/// Daubechies-4 (db4) orthonormal scaling filter coefficients.
fn db4_filters() -> ([f64; 4], [f64; 4]) {
    let s3 = 3.0_f64.sqrt();
    let denom = 4.0 * 2.0_f64.sqrt();
    let h = [
        (1.0 + s3) / denom,
        (3.0 + s3) / denom,
        (3.0 - s3) / denom,
        (1.0 - s3) / denom,
    ];
    let g = [h[3], -h[2], h[1], -h[0]];
    (h, g)
}

/// Single-level Haar wavelet forward transform.
///
/// Input length must be even. Output layout: approx coeffs then detail coeffs.
///
/// # Panics
///
/// Panics if input length is odd.
#[must_use]
pub fn dwt_haar_forward(signal: &[f64]) -> Vec<f64> {
    let n = signal.len();
    assert!(n.is_multiple_of(2), "Haar DWT requires even-length input");
    let half = n / 2;
    let mut out = vec![0.0; n];
    for i in 0..half {
        let a = signal[2 * i];
        let b = signal[2 * i + 1];
        out[i] = (a + b) * FRAC_1_SQRT_2;
        out[half + i] = (a - b) * FRAC_1_SQRT_2;
    }
    out
}

/// Single-level Haar wavelet inverse transform.
///
/// Reconstructs signal from `[approx, detail]`. Input length must be even.
///
/// # Panics
///
/// Panics if input length is odd.
#[must_use]
pub fn dwt_haar_inverse(coeffs: &[f64]) -> Vec<f64> {
    let n = coeffs.len();
    assert!(n.is_multiple_of(2), "Haar IDWT requires even-length input");
    let half = n / 2;
    let mut out = vec![0.0; n];
    for i in 0..half {
        let a = coeffs[i];
        let d = coeffs[half + i];
        out[2 * i] = (a + d) * FRAC_1_SQRT_2;
        out[2 * i + 1] = (a - d) * FRAC_1_SQRT_2;
    }
    out
}

/// Multi-level Haar wavelet forward transform.
///
/// Repeatedly splits the leading approximation band up to `levels` times (clamped to the
/// maximum number of even halvings possible for `signal.len()`).
/// Output layout: `[cA_L, cD_L, ..., cD_2, cD_1]`.
#[must_use]
pub fn dwt_haar_multilevel_forward(signal: &[f64], levels: usize) -> Vec<f64> {
    split(signal, levels, dwt_haar_forward)
}

/// Inverse of [`dwt_haar_multilevel_forward`] using the same `levels` count.
#[must_use]
pub fn dwt_haar_multilevel_inverse(coeffs: &[f64], levels: usize) -> Vec<f64> {
    join(coeffs, levels, dwt_haar_inverse)
}

/// Multi-level Daubechies-4 (db4) forward transform, with the layout of
/// [`dwt_haar_multilevel_forward`].
#[must_use]
pub fn dwt_db4_multilevel_forward(signal: &[f64], levels: usize) -> Vec<f64> {
    split(signal, levels, dwt_db4_forward)
}

/// Inverse of [`dwt_db4_multilevel_forward`] using the same `levels` count.
#[must_use]
pub fn dwt_db4_multilevel_inverse(coeffs: &[f64], levels: usize) -> Vec<f64> {
    join(coeffs, levels, dwt_db4_inverse)
}

/// Lengths of the band that each level splits: n, n/2, n/4, and so on while they are even.
fn band_lengths(n: usize, levels: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(Some(n), |&len| Some(len / 2))
        .take_while(|&len| len >= 2 && len.is_multiple_of(2))
        .take(levels)
}

/// Splits the averages again and again with a single-level transform.
fn split(signal: &[f64], levels: usize, one_level: fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
    let mut out = signal.to_vec();
    for len in band_lengths(signal.len(), levels) {
        let next = one_level(&out[..len]);
        out[..len].copy_from_slice(&next);
    }
    out
}

/// Undoes [`split`], from the shortest band to the longest.
fn join(coeffs: &[f64], levels: usize, one_level: fn(&[f64]) -> Vec<f64>) -> Vec<f64> {
    let mut out = coeffs.to_vec();
    let lengths: Vec<_> = band_lengths(coeffs.len(), levels).collect();
    for len in lengths.into_iter().rev() {
        let next = one_level(&out[..len]);
        out[..len].copy_from_slice(&next);
    }
    out
}

/// Single-level Daubechies-4 (db4) orthonormal forward wavelet transform with periodic wrapping.
///
/// Input length must be even and at least 4 (falls back to Haar for length 2).
/// Output layout: `[approx, detail]`.
///
/// # Panics
///
/// Panics if input length is odd.
#[must_use]
pub fn dwt_db4_forward(signal: &[f64]) -> Vec<f64> {
    let n = signal.len();
    assert!(n.is_multiple_of(2), "db4 DWT requires even-length input");
    if n < 4 {
        return dwt_haar_forward(signal);
    }
    let (h, g) = db4_filters();
    let half = n / 2;
    let mut out = vec![0.0; n];
    for i in 0..half {
        let mut approx = 0.0;
        let mut detail = 0.0;
        for k in 0..4 {
            let x = signal[(2 * i + k) % n];
            approx += h[k] * x;
            detail += g[k] * x;
        }
        out[i] = approx;
        out[half + i] = detail;
    }
    out
}

/// Inverse of [`dwt_db4_forward`] reconstructing the signal from `[approx, detail]`.
///
/// # Panics
///
/// Panics if input length is odd.
#[must_use]
pub fn dwt_db4_inverse(coeffs: &[f64]) -> Vec<f64> {
    let n = coeffs.len();
    assert!(n.is_multiple_of(2), "db4 IDWT requires even-length input");
    if n < 4 {
        return dwt_haar_inverse(coeffs);
    }
    let (h, g) = db4_filters();
    let half = n / 2;
    let mut out = vec![0.0; n];
    for i in 0..half {
        let a = coeffs[i];
        let d = coeffs[half + i];
        for k in 0..4 {
            let idx = (2 * i + k) % n;
            out[idx] += h[k] * a + g[k] * d;
        }
    }
    out
}
