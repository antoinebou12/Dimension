//! Digital filters: make some tones quieter or louder than others.
//!
//! A [`Biquad`] mixes the last three input values with its own last two results. This feedback
//! gives a steep curve for five multiplications per sample. A finite filter only mixes input
//! values. It needs many more of them, but it delays all tones equally and can never become
//! unstable.

use std::f64::consts::{PI, TAU};

/// A filter with two poles and two zeros:
/// y\[n\] = b₀x\[n\] + b₁x\[n−1\] + b₂x\[n−2\] − a₁y\[n−1\] − a₂y\[n−2\].
///
/// The formulas come from the *Audio EQ Cookbook* by Robert Bristow-Johnson. They take a frequency
/// between 0 and half of the sampling `rate`, and a quality `q` above 0. A higher quality gives a
/// narrower band or a sharper corner. Without a bump at the corner, the steepest low-pass and
/// high-pass filters have `q` = 1/√2.
///
/// # Examples
///
/// ```
/// use algorithms::sound::{filters::Biquad, sampling::sine};
///
/// // Two tones, and a filter that lets the low one through.
/// let (low, high) = (sine(200.0, 8000.0, 800), sine(3000.0, 8000.0, 800));
/// let mut sound: Vec<f64> = low.iter().zip(&high).map(|(a, b)| a + b).collect();
/// Biquad::low_pass(500.0, 8000.0, 0.7).filter(&mut sound, &mut [0.0; 2]);
/// // After a short start, only a wave with about the height 1 is left.
/// assert!(sound[400..].iter().all(|x| x.abs() < 1.05));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    /// Factors of the input values: b₀, b₁ and b₂.
    pub b: [f64; 3],
    /// Factors of the last results: a₁ and a₂.
    pub a: [f64; 2],
}

impl Biquad {
    /// Lets low tones through.
    #[must_use]
    pub fn low_pass(frequency: f64, rate: f64, q: f64) -> Self {
        let (cos, alpha) = angle(frequency, rate, q);
        let b = 0.5 * (1.0 - cos);
        Self::new([b, 2.0 * b, b], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// Lets high tones through.
    #[must_use]
    pub fn high_pass(frequency: f64, rate: f64, q: f64) -> Self {
        let (cos, alpha) = angle(frequency, rate, q);
        let b = 0.5 * (1.0 + cos);
        Self::new([b, -2.0 * b, b], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// Lets the tones around `frequency` through.
    #[must_use]
    pub fn band_pass(frequency: f64, rate: f64, q: f64) -> Self {
        let (cos, alpha) = angle(frequency, rate, q);
        Self::new([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    /// Makes the tones around `frequency` louder, or quieter if `decibels` is negative.
    #[must_use]
    pub fn peak(frequency: f64, rate: f64, q: f64, decibels: f64) -> Self {
        let (cos, alpha) = angle(frequency, rate, q);
        let gain = 10_f64.powf(decibels / 40.0);
        Self::new(
            [1.0 + alpha * gain, -2.0 * cos, 1.0 - alpha * gain],
            [1.0 + alpha / gain, -2.0 * cos, 1.0 - alpha / gain],
        )
    }

    /// Divides all factors by a₀, so that it is 1 and needs no work later.
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Self {
            b: b.map(|x| x / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
        }
    }

    /// Filters a sound in place.
    ///
    /// `memory` carries two numbers from one piece of sound to the next. Start with zeros.
    pub fn filter(&self, sound: &mut [f64], memory: &mut [f64; 2]) {
        let ([b0, b1, b2], [a1, a2]) = (self.b, self.a);
        for x in sound {
            let y = b0 * *x + memory[0];
            memory[0] = b1 * *x - a1 * y + memory[1];
            memory[1] = b2 * *x - a2 * y;
            *x = y;
        }
    }

    /// By which factor the filter changes the height of a sine wave.
    #[must_use]
    pub fn gain(&self, frequency: f64, rate: f64) -> f64 {
        let [a1, a2] = self.a;
        finite_gain(&self.b, frequency, rate) / finite_gain(&[1.0, a1, a2], frequency, rate)
    }

    /// The two poles, as points (real, imaginary) in the plane of complex numbers.
    ///
    /// A tone is a point on the circle with the radius 1, and tones near a pole get louder. All
    /// poles must lie inside of the circle, or the filter runs away.
    #[must_use]
    pub fn poles(&self) -> [(f64, f64); 2] {
        roots(1.0, self.a[0], self.a[1])
    }

    /// The two zeros, as points (real, imaginary). Tones near a zero get quieter.
    #[must_use]
    pub fn zeros(&self) -> [(f64, f64); 2] {
        roots(self.b[0], self.b[1], self.b[2])
    }
}

/// The cosine of the angle of a tone on the circle, and the width α of the cookbook.
fn angle(frequency: f64, rate: f64, q: f64) -> (f64, f64) {
    let angle = TAU * frequency / rate;
    (angle.cos(), angle.sin() / (2.0 * q))
}

/// The solutions of a z² + b z + c = 0.
fn roots(a: f64, b: f64, c: f64) -> [(f64, f64); 2] {
    let middle = -0.5 * b / a;
    let square = middle * middle - c / a;
    let away = square.abs().sqrt();
    if square < 0.0 {
        [(middle, away), (middle, -away)]
    } else {
        [(middle + away, 0.0), (middle - away, 0.0)]
    }
}

/// The factors of a finite low-pass filter: a windowed sinc.
///
/// The perfect low-pass filter is sin(x)/x, which never ends. The window of Blackman fades it out
/// softly at both sides. Then tones above the corner are about 74 dB quieter, and the corner is
/// 5.5 · `rate` / `taps` wide. The result is delayed by half of the `taps`.
///
/// # Panics
///
/// If `taps` is even or less than 3. An odd number puts one factor in the middle.
#[must_use]
pub fn windowed_sinc(frequency: f64, rate: f64, taps: usize) -> Vec<f64> {
    assert!(taps % 2 == 1 && taps >= 3, "the filter needs a middle");
    let half = (taps / 2) as f64;
    let mut factors: Vec<f64> = (0..taps)
        .map(|i| {
            let from_middle = i as f64 - half;
            let x = TAU * frequency / rate * from_middle;
            let sinc = if x == 0.0 { 1.0 } else { x.sin() / x };
            let turn = PI * from_middle / half;
            sinc * (0.42 + 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos())
        })
        .collect();
    let sum: f64 = factors.iter().sum();
    factors.iter_mut().for_each(|factor| *factor /= sum);
    factors
}

/// Mixes each sample with the ones before it: y\[n\] = f₀x\[n\] + f₁x\[n−1\] + f₂x\[n−2\] + …
///
/// The work is the product of both lengths. For thousands of factors, the way over the fast
/// Fourier transform is faster.
#[must_use]
pub fn finite_filter(factors: &[f64], sound: &[f64]) -> Vec<f64> {
    (0..sound.len())
        .map(|n| {
            let before = sound[..=n].iter().rev();
            factors.iter().zip(before).map(|(f, x)| f * x).sum()
        })
        .collect()
}

/// A [`finite_filter`] that mixes each sample with both of its sides, so that nothing gets delayed.
#[must_use]
pub fn centered_filter(factors: &[f64], sound: &[f64]) -> Vec<f64> {
    let half = factors.len() / 2;
    let mut longer = sound.to_vec();
    longer.resize(sound.len() + half, 0.0);
    finite_filter(factors, &longer).split_off(half)
}

/// By which factor a finite filter changes the height of a sine wave.
#[must_use]
pub fn finite_gain(factors: &[f64], frequency: f64, rate: f64) -> f64 {
    let angle = TAU * frequency / rate;
    let (mut real, mut imaginary) = (0.0, 0.0);
    for (k, factor) in factors.iter().enumerate() {
        let (sin, cos) = (angle * k as f64).sin_cos();
        real += factor * cos;
        imaginary -= factor * sin;
    }
    real.hypot(imaginary)
}
