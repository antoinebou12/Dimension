//! The steps of the transforms, one by one, for pictures and for teaching.
//!
//! Each function takes the same way as the transform that it explains: the FFT hands its own
//! butterflies over, and the Haar steps come out of [`dwt_haar_forward`].

use crate::transforms::complex::Complex64;
use crate::transforms::fft::{Butterfly, fft_steps, spectrum_order};
use crate::transforms::{TransformsError, dwt_haar_forward, fft_forward_real};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

/// Every step of [`fft_forward`](crate::transforms::fft_forward).
#[derive(Debug, Clone, PartialEq)]
pub struct FftTrace {
    /// Which sample stands at each place before the first butterfly.
    pub order: Vec<usize>,
    /// The butterflies in the order in which they run, n/2 for each of the log₂ n stages.
    pub butterflies: Vec<Butterfly>,
    /// The spectrum.
    pub result: Vec<Complex64>,
}

/// Runs the FFT and writes every butterfly down.
///
/// # Errors
///
/// Like [`fft_forward`](crate::transforms::fft_forward): the length must be a power of two.
pub fn fft_trace(signal: &[Complex64]) -> Result<FftTrace, TransformsError> {
    let mut result = signal.to_vec();
    let mut butterflies = Vec::new();
    fft_steps(&mut result, |step| butterflies.push(step))?;
    Ok(FftTrace {
        order: spectrum_order(signal.len()),
        butterflies,
        result,
    })
}

/// One arrow of a real signal. It turns `frequency` times while the signal runs once, and its
/// part of the signal is `length * cos(angle)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// Turns during the whole signal.
    pub frequency: usize,
    /// Length, in the unit of the signal.
    pub length: f64,
    /// Angle at the start, in radians.
    pub angle: f64,
}

impl Arrow {
    /// The tip of the arrow at a time from 0 (start) to 1 (end), seen from its other end.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn at(&self, time: f64) -> Complex64 {
        Complex64::from_polar(self.length, TAU * self.frequency as f64 * time + self.angle)
    }
}

/// The turning arrows whose sum is a real signal, the longest first. There are n/2 + 1 of them.
///
/// The spectrum of a real signal has each frequency twice, turning left and turning right. Both
/// add the same to the signal, so one arrow of twice the length stands for them.
///
/// # Errors
///
/// Like [`fft_forward_real`]: the length must be a power of two.
#[allow(clippy::cast_precision_loss)]
pub fn fourier_arrows(signal: &[f64]) -> Result<Vec<Arrow>, TransformsError> {
    let spectrum = fft_forward_real(signal)?;
    let n = signal.len();
    let arrow = |(frequency, value): (usize, &Complex64)| {
        let alone = frequency == 0 || 2 * frequency == n;
        Arrow {
            frequency,
            length: if alone { 1.0 } else { 2.0 } * value.norm() / n as f64,
            angle: value.arg(),
        }
    };
    let mut arrows: Vec<_> = spectrum
        .iter()
        .enumerate()
        .take(n / 2 + 1)
        .map(arrow)
        .collect();
    arrows.sort_by(|a, b| b.length.total_cmp(&a.length));
    Ok(arrows)
}

/// The arrows put end to end at a time from 0 to 1: where each of them ends. The real part of the
/// last end is the signal.
#[must_use]
pub fn arrow_chain(arrows: &[Arrow], time: f64) -> Vec<Complex64> {
    arrows
        .iter()
        .scan(Complex64::ZERO, |end, arrow| {
            *end = *end + arrow.at(time);
            Some(*end)
        })
        .collect()
}

/// The signal wound around a circle, `turns` times: sample n is multiplied with
/// `exp(-2πi · turns · n / N)`. For a whole number of turns, the sum of these points is one value
/// of the spectrum.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn winding(signal: &[f64], turns: f64) -> Vec<Complex64> {
    let step = -TAU * turns / signal.len() as f64;
    let wind = |(n, &x): (usize, &f64)| Complex64::from_polar(x, step * n as f64);
    signal.iter().enumerate().map(wind).collect()
}

/// One pair of the Haar transform: `left = average + difference` and
/// `right = average - difference`.
///
/// The transform itself divides by √2 in each level and not by 2, so that no energy gets lost. Its
/// numbers are `average` and `difference` times `2^(level / 2)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaarStep {
    /// 1 for pairs of samples, 2 for pairs of averages of two samples, and so on.
    pub level: usize,
    /// Number of the pair in its level.
    pub index: usize,
    /// First value of the pair.
    pub left: f64,
    /// Second value of the pair.
    pub right: f64,
    /// Average of both.
    pub average: f64,
    /// Half of the difference, `(left - right) / 2`.
    pub difference: f64,
}

/// The pairs that [`dwt_haar_multilevel_forward`](crate::transforms::dwt_haar_multilevel_forward)
/// puts together, level by level.
#[must_use]
pub fn haar_steps(signal: &[f64], levels: usize) -> Vec<HaarStep> {
    let mut steps = Vec::new();
    let mut band = signal.to_vec();
    let mut below = 1.0;
    for level in 1..=levels {
        if band.len() < 2 || !band.len().is_multiple_of(2) {
            break;
        }
        let half = band.len() / 2;
        let next = dwt_haar_forward(&band);
        let scale = below * FRAC_1_SQRT_2;
        steps.extend((0..half).map(|index| HaarStep {
            level,
            index,
            left: below * band[2 * index],
            right: below * band[2 * index + 1],
            average: scale * next[index],
            difference: scale * next[half + index],
        }));
        band = next[..half].to_vec();
        below = scale;
    }
    steps
}
