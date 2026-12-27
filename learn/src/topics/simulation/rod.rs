//! Rods that bend and twist: a rod between two hands, a coil, and a wire.

use super::{check, check_index};
use algorithms::simulation::rod::{Material, Rod};
use wasm_bindgen::prelude::*;

/// A rod. See `algorithms::simulation::rod`.
#[wasm_bindgen]
pub struct RodLab {
    rod: Rod,
}

/// Reads Young's modulus, Poisson's ratio, the density and the yield stress.
fn material(numbers: &[f64]) -> Result<Material, String> {
    let &[young, poisson, density, yield_stress] = numbers else {
        return Err("a material has four numbers".into());
    };
    Ok(Material {
        young: check("the stiffness", young, 1e3..=1e12)?,
        poisson: check("Poisson's ratio", poisson, 0.0..=0.5)?,
        density: check("the density", density, 1.0..=1e5)?,
        yield_stress: check("the yield stress", yield_stress, 1.0..=f64::INFINITY)?,
    })
}

fn three(numbers: Option<Vec<f64>>) -> Result<Option<[f64; 3]>, String> {
    let Some(numbers) = numbers else {
        return Ok(None);
    };
    let three = numbers.try_into();
    three.map(Some).map_err(|_| "it needs three numbers".into())
}

#[wasm_bindgen]
impl RodLab {
    /// A straight rod along the x axis, with a length, a number of pieces and a radius.
    pub fn straight(
        long: f64,
        pieces: usize,
        radius: f64,
        numbers: &[f64],
    ) -> Result<RodLab, String> {
        check("the number of pieces", pieces as f64, 2.0..=500.0)?;
        check("the length", long, 1e-3..=100.0)?;
        check("the radius", radius, 1e-5..=1.0)?;
        let rod = Rod::straight(long, pieces, radius, material(numbers)?);
        Ok(Self { rod })
    }

    /// A coil around the y axis, with a width and a height for each round.
    pub fn coil(
        wide: f64,
        rise: f64,
        rounds: usize,
        pieces: usize,
        radius: f64,
        numbers: &[f64],
    ) -> Result<RodLab, String> {
        check("the number of rounds", rounds as f64, 1.0..=50.0)?;
        check("the pieces of a round", pieces as f64, 5.0..=60.0)?;
        check("the width", wide, 1e-3..=10.0)?;
        check("the radius", radius, 1e-5..=1.0)?;
        let rod = Rod::coil([wide, rise], [rounds, pieces], radius, material(numbers)?);
        Ok(Self { rod })
    }

    /// Acceleration downwards, the part of the speed that is lost in a second, and whether the rod
    /// feels itself.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gravity: f64, drag: f64, self_collision: bool) {
        self.rod.gravity = [0.0, -gravity, 0.0];
        self.rod.drag = drag.max(0.0);
        self.rod.self_collision = self_collision;
    }

    /// Holds a point that moves with a velocity. Without one, it is free.
    pub fn hold(&mut self, point: usize, velocity: Option<Vec<f64>>) -> Result<(), String> {
        let point = check_index("point", point, self.rod.points.len())?;
        self.rod.held[point] = three(velocity)?;
        Ok(())
    }

    /// Holds a piece that turns with a speed around an axis. Without one, it is free.
    pub fn grip(&mut self, piece: usize, speed: Option<Vec<f64>>) -> Result<(), String> {
        let piece = check_index("piece", piece, self.rod.turns.len())?;
        self.rod.grips[piece] = three(speed)?;
        Ok(())
    }

    /// Pulls one point with a force. It replaces the last pull.
    pub fn pull(&mut self, point: usize, force: &[f64]) -> Result<(), String> {
        let point = check_index("point", point, self.rod.points.len())?;
        let force = three(Some(force.to_vec()))?.unwrap_or_default();
        self.rod.pulls = vec![(point, force)];
        Ok(())
    }

    /// Gives all points a small push, stronger in the middle.
    pub fn nudge(&mut self, speed: f64) {
        let count = self.rod.points.len() as f64;
        for (i, velocity) in self.rod.velocities.iter_mut().enumerate() {
            velocity[1] += speed * (std::f64::consts::PI * i as f64 / count).sin();
        }
    }

    /// Moves everything. A picture has at most a tenth of a second.
    pub fn step(&mut self, time: f64) {
        self.rod.step(time.clamp(0.0, 0.1));
    }

    /// Three numbers for each point.
    pub fn points(&self) -> Vec<f64> {
        self.rod.points.concat()
    }

    /// The quaternion of each piece, with its real part first.
    pub fn turns(&self) -> Vec<f64> {
        self.rod.turns.concat()
    }

    /// How much a piece is stretched, and how much it leans to its two sides.
    pub fn strain(&self, piece: usize) -> Result<Vec<f64>, String> {
        let piece = check_index("piece", piece, self.rod.turns.len())?;
        Ok(self.rod.strain(piece).to_vec())
    }

    /// The twist and both bends between a piece and the one before it, for each length.
    pub fn bend(&self, piece: usize) -> Result<Vec<f64>, String> {
        check_index("piece", piece, self.rod.turns.len())?;
        if piece == 0 {
            return Err("there is no piece before the first one".into());
        }
        Ok(self.rod.bend(piece).to_vec())
    }

    /// The angles between all pieces when the rod is at rest, added up.
    #[wasm_bindgen(js_name = restAngle)]
    pub fn rest_angle(&self) -> f64 {
        let long = |i: usize| {
            let [a, b] = [i, i + 1].map(|k| self.rod.points[k]);
            (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
        };
        let each = self.rod.rest.iter().enumerate();
        each.map(|(i, bend)| bend[1].hypot(bend[2]) * long(i)).sum()
    }

    /// How many times it is twisted around itself.
    pub fn twist(&self) -> f64 {
        self.rod.twist()
    }

    /// How many loops it has made instead.
    pub fn writhe(&self) -> f64 {
        self.rod.writhe()
    }

    /// The longest small step that is stable.
    #[wasm_bindgen(js_name = longestStep)]
    pub fn longest_step(&self) -> f64 {
        self.rod.longest_step()
    }
}
