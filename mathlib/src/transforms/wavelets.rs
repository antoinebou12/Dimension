//! Discrete wavelet transforms: Haar (single- and multi-level) and Daubechies-4 (db4).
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
    let mut out = signal.to_vec();
    let mut active = out.len();
    for _ in 0..levels {
        if active < 2 || !active.is_multiple_of(2) {
            break;
        }
        let next = dwt_haar_forward(&out[..active]);
        out[..active].copy_from_slice(&next);
        active /= 2;
    }
    out
}

/// Inverse of [`dwt_haar_multilevel_forward`] using the same `levels` count.
#[must_use]
pub fn dwt_haar_multilevel_inverse(coeffs: &[f64], levels: usize) -> Vec<f64> {
    let mut out = coeffs.to_vec();
    let mut active = out.len();
    let mut sizes = Vec::new();
    for _ in 0..levels {
        if active < 2 || !active.is_multiple_of(2) {
            break;
        }
        sizes.push(active);
        active /= 2;
    }
    for size in sizes.into_iter().rev() {
        let next = dwt_haar_inverse(&out[..size]);
        out[..size].copy_from_slice(&next);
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
