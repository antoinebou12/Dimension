//! Bindings of `algorithms::mechanics::fracture` for the fracture & shear page.

use algorithms::mechanics::fracture::{FractureWorld, LoadMode, fracture_criterion};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn parse_mode(name: &str) -> Result<LoadMode, String> {
    match name {
        "impact" => Ok(LoadMode::ImpactDrop),
        "shear" => Ok(LoadMode::SidewaysShear),
        "bend" => Ok(LoadMode::ThreePointBend),
        "pull" => Ok(LoadMode::TensilePull),
        "notched" => Ok(LoadMode::NotchedPlate),
        "shatter" => Ok(LoadMode::ShatterDrop),
        _ => Err(format!("unknown load mode: {name}")),
    }
}

/// Interactive 2D cohesive-bond fracture simulator.
#[wasm_bindgen]
pub struct FractureSim {
    world: FractureWorld,
}

#[wasm_bindgen]
impl FractureSim {
    /// Creates a new fracture world for `mode` and `ductility` (`0` brittle .. `1` ductile).
    ///
    /// # Errors
    ///
    /// Returns an error if the load mode name is unknown.
    #[wasm_bindgen(constructor)]
    pub fn new(mode: &str, ductility: f64) -> Result<Self, String> {
        Ok(Self {
            world: FractureWorld::new(parse_mode(mode)?, ductility),
        })
    }

    /// Updates bond strength threshold.
    #[wasm_bindgen(js_name = setStrength)]
    pub fn set_strength(&mut self, value: f64) {
        self.world.strength = value.clamp(0.05, 0.45);
    }

    /// Updates ductility (`0` brittle .. `1` ductile).
    #[wasm_bindgen(js_name = setDuctility)]
    pub fn set_ductility(&mut self, value: f64) {
        self.world.ductility = value.clamp(0.0, 1.0);
    }

    /// Applies an interactive localized impact near `(x, y)` in world coordinates.
    pub fn strike(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        self.world.strike(x, y, vx, vy);
    }

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.world.step(dt.clamp(0.002, 0.025));
    }

    /// Exports shards, bonds, striker, and stats as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(6144);
        let st = self.world.striker;
        let _ = write!(
            out,
            "{{\"broken\":{},\"total_bonds\":{},\"time\":{:.2},\"striker\":[{:.3},{:.3},{:.3}],\"shards\":[",
            self.world.broken_count,
            self.world.bonds.len(),
            self.world.time,
            st[0],
            st[1],
            st[3]
        );
        for (i, s) in self.world.shards.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"x\":{:.3},\"y\":{:.3},\"a\":{:.3},\"p\":{},\"pl\":{:.3},\"poly\":[",
                s.pos[0], s.pos[1], s.angle, s.pinned, s.plastic_strain
            );
            for (pi, pt) in s.poly.iter().enumerate() {
                if pi > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{:.3},{:.3}]", pt[0], pt[1]);
            }
            out.push_str("]}");
        }
        out.push_str("],\"bonds\":[");
        for (i, b) in self.world.bonds.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "[{},{},{},{:.2},{:.2}]",
                b.a,
                b.b,
                u8::from(b.intact),
                b.stress_ratio,
                b.shear_share
            );
        }
        out.push_str("]}");
        out
    }
}

/// Evaluates Mohr's circle principal stresses, von Mises stress, and crack angle (JSON).
#[wasm_bindgen(js_name = fractureCriterionJson)]
#[must_use]
pub fn fracture_criterion_json(sigma: f64, tau: f64, toughness: f64) -> String {
    let c = fracture_criterion(sigma, tau, toughness);
    format!(
        "{{\"s1\":{:.2},\"s2\":{:.2},\"vm\":{:.2},\"r\":{:.2},\"angle\":{:.2},\"breaks\":{}}}",
        c.sigma_1, c.sigma_2, c.von_mises, c.mohr_radius, c.crack_angle_deg, c.will_fracture
    )
}
