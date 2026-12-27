//! Bindings of `algorithms::mechanics::dem_3d` for the page about grains in 3D.

use algorithms::mechanics::dem::{ContactLaw, Hopper, Impossible, Material, RADIUS};
use algorithms::mechanics::dem_3d::{
    Ball, Grains, Hourglass, Memory, Motion, Pile, Shaker, Shape, touch,
};
use wasm_bindgen::prelude::*;

/// More grains than this take too long for a picture.
const MOST: usize = 2000;

fn text(error: Impossible) -> String {
    error.to_string()
}

fn check(name: &str, value: f64, most: f64) -> Result<f64, String> {
    if (0.0..=most).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "the {name} must be from 0 to {most}, but it is {value}"
        ))
    }
}

fn check_count(count: usize) -> Result<usize, String> {
    if count > MOST {
        return Err(format!("{count} grains are too many"));
    }
    Ok(count)
}

/// Center, radius, and the direction of a mark on the surface, seven numbers for each ball.
fn balls(grains: &Grains) -> Vec<f32> {
    let one = |ball: &Ball| {
        let [w, x, y, z] = ball.turn;
        // The first axis of the ball, turned with it.
        let mark = [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        ];
        let [a, b, c] = ball.place;
        [a, b, c, ball.radius, mark[0], mark[1], mark[2]].map(|v| v as f32)
    };
    grains.balls.iter().flat_map(one).collect()
}

/// Both ends of each round wall: distance from the axis and height, four numbers each.
fn walls(grains: &Grains) -> Vec<f64> {
    let ends = grains.walls.iter().filter_map(|wall| match wall.shape {
        Shape::Round { from, to, .. } => Some([from[0], from[1], to[0], to[1]]),
        Shape::Flat { .. } => None,
    });
    ends.flatten().collect()
}

/// Force that presses on each ball, as a multiple of the average weight.
fn loads(grains: &Grains) -> Vec<f32> {
    let masses = grains.masses();
    let weight = 9.81 * masses.iter().sum::<f64>() / masses.len() as f64;
    let loads = grains.loads();
    loads.iter().map(|load| (load / weight) as f32).collect()
}

/// A heap that grains form when the tube around them is lifted.
#[wasm_bindgen]
pub struct DemPile {
    pile: Pile,
}

#[wasm_bindgen]
impl DemPile {
    /// `rolling` is how much the grains resist rolling. The same seed gives the same grains.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, friction: f64, rolling: f64, seed: u32) -> Result<DemPile, String> {
        let count = check_count(count)?;
        let friction = check("friction", friction, 2.0)?;
        let rolling = check("resistance against rolling", rolling, 2.0)?;
        let pile = Pile::new(count, friction, rolling, seed.into()).map_err(text)?;
        Ok(Self { pile })
    }

    /// Starts to pull the tube up.
    pub fn lift(&mut self) {
        self.pile.lift();
    }

    /// Moves everything by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.pile.advance(time.min(0.1));
        }
    }

    /// Seven numbers for each ball: center, radius, and the direction of a mark.
    pub fn balls(&self) -> Vec<f32> {
        balls(&self.pile.inside)
    }

    /// Force that presses on each ball, as a multiple of the average weight.
    pub fn loads(&self) -> Vec<f32> {
        loads(&self.pile.inside)
    }

    /// Four numbers for each wall: distance from the axis and height of both ends.
    pub fn walls(&self) -> Vec<f64> {
        walls(&self.pile.inside)
    }

    /// How high the lower end of the tube is.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.pile.height()
    }

    /// Points on the surface of the heap: distance from the axis and height.
    pub fn surface(&self) -> Vec<f64> {
        self.pile.surface().into_flattened()
    }

    /// The line through them: its angle in radians, and its height at the axis.
    pub fn slope(&self) -> Vec<f64> {
        self.pile.slope().to_vec()
    }

    /// Length of a step in seconds.
    #[wasm_bindgen(getter, js_name = timeStep)]
    pub fn time_step(&self) -> f64 {
        self.pile.inside.time_step()
    }
}

/// An hourglass.
#[wasm_bindgen]
pub struct DemHourglass {
    glass: Hourglass,
}

#[wasm_bindgen]
impl DemHourglass {
    /// `opening` is the width of the neck in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(
        count: usize,
        opening: f64,
        friction: f64,
        seed: u32,
    ) -> Result<DemHourglass, String> {
        let count = check_count(count)?;
        let friction = check("friction", friction, 2.0)?;
        let glass = Hourglass::new(count, opening, friction, seed.into()).map_err(text)?;
        Ok(Self { glass })
    }

    /// Moves everything by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.glass.advance(time.min(0.1));
        }
    }

    /// Turns the glass over at once.
    #[wasm_bindgen(js_name = turnOver)]
    pub fn turn_over(&mut self) {
        self.glass.turn_over();
    }

    /// Seven numbers for each ball: center, radius, and the direction of a mark.
    pub fn balls(&self) -> Vec<f32> {
        balls(&self.glass.inside)
    }

    /// Force that presses on each ball, as a multiple of the average weight.
    pub fn loads(&self) -> Vec<f32> {
        loads(&self.glass.inside)
    }

    /// Four numbers for each wall: distance from the axis and height of both ends.
    pub fn walls(&self) -> Vec<f64> {
        walls(&self.glass.inside)
    }

    /// Seconds since it was turned over.
    #[wasm_bindgen(getter)]
    pub fn clock(&self) -> f64 {
        self.glass.clock()
    }

    /// Grains below the neck.
    #[wasm_bindgen(getter)]
    pub fn passed(&self) -> usize {
        self.glass.passed()
    }

    /// Grains per second that Beverloo's law predicts.
    #[wasm_bindgen(getter)]
    pub fn beverloo(&self) -> f64 {
        self.glass.beverloo()
    }
}

/// A shaken box with one large ball, which is the first one.
#[wasm_bindgen]
pub struct DemShaker {
    shaker: Shaker,
}

#[wasm_bindgen]
impl DemShaker {
    /// `size` is how many times larger the large ball is.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, size: f64, friction: f64, seed: u32) -> Result<DemShaker, String> {
        let count = check_count(count)?;
        let friction = check("friction", friction, 2.0)?;
        let shaker = Shaker::new(count, size, friction, seed.into()).map_err(text)?;
        Ok(Self { shaker })
    }

    /// Shakes with an acceleration of up to `strength` times gravity, `rate` times per second.
    pub fn shake(&mut self, strength: f64, rate: f64) {
        self.shaker.shake(strength, rate);
    }

    /// Moves everything by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.shaker.advance(time.min(0.1));
        }
    }

    /// Seven numbers for each ball: center, radius, and the direction of a mark.
    pub fn balls(&self) -> Vec<f32> {
        balls(&self.shaker.inside)
    }

    /// Four numbers for each wall: distance from the axis and height of both ends.
    pub fn walls(&self) -> Vec<f64> {
        walls(&self.shaker.inside)
    }

    /// How far the box is above its middle position.
    #[wasm_bindgen(getter)]
    pub fn shift(&self) -> f64 {
        self.shaker.shift()
    }

    /// Part of the small grains that is below the large ball.
    #[wasm_bindgen(getter)]
    pub fn risen(&self) -> f64 {
        self.shaker.risen()
    }
}

/// A grain on a plate that a hand presses down and shifts in both directions, very slowly.
#[wasm_bindgen]
pub struct DemTouch {
    law: ContactLaw,
    overlap: f64,
    shift: [f64; 2],
    memory: Memory,
}

#[wasm_bindgen]
impl DemTouch {
    #[wasm_bindgen(constructor)]
    pub fn new(friction: f64) -> Result<DemTouch, String> {
        let rubber = Material {
            friction: check("friction", friction, 2.0)?,
            ..Hopper::RUBBER
        };
        let ball = [RADIUS, rubber.density * 4.2 * RADIUS.powi(3)];
        Ok(Self {
            law: ContactLaw::with_wall(&rubber, ball),
            overlap: 0.0,
            shift: [0.0; 2],
            memory: Memory::default(),
        })
    }

    /// Goes to an overlap and a shift in small steps. Returns the normal force, both parts of the
    /// sideways force on the grain, 1 if the contact slips or 0 if it sticks, and both parts of how
    /// far the sideways spring is stretched.
    #[wasm_bindgen(js_name = moveTo)]
    pub fn move_to(&mut self, overlap: f64, x: f64, z: f64) -> Result<Vec<f64>, String> {
        const STEPS: usize = 32;
        // So slow that the damping does nothing.
        const TIME: f64 = 1e3;
        if !(0.0..=RADIUS).contains(&overlap) || !x.is_finite() || !z.is_finite() {
            return Err("the grain cannot be there".into());
        }
        let step = [x - self.shift[0], z - self.shift[1]].map(|v| v / STEPS as f64 / TIME);
        let deeper = (overlap - self.overlap) / STEPS as f64;
        let motion = Motion {
            slip: [step[0], 0.0, step[1]],
            ..Motion::default()
        };
        let mut found = Default::default();
        for i in 1..=STEPS {
            let overlap = self.overlap + i as f64 * deeper;
            if overlap > 1e-12 {
                let up = [0.0, 1.0, 0.0];
                found = touch(&self.law, overlap, up, motion, 0.0, &mut self.memory, TIME);
            } else {
                (found, self.memory) = Default::default();
            }
        }
        (self.overlap, self.shift) = (overlap, [x, z]);
        let slips = f64::from(u8::from(found.slips));
        let [side, _, ahead] = found.sideways;
        let [x, _, z] = self.memory.slide;
        Ok(vec![found.normal, side, ahead, slips, x, z])
    }
}
