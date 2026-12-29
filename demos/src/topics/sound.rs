//! Sound: samples of a wave, rounding, and filters.

use algorithms::sound::filters::{Biquad, finite_filter, finite_gain, windowed_sinc};
use algorithms::sound::sampling::{alias, quantize, signal_to_noise, sine};
use algorithms::sound::wavelet::{demo_signal, haar_denoise, morlet_scalogram, snr_db};
use algorithms::statistic::Pcg32;
use std::f64::consts::TAU;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// The tone that you hear if a tone is sampled at this rate. Negative ones run backward.
#[wasm_bindgen(js_name = filtersAlias)]
#[must_use]
pub fn filters_alias(frequency: f64, rate: f64) -> f64 {
    alias(frequency, rate)
}

/// Samples of a sine wave.
#[wasm_bindgen(js_name = filtersSine)]
#[must_use]
pub fn filters_sine(frequency: f64, rate: f64, count: usize) -> Vec<f64> {
    sine(frequency, rate, count)
}

/// Samples of a tone that rises steadily from one frequency to another.
#[wasm_bindgen(js_name = filtersRising)]
#[must_use]
pub fn filters_rising(from: f64, to: f64, rate: f64, count: usize) -> Vec<f64> {
    let mut turns = 0.0;
    (0..count)
        .map(|i| {
            turns += (from + (to - from) * i as f64 / count as f64) / rate;
            (TAU * turns).sin()
        })
        .collect()
}

/// Rounds each value to one of 2ᵇⁱᵗˢ steps.
#[wasm_bindgen(js_name = filtersRound)]
#[must_use]
pub fn filters_round(mut values: Vec<f64>, bits: u32) -> Vec<f64> {
    values.iter_mut().for_each(|x| *x = quantize(*x, bits));
    values
}

/// The measured distance between signal and rounding noise in decibels, for one second of a full
/// 997 Hz tone. This odd number visits all parts of the wave.
#[wasm_bindgen(js_name = filtersNoise)]
#[must_use]
pub fn filters_noise(bits: u32) -> f64 {
    let sound = sine(997.0, 8000.0, 8000);
    signal_to_noise(&sound, &filters_round(sound.clone(), bits))
}

/// Several tones at once, each with its frequency and its height.
fn mixed(tones: &[(f64, f64)], rate: f64, count: usize) -> Vec<f64> {
    let mut sound = vec![0.0; count];
    for &(frequency, height) in tones {
        for (x, y) in sound.iter_mut().zip(sine(frequency, rate, count)) {
            *x += height * y;
        }
    }
    sound
}

/// A sound to try filters on, with heights up to about 1: `tones`, `saw` or `noise`.
#[wasm_bindgen(js_name = filtersSource)]
pub fn filters_source(name: &str, rate: f64, count: usize) -> Result<Vec<f64>, String> {
    match name {
        "tones" => Ok(mixed(&[(200.0, 0.5), (3000.0, 0.3)], rate, count)),
        "saw" => {
            // Overtones only below half of the rate, so that none turns into a false tone.
            let tones: Vec<_> = (1..100)
                .map(|k| (160.0 * f64::from(k), 0.5 / f64::from(k)))
                .take_while(|(frequency, _)| *frequency < 0.5 * rate)
                .collect();
            Ok(mixed(&tones, rate, count))
        }
        "noise" => {
            let mut random = Pcg32::new(7);
            Ok((0..count).map(|_| random.unit() - 0.5).collect())
        }
        _ => Err(format!("there is no sound named {name}")),
    }
}

enum Kind {
    Feedback(Biquad),
    Finite(Vec<f64>),
}

/// One filter with its curve and its work.
#[wasm_bindgen]
pub struct FiltersTool {
    kind: Kind,
    rate: f64,
}

#[wasm_bindgen]
impl FiltersTool {
    /// A `low`, `high`, `band`, `peak` or `sinc` filter. The peak uses `decibels`, and the sinc
    /// filter uses `taps` instead of `q`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        frequency: f64,
        rate: f64,
        q: f64,
        decibels: f64,
        taps: usize,
    ) -> Result<Self, String> {
        if !(frequency > 0.0 && frequency < 0.5 * rate && q > 0.0 && decibels.is_finite()) {
            return Err("the frequency must lie below half of the rate, and q above 0".into());
        }
        let kind = match name {
            "low" => Kind::Feedback(Biquad::low_pass(frequency, rate, q)),
            "high" => Kind::Feedback(Biquad::high_pass(frequency, rate, q)),
            "band" => Kind::Feedback(Biquad::band_pass(frequency, rate, q)),
            "peak" => Kind::Feedback(Biquad::peak(frequency, rate, q, decibels)),
            "sinc" if taps % 2 == 1 && (3..2000).contains(&taps) => {
                Kind::Finite(windowed_sinc(frequency, rate, taps))
            }
            "sinc" => return Err("the number of factors must be odd".into()),
            _ => return Err(format!("there is no filter named {name}")),
        };
        Ok(Self { kind, rate })
    }

    /// How much louder each tone gets, in decibels.
    #[must_use]
    pub fn gains(&self, frequencies: &[f64]) -> Vec<f64> {
        let gain = |&frequency: &f64| match &self.kind {
            Kind::Feedback(filter) => filter.gain(frequency, self.rate),
            Kind::Finite(factors) => finite_gain(factors, frequency, self.rate),
        };
        frequencies
            .iter()
            .map(|f| 20.0 * gain(f).max(1e-12).log10())
            .collect()
    }

    /// The two poles and then the two zeros, as pairs of real and imaginary part. Empty for a
    /// finite filter.
    #[must_use]
    pub fn roots(&self) -> Vec<f64> {
        match &self.kind {
            Kind::Feedback(filter) => {
                let both = filter.poles().into_iter().chain(filter.zeros());
                both.flat_map(|(x, y)| [x, y]).collect()
            }
            Kind::Finite(_) => Vec::new(),
        }
    }

    /// b₀, b₁, b₂, a₁, a₂, or all factors of a finite filter.
    #[must_use]
    pub fn factors(&self) -> Vec<f64> {
        match &self.kind {
            Kind::Feedback(filter) => [&filter.b[..], &filter.a[..]].concat(),
            Kind::Finite(factors) => factors.clone(),
        }
    }

    /// The sound after the filter.
    #[must_use]
    pub fn apply(&self, mut sound: Vec<f64>) -> Vec<f64> {
        match &self.kind {
            Kind::Feedback(filter) => {
                filter.filter(&mut sound, &mut [0.0; 2]);
                sound
            }
            Kind::Finite(factors) => finite_filter(factors, &sound),
        }
    }
}

/// Computes a Morlet wavelet scalogram and Haar wavelet denoising on a rock riff or audio preset.
#[wasm_bindgen(js_name = soundWaveletJson)]
#[must_use]
pub fn sound_wavelet_json(preset: &str, noise_level: f64, threshold: f64) -> String {
    let (clean, noisy) = demo_signal(preset, 256, noise_level);
    let (denoised, _) = haar_denoise(&noisy, 3, threshold);
    let scalogram = morlet_scalogram(&denoised, 16, 48);
    let snr_in = snr_db(&clean, &noisy);
    let snr_out = snr_db(&clean, &denoised);

    let mut out = String::with_capacity(8192);
    let _ = write!(
        out,
        "{{\"snr_in\":{snr_in:.2},\"snr_out\":{snr_out:.2},\"scales\":16,\"bins\":48,\"clean\":["
    );
    let write_vec = |out: &mut String, data: &[f64]| {
        for (i, &v) in data.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{v:.3}");
        }
    };
    write_vec(&mut out, &clean);
    out.push_str("],\"noisy\":[");
    write_vec(&mut out, &noisy);
    out.push_str("],\"denoised\":[");
    write_vec(&mut out, &denoised);
    out.push_str("],\"scalo\":[");
    write_vec(&mut out, &scalogram);
    out.push_str("]}");
    out
}
