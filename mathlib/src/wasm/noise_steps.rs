//! Perlin noise from the inside, its layers, and height maps, for the pages that explain them.

use std::collections::BTreeMap;

use wasm_bindgen::prelude::*;

use super::optimization_steps::cells;
use crate::colormap::{height_to_land, height_to_rgb, scalar_to_rgb_viridis};
use crate::noise::{
    HeightMap, fbm_2d, fbm_2d_parts, perlin_2d, perlin_2d_steps, perlin_arrow, perlin_fade, wave_2d,
};

/// Perlin noise whose arrows can be turned.
#[wasm_bindgen(js_name = WasmPerlin)]
#[derive(Clone, Default)]
pub struct WasmPerlin {
    turned: BTreeMap<(i32, i32), [f64; 2]>,
}

#[wasm_bindgen(js_class = WasmPerlin)]
impl WasmPerlin {
    /// Starts with the arrows of `perlin2d`.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    fn at(&self, column: i32, row: i32) -> [f64; 2] {
        let own = self.turned.get(&(column, row));
        own.copied().unwrap_or_else(|| perlin_arrow(column, row))
    }

    /// The arrow at a corner of the grid.
    pub fn arrow(&self, column: i32, row: i32) -> Vec<f64> {
        self.at(column, row).to_vec()
    }

    /// Gives a corner another arrow.
    pub fn turn(&mut self, column: i32, row: i32, x: f64, y: f64) {
        self.turned.insert((column, row), [x, y]);
    }

    /// The numbers of `PerlinSteps` without the arrows: cell, place, products, blend, sides and value.
    pub fn steps(&self, x: f64, y: f64) -> Vec<f64> {
        let steps = perlin_2d_steps(x, y, |i, j| self.at(i, j));
        let mut out: Vec<f64> = steps.cell.map(f64::from).to_vec();
        out.extend(steps.place);
        out.extend(steps.products);
        out.extend(steps.blend);
        out.extend(steps.sides);
        out.push(steps.value);
        out
    }

    /// The noise in the middle of each cell of a picture, row by row from the top.
    pub fn picture(&self, area: &[f64], columns: usize, rows: usize) -> Result<Vec<f32>, JsError> {
        let value = |[x, y]: [f64; 2]| perlin_2d_steps(x, y, |i, j| self.at(i, j)).value as f32;
        Ok(cells(area, columns, rows)?.into_iter().map(value).collect())
    }
}

/// The curve that blends the corners.
#[wasm_bindgen(js_name = perlinFade)]
pub fn perlin_fade_wasm(t: f64) -> f64 {
    perlin_fade(t)
}

/// The layers of `fbm2dPerlin` from number `first` to `last` as a picture, row by row from the top. A
/// layer can count in part: from 0 to 2.5, the third one has half its strength.
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen(js_name = fbmPicture)]
pub fn fbm_picture(
    area: &[f64],
    columns: usize,
    rows: usize,
    first: f64,
    last: f64,
    octaves: u32,
    lacunarity: f64,
    persistence: f64,
) -> Result<Vec<f32>, JsError> {
    let part = |k: usize| {
        let until = |end: f64| (end - k as f64).clamp(0.0, 1.0);
        until(last) - until(first)
    };
    let value = |[x, y]: [f64; 2]| {
        let parts = fbm_2d_parts(
            x,
            y,
            octaves.clamp(1, 16),
            lacunarity,
            persistence,
            perlin_2d,
        );
        let sum: f64 = parts.iter().enumerate().map(|(k, v)| v * part(k)).sum();
        sum as f32
    };
    Ok(cells(area, columns, rows)?.into_iter().map(value).collect())
}

/// A height map that a page draws and paints on.
#[wasm_bindgen(js_name = WasmHeightMap)]
#[derive(Clone)]
pub struct WasmHeightMap {
    map: HeightMap,
}

#[wasm_bindgen(js_class = WasmHeightMap)]
impl WasmHeightMap {
    /// Heights from 0 to 1 over a rectangle: `hills`, `waves`, `cliff` or `flat`. The grid has at most
    /// 200 × 200 corners.
    #[wasm_bindgen(constructor)]
    pub fn new(
        kind: &str,
        columns: usize,
        rows: usize,
        width: f64,
    ) -> Result<WasmHeightMap, JsError> {
        let hills = |x: f64, y: f64| fbm_2d(x + 2.6, y + 21.1, 6, 2.03, 0.5, perlin_2d);
        let height: Box<dyn Fn(f64, f64) -> f64> = match kind {
            // The lowest places are lakes.
            "hills" => Box::new(move |x, y| (0.52 + 1.25 * hills(x, y)).max(0.35)),
            "waves" => Box::new(move |x, y| 0.1 + 0.8 * wave_2d(x / width, y / width)),
            "cliff" => Box::new(move |x, y| {
                let edge = 0.42 * width + 0.35 * (3.0 * y / width).sin();
                (if x > edge { 0.74 } else { 0.43 }) + 0.16 * hills(x, y)
            }),
            "flat" => Box::new(|_, _| 0.45),
            _ => return Err(JsError::new("unknown land")),
        };
        let (columns, rows) = (columns.clamp(2, 200), rows.clamp(2, 200));
        let spacing = width / (columns - 1) as f64;
        let height = |x, y| height(x, y).clamp(0.0, 1.0);
        Ok(Self {
            map: HeightMap::from_fn(columns, rows, spacing, height),
        })
    }

    /// A small map from its heights, row by row.
    #[allow(clippy::cast_sign_loss)]
    pub fn from(columns: usize, spacing: f64, heights: &[f64]) -> WasmHeightMap {
        let columns = columns.max(2);
        let at = |v: f64| (v / spacing).round() as usize;
        let height = |x, y| {
            let corner = at(y) * columns + at(x);
            heights.get(corner).copied().unwrap_or_default()
        };
        Self {
            map: HeightMap::from_fn(columns, heights.len() / columns, spacing, height),
        }
    }

    /// All heights, row by row.
    pub fn heights(&self) -> Vec<f32> {
        self.map.heights().iter().map(|&h| h as f32).collect()
    }

    /// Three corners for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let corners = self.map.triangles();
        corners.into_iter().flatten().map(|k| k as u32).collect()
    }

    /// The direction that points away from the ground, for each corner.
    pub fn normals(&self) -> Vec<f32> {
        let all = 0..self.map.heights().len();
        let columns = self.map.columns();
        all.flat_map(|k| self.map.normal(k % columns, k / columns))
            .map(|v| v as f32)
            .collect()
    }

    /// The light at each corner, from 0 to 1.
    pub fn light(&self, x: f64, y: f64, z: f64) -> Vec<f32> {
        let light = self.map.light([x, y, z]);
        light.into_iter().map(|v| v as f32).collect()
    }

    /// Red, green and blue for each corner: `land`, `viridis`, or `height` for `heightToRgb`.
    pub fn colors(&self, palette: &str) -> Vec<u8> {
        let color = match palette {
            "viridis" => scalar_to_rgb_viridis,
            "height" => height_to_rgb,
            _ => height_to_land,
        };
        self.map.heights().iter().flat_map(|&h| color(h)).collect()
    }

    /// Lines of equal height at `count` heights between 0 and 1, in pieces with x and y of both ends.
    pub fn contours(&self, count: usize) -> Vec<f32> {
        let levels = (1..=count.min(100)).map(|i| i as f64 / (count + 1) as f64);
        levels
            .flat_map(|level| self.map.contour(level))
            .flatten()
            .map(|v| v as f32)
            .collect()
    }

    /// Paints with a soft brush.
    pub fn raise(&mut self, x: f64, y: f64, radius: f64, amount: f64) {
        self.map.raise(x, y, radius, amount);
    }
}
