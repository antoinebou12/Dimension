//! A rope that feels itself, and the pairs of pieces that it looks at.

use super::{check, check_index};
use algorithms::simulation::rope::{Hand, Rope, loose_knot};
use wasm_bindgen::prelude::*;

/// Points of a loose overhand knot, three numbers for each. See `algorithms::simulation::rope`.
#[wasm_bindgen(js_name = looseKnot)]
pub fn knot(piece: f64, scale: f64, height: f64, tail: f64) -> Result<Vec<f64>, String> {
    check("the length of a piece", piece, 1e-3..=1.0)?;
    check("the size", scale, 1e-3..=1.0)?;
    check("the tail", tail, 0.0..=100.0 * piece)?;
    Ok(loose_knot(piece, scale, height, tail).concat())
}

/// A rope.
#[wasm_bindgen]
pub struct RopeLab {
    rope: Rope,
}

#[wasm_bindgen]
impl RopeLab {
    /// A rope through points with the same distance to each other, three numbers for each.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64], radius: f64, mass: f64) -> Result<RopeLab, String> {
        check("the number of points", points.len() as f64 / 3.0, 2.0..=2e3)?;
        check("the radius", radius, 1e-4..=10.0)?;
        check("the mass", mass, 1e-6..=1e6)?;
        let points = points.as_chunks().0.to_vec();
        Ok(Self {
            rope: Rope::new(points, radius, mass),
        })
    }

    /// Whether the rope feels itself, and how well its surface grips.
    #[wasm_bindgen(js_name = setSurface)]
    pub fn set_surface(&mut self, self_collision: bool, friction: f64) {
        self.rope.self_collision = self_collision;
        self.rope.friction = friction.max(0.0);
    }

    /// Small steps in one step, the drag of the air, and the stiffness against bending.
    #[wasm_bindgen(js_name = setSteps)]
    pub fn set_steps(&mut self, substeps: usize, drag: f64, stiffness: f64) {
        self.rope.substeps = substeps.clamp(1, 1000);
        self.rope.drag = drag.max(0.0);
        self.rope.stiffness = stiffness.max(0.0);
    }

    /// Acceleration downwards, and the height of the floor. Without a number there is no floor.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gravity: f64, floor: Option<f64>) {
        self.rope.gravity = [0.0, -gravity, 0.0];
        self.rope.floor = floor;
    }

    /// Pulls a point to a place with a largest force, also if another hand holds it. A strength of
    /// 0 lets go.
    pub fn pull(&mut self, point: usize, target: &[f64], strength: f64) -> Result<(), String> {
        check_index("point", point, self.rope.points.len())?;
        let target = target.try_into().map_err(|_| "a place has 3 numbers")?;
        self.rope.hands.retain(|hand| hand.point != point);
        if strength > 0.0 {
            self.rope.hands.push(Hand {
                point,
                target,
                strength,
            });
        }
        Ok(())
    }

    /// Moves everything.
    pub fn step(&mut self, time: f64) {
        self.rope.step(time);
    }

    /// Three numbers for each point.
    pub fn points(&self) -> Vec<f64> {
        self.rope.points.concat()
    }

    /// Sets how fast each point moves, three numbers for each.
    #[wasm_bindgen(js_name = setVelocities)]
    pub fn set_velocities(&mut self, velocities: &[f64]) {
        let given = velocities.as_chunks().0;
        for (v, new) in self.rope.velocities.iter_mut().zip(given) {
            *v = *new;
        }
    }

    /// The pairs of pieces that touched in the last small step.
    pub fn contacts(&self) -> Vec<u32> {
        flat(&self.rope.contacts)
    }

    /// All pairs of pieces that are close enough to touch, with the neighbors along the rope.
    #[wasm_bindgen(js_name = nearPairs)]
    pub fn near_pairs(&mut self) -> Vec<u32> {
        flat(&self.rope.near_pairs())
    }

    /// Whether two pieces are so near along the rope that they always overlap.
    #[wasm_bindgen(js_name = areNeighbors)]
    pub fn are_neighbors(&self, a: usize, b: usize) -> bool {
        self.rope.are_neighbors([a, b])
    }

    /// The nearest places on two pieces, three numbers for each.
    pub fn closest(&self, a: usize, b: usize) -> Result<Vec<f64>, String> {
        for piece in [a, b] {
            check_index("piece", piece, self.rope.points.len() - 1)?;
        }
        Ok(self.rope.closest([a, b]).places.concat())
    }

    /// The distance between both ends, divided by the length of the rope.
    pub fn span(&self) -> f64 {
        self.rope.span() / self.rope.full_length()
    }

    /// How deep the worst piece is inside of another one.
    #[wasm_bindgen(js_name = deepestOverlap)]
    pub fn deepest_overlap(&self) -> f64 {
        self.rope.deepest_overlap()
    }
}

fn flat(pairs: &[[usize; 2]]) -> Vec<u32> {
    pairs.iter().flatten().map(|i| *i as u32).collect()
}
