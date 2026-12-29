//! WASM bindings for the side-by-side PBD vs XPBD hanging-chain simulation.

use algorithms::simulation::pbd::PbdComparison;
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Side-by-side PBD vs XPBD chain simulation wrapper.
#[wasm_bindgen]
pub struct PbdLab {
    sim: PbdComparison,
}

#[wasm_bindgen]
impl PbdLab {
    /// Creates two identical hanging chains with `nodes` vertices.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(nodes: usize) -> Self {
        Self {
            sim: PbdComparison::new(nodes),
        }
    }

    /// Updates iteration count, timestep, PBD stiffness, and XPBD compliance.
    #[wasm_bindgen(js_name = setParams)]
    pub fn set_params(&mut self, iterations: usize, dt: f64, stiffness: f64, compliance: f64) {
        self.sim.set_params(iterations, dt, stiffness, compliance);
    }

    /// Resets both chains to horizontal rest.
    pub fn reset(&mut self) {
        self.sim.reset();
    }

    /// Pokes both chain tips with an identical sideways impulse.
    pub fn poke(&mut self) {
        self.sim.poke();
    }

    /// Advances both chains by one step.
    pub fn step(&mut self) {
        self.sim.step();
    }

    /// Returns node coordinates and stretch/sag metrics for both chains as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(2048);
        let _ = write!(
            out,
            "{{\"pbd_stretch\":{:.2},\"xpbd_stretch\":{:.2},\"pbd_sag\":{:.3},\"xpbd_sag\":{:.3},\"pbd\":[",
            self.sim.stretch_pct(false),
            self.sim.stretch_pct(true),
            self.sim.tip_sag(false),
            self.sim.tip_sag(true)
        );
        for (i, n) in self.sim.pbd.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", n.pos[0], n.pos[1]);
        }
        out.push_str("],\"xpbd\":[");
        for (i, n) in self.sim.xpbd.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", n.pos[0], n.pos[1]);
        }
        out.push_str("]}");
        out
    }
}
