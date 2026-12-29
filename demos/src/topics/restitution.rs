//! WASM bindings for Newton restitution and paintable spatial restitution maps.

use algorithms::mechanics::restitution::{
    RestitutionMap, RestitutionWorld as CoreRestitutionWorld, theoretical_heights,
};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Interactive arena of bouncing balls over a paintable spatial restitution map.
#[wasm_bindgen]
pub struct RestitutionSim {
    world: CoreRestitutionWorld,
}

#[wasm_bindgen]
impl RestitutionSim {
    /// Creates a new simulation initialized with a named preset map.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(preset: &str) -> Self {
        Self {
            world: CoreRestitutionWorld::new(preset),
        }
    }

    /// Loads a new preset map and drops a fresh row of balls.
    #[wasm_bindgen(js_name = setPreset)]
    pub fn set_preset(&mut self, preset: &str) {
        self.world.map = RestitutionMap::new_preset(preset, 64, 1);
        self.world.drop_row();
    }

    /// Resets the four balls to their starting drop height.
    #[wasm_bindgen(js_name = dropRow)]
    pub fn drop_row(&mut self) {
        self.world.drop_row();
    }

    /// Paints a brush of restitution `e` onto the floor at normalized coordinate `u in [0, 1]`.
    pub fn paint(&mut self, u: f64, e: f64) {
        self.world.map.paint(u, 0.5, 0.055, e);
    }

    /// Spawns a ball at `(x, y)` with velocity `(vx, vy)`.
    pub fn launch(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        self.world.launch_ball(x, y, vx, vy);
    }

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.world.step(dt);
    }

    /// Returns the floor restitution map, balls, and analytic peak predictions as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(4096);
        let _ = write!(
            out,
            "{{\"width\":{:.2},\"height\":{:.2},\"map\":[",
            self.world.width, self.world.height
        );
        for (i, v) in self.world.map.values.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{v:.3}");
        }
        out.push_str("],\"balls\":[");
        for (i, b) in self.world.balls.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"x\":{:.3},\"y\":{:.3},\"r\":{:.3},\"e\":{:.2},\"bounces\":{},\"energy\":{:.3},\"trail\":[",
                b.pos[0], b.pos[1], b.radius, b.last_e, b.bounces, b.energy_ratio
            );
            for (j, p) in b.trail.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
            }
            out.push_str("]}");
        }
        out.push_str("],\"theory\":[");
        let preds = theoretical_heights(3.18, 0.78, 6);
        for (i, h) in preds.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "{h:.3}");
        }
        out.push_str("]}");
        out
    }
}
