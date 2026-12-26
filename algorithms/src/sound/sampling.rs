//! Sampling and quantization: how a sound becomes a list of numbers, and what gets lost.
//!
//! Sampling measures the wave at fixed times. It loses nothing if every tone is below half of the
//! sampling rate, and it mistakes higher tones for lower ones. Quantization rounds each value to
//! one of a few steps, which adds a little noise.

use std::f64::consts::TAU;

/// The tone that the samples of a tone really show, in the same unit as `frequency`.
///
/// Tones that differ by a multiple of the sampling rate have the same samples, so the ear gets the
/// one closest to 0. The result lies between plus and minus half of the rate. A negative one is a
/// wave that runs backward, and sounds like the positive one.
///
/// # Examples
///
/// ```
/// use algorithms::sound::sampling::alias;
///
/// assert_eq!(alias(3000.0, 8000.0), 3000.0);
/// assert_eq!(alias(5000.0, 8000.0), -3000.0); // more than half of the rate
/// assert_eq!(alias(8000.0, 8000.0), 0.0); // always the same point of the wave
/// ```
#[must_use]
pub fn alias(frequency: f64, rate: f64) -> f64 {
    frequency - rate * (frequency / rate).round()
}

/// Samples of a sine wave with the height 1.
#[must_use]
pub fn sine(frequency: f64, rate: f64, count: usize) -> Vec<f64> {
    (0..count)
        .map(|i| (TAU * frequency * i as f64 / rate).sin())
        .collect()
}

/// Rounds a value from −1 to 1 to the middle of one of 2ᵇⁱᵗˢ equal steps.
///
/// Values outside of the range end in the lowest or the highest step.
///
/// # Examples
///
/// ```
/// use algorithms::sound::sampling::quantize;
///
/// // Two bits can store −0.75, −0.25, 0.25 and 0.75.
/// assert_eq!(quantize(0.1, 2), 0.25);
/// assert_eq!(quantize(-3.0, 2), -0.75);
/// ```
#[inline]
#[must_use]
pub fn quantize(value: f64, bits: u32) -> f64 {
    let steps = f64::from(bits).exp2();
    let step = (0.5 * steps * (value + 1.0)).floor();
    (step.clamp(0.0, steps - 1.0) + 0.5) * 2.0 / steps - 1.0
}

/// How much stronger a signal is than the error in its copy, in decibels.
///
/// 10 dB are a factor of 10 in power. The result is infinite if both are equal. For a sine wave
/// that uses the full range, `bits` bits give about 6.02 · bits + 1.76 dB (Bennett, 1948).
///
/// # Panics
///
/// If the lists do not have the same length.
#[must_use]
pub fn signal_to_noise(signal: &[f64], copy: &[f64]) -> f64 {
    assert_eq!(signal.len(), copy.len(), "each sample needs its copy");
    let power: f64 = signal.iter().map(|x| x * x).sum();
    let noise: f64 = signal.iter().zip(copy).map(|(x, y)| (x - y).powi(2)).sum();
    10.0 * (power / noise).log10()
}
