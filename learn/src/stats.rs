//! How well a world satisfies its constraints.

use physics::PhysicsState;
use physics::pipeline::collide;
use physics::wasm::PhysicsWorld;
use wasm_bindgen::prelude::*;

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// Largest gap between the two sides of a joint, in meters.
#[wasm_bindgen(js_name = jointError)]
#[must_use]
pub fn joint_error(world: &PhysicsWorld) -> f32 {
    let world = world.inner();
    let bodies = &world.state.rigid_bodies;
    let gap =
        |a: usize, b: usize, r_a, r_b| distance(bodies[a].to_world(r_a), bodies[b].to_world(r_b));
    let balls = world.integrator.positional_constraints.iter();
    let hinges = world.integrator.revolute_constraints.iter();
    balls
        .map(|j| gap(j.body_a, j.body_b, j.r_a, j.r_b))
        .chain(hinges.map(|j| gap(j.body_a, j.body_b, j.r_a, j.r_b)))
        .fold(0.0, f32::max)
}

/// Deepest overlap between two rigid bodies that may collide, in meters.
#[wasm_bindgen]
#[must_use]
pub fn overlap(world: &PhysicsWorld) -> f32 {
    let world = world.inner();
    let state: &PhysicsState = &world.state;
    let pairs = world.pipeline.candidate_pairs().iter();
    pairs
        .filter_map(|&(a, b)| {
            let [a, b] = [a, b].map(|i| state.rigid_bodies[i].world_shape());
            collide(&a, &b, 0.0).map(|m| m.depth())
        })
        .fold(0.0, f32::max)
}
