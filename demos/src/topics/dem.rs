//! Bindings of `algorithms::mechanics::dem` for the page about grains.

use algorithms::mechanics::dem::{ContactLaw, Hopper, Impossible, Material, RADIUS};
use wasm_bindgen::prelude::*;

fn text(error: Impossible) -> String {
    error.to_string()
}

fn check_friction(friction: f64) -> Result<f64, String> {
    if (0.0..=2.0).contains(&friction) {
        Ok(friction)
    } else {
        Err(format!(
            "the friction must be from 0 to 2, but it is {friction}"
        ))
    }
}

/// A funnel full of grains.
#[wasm_bindgen]
pub struct DemHopper {
    hopper: Hopper,
}

#[wasm_bindgen]
impl DemHopper {
    /// `opening` is the width of the hole in meters. The same seed gives the same grains.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, opening: f64, friction: f64, seed: u32) -> Result<DemHopper, String> {
        if count > 2000 {
            return Err(format!("{count} grains are too many"));
        }
        let friction = check_friction(friction)?;
        let hopper = Hopper::new(count, opening, friction, seed.into()).map_err(text)?;
        Ok(Self { hopper })
    }

    /// Moves everything by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.hopper.advance(time.min(0.1));
        }
    }

    #[wasm_bindgen(js_name = setOpening)]
    pub fn set_opening(&mut self, opening: f64) -> Result<(), String> {
        self.hopper.set_opening(opening).map_err(text)
    }

    #[wasm_bindgen(js_name = setFriction)]
    pub fn set_friction(&mut self, friction: f64) -> Result<(), String> {
        self.hopper.inside.set_friction(check_friction(friction)?);
        Ok(())
    }

    pub fn shake(&mut self) {
        self.hopper.shake();
    }

    /// Place, radius and angle of each grain.
    pub fn grains(&self) -> Vec<f64> {
        let grains = self.hopper.inside.grains.iter();
        let flat = grains.flat_map(|g| [g.place[0], g.place[1], g.radius, g.angle]);
        flat.collect()
    }

    /// Where each force acts, from the center of a grain to the next center or to a wall, and how
    /// large it was on average during the last call of `advance`. Five numbers each.
    pub fn chains(&self) -> Vec<f64> {
        let inside = &self.hopper.inside;
        let line = |c| {
            let [x, y] = inside.other_side(c);
            let from = inside.grains[c.a].place;
            [from[0], from[1], x, y, c.force]
        };
        inside.contacts().flat_map(line).collect()
    }

    /// Both ends of each wall, four numbers each.
    pub fn walls(&self) -> Vec<f64> {
        let walls = &self.hopper.inside.walls;
        walls.as_flattened().as_flattened().to_vec()
    }

    /// How far the shaking pushes the hopper to the side now.
    #[wasm_bindgen(getter)]
    pub fn shift(&self) -> f64 {
        self.hopper.shift()
    }

    #[wasm_bindgen(getter)]
    pub fn passed(&self) -> usize {
        self.hopper.passed()
    }

    /// Grains per second.
    #[wasm_bindgen(getter)]
    pub fn flow(&self) -> f64 {
        self.hopper.flow()
    }

    #[wasm_bindgen(getter)]
    pub fn blocked(&self) -> bool {
        self.hopper.is_blocked()
    }

    /// Length of a step in seconds.
    #[wasm_bindgen(getter, js_name = timeStep)]
    pub fn time_step(&self) -> f64 {
        self.hopper.inside.time_step()
    }
}

/// Two grains of the hopper that a hand presses together and shifts, very slowly.
#[wasm_bindgen]
pub struct DemContact {
    law: ContactLaw,
    overlap: f64,
    shift: f64,
    slide: f64,
}

#[wasm_bindgen]
impl DemContact {
    #[wasm_bindgen(constructor)]
    pub fn new(friction: f64) -> Result<DemContact, String> {
        let rubber = Material {
            friction: check_friction(friction)?,
            ..Hopper::RUBBER
        };
        let ball = [RADIUS, rubber.density * 4.2 * RADIUS.powi(3)];
        Ok(Self {
            law: ContactLaw::between(&rubber, ball, ball),
            overlap: 0.0,
            shift: 0.0,
            slide: 0.0,
        })
    }

    /// Goes to an overlap and a shift in small steps. Returns the normal force, the sideways force,
    /// how far the sideways spring is stretched, and 1 if the contact slips or 0 if it sticks.
    #[wasm_bindgen(js_name = moveTo)]
    pub fn move_to(&mut self, overlap: f64, shift: f64) -> Result<Vec<f64>, String> {
        const STEPS: usize = 64;
        // So slow that the damping does nothing.
        const TIME: f64 = 1e3;
        if !(0.0..=RADIUS).contains(&overlap) || !shift.is_finite() {
            return Err("the two grains cannot be there".into());
        }
        let step = (shift - self.shift) / STEPS as f64;
        let deeper = (overlap - self.overlap) / STEPS as f64;
        let mut touch = Default::default();
        for i in 1..=STEPS {
            let overlap = self.overlap + i as f64 * deeper;
            if overlap > 1e-12 {
                let slide = &mut self.slide;
                touch = self.law.force(overlap, 0.0, slide, step / TIME, TIME);
            } else {
                (touch, self.slide) = (Default::default(), 0.0);
            }
        }
        (self.overlap, self.shift) = (overlap, shift);
        let slips = f64::from(u8::from(touch.slips));
        Ok(vec![touch.normal, touch.sideways, self.slide, slips])
    }

    /// The normal force at `count` + 1 overlaps from 0 to `most`.
    pub fn curve(&self, most: f64, count: usize) -> Vec<f64> {
        let count = count.clamp(1, 1000);
        let force = |i: usize| match most * i as f64 / count as f64 {
            overlap if overlap > 0.0 => self.law.force(overlap, 0.0, &mut 0.0, 0.0, 1.0).normal,
            _ => 0.0,
        };
        (0..=count).map(force).collect()
    }
}
