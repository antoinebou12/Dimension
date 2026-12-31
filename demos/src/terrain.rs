//! Which part of a terrain a body is checked against.

use physics::CollisionShape;
use physics::wasm::PhysicsWorld;
use wasm_bindgen::prelude::*;

/// Six numbers for the box around `body`, then column and row of each cell of the terrain below it.
///
/// The terrain has to be the body `ground`, at the origin and not turned.
#[wasm_bindgen(js_name = terrainCells)]
pub fn terrain_cells(
    world: &PhysicsWorld,
    body: usize,
    ground: usize,
) -> Result<Vec<f32>, JsError> {
    let bodies = &world.inner().state.rigid_bodies;
    let field = bodies.get(ground).and_then(|b| match &b.shape {
        CollisionShape::HeightField(field) => Some(field),
        _ => None,
    });
    let field = field.ok_or_else(|| JsError::new("this body is not a terrain"))?;
    let bounds = bodies.get(body).and_then(|b| b.world_shape().aabb());
    let bounds = bounds.ok_or_else(|| JsError::new("no such body with a box around it"))?;
    let cells = field.cells(&bounds).flatten().map(|k| k as f32);
    Ok(bounds
        .min
        .into_iter()
        .chain(bounds.max)
        .chain(cells)
        .collect())
}
