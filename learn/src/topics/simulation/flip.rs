//! Splashing water made of particles and a grid.

use super::check;
use algorithms::simulation::flip::FlipWater;
use wasm_bindgen::prelude::*;

/// A box with water that moves by FLIP or PIC.
#[wasm_bindgen]
pub struct FlipLab {
    water: FlipWater,
}

#[wasm_bindgen]
impl FlipLab {
    /// An empty box. The walls are one cell thick.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, cell: f32) -> Result<FlipLab, String> {
        check("the number of columns", columns as f64, 3.0..=2000.0)?;
        check("the number of rows", rows as f64, 3.0..=2000.0)?;
        check("the size of a cell", f64::from(cell), 1e-4..=100.0)?;
        Ok(Self {
            water: FlipWater::new(columns, rows, cell),
        })
    }

    /// Fills a rectangle with water, with four particles for each cell.
    pub fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) -> Result<(), String> {
        check("the right end", f64::from(x1), f64::from(x0)..=1e4)?;
        check("the upper end", f64::from(y1), f64::from(y0)..=1e4)?;
        self.water.fill([x0, y0], [x1, y1]);
        Ok(())
    }

    /// Sets the share of FLIP, and how strongly crowded cells push particles out.
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, flip: f32, firmness: f32) {
        self.water.flip = flip.clamp(0.0, 1.0);
        self.water.firmness = firmness.clamp(0.0, 1.0);
    }

    /// Gives a speed to the particles around a place, like a hand in the water.
    pub fn stir(&mut self, x: f32, y: f32, radius: f32, vx: f32, vy: f32) {
        let water = &mut self.water;
        for (p, v) in water.positions.iter().zip(&mut water.velocities) {
            let distance = (p[0] - x).hypot(p[1] - y);
            let share = (1.0 - distance / radius.max(1e-6)).max(0.0);
            *v = [v[0] + share * (vx - v[0]), v[1] + share * (vy - v[1])];
        }
    }

    /// Moves the water in `steps` small steps, each with `rounds` over the cells for the pressure.
    pub fn step(&mut self, time: f32, steps: usize, rounds: usize) {
        let steps = steps.clamp(1, 100);
        for _ in 0..steps {
            self.water.step(time / steps as f32, rounds.min(1000));
        }
    }

    /// Two numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.water.positions.as_flattened().to_vec()
    }

    /// Two numbers for each particle, in the same order as the positions.
    pub fn velocities(&self) -> Vec<f32> {
        self.water.velocities.as_flattened().to_vec()
    }

    /// The speed to the right through the left edge of each cell.
    pub fn right(&self) -> Vec<f32> {
        self.water.right.clone()
    }

    /// The speed up through the lower edge of each cell.
    pub fn up(&self) -> Vec<f32> {
        self.water.up.clone()
    }

    /// The number of cells with water.
    #[wasm_bindgen(js_name = wetCells)]
    pub fn wet_cells(&self) -> usize {
        self.water.wet_cells()
    }

    /// Energy of the motion and of the height, for each kilogram.
    pub fn energy(&self) -> Vec<f32> {
        self.water.energy().to_vec()
    }
}
