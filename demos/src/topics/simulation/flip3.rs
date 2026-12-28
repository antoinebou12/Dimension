//! 3D splashing water using PIC and FLIP.

use super::check;
use algorithms::simulation::flip3::FlipWater3;
use wasm_bindgen::prelude::*;

/// A 3D tank of incompressible FLIP/PIC water.
#[wasm_bindgen]
pub struct Flip3Lab {
    water: FlipWater3,
    pos_buf: Vec<f32>,
    vel_buf: Vec<f32>,
}

#[wasm_bindgen]
impl Flip3Lab {
    /// Creates an empty 3D tank with 1-cell solid walls.
    #[wasm_bindgen(constructor)]
    pub fn new(nx: usize, ny: usize, nz: usize, cell: f32) -> Result<Flip3Lab, String> {
        check("nx", nx as f64, 4.0..=64.0)?;
        check("ny", ny as f64, 4.0..=64.0)?;
        check("nz", nz as f64, 4.0..=64.0)?;
        check("cell", f64::from(cell), 1e-3..=10.0)?;
        Ok(Self {
            water: FlipWater3::new(nx, ny, nz, cell),
            pos_buf: Vec::new(),
            vel_buf: Vec::new(),
        })
    }

    fn sync(&mut self) {
        self.pos_buf.clear();
        self.pos_buf.reserve(self.water.positions.len() * 3);
        for p in &self.water.positions {
            self.pos_buf.extend_from_slice(p);
        }
        self.vel_buf.clear();
        self.vel_buf.reserve(self.water.velocities.len() * 3);
        for v in &self.water.velocities {
            self.vel_buf.extend_from_slice(v);
        }
    }

    /// Fills an axis-aligned 3D region with water particles (2x2x2 per cell).
    pub fn fill(&mut self, bounds: &[f32]) -> Result<(), String> {
        if bounds.len() != 6 {
            return Err("expected 6 floats [x0, y0, z0, x1, y1, z1]".into());
        }
        self.water.fill(
            [bounds[0], bounds[1], bounds[2]],
            [bounds[3], bounds[4], bounds[5]],
        );
        self.sync();
        Ok(())
    }

    /// Sets FLIP blend ratio (`0..1`) and drift-compensation firmness (`0..1`).
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, flip: f32, firmness: f32) {
        self.water.flip = flip.clamp(0.0, 1.0);
        self.water.firmness = firmness.clamp(0.0, 1.0);
    }

    /// Adds a velocity impulse around a 3D point: `[cx, cy, cz, radius, vx, vy, vz]`.
    pub fn stir(&mut self, spec: &[f32]) {
        if spec.len() != 7 {
            return;
        }
        self.water.stir(
            [spec[0], spec[1], spec[2]],
            spec[3],
            [spec[4], spec[5], spec[6]],
        );
    }

    /// Advances the water in `steps` substeps, each with `rounds` SOR iterations.
    pub fn step(&mut self, time: f32, steps: usize, rounds: usize) {
        let s = steps.clamp(1, 8);
        let dt = time.clamp(1e-5, 0.05) / s as f32;
        let r = rounds.clamp(1, 100);
        for _ in 0..s {
            self.water.step(dt, r);
        }
        self.sync();
    }

    /// Flat `[x, y, z, ...]` particle positions.
    pub fn positions(&self) -> Vec<f32> {
        self.pos_buf.clone()
    }

    /// Flat `[vx, vy, vz, ...]` particle velocities.
    pub fn velocities(&self) -> Vec<f32> {
        self.vel_buf.clone()
    }

    /// Number of active wet grid cells.
    #[wasm_bindgen(js_name = wetCells)]
    pub fn wet_cells(&self) -> usize {
        self.water.wet_cells()
    }

    /// Kinetic and potential energy per kilogram.
    pub fn energy(&self) -> Vec<f32> {
        self.water.energy().to_vec()
    }

    /// Total particle count.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.water.positions.len()
    }
}
