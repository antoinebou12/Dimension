//! WASM bindings for the steps of the transforms, for the pages that explain them.

use wasm_bindgen::prelude::*;

use crate::transforms::{
    Arrow, Complex64, arrow_chain, dct2_products, drop_small_details, dwt_db4_multilevel_forward,
    dwt_db4_multilevel_inverse, fft_trace, fourier_arrows, haar_steps, keep_largest, noise_limit,
    winding,
};

fn pairs(values: impl IntoIterator<Item = Complex64>) -> Vec<f64> {
    values.into_iter().flat_map(|c| [c.re, c.im]).collect()
}

/// Every step of the FFT of a real signal. First, for each of the n places, the sample that stands
/// there at the start. Then 13 numbers for each butterfly: size of its block, place of a, place of
/// b, and as pairs (re, im) the turn, a, b, the sum and the difference.
#[wasm_bindgen(js_name = fftTrace)]
#[allow(clippy::cast_precision_loss)]
pub fn fft_trace_wasm(signal: &[f64]) -> Result<Vec<f64>, JsError> {
    let signal: Vec<Complex64> = signal.iter().map(|&x| x.into()).collect();
    let trace = fft_trace(&signal).map_err(|e| JsError::new(&e.to_string()))?;
    let mut out: Vec<f64> = trace.order.iter().map(|&i| i as f64).collect();
    for step in &trace.butterflies {
        let (sum, difference) = step.results();
        out.extend([step.size as f64, step.upper as f64, step.lower as f64]);
        out.extend(pairs([step.turn, step.a, step.b, sum, difference]));
    }
    Ok(out)
}

/// The turning arrows whose sum is the signal, the longest first, as (frequency, length, angle).
#[wasm_bindgen(js_name = fourierArrows)]
#[allow(clippy::cast_precision_loss)]
pub fn fourier_arrows_wasm(signal: &[f64]) -> Result<Vec<f64>, JsError> {
    let arrows = fourier_arrows(signal).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(arrows
        .iter()
        .flat_map(|a| [a.frequency as f64, a.length, a.angle])
        .collect())
}

/// The ends of the arrows from `fourierArrows` at a time from 0 to 1, put end to end, as (re, im).
#[wasm_bindgen(js_name = arrowChain)]
pub fn arrow_chain_wasm(arrows: &[f64], time: f64) -> Vec<f64> {
    pairs(arrow_chain(&read_arrows(arrows), time))
}

/// The sum of the arrows at `count` even times from 0 to just before 1.
#[wasm_bindgen(js_name = arrowSum)]
#[allow(clippy::cast_precision_loss)]
pub fn arrow_sum_wasm(arrows: &[f64], count: usize) -> Vec<f64> {
    let arrows = read_arrows(arrows);
    (0..count)
        .map(|i| arrow_chain(&arrows, i as f64 / count as f64))
        .map(|chain| chain.last().map_or(0.0, |end| end.re))
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn read_arrows(flat: &[f64]) -> Vec<Arrow> {
    flat.as_chunks::<3>()
        .0
        .iter()
        .map(|&[frequency, length, angle]| Arrow {
            frequency: frequency as usize,
            length,
            angle,
        })
        .collect()
}

/// The signal wound around a circle, as (re, im) for each sample.
#[wasm_bindgen(js_name = winding)]
pub fn winding_wasm(signal: &[f64], turns: f64) -> Vec<f64> {
    pairs(winding(signal, turns))
}

/// Each sample times the cosine pattern `k`. The sum is coefficient `k` of `dct2Forward`.
#[wasm_bindgen(js_name = dct2Products)]
pub fn dct2_products_wasm(signal: &[f64], k: usize) -> Vec<f64> {
    dct2_products(signal, k)
}

/// The pairs of the Haar transform, as (level, index, left, right, average, half the difference).
#[wasm_bindgen(js_name = haarSteps)]
#[allow(clippy::cast_precision_loss)]
pub fn haar_steps_wasm(signal: &[f64], levels: usize) -> Vec<f64> {
    haar_steps(signal, levels)
        .iter()
        .flat_map(|s| {
            let place = [s.level as f64, s.index as f64];
            let values = [s.left, s.right, s.average, s.difference];
            place.into_iter().chain(values)
        })
        .collect()
}

/// Multi-level Daubechies-4 (db4) forward wavelet transform.
#[wasm_bindgen(js_name = dwtDb4MultilevelForward)]
pub fn dwt_db4_multilevel_forward_wasm(signal: &[f64], levels: usize) -> Vec<f64> {
    dwt_db4_multilevel_forward(signal, levels)
}

/// Multi-level Daubechies-4 (db4) inverse wavelet transform.
#[wasm_bindgen(js_name = dwtDb4MultilevelInverse)]
pub fn dwt_db4_multilevel_inverse_wasm(coeffs: &[f64], levels: usize) -> Vec<f64> {
    dwt_db4_multilevel_inverse(coeffs, levels)
}

/// Keeps the largest coefficients and sets the others to zero.
#[wasm_bindgen(js_name = keepLargest)]
pub fn keep_largest_wasm(coefficients: &[f64], count: usize) -> Vec<f64> {
    keep_largest(coefficients, count)
}

/// Sets the details of a wavelet transform to zero that are not larger than `limit`. The first
/// `averages` numbers stay.
#[wasm_bindgen(js_name = dropSmallDetails)]
pub fn drop_small_details_wasm(coefficients: &[f64], averages: usize, limit: f64) -> Vec<f64> {
    drop_small_details(coefficients, averages, limit)
}

/// The limit of Donoho and Johnstone below which noise hides, from the finest details of a
/// wavelet transform and the length of the signal.
#[wasm_bindgen(js_name = noiseLimit)]
pub fn noise_limit_wasm(finest: &[f64], n: usize) -> f64 {
    noise_limit(finest, n)
}
