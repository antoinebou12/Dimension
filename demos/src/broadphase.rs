//! Bindings of `BvhTree::trace`: how a query walks through a bounding volume hierarchy.

use crate::vector;
use collision::wasm::Bvh;
use collision::{Aabb, BvhVisit, ray_aabb};
use wasm_bindgen::prelude::*;

/// Outcome of testing a node: its box was missed and the whole subtree is skipped.
pub const SKIPPED: u32 = 0;
/// The box of an inner node was hit, so its children are next.
pub const ENTERED: u32 = 1;
/// The box of a leaf was hit, so its items are tested.
pub const LEAF: u32 = 2;

fn walk(bvh: &Bvh, hit: impl FnMut(&Aabb) -> bool) -> Vec<u32> {
    let numbers = |(node, visit)| {
        let outcome = match visit {
            BvhVisit::Skipped => SKIPPED,
            BvhVisit::Entered => ENTERED,
            BvhVisit::Leaf => LEAF,
        };
        [node as u32, outcome]
    };
    let visits = bvh.tree().trace(hit).into_iter();
    visits.flat_map(numbers).collect()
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
