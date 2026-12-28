//! Bindings of `algorithms::rendering::stencil` for the stencil buffer page.

use algorithms::rendering::stencil::{StencilScene, StencilStage, render_stencil_scene};
use wasm_bindgen::prelude::*;

fn parse_scene(name: &str) -> Result<StencilScene, String> {
    match name {
        "outline" => Ok(StencilScene::Outline),
        "portal" => Ok(StencilScene::Portal),
        "mirror" => Ok(StencilScene::Mirror),
        "shadow" | "shadow-volume" => Ok(StencilScene::ShadowVolume),
        _ => Err(format!("unknown stencil scene: {name}")),
    }
}

fn parse_stage(name: &str) -> Result<StencilStage, String> {
    match name {
        "pass1" => Ok(StencilStage::Pass1Mask),
        "pass2" => Ok(StencilStage::Pass2Masked),
        "final" => Ok(StencilStage::Final),
        _ => Err(format!("unknown stencil stage: {name}")),
    }
}

/// Output framebuffer from one rendered stencil-buffer pass.
#[wasm_bindgen]
pub struct StencilOutput {
    rgba: Vec<u8>,
    stencil_rgba: Vec<u8>,
    nonzero: usize,
    passed: usize,
}

#[wasm_bindgen]
impl StencilOutput {
    /// Main color buffer bytes (RGBA).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn rgba(&self) -> Vec<u8> {
        self.rgba.clone()
    }

    /// Colorized view of the 8-bit stencil buffer (RGBA).
    #[wasm_bindgen(getter, js_name = stencilRgba)]
    #[must_use]
    pub fn stencil_rgba(&self) -> Vec<u8> {
        self.stencil_rgba.clone()
    }

    /// Count of pixels with non-zero stencil values.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn nonzero(&self) -> usize {
        self.nonzero
    }

    /// Count of pixels that passed the Pass 2 stencil test.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn passed(&self) -> usize {
        self.passed
    }
}

/// Renders one stencil scene at the requested pass stage.
///
/// # Errors
///
/// Returns an error if `scene` or `stage` is unknown.
#[wasm_bindgen(js_name = renderStencil)]
pub fn render_stencil(
    scene: &str,
    stage: &str,
    width: u32,
    height: u32,
    shift_x: f64,
    phase: f64,
) -> Result<StencilOutput, String> {
    let f = render_stencil_scene(
        parse_scene(scene)?,
        parse_stage(stage)?,
        width as usize,
        height as usize,
        shift_x,
        phase,
    );
    let mut stencil_rgba = Vec::with_capacity(f.stencil.len() * 4);
    for &s in &f.stencil {
        let col = match s {
            0 => [18, 22, 32, 255],
            1 => [56, 189, 248, 255],
            2 => [168, 85, 247, 255],
            _ => [251, 146, 60, 255],
        };
        stencil_rgba.extend_from_slice(&col);
    }
    Ok(StencilOutput {
        rgba: f.rgba,
        stencil_rgba,
        nonzero: f.nonzero_stencil_pixels,
        passed: f.passed_pass2_pixels,
    })
}
