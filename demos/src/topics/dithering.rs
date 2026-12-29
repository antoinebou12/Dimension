//! Bindings of `algorithms::images::dithering` for the dithering and fractional IGN demo.

use algorithms::images::dithering::{DitherMethod, DitherScene, apply_dither};
use wasm_bindgen::prelude::*;

fn parse_scene(name: &str) -> DitherScene {
    match name {
        "torus" | "torus-shaded" => DitherScene::TorusShaded,
        "gradient" | "color-gradient" => DitherScene::ColorGradient,
        _ => DitherScene::SphereRamp,
    }
}

fn parse_method(name: &str) -> DitherMethod {
    match name {
        "threshold" => DitherMethod::Threshold,
        "bayer2" => DitherMethod::Bayer2,
        "bayer4" => DitherMethod::Bayer4,
        "bayer8" => DitherMethod::Bayer8,
        "floyd" | "floyd-steinberg" => DitherMethod::FloydSteinberg,
        "atkinson" => DitherMethod::Atkinson,
        "blue-noise" | "blue" => DitherMethod::BlueNoise,
        _ => DitherMethod::FractionalIgn,
    }
}

/// Interactive dithering workbench returning original + quantized RGBA8 buffers and error stats.
#[wasm_bindgen]
pub struct DitherLab {
    width: usize,
    height: usize,
    orig: Vec<u8>,
    dithered: Vec<u8>,
}

#[wasm_bindgen]
impl DitherLab {
    /// Creates a new dithering buffer of size `width x height`.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let width = (width as usize).clamp(32, 320);
        let height = (height as usize).clamp(32, 240);
        Self {
            width,
            height,
            orig: vec![0; width * height * 4],
            dithered: vec![0; width * height * 4],
        }
    }

    /// Runs the selected dithering method and returns JSON error metrics.
    pub fn render(
        &mut self,
        scene: &str,
        method: &str,
        levels: u8,
        ign_strength: f32,
        phase: f32,
    ) -> String {
        let out = apply_dither(
            parse_scene(scene),
            parse_method(method),
            self.width,
            self.height,
            levels,
            ign_strength,
            phase,
        );
        self.orig = out.original_rgba;
        self.dithered = out.dithered_rgba;
        format!(
            "{{\"mse\":{:.6},\"lowpass_error\":{:.6},\"levels\":{}}}",
            out.mse, out.lowpass_error, out.unique_levels
        )
    }

    /// Original unquantized RGBA8 pixels.
    #[wasm_bindgen(js_name = originalPixels)]
    #[must_use]
    pub fn original_pixels(&self) -> Vec<u8> {
        self.orig.clone()
    }

    /// Quantized / dithered RGBA8 pixels.
    #[wasm_bindgen(js_name = ditheredPixels)]
    #[must_use]
    pub fn dithered_pixels(&self) -> Vec<u8> {
        self.dithered.clone()
    }
}
