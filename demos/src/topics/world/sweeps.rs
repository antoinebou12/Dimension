//! The steps of a sweep, one by one.

use super::{V3, finite, shape, turn};
use collision::{CastHit, Motion, Patch, Support, sweep_steps};
use physics::WorldShape;
use wasm_bindgen::prelude::*;

/// A shape that moves and one that stands still.
#[wasm_bindgen]
pub struct Sweep {
    moving: WorldShape,
    target: WorldShape,
    motion: Motion,
}

#[wasm_bindgen]
impl Sweep {
    /// `kinds`, `sizes` and the places are those of the moving shape and of the other one. See
    /// `addBody` of the world for the names and the sizes.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: &str,
        size: &[f32],
        from: &[f32],
        turned: &[f32],
        way: &[f32],
        spin: &[f32],
        target_kind: &str,
        target_size: &[f32],
        target_at: &[f32],
    ) -> Result<Self, String> {
        let from: V3 = finite("a place", from)?;
        let still = [1.0, 0.0, 0.0, 0.0];
        let target_at = finite("a place", target_at)?;
        Ok(Self {
            moving: WorldShape::new(&shape(kind, size)?, from, &turn(turned)?),
            target: WorldShape::new(&shape(target_kind, target_size)?, target_at, &still),
            motion: Motion {
                slide: finite("a way", way)?,
                turn: finite("a spin", spin)?,
                center: from,
            },
        })
    }

    fn run(&self, motion: &Motion, moving: &WorldShape) -> (Vec<f32>, Option<CastHit>) {
        let (Some(a), Some(b)) = (moving.convex(), self.target.convex()) else {
            return (Vec::new(), None);
        };
        let mut out = Vec::new();
        let hit = sweep_steps(&a, motion, &b, &mut |s| {
            out.extend([s.fraction, s.gap, s.speed]);
            out.extend(s.on_a);
            out.extend(s.on_b);
        });
        (out, hit)
    }

    /// Nine numbers for each step: the part of the motion, the gap, how much of it the whole motion
    /// could close at most, and the closest points of the moving shape and of the other one.
    pub fn steps(&self) -> Vec<f32> {
        self.run(&self.motion, &self.moving).0
    }

    /// The part of the motion, the place and the normal of the first touch, or nothing.
    pub fn hit(&self) -> Vec<f32> {
        let hit = self.run(&self.motion, &self.moving).1;
        hit.map_or_else(Vec::new, |h| {
            [&[h.fraction][..], &h.point, &h.normal].concat()
        })
    }

    /// The gap at evenly spaced parts of the motion, 0 where the shapes overlap.
    pub fn gaps(&self, count: usize) -> Vec<f32> {
        let count = count.clamp(2, 10_000);
        let at = |i: usize| self.gap(i as f32 / (count - 1) as f32);
        (0..count).map(at).collect()
    }
}

/// The moving shape after a part of its motion.
struct Placed<'a> {
    shape: &'a dyn Patch,
    motion: &'a Motion,
    fraction: f32,
}

impl Support for Placed<'_> {
    fn support(&self, dir: V3) -> V3 {
        // Turning the direction back is the same as turning the shape.
        let back = Motion {
            turn: self.motion.turn.map(|x| -x),
            ..Motion::default()
        };
        let local = self.shape.support(back.place(dir, self.fraction));
        self.motion.place(local, self.fraction)
    }

    fn margin(&self) -> f32 {
        self.shape.margin()
    }
}

impl Sweep {
    /// The first step of any sweep measures the gap at its start.
    fn gap(&self, fraction: f32) -> f32 {
        let (Some(shape), Some(target)) = (self.moving.convex(), self.target.convex()) else {
            return 0.0;
        };
        let placed = Placed {
            shape,
            motion: &self.motion,
            fraction,
        };
        let mut gap = None;
        let creep = Motion::slide([1e-3, 0.0, 0.0]);
        sweep_steps(&placed, &creep, &target, &mut |s| {
            gap.get_or_insert(s.gap);
        });
        gap.unwrap_or(0.0)
    }
}
