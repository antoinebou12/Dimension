//! WASM bindings for the hierarchical multigrid spatial-hash broadphase demo.

use algorithms::structures::multigrid_broadphase::MultigridArena;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Interactive mixed-size broadphase arena comparing multigrid hashing against BVH and brute force.
#[wasm_bindgen]
pub struct MultigridLab {
    arena: MultigridArena,
}

#[wasm_bindgen]
impl MultigridLab {
    /// Creates a preset arena (`"mixed-sizes"`, `"uniform"`, or `"clusters"`).
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(preset: &str) -> Self {
        Self {
            arena: MultigridArena::preset(preset),
        }
    }

    /// Loads a different preset distribution.
    #[wasm_bindgen(js_name = setPreset)]
    pub fn set_preset(&mut self, preset: &str) {
        self.arena = MultigridArena::preset(preset);
    }

    /// Steps box motion by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.arena.step(dt);
    }

    /// Returns boxes, overlapping pairs, and probe/visit/brute counters as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let rep = self.arena.evaluate();
        let mut out = String::with_capacity(4096);
        let _ = write!(
            out,
            "{{\"base_cell\":{:.2},\"mg_probes\":{},\"bvh_visits\":{},\"brute_checks\":{},\"exact\":{},\"pairs\":[",
            self.arena.base_cell,
            rep.multigrid_probes,
            rep.bvh_visits,
            rep.brute_checks,
            rep.exact_match
        );
        for (i, &(a, b)) in rep.pairs.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{a},{b}]");
        }
        out.push_str("],\"boxes\":[");
        for (i, b) in self.arena.boxes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"x\":{:.3},\"y\":{:.3},\"hx\":{:.3},\"hy\":{:.3},\"lvl\":{}}}",
                b.pos[0], b.pos[1], b.half[0], b.half[1], b.level
            );
        }
        out.push_str("]}");
        out
    }
}
