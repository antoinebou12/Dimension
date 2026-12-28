//! Bindings of `algorithms::sound::noise_colors` for the page about the colors of noise.

use algorithms::sound::noise_colors::{self as colors, Color, Dice};
use wasm_bindgen::prelude::*;

fn color(name: &str) -> Result<Color, String> {
    Ok(match name {
        "brown" => Color::Brown,
        "pink" => Color::Pink,
        "white" => Color::White,
        "blue" => Color::Blue,
        "violet" => Color::Violet,
        _ => return Err(format!("no noise is called {name}")),
    })
}

/// Samples of noise in one color. Their usual size is 1.
#[wasm_bindgen(js_name = coloredNoise)]
pub fn colored_noise(name: &str, count: usize, seed: u32) -> Result<Vec<f32>, String> {
    let samples = colors::noise(color(name)?, count.min(1 << 20), seed.into());
    Ok(samples.into_iter().map(|x| x as f32).collect())
}

/// Pairs of a frequency, as a part of the sampling rate, and the power per hertz there in decibels.
#[wasm_bindgen(js_name = noiseBands)]
pub fn noise_bands(samples: &[f32], from: f64, to: f64) -> Result<Vec<f64>, String> {
    let samples: Vec<f64> = samples.iter().map(|&x| x.into()).collect();
    const SIZE: usize = 8192;
    if samples.len() < SIZE {
        return Err("the sound is too short".into());
    }
    if !(from > 0.0 && from < to && to <= 0.5) {
        return Err("the frequencies are not in order".into());
    }
    Ok(colors::bands(&colors::spectrum(&samples, SIZE), from, to).concat())
}

/// How many decibels the power per hertz changes with each octave.
#[wasm_bindgen(js_name = noiseSlope)]
pub fn noise_slope(samples: &[f32]) -> Result<f64, String> {
    let samples: Vec<f64> = samples.iter().map(|&x| x.into()).collect();
    if samples.len() < 4096 {
        return Err("the sound is too short".into());
    }
    Ok(colors::slope(&samples))
}

/// What `count` dice show at each step. For each step, there is one number from 1 to 6 for each die,
/// and then the number of the die that rolled, or −1 for none.
#[wasm_bindgen(js_name = noiseDice)]
pub fn noise_dice(count: usize, steps: usize, seed: u32) -> Vec<i32> {
    let mut dice = Dice::new(count.min(12), seed.into());
    let mut all = Vec::new();
    let mut rolled = None;
    for _ in 0..steps.min(1000) {
        let faces = dice
            .values()
            .iter()
            .map(|v| ((v + 1.0) * 3.0).min(5.0) as i32 + 1);
        all.extend(faces);
        all.push(rolled.map_or(-1, |die: usize| die as i32));
        rolled = dice.roll();
    }
    all
}
