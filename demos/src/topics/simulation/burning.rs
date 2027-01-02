//! Burning wood: a pile with air around it, and a beam in a furnace.

use super::check;
use algorithms::simulation::burning::{Beam, DENSITY, Fire, standard_fire};
use wasm_bindgen::prelude::*;

/// Wood above a floor that you can light.
#[wasm_bindgen]
pub struct FireLab {
    fire: Fire,
}

/// How far a place is from the line in the middle of a round log or a board. 1 is its surface.
fn from_middle([ax, ay, bx, by, thickness]: [f32; 5], [x, y]: [f32; 2]) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let along = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9);
    let along = along.clamp(0.0, 1.0);
    (x - ax - along * dx).hypot(y - ay - along * dy) / (0.5 * thickness)
}

#[wasm_bindgen]
impl FireLab {
    /// Air without wood. `grate` is the height of the iron grate that carries the logs.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, cell: f32, grate: f32) -> Result<FireLab, String> {
        check("the number of columns", columns as f64, 8.0..=1000.0)?;
        check("the number of rows", rows as f64, 8.0..=1000.0)?;
        check("the size of a cell", f64::from(cell), 1e-3..=1.0)?;
        let mut fire = Fire::new(columns, rows, cell);
        fire.grate = grate;
        Ok(Self { fire })
    }

    /// Adds a log from one point to another, or a round one if both are the same.
    pub fn add(&mut self, ax: f32, ay: f32, bx: f32, by: f32, thickness: f32, moisture: f32) {
        let log = [ax, ay, bx, by, thickness.max(1e-3)];
        self.fire
            .add(moisture.max(0.0), |place| from_middle(log, place));
    }

    /// Holds a burner at a place.
    pub fn torch(&mut self, x: f32, y: f32, radius: f32) {
        self.fire.torch([x, y], radius);
    }

    /// Pours water on a place.
    pub fn pour(&mut self, x: f32, y: f32, radius: f32, amount: f32) {
        self.fire.pour([x, y], radius, amount);
    }

    /// Puts the glass box over the fire or takes it away.
    pub fn cover(&mut self, covered: bool) {
        self.fire.cover(covered);
    }

    /// Left side, right side and top of the glass box in meters.
    pub fn glass(&self) -> Vec<f32> {
        self.fire.glass().to_vec()
    }

    /// How much faster the wood lives than the air, and the speed of the wind.
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, pace: f32, wind: f32) -> Result<(), String> {
        self.fire.pace = check("the pace", f64::from(pace), 1.0..=1000.0)? as f32;
        self.fire.wind = wind;
        Ok(())
    }

    /// Lets a short time pass.
    pub fn step(&mut self, time: f32) {
        self.fire.step(time);
    }

    /// Kilograms of wood that are left, watts of the flames, and kelvins of the hottest wood.
    pub fn numbers(&self) -> Vec<f32> {
        vec![self.fire.mass(), self.fire.power(), self.fire.hottest()]
    }

    /// Red, green, blue and opacity for each pixel, from the top row on.
    pub fn picture(&self, width: usize, height: usize) -> Vec<u8> {
        self.fire.picture(width, height)
    }
}

/// A beam with one side in a furnace.
#[wasm_bindgen]
pub struct BeamLab {
    beam: Beam,
}

#[wasm_bindgen]
impl BeamLab {
    /// A cold beam.
    #[wasm_bindgen(constructor)]
    pub fn new(thickness: f32, count: usize, moisture: f32) -> Result<BeamLab, String> {
        check("the thickness", f64::from(thickness), 1e-3..=10.0)?;
        check("the number of pieces", count as f64, 1.0..=1000.0)?;
        Ok(Self {
            beam: Beam::new(thickness, count, moisture.max(0.0)),
        })
    }

    /// Lets some seconds pass at a temperature in kelvins.
    pub fn step(&mut self, time: f32, fire: f32) {
        self.beam.step(time, fire);
    }

    /// Takes the char off.
    pub fn brush(&mut self) {
        self.beam.brush();
    }

    /// How deep the fire got, in meters.
    pub fn charred(&self) -> f32 {
        self.beam.charred()
    }

    /// Kelvins of each piece that is left, from the surface on.
    pub fn temperatures(&self) -> Vec<f32> {
        let cells = self.beam.cells().iter();
        cells.map(|wood| wood.temperature).collect()
    }

    /// Share of each piece that is still wood.
    pub fn fresh(&self) -> Vec<f32> {
        let cells = self.beam.cells().iter();
        cells.map(|wood| wood.fresh / DENSITY).collect()
    }
}

/// Kelvins of the standard fire after some seconds.
#[wasm_bindgen(js_name = standardFire)]
pub fn standard_fire_at(seconds: f32) -> f32 {
    standard_fire(seconds)
}

/// A stack of finite timbers in three dimensions.
#[wasm_bindgen]
pub struct CribLab {
    fire: algorithms::simulation::burning::Fire3,
}

#[wasm_bindgen]
impl CribLab {
    /// Alternating layers of timber with the same initial moisture.
    #[wasm_bindgen(constructor)]
    pub fn new(layers: usize, moisture: f32) -> Self {
        Self {
            fire: algorithms::simulation::burning::Fire3::new(layers, moisture),
        }
    }

    /// Advances up to eight 20 ms steps. Wind is in m/s and offset in meters.
    pub fn advance(&mut self, steps: usize, wind: f32, lit: bool, offset: f32) {
        for _ in 0..steps.min(8) {
            self.fire.step(wind, lit.then_some(offset));
        }
    }

    /// Time in seconds, remaining dry mass and char in kg, and flame power in watts.
    pub fn numbers(&self) -> Vec<f32> {
        vec![
            self.fire.seconds(),
            self.fire.mass(),
            self.fire.char_mass(),
            self.fire.power(),
        ]
    }

    /// RGBA volume rendering from an orbiting camera, 384 by 256 pixels.
    pub fn picture(&self, yaw: f32, pitch: f32) -> Vec<u8> {
        self.fire.picture(yaw, pitch)
    }

    /// Playback at 192 by 128 pixels.
    pub fn preview(&self, yaw: f32, pitch: f32) -> Vec<u8> {
        self.fire.preview(yaw, pitch)
    }
}
