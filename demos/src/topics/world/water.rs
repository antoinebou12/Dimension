//! Water that carries bodies.

use super::WorldLab;
use physics::Water;
use wasm_bindgen::prelude::*;

const GRAVITY: f32 = 9.81;

#[wasm_bindgen]
impl WorldLab {
    /// Fills the world with a liquid of a density up to a level, with one row of waves along x. Waves
    /// without height are still water.
    #[wasm_bindgen(js_name = setWater)]
    pub fn set_water(&mut self, level: f32, density: f32, height: f32, length: f32) {
        let time = self.world.water.as_ref().map_or(0.0, |w| w.time);
        let water = Water::new(level);
        let mut water = if height > 0.0 {
            water.with_wave(height, length.max(0.5), 0.0)
        } else {
            water
        };
        (water.density, water.time) = (density.max(0.0), time);
        self.world.water = Some(water);
        for body in &mut self.world.state.rigid_bodies {
            body.wake();
        }
    }

    /// Heights of the water at places (x, z, x, z, …).
    #[wasm_bindgen(js_name = waterHeights)]
    pub fn water_heights(&self, places: &[f32]) -> Vec<f32> {
        let Some(water) = &self.world.water else {
            return Vec::new();
        };
        let at = |[x, z]: &[f32; 2]| water.height(*x, *z, GRAVITY);
        places.as_chunks::<2>().0.iter().map(at).collect()
    }

    /// The water pushes on each wet piece of a body: its middle and the force, six numbers each.
    pub fn pressures(&self, body: usize) -> Vec<f32> {
        let body = self.world.state.rigid_bodies.get(body);
        let (Some(water), Some(body)) = (&self.world.water, body) else {
            return Vec::new();
        };
        let patches = water.wet_patches(body, GRAVITY);
        patches
            .iter()
            .flat_map(|p| [p.at, p.pressure].concat())
            .collect()
    }
}
