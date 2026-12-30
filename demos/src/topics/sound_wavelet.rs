//! Cleaning a sound with wavelets, next to a low-pass filter.

use algorithms::sound::filters::{centered_filter, windowed_sinc};
use algorithms::sound::sampling::signal_to_noise;
use algorithms::sound::wavelet::{Levels, Rule, Wavelet, add_crackles, add_hiss, melody, sticks};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

const RATE: f64 = 16_000.0;
const TAPS: usize = 101;

fn wavelet(name: &str) -> Result<Wavelet, String> {
    match name {
        "haar" => Ok(Wavelet::Haar),
        "daubechies" => Ok(Wavelet::Daubechies4),
        _ => Err(format!("there is no wavelet {name}")),
    }
}

fn rule(name: &str) -> Result<Rule, String> {
    match name {
        "soft" => Ok(Rule::Soft),
        "hard" => Ok(Rule::Hard),
        "peaks" => Ok(Rule::Peaks),
        _ => Err(format!("there is no rule {name}")),
    }
}

fn split(sound: &[f64], name: &str, levels: usize) -> Result<Levels, String> {
    Levels::new(sound, wavelet(name)?, levels).map_err(|e| e.to_string())
}

/// A made-up sound of 2 seconds with noise, and its copies after cleaning.
#[wasm_bindgen]
pub struct SoundCleaner {
    clean: Vec<f64>,
    noisy: Vec<f64>,
}

#[wasm_bindgen]
impl SoundCleaner {
    /// The sound is `clicks`, `melody` or `both`, and the noise is `hiss` or `crackles`. The amount
    /// is the deviation of the hiss, or the height of the crackles.
    #[wasm_bindgen(constructor)]
    pub fn new(sound: &str, noise: &str, amount: f64, power: u32) -> Result<Self, String> {
        if !(0.0..=2.0).contains(&amount) || !(8..=16).contains(&power) {
            return Err("the amount or the length is out of range".into());
        }
        let count = 1 << power;
        let clean = match sound {
            "clicks" => sticks(RATE, count),
            "melody" => melody(RATE, count),
            "both" => {
                let pairs = melody(RATE, count).into_iter().zip(sticks(RATE, count));
                pairs.map(|(a, b)| a + b).collect()
            }
            _ => return Err(format!("there is no sound {sound}")),
        };
        let mut noisy = clean.clone();
        let mut random = Pcg32::new(3);
        match noise {
            "hiss" => add_hiss(&mut noisy, amount, &mut random),
            "crackles" => add_crackles(&mut noisy, count / 512, amount, &mut random),
            _ => return Err(format!("there is no noise {noise}")),
        }
        Ok(Self { clean, noisy })
    }

    /// Samples in one second.
    #[wasm_bindgen(getter)]
    pub fn rate(&self) -> f64 {
        RATE
    }

    /// The sound without noise.
    pub fn clean(&self) -> Vec<f64> {
        self.clean.clone()
    }

    /// The sound with noise.
    pub fn noisy(&self) -> Vec<f64> {
        self.noisy.clone()
    }

    /// Signal-to-noise ratio of a copy in decibels.
    pub fn ratio(&self, copy: &[f64]) -> f64 {
        signal_to_noise(&self.clean, copy)
    }

    /// The limit of Donoho and Johnstone for this sound.
    pub fn limit(&self, name: &str, levels: usize) -> Result<f64, String> {
        Ok(split(&self.noisy, name, levels)?.limit())
    }

    /// The number of details that are left, and then the sound after `soft`, `hard` or `peaks`.
    pub fn wavelets(
        &self,
        name: &str,
        levels: usize,
        shrink: &str,
        limit: f64,
    ) -> Result<Vec<f64>, String> {
        let mut parts = split(&self.noisy, name, levels)?;
        let left = parts.clean(rule(shrink)?, limit);
        let mut result = vec![left as f64];
        result.extend(parts.sound());
        Ok(result)
    }

    /// The sound after a low-pass filter with this corner in hertz.
    #[wasm_bindgen(js_name = lowPass)]
    pub fn low_pass(&self, corner: f64) -> Result<Vec<f64>, String> {
        if !(corner > 0.0 && corner < 0.5 * RATE) {
            return Err("the corner must lie below half of the rate".into());
        }
        let factors = windowed_sinc(corner, RATE, TAPS);
        Ok(centered_filter(&factors, &self.noisy))
    }
}

/// The largest details of a sound, with a row for each level and `columns` parts of the time.
#[wasm_bindgen(js_name = soundScalogram)]
pub fn sound_scalogram(
    sound: &[f64],
    name: &str,
    levels: usize,
    columns: usize,
) -> Result<Vec<f64>, String> {
    Ok(split(sound, name, levels)?.scalogram(columns.max(1)))
}

/// One step of the transform: the rough half, and then the details.
#[wasm_bindgen(js_name = waveletStep)]
pub fn wavelet_step(sound: &[f64], name: &str) -> Result<Vec<f64>, String> {
    let parts = split(sound, name, 1)?;
    Ok([parts.rough(), parts.details(1)].concat())
}
