//! What a fluid particle sees: its kernel and its neighbors.

use physics::wasm::PhysicsWorld;
use wasm_bindgen::prelude::*;

/// Kernel of a fluid at `samples` distances from 0 to the kernel radius.
///
/// Three numbers per sample: distance, weight (share of the density) and push.
#[wasm_bindgen(js_name = fluidKernel)]
pub fn fluid_kernel(
    world: &PhysicsWorld,
    fluid: usize,
    samples: usize,
) -> Result<Vec<f32>, JsError> {
    let fluids = &world.inner().state.fluids;
    let fluid = fluids
        .get(fluid)
        .ok_or_else(|| JsError::new("no such fluid"))?;
    let step = fluid.kernel_radius() / samples.max(2).saturating_sub(1) as f32;
    let distances = (0..samples).map(|i| i as f32 * step);
    Ok(distances
        .flat_map(|r| {
            let (weight, push) = fluid.kernel(r);
            [r, weight, push]
        })
        .collect())
}

/// Particles inside the kernel of particle `index`: particle index, distance, weight.
#[wasm_bindgen(js_name = fluidNeighbors)]
pub fn fluid_neighbors(
    world: &PhysicsWorld,
    fluid: usize,
    index: usize,
) -> Result<Vec<f32>, JsError> {
    let state = &world.inner().state;
    let fluid = state
        .fluids
        .get(fluid)
        .filter(|f| f.range().contains(&index))
        .ok_or_else(|| JsError::new("no such fluid particle"))?;
    let center = state.particles[index].x;
    let radius = fluid.kernel_radius();
    let mut out = Vec::new();
    for i in fluid.range() {
        let x = state.particles[i].x;
        let r = (0..3)
            .map(|k| (x[k] - center[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        if r < radius {
            out.extend([i as f32, r, fluid.kernel(r).0]);
        }
    }
    Ok(out)
}
