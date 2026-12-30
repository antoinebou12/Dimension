//! How well a world satisfies its constraints.

use physics::wasm::PhysicsWorld;
use wasm_bindgen::prelude::*;

/// Largest gap between the two sides of a joint, in meters.
#[wasm_bindgen(js_name = jointError)]
#[must_use]
pub fn joint_error(world: &PhysicsWorld) -> f32 {
    world.inner().joint_error()
}

/// Deepest overlap between two rigid bodies that may collide, in meters.
#[wasm_bindgen]
#[must_use]
pub fn overlap(world: &PhysicsWorld) -> f32 {
    world.inner().deepest_overlap()
}
