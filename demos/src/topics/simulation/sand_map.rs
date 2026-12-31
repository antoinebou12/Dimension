//! Sand as a map of heights, with things that press into it.

use super::check;
use algorithms::simulation::sand_map::{Rake, Roller, SandMap, Shape};
use wasm_bindgen::prelude::*;

/// Seconds for each step of a ball or a wheel, unless it is faster than one column in a step.
const STEP: f64 = 1.0 / 240.0;

/// A box of sand with at most one ball or wheel.
#[wasm_bindgen]
pub struct SandLab {
    sand: SandMap,
    spacing: f64,
    roller: Option<Roller>,
    debt: f64,
    sliding: f64,
}

#[wasm_bindgen]
impl SandLab {
    /// Flat sand. All lengths are in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, spacing: f64, depth: f64) -> Result<SandLab, String> {
        check("the number of columns", columns as f64, 1.0..=400.0)?;
        check("the number of rows", rows as f64, 1.0..=400.0)?;
        check("the width of a column", spacing, 1e-4..=1.0)?;
        check("the depth", depth, 0.0..=1.0)?;
        Ok(Self {
            sand: SandMap::new(columns, rows, spacing, depth),
            spacing,
            roller: None,
            debt: 0.0,
            sliding: 0.0,
        })
    }

    /// All heights in meters, row by row.
    pub fn heights(&self) -> Vec<f32> {
        self.sand.heights().iter().map(|&h| h as f32).collect()
    }

    /// Cubic meters of sand.
    pub fn volume(&self) -> f64 {
        self.sand.volume()
    }

    /// The steepest slope in degrees.
    pub fn steepest(&self) -> f64 {
        self.sand.steepest()
    }

    /// Sets the angle of rest in degrees.
    #[wasm_bindgen(js_name = setAngle)]
    pub fn set_angle(&mut self, angle: f64) -> Result<(), String> {
        check("the angle", angle, 5.0..=70.0)?;
        self.sand.set_angle(angle);
        Ok(())
    }

    /// Lets a volume of sand fall into a circle.
    pub fn pour(&mut self, x: f64, z: f64, radius: f64, volume: f64) -> Result<(), String> {
        check("the volume", volume, 0.0..=1.0)?;
        self.sand.pour([x, z], radius.max(1e-4), volume);
        Ok(())
    }

    /// Makes the sand flat.
    pub fn smooth(&mut self) {
        self.sand.smooth();
    }

    /// Draws a line from (x, z) to (x, z) with `count` tips of a radius, `gap` apart, at a height.
    pub fn rake(
        &mut self,
        way: &[f64],
        tip: f64,
        height: f64,
        count: usize,
        gap: f64,
    ) -> Result<(), String> {
        let &[from_x, from_z, to_x, to_z] = way else {
            return Err("a line needs 4 numbers".into());
        };
        let long = (to_x - from_x).hypot(to_z - from_z);
        check("the length of the line", long, 0.0..=10.0)?;
        check("the radius of a tip", tip, 1e-4..=0.1)?;
        check("the number of tips", count as f64, 1.0..=50.0)?;
        let rake = Rake {
            tip,
            height,
            count,
            gap,
        };
        self.sand.rake([from_x, from_z], [to_x, to_z], &rake);
        Ok(())
    }

    /// One round of sliding. Returns the volume that has moved.
    pub fn slide(&mut self) -> f64 {
        self.sand.slide()
    }

    /// Slides until nothing is too steep.
    pub fn settle(&mut self) -> usize {
        self.sand.settle(20_000)
    }

    /// Throws a ball of a density in kg/m³ with a speed along x and z.
    pub fn throw(
        &mut self,
        place: &[f64],
        radius: f64,
        density: f64,
        speed: &[f64],
    ) -> Result<(), String> {
        let (&[x, y, z], &[along_x, along_z]) = (place, speed) else {
            return Err("a throw needs 3 numbers for the place and 2 for the speed".into());
        };
        check("the radius", radius, 0.005..=0.2)?;
        check("the density", density, 50.0..=25_000.0)?;
        check("the speed", along_x.hypot(along_z), 0.0..=10.0)?;
        let mut ball = Roller::ball([x, y, z], radius, density);
        ball.velocity = [along_x, 0.0, along_z];
        self.roller = Some(ball);
        Ok(())
    }

    /// Puts a wheel on the sand.
    #[wasm_bindgen(js_name = putWheel)]
    pub fn put_wheel(
        &mut self,
        place: &[f64],
        radius: f64,
        width: f64,
        mass: f64,
    ) -> Result<(), String> {
        let &[x, y, z] = place else {
            return Err("a place needs 3 numbers".into());
        };
        check("the radius", radius, 0.005..=0.2)?;
        check("the width", width, 0.005..=0.2)?;
        check("the mass", mass, 0.001..=100.0)?;
        self.roller = Some(Roller::wheel([x, y, z], radius, width, mass));
        Ok(())
    }

    /// Takes the ball or the wheel away.
    pub fn clear(&mut self) {
        self.roller = None;
        self.sand.release();
    }

    /// Moves on for a time in seconds. A wheel drives toward (x, z) with a speed. Returns how much sand
    /// slides, in cubic meters per second.
    pub fn advance(&mut self, time: f64, x: f64, z: f64, speed: f64) -> f64 {
        self.debt = (self.debt + time.clamp(0.0, 0.1)).min(0.05);
        while self.debt > 0.0 {
            let fast = self
                .roller
                .map_or(0.0, |r| r.velocity[0].hypot(r.velocity[2]));
            let step = STEP.min(0.7 * self.spacing / fast);
            self.debt -= step;
            if let Some(roller) = &mut self.roller {
                roller.drive([x, z], speed.clamp(-2.0, 2.0), step);
                roller.step(&mut self.sand, step);
            }
            self.sliding += 24.0 * (self.sand.slide() - self.sliding * step);
        }
        self.sliding
    }

    /// Place, velocity and spin of the ball or the wheel, then its heading and turn. Empty without one.
    pub fn roller(&self) -> Vec<f64> {
        let Some(roller) = &self.roller else {
            return Vec::new();
        };
        let angles = match roller.shape {
            Shape::Wheel { heading, turn, .. } => [heading, turn],
            Shape::Ball { .. } | Shape::Sole { .. } => [0.0; 2],
        };
        [
            &roller.place[..],
            &roller.velocity[..],
            &roller.spin[..],
            &angles[..],
        ]
        .concat()
    }
}
