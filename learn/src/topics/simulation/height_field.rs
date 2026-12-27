//! A basin of water with balls.

use super::{check, check_index};
use algorithms::simulation::height_field::{Ball, Basin, floating_depth};
use wasm_bindgen::prelude::*;

/// Water in upright columns, and balls that float in it.
#[wasm_bindgen]
pub struct BasinLab {
    basin: Basin,
}

#[wasm_bindgen]
impl BasinLab {
    /// Calm water.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        spacing: f32,
        depth: f32,
        damping: f32,
    ) -> Result<BasinLab, String> {
        check("the number of columns", columns as f64, 1.0..=1000.0)?;
        check("the number of rows", rows as f64, 1.0..=1000.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=100.0)?;
        check("the depth", f64::from(depth), 1e-3..=1000.0)?;
        let mut basin = Basin::new(columns, rows, spacing, depth);
        basin.damping = damping.max(0.0);
        Ok(Self { basin })
    }

    /// Adds a ball at rest and returns its number. `density` is compared to water.
    #[wasm_bindgen(js_name = addBall)]
    pub fn add_ball(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        radius: f32,
        density: f32,
    ) -> Result<usize, String> {
        check("the radius", f64::from(radius), 1e-3..=100.0)?;
        check("the density", f64::from(density), 0.01..=100.0)?;
        self.basin.balls.push(Ball {
            position: [x, y, z],
            velocity: [0.0; 3],
            radius,
            density,
            held: false,
        });
        Ok(self.basin.balls.len() - 1)
    }

    /// Moves a ball by hand, so that it arrives at a place after `time`.
    pub fn hold(&mut self, ball: usize, x: f32, y: f32, z: f32, time: f32) -> Result<(), String> {
        check_index("ball", ball, self.basin.balls.len())?;
        check("the time", f64::from(time), 1e-4..=10.0)?;
        let ball = &mut self.basin.balls[ball];
        ball.held = true;
        let target = [x, y, z];
        ball.velocity = [0, 1, 2].map(|k| (target[k] - ball.position[k]) / time);
        Ok(())
    }

    /// Puts a held ball at a place at once, for example out of the water.
    pub fn place(&mut self, ball: usize, x: f32, y: f32, z: f32) -> Result<(), String> {
        check_index("ball", ball, self.basin.balls.len())?;
        let ball = &mut self.basin.balls[ball];
        (ball.held, ball.position, ball.velocity) = (true, [x, y, z], [0.0; 3]);
        Ok(())
    }

    /// Lets go of a ball.
    pub fn release(&mut self, ball: usize) -> Result<(), String> {
        check_index("ball", ball, self.basin.balls.len())?;
        self.basin.balls[ball].held = false;
        Ok(())
    }

    /// Makes the water at one place higher, like a drop that falls into it.
    pub fn raise(&mut self, x: f32, z: f32, radius: f32, height: f32, spacing: f32) {
        let [columns, _] = self.basin.size();
        for (i, h) in self.basin.heights.iter_mut().enumerate() {
            let dx = ((i % columns) as f32 + 0.5) * spacing - x;
            let dz = ((i / columns) as f32 + 0.5) * spacing - z;
            let near = (1.0 - (dx * dx + dz * dz) / (radius * radius)).max(0.0);
            *h += height * near * near;
        }
    }

    /// Moves the water and the balls.
    pub fn step(&mut self, time: f32) {
        self.basin.step(time.clamp(0.0, 0.1));
    }

    /// Height of each column.
    pub fn heights(&self) -> Vec<f32> {
        self.basin.heights.clone()
    }

    /// How fast each column rises.
    pub fn speeds(&self) -> Vec<f32> {
        self.basin.speeds.clone()
    }

    /// Three numbers for each ball: the place of its middle.
    pub fn balls(&self) -> Vec<f32> {
        let flat = self.basin.balls.iter().flat_map(|ball| ball.position);
        flat.collect()
    }

    /// Volume of the water.
    pub fn volume(&self) -> f32 {
        self.basin.volume()
    }

    /// Speed of long waves.
    #[wasm_bindgen(js_name = waveSpeed)]
    pub fn wave_speed(&self) -> f32 {
        self.basin.wave_speed()
    }

    /// The longest stable time step.
    #[wasm_bindgen(js_name = stepLimit)]
    pub fn step_limit(&self) -> f32 {
        self.basin.step_limit()
    }

    /// How deep the lowest point of a ball is below the water.
    #[wasm_bindgen(js_name = sunkDepth)]
    pub fn sunk_depth(&self, ball: usize) -> Result<f32, String> {
        check_index("ball", ball, self.basin.balls.len())?;
        Ok(self.basin.sunk_depth(ball))
    }

    /// Sets the basin floor shape (`"flat"`, `"beach"`, or `"shoal"`).
    #[wasm_bindgen(js_name = setFloor)]
    pub fn set_floor(&mut self, kind: &str) {
        self.basin.set_floor_profile(kind);
    }

    /// Floor elevation of each column.
    pub fn floor(&self) -> Vec<f32> {
        self.basin.floor.clone()
    }

    /// Sets wave damping rate per second.
    #[wasm_bindgen(js_name = setDamping)]
    pub fn set_damping(&mut self, damping: f32) {
        self.basin.damping = damping.clamp(0.0, 4.0);
    }

    /// Launches a plane wave from the `-x` wall without changing water volume.
    #[wasm_bindgen(js_name = makeWave)]
    pub fn make_wave(&mut self, amplitude: f32) {
        self.basin.make_wave(amplitude.clamp(-0.2, 0.25));
    }
}

/// The depth from Archimedes' law.
#[wasm_bindgen(js_name = floatingDepth)]
pub fn floating_depth_of_ball(radius: f32, density: f32) -> f32 {
    floating_depth(radius, density)
}
