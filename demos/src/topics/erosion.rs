//! Bindings of `algorithms::images::erosion`.

use super::noise::kind;
use algorithms::images::erosion::{Rain, Terrain, mountain};
use algorithms::images::noise::Recipe;
use wasm_bindgen::prelude::*;

/// Land made of noise, and the rain that changes it.
#[wasm_bindgen]
pub struct ErosionLab {
    land: Terrain,
    rain: Rain,
}

#[wasm_bindgen]
impl ErosionLab {
    /// A mountain of `size × size` corners from noise with a name of the noise page.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, size: usize, seed: u32) -> Result<Self, String> {
        if !(8..=256).contains(&size) {
            return Err(format!("the land cannot have {size} corners in a row"));
        }
        let recipe = Recipe {
            kind: kind(name)?,
            seed,
            layers: 6,
            gain: 0.45,
            warp: 0.6,
        };
        let heights = mountain(size, &recipe);
        Ok(Self {
            land: Terrain::new(size, size, heights, seed.into()),
            rain: Rain::default(),
        })
    }

    /// Sets how much a drop can carry, how much it dries in each step, and how it keeps its way.
    pub fn set(&mut self, capacity: f64, evaporation: f64, inertia: f64) {
        self.rain = Rain {
            capacity: capacity.clamp(0.0, 20.0),
            evaporation: evaporation.clamp(0.0, 1.0),
            inertia: inertia.clamp(0.0, 0.95),
            ..Rain::default()
        };
    }

    /// Lets drops fall at random places.
    pub fn rain(&mut self, drops: usize) {
        self.land.rain(drops, &self.rain);
    }

    /// Lets one drop fall. Returns column, row, height, load and capacity for each of its steps.
    pub fn follow(&mut self, column: f64, row: f64) -> Vec<f64> {
        let way = self.land.follow([column, row], &self.rain);
        way.iter()
            .flat_map(|s| [s.at[0], s.at[1], s.height, s.load, s.capacity])
            .collect()
    }

    pub fn heights(&self) -> Vec<f32> {
        self.land.heights().iter().map(|&h| h as f32).collect()
    }

    #[wasm_bindgen(js_name = firstHeights)]
    pub fn first_heights(&self) -> Vec<f32> {
        self.land
            .first_heights()
            .iter()
            .map(|&h| h as f32)
            .collect()
    }

    /// How much water has passed each corner, per drop on each corner.
    pub fn water(&self) -> Vec<f32> {
        let share = self.land.heights().len() as f64 / self.land.drops().max(1) as f64;
        self.land
            .water()
            .iter()
            .map(|&w| (w * share) as f32)
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn drops(&self) -> usize {
        self.land.drops()
    }

    /// Earth that was picked up, as a share of all earth at the start.
    #[wasm_bindgen(getter)]
    pub fn moved(&self) -> f64 {
        self.land.moved() / self.first_volume()
    }

    /// Earth that left over the edge, as a share of all earth at the start.
    #[wasm_bindgen(getter, js_name = washedOff)]
    pub fn washed_off(&self) -> f64 {
        self.land.washed_off() / self.first_volume()
    }

    /// Earth that is still there, as a share of all earth at the start.
    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.land.volume() / self.first_volume()
    }

    fn first_volume(&self) -> f64 {
        self.land.first_heights().iter().sum()
    }
}
