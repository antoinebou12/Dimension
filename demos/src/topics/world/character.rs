//! A character that walks through the world: with sweeps, or as a body.

use super::{WorldLab, finite};
use physics::{BodyCharacter, Bump, Character, Footing};
use wasm_bindgen::prelude::*;

pub enum Walker {
    Sweeps(Box<Character>),
    Body(BodyCharacter),
}

const RADIUS: f32 = 0.3;
const HALF: f32 = 0.6;

fn numbers(bumps: &[Bump]) -> Vec<f32> {
    let flat = bumps.iter().map(|b| [b.at, b.point, b.normal].concat());
    flat.flatten().collect()
}

#[wasm_bindgen]
impl WorldLab {
    /// Adds a character of 75 kg and 1.8 m. As a `body`, it is a part of the simulation. If not, it
    /// only looks for things in its way, and has no body.
    #[wasm_bindgen(js_name = addWalker)]
    pub fn add_walker(&mut self, place: &[f32], body: bool) -> Result<(), String> {
        let place = finite("a place", place)?;
        self.walker = Some(if body {
            Walker::Body(BodyCharacter::new(
                &mut self.world,
                place,
                RADIUS,
                HALF,
                75.0,
            ))
        } else {
            Walker::Sweeps(Box::new(Character::new(place, RADIUS, HALF)))
        });
        Ok(())
    }

    /// The steepest ground in radians and the highest step in meters that it takes.
    #[wasm_bindgen(js_name = tuneWalker)]
    pub fn tune_walker(&mut self, slope: f32, step: f32) {
        match &mut self.walker {
            Some(Walker::Sweeps(w)) => (w.max_slope, w.step_height) = (slope, step.max(0.0)),
            Some(Walker::Body(w)) => w.max_slope = slope,
            None => {}
        }
    }

    /// Takes a step with the wanted speed. A `jump` above 0 is a speed upward.
    pub fn walk(&mut self, wish: &[f32], jump: f32, dt: f32) -> Result<(), String> {
        let wish = finite("a speed", wish)?;
        let jump = (jump > 0.0).then_some(jump);
        match &mut self.walker {
            Some(Walker::Sweeps(w)) => w.walk(&mut self.world, wish, jump, dt),
            Some(Walker::Body(w)) => w.walk(&mut self.world, wish, jump, dt),
            None => {}
        }
        Ok(())
    }

    /// 13 numbers: its middle, its speed, 0 in the air, 1 on ground to walk on or 2 on a slope that is
    /// too steep, then the normal of the ground and the place of its feet.
    pub fn walker(&self) -> Vec<f32> {
        let bodies = &self.world.state.rigid_bodies;
        let (at, v, ground) = match &self.walker {
            Some(Walker::Sweeps(w)) => (w.position, w.velocity, w.ground),
            Some(Walker::Body(w)) => (bodies[w.body].x, bodies[w.body].v, w.ground),
            None => return Vec::new(),
        };
        let state = |g: Footing| if g.walkable { 1.0 } else { 2.0 };
        let mut out = [at, v].concat();
        out.push(ground.map_or(0.0, state));
        out.extend(ground.map_or([0.0; 3], |g| g.normal));
        out.extend(ground.map_or(at, |g| g.point));
        out
    }

    /// What was in its way in the last step, nine numbers each: where the character was then, the
    /// place of touch, and the normal.
    #[wasm_bindgen(js_name = walkerBumps)]
    pub fn walker_bumps(&self) -> Vec<f32> {
        match &self.walker {
            Some(Walker::Sweeps(w)) => numbers(&w.bumps),
            _ => Vec::new(),
        }
    }

    /// Lets the character go a way in one single step, without gravity. Returns what was in its way
    /// like [`walker_bumps`](Self::walker_bumps), and at the end the place where it stops.
    pub fn slide(&mut self, from: &[f32], way: &[f32]) -> Result<Vec<f32>, String> {
        let (from, way) = (finite("a place", from)?, finite("a way", way)?);
        let mut walker = Character::new(from, RADIUS, HALF);
        (walker.velocity, walker.step_height, walker.strength) = (way, 0.0, 0.0);
        walker.travel(&mut self.world, false, 1.0);
        let mut out = numbers(&walker.bumps);
        out.extend(walker.position);
        Ok(out)
    }
}
