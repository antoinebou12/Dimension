//! Bindings of `algorithms::images::noise`.

use algorithms::images::noise::{self, NoiseKind, Recipe};
use wasm_bindgen::prelude::*;

/// Finds a kind of noise by its name on the pages.
pub fn kind(name: &str) -> Result<NoiseKind, String> {
    Ok(match name {
        "value" => NoiseKind::Value,
        "perlin" => NoiseKind::Perlin,
        "simplex" => NoiseKind::Simplex,
        "cells" => NoiseKind::Cells,
        "cracks" => NoiseKind::Cracks,
        "layers" => NoiseKind::Layers,
        "ridges" => NoiseKind::Ridges,
        "warped" => NoiseKind::Warped,
        "snow" => NoiseKind::Snow,
        "billows" => NoiseKind::Billows,
        "marble" => NoiseKind::Marble,
        "wood" => NoiseKind::Wood,
        "blocks" => NoiseKind::Blocks,
        "stripes" => NoiseKind::Stripes,
        "voronoi-smooth" => NoiseKind::VoronoiSmooth,
        "caustics" => NoiseKind::Caustics,
        "curl" => NoiseKind::Curl,
        "alligator" => NoiseKind::Alligator,
        "hex" => NoiseKind::HexCells,
        "tileable" => NoiseKind::Tileable,
        _ => return Err(format!("no noise is called {name}")),
    })
}

/// A picture of noise with brightness from 0 to 1. `squares` of the grid fit into its width.
#[wasm_bindgen(js_name = noisePicture)]
#[allow(clippy::too_many_arguments)]
pub fn noise_picture(
    name: &str,
    width: usize,
    height: usize,
    squares: f64,
    seed: u32,
    layers: u32,
    gain: f64,
    warp: f64,
) -> Result<Vec<f32>, String> {
    let recipe = Recipe {
        kind: kind(name)?,
        seed,
        layers: layers.min(12),
        gain,
        warp,
    };
    let scale = squares / width as f64;
    let at = |i: usize| ((i % width) as f64 * scale, (i / width) as f64 * scale);
    let cell = |i| {
        let (x, y) = at(i);
        noise::noise(&recipe, x, y) as f32
    };
    Ok((0..width * height).map(cell).collect())
}

/// Heights of a line at `count` places from its first to its last point.
#[wasm_bindgen(js_name = noiseLine)]
pub fn noise_line(points: &[f64], count: usize, slopes: bool) -> Vec<f64> {
    let step = points.len().saturating_sub(1) as f64 / count.saturating_sub(1).max(1) as f64;
    (0..count)
        .map(|i| noise::line_noise(points, i as f64 * step, slopes))
        .collect()
}

/// One row of numbers for each layer and then their sum, `count` numbers each.
#[wasm_bindgen(js_name = noiseLayers)]
pub fn noise_layers(count: usize, squares: f64, seed: u32, layers: u32, gain: f64) -> Vec<f64> {
    let layers = layers.clamp(1, 12);
    let sum = |last: u32, x: f64| {
        // The sum is divided by all strengths. Without that, the difference of two sums is a layer.
        let strengths: f64 = (0..last).map(|k| gain.powi(k as i32)).sum();
        strengths * noise::layers(x, 0.37, seed, last, gain)
    };
    let at = |i: usize| i as f64 * squares / count as f64;
    let layer = |k: u32| {
        let before = move |x: f64| if k == 0 { 0.0 } else { sum(k, x) };
        (0..count).map(move |i| sum(k + 1, at(i)) - before(at(i)))
    };
    let all = (0..count).map(|i| sum(layers, at(i)));
    (0..layers).flat_map(layer).chain(all).collect()
}
