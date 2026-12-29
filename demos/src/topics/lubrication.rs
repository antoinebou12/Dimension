//! WASM bindings for 1D Reynolds hydrodynamic lubrication and Stribeck curves.

use algorithms::mechanics::lubrication::{SliderBearing, solve_bearing, stribeck_curve};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Solves a tilted-pad slider bearing and computes the matching Stribeck curve as JSON.
#[wasm_bindgen(js_name = lubricationSolveJson)]
#[must_use]
pub fn lubrication_solve_json(
    h_inlet_um: f64,
    h_outlet_um: f64,
    viscosity: f64,
    speed: f64,
    roughness_um: f64,
) -> String {
    let bearing = SliderBearing {
        length: 0.08,
        h_inlet: h_inlet_um.max(1.0) * 1e-6,
        h_outlet: h_outlet_um.max(1.0) * 1e-6,
        viscosity: viscosity.max(1e-4),
        speed: speed.max(0.0),
        roughness: roughness_um.max(0.1) * 1e-6,
    };
    let sol = solve_bearing(bearing, 64);
    let p_avg = (sol.load_per_width / bearing.length).max(1.0);
    let hersey = bearing.viscosity * bearing.speed / p_avg;
    let curve = stribeck_curve(bearing.viscosity, p_avg.max(5e4), bearing.roughness, 48);

    let mut out = String::with_capacity(4096);
    let _ = write!(
        out,
        "{{\"load_n_m\":{:.2},\"peak_kpa\":{:.2},\"shear_n_m\":{:.3},\"mu\":{:.5},\"lambda\":{:.2},\"hersey\":{:.4e},\"regime\":\"{}\",\"xs\":[",
        sol.load_per_width,
        sol.peak_pressure / 1000.0,
        sol.shear_force,
        sol.friction_coeff,
        sol.film_ratio,
        hersey,
        sol.regime
    );
    for (i, x) in sol.xs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{:.5}", x / bearing.length);
    }
    out.push_str("],\"heights_um\":[");
    for (i, h) in sol.heights.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{:.2}", h * 1e6);
    }
    out.push_str("],\"pressures_kpa\":[");
    for (i, p) in sol.pressures.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{:.2}", p / 1000.0);
    }
    out.push_str("],\"stribeck\":[");
    for (i, pt) in curve.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"h\":{:.4e},\"mu\":{:.5},\"lam\":{:.2},\"r\":\"{}\"}}",
            pt.hersey, pt.mu, pt.film_ratio, pt.regime
        );
    }
    out.push_str("]}");
    out
}
