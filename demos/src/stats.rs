//! How well a world satisfies its constraints.

use physics::wasm::PhysicsWorld;
use wasm_bindgen::prelude::*;

/// Largest gap between the two sides of a joint, in meters.
#[wasm_bindgen(js_name = jointError)]
#[must_use]
pub fn joint_error(world: &PhysicsWorld) -> f32 {
    world.inner().joint_error()
}

/// First stored column of each row in the factor of all joints.
#[wasm_bindgen(js_name = jointColumns)]
#[must_use]
pub fn joint_columns(world: &PhysicsWorld) -> Vec<u32> {
    let (left, _) = world.inner().joint_factor();
    left.iter().map(|&column| column as u32).collect()
}

/// The stored numbers of this factor, row by row up to the diagonal.
#[wasm_bindgen(js_name = jointFactor)]
#[must_use]
pub fn joint_factor(world: &PhysicsWorld) -> Vec<f32> {
    let (_, factor) = world.inner().joint_factor();
    factor.iter().map(|&x| x as f32).collect()
}

/// Deepest overlap between two rigid bodies that may collide, in meters.
#[wasm_bindgen]
#[must_use]
pub fn overlap(world: &PhysicsWorld) -> f32 {
    world.inner().deepest_overlap()
}
