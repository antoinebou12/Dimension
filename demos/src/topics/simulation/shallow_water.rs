//! Shallow water on a landscape that the page makes.

use super::{check, check_index};
use algorithms::simulation::shallow_water::{DamBreak, Side, Water};
use wasm_bindgen::prelude::*;

/// Water shallower than this does not count as a flood, in meters.
const WET: f64 = 0.02;

/// Water over uneven ground.
#[wasm_bindgen]
pub struct ShallowLab {
    water: Water,
}

#[wasm_bindgen]
impl ShallowLab {
    /// Dry ground. `ground` has the height of each cell, row by row.
    #[wasm_bindgen(constructor)]
    pub fn new(ground: Vec<f64>, columns: usize, spacing: f64) -> Result<ShallowLab, String> {
        check("the number of cells", ground.len() as f64, 1.0..=2e5)?;
        let water = Water::new(ground, columns, spacing).map_err(|e| e.to_string())?;
        Ok(Self { water })
    }

    /// How rough the ground is, and which method the program uses.
    pub fn set(&mut self, roughness: f64, sharp: bool, balanced: bool) -> Result<(), String> {
        self.water.roughness = check("the roughness", roughness, 0.0..=1.0)?;
        self.water.sharp = sharp;
        self.water.balanced = balanced;
        Ok(())
    }

    /// What is at a side: `wall`, `open`, `inflow` in m²/s or `lake` with the height of its surface.
    pub fn side(&mut self, side: usize, kind: &str, value: f64) -> Result<(), String> {
        check_index("side", side, 4)?;
        check("the number of a side", value, -1e4..=1e4)?;
        self.water.sides[side] = match kind {
            "wall" => Side::Wall,
            "open" => Side::Open,
            "inflow" => Side::Inflow(value),
            "lake" => Side::Lake(value),
            _ => return Err(format!("there is no side of the kind {kind}")),
        };
        Ok(())
    }

    /// Fills all places below a height with calm water.
    pub fn fill(&mut self, level: f64) {
        self.water.fill(level);
    }

    /// Changes the height of the ground everywhere. The water stays on it.
    #[wasm_bindgen(js_name = setGround)]
    pub fn set_ground(&mut self, ground: Vec<f64>) -> Result<(), String> {
        self.same(ground.len())?;
        for (cell, height) in ground.into_iter().enumerate() {
            let result = self.water.set_ground(cell, height);
            result.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Changes the depth of the water and its speed along x everywhere.
    #[wasm_bindgen(js_name = setWater)]
    pub fn set_water(&mut self, depth: &[f64], speed: &[f64]) -> Result<(), String> {
        self.same(depth.len())?;
        self.same(speed.len())?;
        for (cell, (h, u)) in depth.iter().zip(speed).enumerate() {
            check("the depth", *h, 0.0..=2e4)?;
            check("the speed", *u, -1e3..=1e3)?;
            self.water.depth[cell] = *h;
            self.water.flow[cell] = [h * u, 0.0];
        }
        Ok(())
    }

    fn same(&self, count: usize) -> Result<(), String> {
        if count == self.water.depth.len() {
            Ok(())
        } else {
            Err("there must be one number for each cell".into())
        }
    }

    /// Adds this many m³ of water around a place.
    pub fn pour(&mut self, x: f64, z: f64, radius: f64, volume: f64) -> Result<(), String> {
        check("the volume", volume, 0.0..=1e9)?;
        self.water.pour([x, z], radius, volume);
        Ok(())
    }

    /// Raises the ground around a place, or digs a hole if the height is negative. Answers with the
    /// cells that changed.
    pub fn raise(&mut self, x: f64, z: f64, radius: f64, height: f64) -> Result<Vec<u32>, String> {
        check("the height", height, -100.0..=100.0)?;
        let cells = self.water.raise([x, z], radius, height);
        let cells = cells.map_err(|e| e.to_string())?;
        Ok(cells.into_iter().map(|cell| cell as u32).collect())
    }

    /// Moves the water, with at most `most` steps. Answers with the time that it really moved.
    pub fn advance(&mut self, time: f64, most: usize) -> Result<f64, String> {
        check("the time", time, 0.0..=1e5)?;
        let mut done = 0.0;
        for _ in 0..most {
            let step = self.water.step_limit().min(time - done);
            if step <= 1e-9 * time {
                return Ok(time);
            }
            self.water.step(step);
            done += step;
        }
        Ok(done)
    }

    /// Height of the ground in each cell.
    pub fn grounds(&self) -> Vec<f32> {
        self.water.ground().iter().map(|z| *z as f32).collect()
    }

    /// Depth of the water in each cell.
    pub fn depths(&self) -> Vec<f32> {
        self.water.depth.iter().map(|h| *h as f32).collect()
    }

    /// Speed of the water along x in each cell.
    pub fn speeds(&self) -> Vec<f32> {
        let cells = 0..self.water.depth.len();
        cells.map(|i| self.water.speed(i)[0] as f32).collect()
    }

    /// Speed of the water along x and z, one pair for each cell.
    pub fn flows(&self) -> Vec<f32> {
        let cells = 0..self.water.depth.len();
        let speeds = cells.flat_map(|i| self.water.speed(i));
        speeds.map(|v| v as f32).collect()
    }

    /// Speed of the water divided by the speed of its waves.
    pub fn froudes(&self) -> Vec<f32> {
        let cells = 0..self.water.depth.len();
        cells.map(|i| self.water.froude(i) as f32).collect()
    }

    /// Height of the surface in each cell for a picture. A dry cell beside the water gets the level
    /// of its neighbors, so that the water ends where it meets the ground. Other dry cells are a
    /// little below the ground.
    pub fn levels(&self) -> Vec<f32> {
        let levels = self.water.levels(WET).into_iter();
        levels.map(|level| level as f32).collect()
    }

    /// Cubic meters of water.
    #[wasm_bindgen(getter)]
    pub fn volume(&self) -> f64 {
        self.water.volume()
    }

    /// Part of the cells with water in them.
    #[wasm_bindgen(getter)]
    pub fn wet(&self) -> f64 {
        let wet = self.water.depth.iter().filter(|h| **h > WET).count();
        wet as f64 / self.water.depth.len() as f64
    }

    /// The fastest water that is not just a thin film.
    #[wasm_bindgen(getter)]
    pub fn fastest(&self) -> f64 {
        let cells = (0..self.water.depth.len()).filter(|i| self.water.depth[*i] > WET);
        let speeds = cells.map(|i| self.water.speed(i));
        speeds.map(|[u, v]| u.hypot(v)).fold(0.0, f64::max)
    }

    /// The longest step that is safe.
    #[wasm_bindgen(getter, js_name = stepLimit)]
    pub fn step_limit(&self) -> f64 {
        self.water.step_limit()
    }
}

/// The exact answer for a dam that breaks. Starts with the depth and the speed behind the front and
/// the speed of the front. Then depth and speed for each place, given as distance divided by time.
#[wasm_bindgen(js_name = damBreak)]
pub fn dam_break(left: f64, right: f64, places: &[f64]) -> Result<Vec<f64>, String> {
    let dam = DamBreak::new(left, right, 9.81).map_err(|e| e.to_string())?;
    let [depth, speed] = dam.middle;
    let mut out = vec![depth, speed, dam.front];
    out.extend(places.iter().flat_map(|x| dam.at(*x)));
    Ok(out)
}
