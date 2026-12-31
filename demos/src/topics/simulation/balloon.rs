//! A balloon that the pointer can pull and a plate can press, and two balloons with a tube.

use super::{check, check_index};
use algorithms::simulation::balloon::{Balloon, Pair, Rubber};
use geometry::TriMesh;
use std::f32::consts::PI;
use wasm_bindgen::prelude::*;

/// Gas in a skin of rubber. Volumes are in liters.
#[wasm_bindgen]
pub struct BalloonLab {
    balloon: Balloon,
}

#[wasm_bindgen]
impl BalloonLab {
    /// A round balloon with its middle at a height over the floor.
    #[wasm_bindgen(constructor)]
    pub fn new(radius: f32, height: f32) -> Result<BalloonLab, String> {
        check("the radius", f64::from(radius), 0.01..=1.0)?;
        let mesh = TriMesh::icosphere(radius, 3);
        let up = |p: &[f32; 3]| [p[0], p[1] + height, p[2]];
        let positions = mesh.positions.iter().map(up).collect();
        let mut balloon = Balloon::new(positions, mesh.indices, Rubber::default());
        balloon.floor = Some(0.0);
        Ok(Self { balloon })
    }

    /// How much air is inside, as liters that it takes outside.
    #[wasm_bindgen(js_name = setGas)]
    pub fn set_gas(&mut self, liters: f32) -> Result<(), String> {
        self.balloon.gas = 1e-3 * check("the air", f64::from(liters), 0.1..=100.0)? as f32;
        Ok(())
    }

    /// Puts a plate at a height. Without a number, there is none.
    #[wasm_bindgen(js_name = setPlate)]
    pub fn set_plate(&mut self, height: Option<f32>) {
        self.balloon.plate = height.map(|h| h.max(0.01));
    }

    /// Takes the skin around a particle in the hand.
    pub fn grab(&mut self, index: usize, reach: f32) -> Result<(), String> {
        let count = self.balloon.positions.len();
        self.balloon
            .grab(check_index("particle", index, count)?, reach);
        Ok(())
    }

    /// Moves the hand.
    #[wasm_bindgen(js_name = moveHand)]
    pub fn move_hand(&mut self, x: f32, y: f32, z: f32) {
        self.balloon.move_hand([x, y, z]);
    }

    /// Lets go.
    pub fn release(&mut self) {
        self.balloon.release();
    }

    /// Moves the balloon.
    pub fn step(&mut self, time: f32) -> Result<(), String> {
        self.balloon
            .step(check("the time", f64::from(time), 1e-5..=0.1)? as f32);
        Ok(())
    }

    /// Three numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.balloon.positions.as_flattened().to_vec()
    }

    /// Three particles for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        self.balloon.triangles.as_flattened().to_vec()
    }

    /// Volume in liters, pressure in kPa more than outside, force on the plate in N, and the area
    /// that touches it in cm².
    pub fn measure(&self) -> Vec<f32> {
        let b = &self.balloon;
        vec![
            1e3 * b.volume(),
            1e-3 * b.pressure(),
            b.plate_force(),
            1e4 * b.plate_area(),
        ]
    }
}

/// Two round balloons with a tube between them. Volumes are in liters and pressures in kPa.
#[wasm_bindgen]
pub struct BalloonPair {
    pair: Pair,
}

#[wasm_bindgen]
impl BalloonPair {
    /// Two balloons of the same kind, with their radius at rest.
    #[wasm_bindgen(constructor)]
    pub fn new(radius: f32, first: f32, second: f32) -> Result<BalloonPair, String> {
        let radius = check("the radius", f64::from(radius), 0.01..=1.0)? as f32;
        let mut pair = Self {
            pair: Pair {
                rubber: Rubber::default(),
                radius,
                volumes: [0.0; 2],
            },
        };
        pair.fill(first, second)?;
        Ok(pair)
    }

    /// Blows both up to a size, as parts of their radius at rest.
    pub fn fill(&mut self, first: f32, second: f32) -> Result<(), String> {
        for (volume, stretch) in self.pair.volumes.iter_mut().zip([first, second]) {
            let stretch = check("the size", f64::from(stretch), 1.0..=5.0)? as f32;
            *volume = 4.0 / 3.0 * PI * (stretch * self.pair.radius).powi(3);
        }
        Ok(())
    }

    /// Lets air flow through the tube.
    pub fn flow(&mut self, width: f32, time: f32) {
        self.pair.flow(width.max(0.0), time);
    }

    /// Size, pressure and volume of the first balloon, and of the second.
    pub fn measure(&self) -> Vec<f32> {
        let (s, p) = (self.pair.stretches(), self.pair.pressures());
        let one = |i: usize| [s[i], 1e-3 * p[i], 1e3 * self.pair.volumes[i]];
        [one(0), one(1)].concat()
    }

    /// Pressure at a size.
    pub fn pressure(&self, stretch: f32) -> f32 {
        1e-3 * self.pair.rubber.pressure(self.pair.radius, stretch)
    }
}
