//! Fast Fourier Transform (Cooley-Tukey radix-2).
//!
//! Requires power-of-2 input length. Works on wasm32.

use crate::transforms::TransformsError;
use crate::transforms::complex::Complex64;
use std::f64::consts::PI;

/// Forward FFT (complex-to-complex).
///
/// # Errors
///
/// Returns `TransformsError::LengthNotPowerOfTwo` if `in_` length is not a power of 2.
/// Returns `TransformsError::EmptyInput` if input is empty.
#[allow(clippy::missing_panics_doc)]
pub fn fft_forward(in_: &[Complex64]) -> Result<Vec<Complex64>, TransformsError> {
    let mut x: Vec<Complex64> = in_.to_vec();
    fft_steps(&mut x, |_| {})?;
    Ok(x)
}

/// Inverse FFT (complex-to-complex), scaled by 1/N.
///
/// # Errors
///
/// Returns `TransformsError::LengthNotPowerOfTwo` if length is not a power of 2.
/// Returns `TransformsError::EmptyInput` if input is empty.
#[allow(clippy::cast_precision_loss, clippy::missing_panics_doc)]
pub fn fft_inverse(in_: &[Complex64]) -> Result<Vec<Complex64>, TransformsError> {
    let mut x: Vec<Complex64> = in_.iter().map(|c| c.conjugate()).collect();
    fft_steps(&mut x, |_| {})?;
    let scale = 1.0 / x.len() as f64;
    for c in &mut *x {
        *c = c.conjugate() * scale;
    }
    Ok(x)
}

/// Forward FFT for real-valued signal: packs as complex and runs FFT.
/// Output has length N (first N/2+1 bins are unique for real input due to symmetry).
///
/// # Errors
///
/// Returns `TransformsError::LengthNotPowerOfTwo` if length is not a power of 2.
/// Returns `TransformsError::EmptyInput` if input is empty.
pub fn fft_forward_real(signal: &[f64]) -> Result<Vec<Complex64>, TransformsError> {
    let complex: Vec<Complex64> = signal.iter().map(|&re| Complex64::new(re, 0.0)).collect();
    fft_forward(&complex)
}

/// The step that the FFT repeats: it turns `b` and makes a sum and a difference out of two values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Butterfly {
    /// How many values belong to one block of this stage: 2, 4, 8, and so on up to n.
    pub size: usize,
    /// Place of `a`, where the sum goes.
    pub upper: usize,
    /// Place of `b`, where the difference goes.
    pub lower: usize,
    /// First value.
    pub a: Complex64,
    /// Second value, before the turn.
    pub b: Complex64,
    /// How far `b` turns, as a number of length 1.
    pub turn: Complex64,
}

impl Butterfly {
    /// The sum `a + turn * b` and the difference `a - turn * b`.
    #[inline]
    #[must_use]
    pub fn results(&self) -> (Complex64, Complex64) {
        let turned = self.turn * self.b;
        (self.a + turned, self.a - turned)
    }
}

/// The forward FFT in place. `visit` sees every butterfly.
pub(super) fn fft_steps(
    x: &mut [Complex64],
    mut visit: impl FnMut(Butterfly),
) -> Result<(), TransformsError> {
    let n = x.len();
    if n == 0 {
        return Err(TransformsError::EmptyInput);
    }
    if !n.is_power_of_two() {
        return Err(TransformsError::LengthNotPowerOfTwo(n));
    }
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = bit_reverse(i, bits);
        if i < j {
            x.swap(i, j);
        }
    }
    // Cooley-Tukey radix-2
    let mut size = 2usize;
    while size <= n {
        let half = size / 2;
        #[allow(clippy::cast_precision_loss)]
        let step = Complex64::exp_i(-2.0 * PI / size as f64);
        for start in (0..n).step_by(size) {
            let mut turn = Complex64::ONE;
            for upper in start..start + half {
                let lower = upper + half;
                let butterfly = Butterfly {
                    size,
                    upper,
                    lower,
                    a: x[upper],
                    b: x[lower],
                    turn,
                };
                (x[upper], x[lower]) = butterfly.results();
                visit(butterfly);
                turn = turn * step;
            }
        }
        size *= 2;
    }
    Ok(())
}

/// Which sample the FFT of `n` values takes to each place before its first butterfly.
pub(super) fn spectrum_order(n: usize) -> Vec<usize> {
    let bits = n.trailing_zeros();
    (0..n).map(|i| bit_reverse(i, bits)).collect()
}

#[inline]
fn bit_reverse(mut x: usize, bits: u32) -> usize {
    let mut r = 0usize;
    for _ in 0..bits {
        r = (r << 1) | (x & 1);
        x >>= 1;
    }
    r
}
