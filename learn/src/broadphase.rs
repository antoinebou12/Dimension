//! How a query walks through a bounding volume hierarchy.

use crate::vector;
use collision::wasm::Bvh;
use collision::{Aabb, ray_aabb};
use wasm_bindgen::prelude::*;

/// Outcome of testing a node: its box was missed and the whole subtree is skipped.
pub const SKIPPED: u32 = 0;
/// The box of an inner node was hit, so its children are next.
pub const ENTERED: u32 = 1;
/// The box of a leaf was hit, so its items are tested.
pub const LEAF: u32 = 2;

fn walk(bvh: &Bvh, mut hit: impl FnMut(&Aabb) -> bool) -> Vec<u32> {
    let nodes = bvh.tree().nodes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(node) = nodes.get(i) {
        let outcome = match (hit(&node.bounds), node.is_leaf()) {
            (false, _) => SKIPPED,
            (true, false) => ENTERED,
            (true, true) => LEAF,
        };
        out.extend([i as u32, outcome]);
        i = if outcome == SKIPPED {
            node.skip as usize
        } else {
            i + 1
        };
    }
    out
}

/// Nodes that a box query tests, in order: node index and outcome (0 skipped, 1 entered, 2 leaf).
#[wasm_bindgen(js_name = traceBoxQuery)]
pub fn trace_box_query(bvh: &Bvh, min: &[f32], max: &[f32]) -> Result<Vec<u32>, JsError> {
    let query = Aabb::new(vector("min", min)?, vector("max", max)?);
    Ok(walk(bvh, |b| b.intersects(&query)))
}

/// Nodes that a ray query tests, in order: node index and outcome (0 skipped, 1 entered, 2 leaf).
#[wasm_bindgen(js_name = traceRayQuery)]
pub fn trace_ray_query(bvh: &Bvh, origin: &[f32], direction: &[f32]) -> Result<Vec<u32>, JsError> {
    let (o, d) = (vector("origin", origin)?, vector("direction", direction)?);
    Ok(walk(bvh, |b| ray_aabb(&o, &d, b).is_some()))
}
