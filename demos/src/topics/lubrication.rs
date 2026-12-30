//! Bindings of `algorithms::mechanics::lubrication`.

use algorithms::mechanics::lubrication::{self, FloatingPad, Pad, Regime};
use wasm_bindgen::prelude::*;

use super::rough_contact::within;

/// Nodes along the motion.
const COLUMNS: usize = 41;
/// Meters along the motion, for all pads of the page.
const LENGTH: f64 = 0.08;

/// A pad that floats on oil. A width of 0 is a pad without ends at the sides, and then all forces are
/// for one meter of it.
#[wasm_bindgen]
pub struct OilPad {
    floating: FloatingPad,
}

#[wasm_bindgen]
impl OilPad {
    /// `width` is in meters. The pad starts `lowest` meters above the runner.
    #[wasm_bindgen(constructor)]
    pub fn new(width: f64, lowest: f64) -> Result<Self, String> {
        let width = within(width, 0.0, 1.0, "the width")?;
        let pad = Pad {
            length: LENGTH,
            width,
            wedge: 30e-6,
            viscosity: 0.05,
            speed: 1.0,
            roughness: 1e-6,
        };
        let rows = if width == 0.0 { 1 } else { 25 };
        let lowest = within(lowest, 1e-7, 1e-3, "the gap")?;
        Ok(Self {
            floating: FloatingPad::new(pad, 1e3, lowest, COLUMNS, rows),
        })
    }

    /// Length of the pad along the motion in meters.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        LENGTH
    }

    /// Newtons on the pad, speed in m/s, viscosity in Pa·s, and wedge and roughness in meters.
    pub fn set(
        &mut self,
        load: f64,
        speed: f64,
        viscosity: f64,
        wedge: f64,
        roughness: f64,
    ) -> Result<(), String> {
        self.floating.load = within(load, 1.0, 1e7, "the load")?;
        self.floating.pad = Pad {
            speed: within(speed, 0.0, 100.0, "the speed")?,
            viscosity: within(viscosity, 1e-4, 10.0, "the viscosity")?,
            wedge: within(wedge, -1e-3, 1e-3, "the wedge")?,
            roughness: within(roughness, 1e-8, 1e-4, "the roughness")?,
            ..self.floating.pad
        };
        Ok(())
    }

    pub fn step(&mut self, seconds: f64) {
        if seconds > 0.0 && seconds.is_finite() {
            self.floating.step(seconds.min(10.0));
        }
    }

    /// Goes to the height where the pad stays.
    pub fn settle(&mut self) {
        self.floating.settle();
    }

    /// Smallest gap, smallest gap divided by the roughness, newtons that the oil carries, newtons that
    /// the bumps carry, friction divided by the load, and speed of sinking in m/s.
    pub fn state(&self) -> Vec<f64> {
        let film = self.floating.film();
        vec![
            self.floating.lowest(),
            self.floating.film_ratio(),
            film.oil_load(),
            film.contact_load(),
            film.friction() / self.floating.load,
            film.sinks(),
        ]
    }

    /// Name of the regime.
    pub fn regime(&self) -> String {
        Regime::of(self.floating.film_ratio()).name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.floating.film().columns()
    }

    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> usize {
        self.floating.film().rows()
    }

    /// Height of the gap at each column in meters.
    pub fn gaps(&self) -> Vec<f64> {
        self.floating.film().gaps().to_vec()
    }

    /// Pressures of all nodes in pascals, row by row.
    pub fn pressures(&self) -> Vec<f64> {
        self.floating.film().pressures()
    }

    /// Speeds of the oil in a column at `count` heights from the runner to the pad, in m/s.
    #[wasm_bindgen(js_name = oilSpeeds)]
    pub fn oil_speeds(&self, column: usize, count: usize) -> Vec<f64> {
        let film = self.floating.film();
        let column = column.min(film.columns() - 1);
        let count = count.clamp(2, 100);
        (0..count)
            .map(|k| film.oil_speed(column, k as f64 / (count - 1) as f64))
            .collect()
    }

    /// Oil that leaves at one side for each column, in m³/s for each meter of the edge.
    #[wasm_bindgen(js_name = sideLeak)]
    pub fn side_leak(&self) -> Vec<f64> {
        self.floating.film().side_leak()
    }

    /// Newtons that a piece of an endless pad as wide as this one would carry at the same height.
    #[wasm_bindgen(getter, js_name = endlessLoad)]
    pub fn endless_load(&self) -> f64 {
        let pad = &self.floating.pad;
        pad.endless_load(self.floating.lowest()) * pad.width
    }

    /// The Stribeck curve for this pad and load without oil that leaves at the sides: speed, friction
    /// divided by the load, gap divided by the roughness, and share of the bumps for each point.
    pub fn stribeck(&self, slowest: f64, fastest: f64, points: usize) -> Result<Vec<f64>, String> {
        let slowest = within(slowest, 1e-6, 100.0, "the slowest speed")?;
        let fastest = within(fastest, slowest, 100.0, "the fastest speed")?;
        let FloatingPad { pad, load, .. } = self.floating;
        let curve =
            lubrication::stribeck_curve(pad, load, [slowest, fastest], points.clamp(2, 200));
        Ok(curve
            .iter()
            .flat_map(|p| [p.speed, p.friction, p.film_ratio, p.contact])
            .collect())
    }
}

/// How much of the load of an endless pad pads with these ratios of width to length carry.
#[wasm_bindgen(js_name = padWidthCurve)]
pub fn pad_width_curve(entry: f64, ratios: &[f64]) -> Result<Vec<f64>, String> {
    let entry = within(entry, 1.0, 100.0, "the ratio of the gaps")?;
    for &ratio in ratios {
        within(ratio, 0.01, 1000.0, "the ratio of width to length")?;
    }
    Ok(lubrication::width_curve(entry, ratios))
}
