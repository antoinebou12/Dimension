//! Bindings of `algorithms::rendering::styles` for the page about styles of drawing.

use algorithms::rendering::styles::{Notes, Style};
use algorithms::rendering::vector::vec3;
use wasm_bindgen::prelude::*;

fn style_of(name: &str, size: f32) -> Result<Style, String> {
    Ok(match name {
        "photo" => Style::Photo,
        "cartoon" => Style::Cartoon(size),
        "warm" => Style::WarmCold(size),
        "strokes" => Style::Strokes(size),
        "dots" => Style::Dots(size),
        "oil" => Style::Oil(size),
        "pixels" => Style::Pixels(size),
        _ => return Err(format!("there is no style {name}")),
    })
}

/// What a still life looks like from one side, ready to be drawn in any style.
#[wasm_bindgen]
pub struct StillLife {
    notes: Notes,
}

#[wasm_bindgen]
impl StillLife {
    /// The angles are in radians: around the table and above it for the eye, and around the table
    /// for the lamp.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize, yaw: f64, pitch: f64, lamp: f64) -> Self {
        let sun = vec3(lamp.sin(), 0.85, lamp.cos());
        let [width, height] = [width, height].map(|v| v.clamp(1, 2048));
        Self {
            notes: Notes::still_life(width, height, [yaw, pitch], sun),
        }
    }

    /// Red, green and blue of each pixel. The meaning of `size` depends on the style.
    pub fn draw(&self, style: &str, size: f32, ink: bool) -> Result<Vec<u8>, String> {
        Ok(self.notes.draw(style_of(style, size)?, ink))
    }
}

/// A strip that gets brighter from the left to the right, in a style.
#[wasm_bindgen(js_name = styleRamp)]
pub fn style_ramp(width: usize, height: usize, style: &str, size: f32) -> Result<Vec<u8>, String> {
    let [width, height] = [width, height].map(|v| v.clamp(1, 2048));
    let notes = Notes::ramp(width, height, [0.88, 0.5, 0.26]);
    Ok(notes.draw(style_of(style, size)?, false))
}
