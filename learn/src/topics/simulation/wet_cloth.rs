//! Cloth that takes in water, and drops that run off it.

use super::{check, check_index};
use algorithms::simulation::cloth::Cloth;
use algorithms::simulation::wet_cloth::WetCloth;
use wasm_bindgen::prelude::*;

/// A sheet of cloth with water around it.
#[wasm_bindgen]
pub struct WetLab {
    wet: WetCloth,
}

#[wasm_bindgen]
impl WetLab {
    /// A sheet of `columns` × `rows` particles that weighs `density` kilograms per square meter, for
    /// drops with the distance `drop`. It lies flat at a height, or it hangs down from there.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        spacing: f32,
        density: f32,
        drop: f32,
        height: f32,
        upright: bool,
    ) -> Result<WetLab, String> {
        check("the number of columns", columns as f64, 2.0..=200.0)?;
        check("the number of rows", rows as f64, 2.0..=200.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        check("the density", f64::from(density), 1e-3..=100.0)?;
        check("the distance of the drops", f64::from(drop), 1e-3..=1.0)?;
        let mut cloth = Cloth::sheet(columns, rows, spacing, density);
        let half = 0.5 * spacing * (rows - 1) as f32;
        for x in &mut cloth.positions {
            *x = if upright {
                [x[0], height - half - x[2], 0.0]
            } else {
                [x[0], height, x[2]]
            };
        }
        cloth.iterations = 4;
        cloth.floor = Some(0.004);
        let mut wet = WetCloth::new(cloth, drop);
        wet.floor = 0.0;
        Ok(Self { wet })
    }

    /// Holds the four corners a little closer together, so that the sheet hangs through.
    pub fn hang(&mut self, columns: usize, part: f32, depth: f32) -> Result<(), String> {
        let x = &mut self.wet.cloth.positions;
        let count = x.len();
        check_index("column", columns.wrapping_sub(1), count)?;
        let half = [x[count - 1][0], x[count - 1][2]];
        for x in x {
            let out = (x[0] / half[0]).powi(2) * (x[2] / half[1]).powi(2);
            *x = [part * x[0], x[1] - depth * (1.0 - out), part * x[2]];
        }
        for corner in [0, columns - 1, count - columns, count - 1] {
            self.wet.cloth.pin(corner);
        }
        Ok(())
    }

    /// Sets what the fabric does with water: how many times its own weight it holds, how fast the
    /// water spreads (m²/s) and sinks (m/s), and which part goes through full fabric in a second.
    #[wasm_bindgen(js_name = setFabric)]
    pub fn set_fabric(&mut self, capacity: f32, spreading: f32, sinking: f32, seeping: f32) {
        self.wet.capacity = capacity.max(0.0);
        self.wet.spreading = spreading.max(0.0);
        self.wet.sinking = sinking.max(0.0);
        self.wet.seeping = seeping.max(0.0);
    }

    /// Sets the resistance of the air, how fast the cloth slows down drops, and the distance of the
    /// walls that hold the drops back.
    #[wasm_bindgen(js_name = setRoom)]
    pub fn set_room(&mut self, air: f32, drag: f32, walls: f32) {
        self.wet.cloth.air = air.max(0.0);
        self.wet.drag = drag.max(0.0);
        self.wet.walls = walls.max(0.0);
    }

    /// Adds drops in a round jet.
    pub fn pour(&mut self, x: f32, y: f32, z: f32, radius: f32, speed: f32, count: usize) {
        self.wet.pour([x, y, z], radius, speed, count.min(1000));
    }

    /// Takes a particle and all others nearer than `radius` in the hand, and moves them.
    pub fn grab(
        &mut self,
        index: usize,
        radius: f32,
        x: f32,
        y: f32,
        z: f32,
    ) -> Result<(), String> {
        let index = check_index("particle", index, self.wet.cloth.positions.len())?;
        self.wet.grab(index, radius, [x, y, z]);
        Ok(())
    }

    /// Lets go of everything in the hand.
    pub fn release(&mut self) {
        self.wet.release();
    }

    /// Fills `count` particles from number `first` on to a part of what they can hold.
    pub fn fill(&mut self, first: usize, count: usize, filling: f32) -> Result<(), String> {
        check_index("last particle", first + count, self.wet.water.len() + 1)?;
        (first..first + count).for_each(|i| self.wet.fill(i, filling));
        Ok(())
    }

    /// Moves cloth and water.
    pub fn step(&mut self, time: f32) {
        self.wet.step(time);
    }

    /// Moves only the water in the fabric, while the cloth stands still.
    pub fn spread(&mut self, time: f32) {
        self.wet.spread(time);
    }

    /// Three numbers for each particle of the cloth.
    pub fn positions(&self) -> Vec<f32> {
        self.wet.cloth.positions.as_flattened().to_vec()
    }

    /// Three particles for each triangle of the cloth.
    pub fn triangles(&self) -> Vec<u32> {
        self.wet.cloth.triangles.as_flattened().to_vec()
    }

    /// Three numbers for each drop.
    pub fn drops(&self) -> Vec<f32> {
        self.wet.drops.as_flattened().to_vec()
    }

    /// How full each particle of the cloth is. 1 is all that the fabric can hold.
    pub fn fillings(&self) -> Vec<f32> {
        let all = 0..self.wet.water.len();
        all.map(|i| self.wet.filling(i)).collect()
    }

    /// The speed of a particle of the cloth downwards.
    pub fn falling(&self, index: usize) -> Result<f32, String> {
        let index = check_index("particle", index, self.wet.cloth.velocities.len())?;
        Ok(-self.wet.cloth.velocities[index][1])
    }

    /// The mass of all drops in kilograms.
    #[wasm_bindgen(js_name = freeWater)]
    pub fn free_water(&self) -> f32 {
        self.wet.free_water()
    }

    /// The mass of the water in the fabric in kilograms.
    #[wasm_bindgen(js_name = absorbedWater)]
    pub fn absorbed_water(&self) -> f32 {
        self.wet.absorbed_water()
    }

    /// The mass of the dry fabric in kilograms.
    #[wasm_bindgen(js_name = dryMass)]
    pub fn dry_mass(&self) -> f32 {
        self.wet.dry_mass()
    }
}
