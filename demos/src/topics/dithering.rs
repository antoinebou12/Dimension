//! Bindings of [`algorithms::images::dithering`].

use algorithms::images::blue_noise::mask;
use algorithms::images::dithering::{
    ATKINSON, Color, Diffusion, FLOYD_STEINBERG, JARVIS, Kernel, Method, Palette, Scene,
    brightness, dither, draw, error_from_afar, from_screen, on_ramp, to_screen,
};
use wasm_bindgen::prelude::*;

/// The greens of the first Game Boy, from dark to bright.
const GREENS: [u32; 4] = [0x0f_380f, 0x30_6230, 0x8b_ac0f, 0x9b_bc0f];
/// The sixteen colors of PICO-8, a game console that only exists as a program.
const SIXTEEN: [u32; 16] = [
    0x00_0000, 0x1d_2b53, 0x7e_2553, 0x00_8751, 0xab_5236, 0x5f_574f, 0xc2_c3c7, 0xff_f1e8,
    0xff_004d, 0xff_a300, 0xff_ec27, 0x00_e436, 0x29_adff, 0x83_769c, 0xff_77a8, 0xff_ccaa,
];

fn light(hex: &u32) -> Color {
    let [_, red, green, blue] = hex.to_be_bytes();
    [red, green, blue].map(|v| from_screen(f32::from(v) / 255.0))
}

fn scene_of(name: &str) -> Result<Scene, String> {
    match name {
        "ball" => Ok(Scene::Ball),
        "ring" => Ok(Scene::Ring),
        "sunset" => Ok(Scene::Sunset),
        _ => Err(format!("no scene “{name}”")),
    }
}

fn kernel_of(name: &str) -> Result<Kernel, String> {
    match name {
        "floyd" => Ok(FLOYD_STEINBERG),
        "jarvis" => Ok(JARVIS),
        "atkinson" => Ok(ATKINSON),
        _ => Err(format!("no way to hand on the error “{name}”")),
    }
}

fn method_of(name: &str, frame: u32) -> Result<Method, String> {
    Ok(match name {
        "closest" => Method::Closest,
        "bayer4" => Method::Bayer(2),
        "bayer8" => Method::Bayer(3),
        "blue" => Method::BlueNoise,
        "gradient" => Method::GradientNoise(frame),
        _ => Method::Diffusion(kernel_of(name)?),
    })
}

fn bytes(image: &[Color]) -> Vec<u8> {
    let byte = |v: f32| (255.0 * to_screen(v.clamp(0.0, 1.0))).round() as u8;
    image
        .iter()
        .flat_map(|c| [byte(c[0]), byte(c[1]), byte(c[2]), 255])
        .collect()
}

/// A picture, and the few colors to draw it with.
#[wasm_bindgen]
pub struct DitherLab {
    width: usize,
    original: Vec<Color>,
    /// The original as well as the palette can show it.
    wanted: Vec<Color>,
    palette: Palette,
}

/// A picture with few colors.
#[wasm_bindgen]
pub struct Dithered {
    pixels: Vec<u8>,
    /// How different it looks from afar, from 0 to 1.
    #[wasm_bindgen(readonly)]
    pub error: f32,
    /// How much light it has in relation to the original.
    #[wasm_bindgen(readonly)]
    pub light: f32,
}

#[wasm_bindgen]
impl Dithered {
    /// Red, green, blue and opacity.
    #[must_use]
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }
}

#[wasm_bindgen]
impl DitherLab {
    /// `scene` is `ball`, `ring` or `sunset`. `palette` is `gray` or `rgb` with so many `levels`, or
    /// `greens` or `sixteen` with a list of colors.
    #[wasm_bindgen(constructor)]
    pub fn new(
        scene: &str,
        palette: &str,
        levels: u8,
        width: usize,
        height: usize,
    ) -> Result<Self, String> {
        if !(8..=640).contains(&width) || !(8..=640).contains(&height) || levels < 2 {
            return Err(format!(
                "no picture with {width} × {height} pixels and {levels} levels"
            ));
        }
        let original = draw(scene_of(scene)?, width, height);
        let greens = GREENS.each_ref().map(light);
        let (palette, tint): (Palette, Option<&[Color]>) = match palette {
            "gray" => (Palette::Levels(levels), Some(&[[0.0; 3], [1.0; 3]])),
            "rgb" => (Palette::Levels(levels), None),
            "greens" => (Palette::List(greens.to_vec()), Some(&greens)),
            "sixteen" => (Palette::List(SIXTEEN.iter().map(light).collect()), None),
            _ => return Err(format!("no palette “{palette}”")),
        };
        let wanted = match tint {
            Some(ramp) => original.iter().map(|c| on_ramp(*c, ramp)).collect(),
            None => original.clone(),
        };
        Ok(Self {
            width,
            original,
            wanted,
            palette,
        })
    }

    /// The picture with all colors, as red, green, blue and opacity.
    #[must_use]
    pub fn original(&self) -> Vec<u8> {
        bytes(&self.original)
    }

    /// Draws it with few colors. `method` is `closest`, `bayer4`, `bayer8`, `blue`, `gradient`,
    /// `floyd`, `jarvis` or `atkinson`, and `frame` changes the noise of `gradient`.
    pub fn dither(&self, method: &str, frame: u32) -> Result<Dithered, String> {
        let method = method_of(method, frame)?;
        let few = dither(&self.wanted, self.width, &self.palette, method);
        let sum = |image: &[Color]| image.iter().map(|c| brightness(*c)).sum::<f32>();
        Ok(Dithered {
            pixels: bytes(&few),
            error: error_from_afar(&self.wanted, &few, self.width),
            light: sum(&few) / sum(&self.wanted).max(1e-6),
        })
    }
}

/// Error diffusion with black and white after `count` pixels.
///
/// `values` are amounts of light, row by row. Gives them back with all changes so far, and then for
/// the last pixel: its column and row, what it wanted, what it got, and 1 or −1 for the direction.
#[wasm_bindgen(js_name = diffusionSteps)]
pub fn diffusion_steps(
    values: &[f32],
    width: usize,
    kernel: &str,
    zigzag: bool,
    count: usize,
) -> Result<Vec<f32>, String> {
    if width == 0 || values.is_empty() || !values.len().is_multiple_of(width) {
        return Err("the rows are not complete".to_owned());
    }
    let image: Vec<Color> = values.iter().map(|v| [*v; 3]).collect();
    let palette = Palette::Levels(2);
    let mut diffusion = Diffusion::new(&image, width, &palette, kernel_of(kernel)?, zigzag);
    let last = diffusion.by_ref().take(count).last();
    let mut out: Vec<f32> = diffusion.image.iter().map(|c| c[0]).collect();
    if let Some(step) = last {
        let [x, y] = step.at.map(|v| v as f32);
        out.extend([x, y, step.wanted[0], step.chosen[0], step.forward as f32]);
    }
    Ok(out)
}

/// The neighbors of a kernel, three numbers each: columns to the right, rows down and the weight.
/// The last number is what the weights are parts of.
#[wasm_bindgen(js_name = diffusionKernel)]
pub fn diffusion_kernel(name: &str) -> Result<Vec<i32>, String> {
    let kernel = kernel_of(name)?;
    let parts = kernel.parts.iter();
    let mut out: Vec<i32> = parts
        .flat_map(|&(right, down, weight)| [right as i32, down as i32, i32::from(weight)])
        .collect();
    out.push(kernel.of.into());
    Ok(out)
}

/// A tile of blue noise with `side` × `side` thresholds from 0 to 255, for a shader.
#[wasm_bindgen(js_name = blueThresholds)]
#[must_use]
pub fn blue_thresholds(side: usize) -> Vec<u8> {
    let side = side.clamp(4, 64);
    let count = side * side;
    let tile = mask(side, 1);
    tile.iter()
        .map(|rank| (usize::from(*rank) * 256 / count) as u8)
        .collect()
}
