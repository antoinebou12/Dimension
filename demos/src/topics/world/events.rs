//! What happened in the last step, and questions about what is where.

use super::{V3, WorldLab, finite, shape, turn};
use collision::Motion;
use physics::{Filter, WorldShape};
use wasm_bindgen::prelude::*;

fn pairs(list: &[(usize, usize)]) -> Vec<u32> {
    list.iter()
        .flat_map(|&(a, b)| [a as u32, b as u32])
        .collect()
}

fn list(list: &[usize]) -> Vec<u32> {
    list.iter().map(|&i| i as u32).collect()
}

#[wasm_bindgen]
impl WorldLab {
    /// Turns a body into a sensor: things go through it, and it tells which.
    #[wasm_bindgen(js_name = makeSensor)]
    pub fn make_sensor(&mut self, body: usize) -> Result<(), String> {
        self.body(body)?.sensor = true;
        Ok(())
    }

    /// Two numbers for each event of a kind: `touched` and `parted` with two bodies, `entered` and
    /// `left` with a sensor and a body. One number for `slept`, `woke` and `moved`.
    pub fn events(&self, kind: &str) -> Result<Vec<u32>, String> {
        let e = &self.world.events;
        Ok(match kind {
            "touched" => pairs(&e.touched),
            "parted" => pairs(&e.parted),
            "entered" => pairs(&e.entered),
            "left" => pairs(&e.left),
            "slept" => list(&e.slept),
            "woke" => list(&e.woke),
            "moved" => list(&e.moved),
            _ => return Err(format!("unknown event {kind}")),
        })
    }

    /// Hits that were faster than 1 m/s, seven numbers each: both bodies, the place, the speed and
    /// the push in N·s.
    pub fn hits(&self) -> Vec<f32> {
        let hits = self.world.events.hits.iter();
        hits.flat_map(|h| {
            let [x, y, z] = h.point;
            [h.a as f32, h.b as f32, x, y, z, h.speed, h.impulse]
        })
        .collect()
    }

    /// Moves a shape through the world and returns where it first touches something: the body, the
    /// part of the way, the place and the normal. Nothing if the way is free. `spin` is the axis times
    /// the angle in radians. A shape with the name `ray` is a point.
    #[allow(clippy::too_many_arguments)]
    pub fn sweep(
        &self,
        kind: &str,
        size: &[f32],
        from: &[f32],
        turned: &[f32],
        way: &[f32],
        spin: &[f32],
    ) -> Result<Vec<f32>, String> {
        let [from, way, spin]: [V3; 3] = [
            finite("a place", from)?,
            finite("a way", way)?,
            finite("a spin", spin)?,
        ];
        let filter = Filter::default();
        let hit = if kind == "ray" {
            self.world.ray_cast(from, way, filter)
        } else {
            let shape = WorldShape::new(&shape(kind, size)?, from, &turn(turned)?);
            let motion = Motion {
                slide: way,
                turn: spin,
                center: from,
            };
            self.world.sweep(&shape, &motion, filter)
        };
        Ok(hit.map_or_else(Vec::new, |h| {
            let mut out = vec![h.body as f32, h.fraction];
            out.extend(h.point);
            out.extend(h.normal);
            out
        }))
    }

    /// Bodies that a shape at a place would touch.
    pub fn overlaps(
        &self,
        kind: &str,
        size: &[f32],
        place: &[f32],
        turned: &[f32],
    ) -> Result<Vec<u32>, String> {
        let place = finite("a place", place)?;
        let shape = WorldShape::new(&shape(kind, size)?, place, &turn(turned)?);
        Ok(list(&self.world.overlap(&shape, Filter::default())))
    }
}
