//! Bindings of `algorithms::shapes::slicing::resin` for the page about the slicer of a resin
//! printer.

use super::slicing::{corners, pack, part_named};
use algorithms::shapes::slicing::resin::{
    Cell, HARD, Layer, Rule, Settings, Stack, Support, Timing, row, slice,
};
use algorithms::shapes::slicing::{Mesh, filament};
use wasm_bindgen::prelude::*;

/// Layers of a real resin print in millimeters. The layers in the pictures are much thicker.
const THIN: f64 = 0.05;
/// The parts are turned a little on the screen, so that their sides do not run along the pixels.
const TURN: f64 = 14.0;

/// A part with the pictures of all its layers.
#[wasm_bindgen]
pub struct ResinSlicer {
    mesh: Mesh,
    settings: Settings,
    stack: Stack,
}

impl ResinSlicer {
    fn layer(&self, number: usize) -> Result<&Layer, String> {
        let layer = self.stack.layers.get(number);
        layer.ok_or_else(|| "there is no such layer".to_owned())
    }
}

#[wasm_bindgen]
impl ResinSlicer {
    /// `tilt` is in degrees and `pixel` in millimeters. `direction` says whether the direction of
    /// the outline counts, or only every other crossing.
    #[wasm_bindgen(constructor)]
    pub fn new(
        part: &str,
        tilt: f64,
        pixel: f64,
        smooth: bool,
        direction: bool,
        supports: bool,
    ) -> Result<Self, String> {
        let mesh = part_named(part)?.tilted(tilt).turned(TURN);
        let settings = Settings {
            pixel: pixel.max(0.2),
            smooth,
            rule: if direction {
                Rule::Winding
            } else {
                Rule::EvenOdd
            },
            supports,
            ..Settings::default()
        };
        let stack = slice(&mesh, &settings).map_err(|e| e.to_string())?;
        Ok(Self {
            mesh,
            settings,
            stack,
        })
    }

    /// Number of layers.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.stack.layers.len()
    }

    /// Thickness of a layer in millimeters.
    #[wasm_bindgen(getter)]
    pub fn thickness(&self) -> f64 {
        self.settings.layer
    }

    /// The smallest x and y of the screen, the size of a pixel, pixels in a row, and rows.
    pub fn screen(&self) -> Vec<f64> {
        let screen = &self.stack.screen;
        let [x, y] = screen.low;
        vec![
            x,
            y,
            screen.pixel,
            screen.width as f64,
            screen.height as f64,
        ]
    }

    /// Three corners for each triangle, as x, y and z.
    pub fn triangles(&self) -> Vec<f32> {
        corners(&self.mesh)
    }

    /// The outline of a layer: for each loop what is on its inner side, as in `cells`, the number
    /// of its points, and then x and y of each.
    pub fn outline(&self, layer: usize) -> Result<Vec<f64>, String> {
        let layer = self.layer(layer)?;
        let tag = |points| layer.beside(points, &self.stack.screen) as usize;
        Ok(pack(layer.outline.iter().map(|l| (tag(l), &l[..]))))
    }

    /// The parts of a row of the screen that are inside, as pairs of x in millimeters.
    pub fn row(&self, layer: usize, y: f64) -> Result<Vec<f64>, String> {
        let spans = row(&self.layer(layer)?.outline, y, self.settings.rule);
        Ok(spans.into_iter().flatten().collect())
    }

    /// The picture of a layer, from the row with the smallest y.
    pub fn light(&self, layer: usize) -> Result<Vec<u8>, String> {
        Ok(self.layer(layer)?.light.clone())
    }

    /// What is at each pixel: 0 open resin, 1 sealed resin, 2 hard and attached, 3 hard and loose.
    pub fn cells(&self, layer: usize) -> Result<Vec<u8>, String> {
        let cells = self.layer(layer)?.cells.iter();
        Ok(cells.map(|&cell| cell as u8).collect())
    }

    /// For each layer: hard area, sealed area and loose area in square millimeters, number of new
    /// islands, and seconds.
    pub fn summary(&self) -> Vec<f64> {
        let timing = Timing::default();
        let mut out = Vec::with_capacity(5 * self.count());
        for (k, layer) in self.stack.layers.iter().enumerate() {
            let area = |kind| layer.count(kind) as f64 * self.stack.screen.pixel_area();
            let loose = area(Cell::Loose);
            let new = self.stack.islands.iter().filter(|(at, _)| *at == k).count();
            out.extend([area(Cell::Attached) + loose, area(Cell::Sealed), loose]);
            out.extend([new as f64, timing.of_layer(k)]);
        }
        out
    }

    /// The columns below islands: x and y, radius, first layer, and the layer of the island.
    pub fn supports(&self) -> Vec<f64> {
        let numbers = |s: &Support| {
            let [x, y] = s.place;
            [x, y, Support::RADIUS, s.from as f64, s.to as f64]
        };
        self.stack.supports.iter().flat_map(numbers).collect()
    }

    /// Resin that stays inside of the finished part, in cubic millimeters.
    #[wasm_bindgen(getter)]
    pub fn locked(&self) -> f64 {
        self.stack.locked
    }
}

/// From this brightness on, the resin gets hard.
#[wasm_bindgen(js_name = hardFrom)]
pub fn hard_from() -> u8 {
    HARD
}

/// Hours to print 1, 2, 3 … parts at once: with filament and with resin, in turns.
///
/// Both use common settings of small printers: layers of 0.2 mm with lines of 0.45 mm for
/// filament, and layers of 0.05 mm for resin.
#[wasm_bindgen(js_name = printHours)]
pub fn print_hours(part: &str, most: usize) -> Result<Vec<f64>, String> {
    let mesh = part_named(part)?;
    let settings = filament::Settings {
        layer: 0.2,
        width: 0.45,
        ..filament::Settings::default()
    };
    let layers = filament::slice(&mesh, &settings).map_err(|e| e.to_string())?;
    let moves = filament::program(&layers, &settings).moves;
    let one: f64 = moves.iter().map(|m| m.seconds).sum();
    let all = Timing::default().of_part((mesh.bounds()[1][2] / THIN).round() as usize);
    let hours = (1..=most.min(100)).flat_map(|n| [n as f64 * one, all]);
    Ok(hours.map(|seconds| seconds / 3600.0).collect())
}
