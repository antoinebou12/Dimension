//! Bindings of `algorithms::rendering::shader` for the pages about shaders.

mod patterns;

use algorithms::rendering::shader::{Inputs, Shader, Type};
use wasm_bindgen::prelude::*;

/// Largest picture that the pages may ask for.
const MOST_PIXELS: usize = 1 << 20;

/// Shaders to start from, with their names on the pages.
pub const EXAMPLES: [(&str, &str); 15] = [
    ("sun", include_str!("sun.glsl")),
    ("place", include_str!("place.glsl")),
    ("curve", include_str!("curve.glsl")),
    ("shapes", include_str!("shapes.glsl")),
    ("flower", include_str!("flower.glsl")),
    ("turn", include_str!("turn.glsl")),
    ("tiles", include_str!("tiles.glsl")),
    ("chance", include_str!("chance.glsl")),
    ("cells", include_str!("cells.glsl")),
    ("clouds", include_str!("clouds.glsl")),
    ("fbm-warp", include_str!("fbm_warp.glsl")),
    ("ridged-noise", include_str!("ridged_noise.glsl")),
    ("caustics", include_str!("caustics.glsl")),
    ("voronoi-edges", include_str!("voronoi_edges.glsl")),
    ("branch", include_str!("branch.glsl")),
];

/// The text of an example, or nothing if it does not exist.
#[wasm_bindgen(js_name = shaderExample)]
#[must_use]
pub fn shader_example(name: &str) -> Option<String> {
    let found = EXAMPLES.iter().find(|(known, _)| *known == name);
    found.map(|(_, text)| (*text).to_owned())
}

/// A shader with a picture of fixed size.
#[wasm_bindgen]
pub struct PixelShader {
    shader: Shader,
    inputs: Inputs,
    kind: Type,
}

/// All steps of one pixel.
#[wasm_bindgen]
pub struct PixelSteps {
    lines: Vec<u32>,
    names: Vec<String>,
    kinds: Vec<String>,
    values: Vec<f32>,
}

#[wasm_bindgen]
impl PixelShader {
    /// Reads a shader.
    ///
    /// # Errors
    ///
    /// A text such as `Line 3: ; is missing before }`.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, width: usize, height: usize) -> Result<Self, String> {
        if width == 0 || height == 0 || width.saturating_mul(height) > MOST_PIXELS {
            return Err("the picture has no pixels, or too many".to_owned());
        }
        let shader = Shader::compile(text).map_err(|e| e.to_string())?;
        let inputs = Inputs {
            size: [width, height],
            time: 0.0,
            mouse: [0.0; 2],
        };
        Ok(Self {
            shader,
            inputs,
            kind: Type::Void,
        })
    }

    /// Sets the seconds since the start and the place of the pointer in pixels from the lower left.
    pub fn set(&mut self, time: f32, x: f32, y: f32) {
        (self.inputs.time, self.inputs.mouse) = (time, [x, y]);
    }

    /// Red, green, blue and opacity of all pixels, row by row from the top.
    ///
    /// # Errors
    ///
    /// If a loop does not end.
    pub fn paint(&mut self) -> Result<Vec<u8>, String> {
        let [width, height] = self.inputs.size;
        let mut colors = vec![0; 4 * width * height];
        self.shader
            .paint(&self.inputs, &mut colors)
            .map_err(|e| e.to_string())?;
        Ok(colors)
    }

    /// Operations on single numbers for each pixel in the last run.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn work(&self) -> usize {
        self.shader.work()
    }

    /// Four numbers per pixel after a line, row by row from the top. Pixels that skipped the line
    /// have "not a number". Afterwards, `kind` says how many of the four numbers count.
    ///
    /// # Errors
    ///
    /// If a loop does not end.
    pub fn layer(&mut self, line: usize) -> Result<Vec<f32>, String> {
        let mut layer = self
            .shader
            .layer(&self.inputs, line)
            .map_err(|e| e.to_string())?;
        self.kind = layer.size;
        for (values, ran) in layer
            .values
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&layer.ran)
        {
            if !ran {
                values.fill(f32::NAN);
            }
        }
        Ok(layer.values)
    }

    /// The type of the values that `layer` has returned, or `void` if no pixel ran the line.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn kind(&self) -> String {
        self.kind.to_string()
    }

    /// What one pixel does, given by its column and its row from the bottom.
    ///
    /// # Errors
    ///
    /// If the pixel is outside of the picture or a loop does not end.
    pub fn trace(&mut self, column: usize, row: usize) -> Result<PixelSteps, String> {
        let [width, height] = self.inputs.size;
        if column >= width || row >= height {
            return Err("this pixel is outside of the picture".to_owned());
        }
        let steps = self
            .shader
            .trace(&self.inputs, [column, row])
            .map_err(|e| e.to_string())?;
        Ok(PixelSteps {
            lines: steps.iter().map(|s| s.line as u32).collect(),
            names: steps.iter().map(|s| s.name.clone()).collect(),
            kinds: steps.iter().map(|s| s.size.to_string()).collect(),
            values: steps.iter().flat_map(|s| s.value).collect(),
        })
    }
}

#[wasm_bindgen]
impl PixelSteps {
    /// The line of each step, counted from 1.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn lines(&self) -> Vec<u32> {
        self.lines.clone()
    }

    /// The variable of each step, or `if` or `return`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.names.clone()
    }

    /// The type of each value.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn kinds(&self) -> Vec<String> {
        self.kinds.clone()
    }

    /// Four numbers for each step.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn values(&self) -> Vec<f32> {
        self.values.clone()
    }
}

/// Values of a formula with `x`, `a` and `b` at `count` places from `low` to `high`.
///
/// # Errors
///
/// What is wrong with the formula, in one sentence.
#[wasm_bindgen(js_name = shaderCurve)]
pub fn shader_curve(
    formula: &str,
    a: f32,
    b: f32,
    low: f32,
    high: f32,
    count: usize,
) -> Result<Vec<f32>, String> {
    if !(2..=4096).contains(&count) || formula.contains(['\n', ';', '#']) {
        return Err("this has to be one formula in one line".to_owned());
    }
    // The middle of the first pixel is at `low`, and the one of the last pixel at `high`.
    let step = (high - low) / (count - 1) as f32;
    let text = format!(
        "void main() {{ float a = {a:?}; float b = {b:?}; float x = {low:?} + (gl_FragCoord.x - 0.5) * {step:?};\n\
         float y = {formula};\n}}"
    );
    let short = |e: algorithms::rendering::shader::Problem| e.message;
    let mut shader = Shader::compile(&text).map_err(short)?;
    let inputs = Inputs {
        size: [count, 1],
        time: 0.0,
        mouse: [0.0; 2],
    };
    let layer = shader.layer(&inputs, 2).map_err(short)?;
    Ok(layer.values.iter().step_by(4).copied().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_examples_draw_a_picture() {
        for (name, text) in EXAMPLES {
            let mut shader =
                PixelShader::new(text, 40, 30).unwrap_or_else(|e| panic!("{name}: {e}"));
            shader.set(1.0, 20.0, 15.0);
            let colors = shader.paint().unwrap();
            let mut seen: Vec<&[u8]> = colors
                .as_chunks::<4>()
                .0
                .iter()
                .map(<[u8; 4]>::as_slice)
                .collect();
            seen.sort_unstable();
            seen.dedup();
            assert!(seen.len() > 1, "{name} has one color only");
            assert!(seen.iter().all(|c| c[3] == 255), "{name} is not solid");
            // Every example fits into the editor, and its lines are short enough for a phone.
            assert!(
                text.lines().count() <= 32 && text.lines().all(|l| l.len() <= 92),
                "{name}"
            );
        }
    }

    #[test]
    fn formulas_become_curves() {
        let line = shader_curve("a * x + b", 2.0, -1.0, -1.0, 2.0, 4).unwrap();
        assert_eq!(line, [-3.0, -1.0, 1.0, 3.0]);
        assert_eq!(
            shader_curve("x +", 0.0, 0.0, 0.0, 1.0, 4).unwrap_err(),
            "a value should stand here, not ;"
        );
        assert!(
            shader_curve("1", 0.0, 0.0, 0.0, 1.0, 4)
                .unwrap_err()
                .contains("1.0 instead of 1")
        );
        assert!(shader_curve("x; }", 0.0, 0.0, 0.0, 1.0, 4).is_err());
    }
}
