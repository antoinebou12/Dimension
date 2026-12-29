//! WASM bindings for coupled wind tunnel (flag + blocks) and suction cup physics.

use algorithms::mechanics::wind_suction::{SuctionCupSim as CoreSuctionCupSim, WindWorld};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Coupled wind tunnel simulation with a flag ribbon and three rigid blocks.
#[wasm_bindgen]
pub struct WindLab {
    world: WindWorld,
}

#[wasm_bindgen]
impl WindLab {
    /// Creates a new wind tunnel scene.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            world: WindWorld::new(),
        }
    }

    /// Sets mean wind speed (m/s) and gust amplitude (m/s).
    #[wasm_bindgen(js_name = setWind)]
    pub fn set_wind(&mut self, speed: f64, gust: f64) {
        self.world.wind_speed = speed.clamp(0.0, 25.0);
        self.world.gustiness = gust.clamp(0.0, 10.0);
    }

    /// Resets flag and blocks.
    pub fn reset(&mut self) {
        self.world.reset();
    }

    /// Advances the wind tunnel by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.world.step(dt);
    }

    /// Returns flag nodes, block poses, and sampled wind arrows as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(4096);
        let _ = write!(
            out,
            "{{\"reach\":{:.2},\"wind\":{:.1},\"gust\":{:.1},\"flag\":[",
            self.world.flag_reach(),
            self.world.wind_speed,
            self.world.gustiness
        );
        for (i, n) in self.world.flag.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", n.pos[0], n.pos[1]);
        }
        out.push_str("],\"blocks\":[");
        for (i, b) in self.world.blocks.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"x\":{:.3},\"y\":{:.3},\"hx\":{:.3},\"hy\":{:.3},\"m\":{:.2},\"label\":\"{}\"}}",
                b.pos[0], b.pos[1], b.half[0], b.half[1], b.mass, b.label
            );
        }
        out.push_str("],\"arrows\":[");
        let mut first = true;
        for gy in [0.9, 1.8, 2.7] {
            for gx in [-2.8, -1.4, 0.0, 1.4, 2.8] {
                if !first {
                    out.push(',');
                }
                first = false;
                let w = self.world.sample_wind(gx, gy);
                let _ = write!(out, "[{gx:.1},{gy:.1},{:.2},{:.2}]", w[0], w[1]);
            }
        }
        out.push_str("]}");
        out
    }
}

impl Default for WindLab {
    fn default() -> Self {
        Self::new()
    }
}

/// Interactive elastomeric suction cup simulation wrapper.
#[wasm_bindgen]
pub struct SuctionCupLab {
    sim: CoreSuctionCupSim,
}

#[wasm_bindgen]
impl SuctionCupLab {
    /// Creates a standard 4 cm radius silicone suction cup.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            sim: CoreSuctionCupSim::new(),
        }
    }

    /// Sets pull force (N), peel angle (deg), cup radius (cm), and vacuum seal fraction (0..1).
    #[wasm_bindgen(js_name = setParams)]
    pub fn set_params(&mut self, pull_n: f64, peel_deg: f64, radius_cm: f64, vacuum: f64) {
        self.sim.pull_force = pull_n.clamp(0.0, 600.0);
        self.sim.peel_angle_deg = peel_deg.clamp(0.0, 90.0);
        self.sim.radius = (radius_cm * 0.01).clamp(0.015, 0.12);
        self.sim.vacuum_seal = vacuum.clamp(0.0, 0.99);
    }

    /// Re-attaches and re-seals the suction cup against the glass wall.
    pub fn reattach(&mut self) {
        self.sim.reattach();
    }

    /// Steps the cup dome stretch and returns telemetry as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&mut self) -> String {
        let s = self.sim.step();
        format!(
            "{{\"attached\":{},\"stretch\":{:.3},\"delta_p_kpa\":{:.1},\"hold_n\":{:.1},\"cap_n\":{:.1},\"normal_n\":{:.1},\"shear_n\":{:.1},\"integrity\":{:.3},\"angle_deg\":{:.1},\"radius_cm\":{:.1}}}",
            s.attached,
            self.sim.stretch,
            s.delta_p_kpa,
            s.hold_force_n,
            s.effective_capacity_n,
            s.normal_pull_n,
            s.shear_pull_n,
            s.seal_integrity,
            self.sim.peel_angle_deg,
            self.sim.radius * 100.0
        )
    }
}

impl Default for SuctionCupLab {
    fn default() -> Self {
        Self::new()
    }
}
