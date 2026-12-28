//! Bindings of `algorithms::simulation::drops` for the page about small drops.

use algorithms::more_statistic::Pcg32;
use algorithms::simulation::drops::{Drops, balance, phases, pressure};
use wasm_bindgen::prelude::*;

/// Densities of vapor and water side by side, or nothing if they mix.
#[wasm_bindgen(js_name = dropPhases)]
pub fn drop_phases(pull: f32) -> Vec<f32> {
    phases(pull).map_or_else(Vec::new, |(vapor, water)| vec![vapor, water])
}

/// The pressure at `count` densities from 0 to `most`.
#[wasm_bindgen(js_name = dropPressures)]
pub fn drop_pressures(pull: f32, most: f32, count: u32) -> Vec<f32> {
    let last = count.max(2) - 1;
    (0..=last)
        .map(|i| pressure(most * i as f32 / last as f32, pull))
        .collect()
}

/// Water and vapor on a grid. Rows count from the bottom.
#[wasm_bindgen]
pub struct DropLab {
    fluid: Drops,
}

#[wasm_bindgen]
impl DropLab {
    /// A box full of vapor.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize) -> Result<Self, String> {
        if columns == 0 || rows == 0 || columns.saturating_mul(rows) > 1 << 20 {
            return Err("the box is empty or too large".into());
        }
        let fluid = Drops::new(columns, rows);
        Ok(Self { fluid })
    }

    /// Gravity points down. See `Drops` for the other two.
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, gravity: f32, wetting: f32, settling: f32) {
        self.fluid.gravity = [0.0, -gravity];
        self.fluid.wetting = wetting;
        self.fluid.settling = settling.max(0.55);
    }

    /// Starts again, with a 1 for each cell that is full of water, and for each solid one.
    pub fn fill(&mut self, wet: &[u8], solid: &[u8]) -> Result<(), String> {
        let columns = self.fluid.columns();
        if wet.len() != columns * self.fluid.rows() || solid.len() != wet.len() {
            return Err("one number for each cell is needed".into());
        }
        self.fluid.fill(|x, y| wet[y * columns + x] != 0);
        self.fluid.set_solid(|x, y| solid[y * columns + x] != 0);
        Ok(())
    }

    /// Starts again with the same amount everywhere, up to small random differences.
    pub fn mist(&mut self, density: f32, seed: u32) {
        let mut random = Pcg32::new(seed.into());
        let cells = self.fluid.density().len();
        let noise: Vec<f32> = (0..cells).map(|_| 0.02 * random.unit_f32()).collect();
        let columns = self.fluid.columns();
        self.fluid
            .set_density(|x, y| density + noise[y * columns + x]);
    }

    /// Starts again with a density for each cell, all at rest.
    #[wasm_bindgen(js_name = setDensity)]
    pub fn set_density(&mut self, density: &[f32]) -> Result<(), String> {
        let columns = self.fluid.columns();
        let full = density.len() == columns * self.fluid.rows();
        if !full || !density.iter().all(|&d| d > 0.0) {
            return Err("each cell needs a density above 0".into());
        }
        self.fluid.set_density(|x, y| density[y * columns + x]);
        Ok(())
    }

    /// How strongly dense cells attract each other.
    #[wasm_bindgen(js_name = setPull)]
    pub fn set_pull(&mut self, pull: f32) {
        self.fluid.pull = pull;
    }

    /// Adds a drop with its middle at a place in cells.
    #[wasm_bindgen(js_name = addDrop)]
    pub fn add_drop(&mut self, x: f32, y: f32, radius: f32, vx: f32, vy: f32) {
        self.fluid.add_drop([x, y], radius, [vx, vy]);
    }

    pub fn step(&mut self, times: u32) {
        for _ in 0..times {
            self.fluid.step();
        }
    }

    /// Only the first half of a step.
    pub fn collide(&mut self) {
        self.fluid.collide();
    }

    /// Only the second half of a step.
    pub fn stream(&mut self) {
        self.fluid.stream();
    }

    pub fn density(&self) -> Vec<f32> {
        self.fluid.density().to_vec()
    }

    /// The speed of each cell, in cells per step.
    pub fn speed(&self) -> Vec<f32> {
        let velocity = self.fluid.velocity().iter();
        velocity.map(|[x, y]| x.hypot(*y)).collect()
    }

    /// The pressure in one cell.
    #[wasm_bindgen(js_name = pressureAt)]
    pub fn pressure_at(&self, column: usize, row: usize) -> f32 {
        let cell = self
            .fluid
            .density()
            .get(row * self.fluid.columns() + column);
        cell.map_or(f32::NAN, |&density| pressure(density, self.fluid.pull))
    }

    /// The nine parts of each cell.
    pub fn flows(&self) -> Vec<f32> {
        self.fluid.flows().as_flattened().to_vec()
    }

    /// The balance that the nine parts of each cell come closer to.
    pub fn balances(&self) -> Vec<f32> {
        let cells = self.fluid.density().iter().zip(self.fluid.velocity());
        cells.flat_map(|(&d, &v)| balance(d, v)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_falls_and_solid_cells_stay_dry() {
        let mut lab = DropLab::new(30, 40).unwrap();
        lab.set_options(1e-4, 0.5, 0.8);
        let solid: Vec<u8> = (0..1200).map(|i| u8::from(i < 30)).collect();
        lab.fill(&[0; 1200], &solid).unwrap();
        lab.add_drop(15.0, 28.0, 6.0, 0.0, 0.0);
        let height = |lab: &DropLab| -> f32 {
            let density = lab.density();
            let sum: f32 = density.iter().sum();
            let rows = density.iter().enumerate().map(|(i, d)| (i / 30) as f32 * d);
            rows.sum::<f32>() / sum
        };
        let before = height(&lab);
        lab.step(300);
        assert!(height(&lab) < before - 1.0);
        assert!(lab.density()[..30].iter().all(|d| *d == 0.0));
        assert_eq!(lab.speed().len(), 1200);
        assert_eq!(lab.flows().len(), 9 * 1200);
        assert!(lab.pressure_at(500, 500).is_nan());
    }

    #[test]
    fn mist_becomes_drops() {
        let mut lab = DropLab::new(48, 48).unwrap();
        lab.mist(0.7, 3);
        lab.step(1500);
        let density = lab.density();
        let dry = density.iter().filter(|d| **d < 0.3).count();
        let wet = density.iter().filter(|d| **d > 2.0).count();
        assert!(dry > 1000 && wet > 200, "{dry} dry and {wet} wet cells");
    }

    #[test]
    fn wrong_sizes_are_errors() {
        assert!(DropLab::new(0, 4).is_err());
        assert!(DropLab::new(4, 4).unwrap().fill(&[0; 3], &[0; 16]).is_err());
        assert!(DropLab::new(2, 2).unwrap().set_density(&[0.0; 4]).is_err());
        assert!(drop_phases(3.0).is_empty());
        assert_eq!(drop_pressures(5.0, 2.0, 11).len(), 11);
    }
}
