//! Bindings of `algorithms::mechanics::manifolds` for contact clustering, contact reduction,
//! and simulation islands demos.

use algorithms::mechanics::manifolds::{
    IslandWorld, cluster_contacts, clustering_preset, reduce_manifold_4, reduction_preset,
};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Clusters a preset contact cloud by spatial distance and normal-cone angle (JSON).
#[wasm_bindgen(js_name = clusterContactsJson)]
#[must_use]
pub fn cluster_contacts_json(preset: &str, max_dist: f64, max_angle_deg: f64) -> String {
    let raw = clustering_preset(preset);
    let patches = cluster_contacts(
        &raw,
        max_dist.clamp(0.1, 3.0),
        max_angle_deg.clamp(5.0, 180.0),
    );
    let mut out = String::with_capacity(4096);
    out.push_str("{\"contacts\":[");
    for (i, c) in raw.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"p\":[{:.3},{:.3},{:.3}],\"n\":[{:.3},{:.3},{:.3}],\"d\":{:.4}}}",
            c.pos[0], c.pos[1], c.pos[2], c.normal[0], c.normal[1], c.normal[2], c.depth
        );
    }
    out.push_str("],\"patches\":[");
    for (pi, p) in patches.iter().enumerate() {
        if pi > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"c\":[{:.3},{:.3},{:.3}],\"n\":[{:.3},{:.3},{:.3}],\"u\":[{:.3},{:.3},{:.3}],\"v\":[{:.3},{:.3},{:.3}],\"ext\":[{:.3},{:.3}],\"area\":{:.3},\"depth\":{:.4},\"members\":[",
            p.centroid[0],
            p.centroid[1],
            p.centroid[2],
            p.normal[0],
            p.normal[1],
            p.normal[2],
            p.tangent_u[0],
            p.tangent_u[1],
            p.tangent_u[2],
            p.tangent_v[0],
            p.tangent_v[1],
            p.tangent_v[2],
            p.extents[0],
            p.extents[1],
            p.area,
            p.max_depth
        );
        for (mi, &m) in p.member_indices.iter().enumerate() {
            if mi > 0 {
                out.push(',');
            }
            let _ = write!(out, "{m}");
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}

/// Runs 4-point persistent manifold reduction on a preset contact patch (JSON).
#[wasm_bindgen(js_name = reduceContactsJson)]
#[must_use]
pub fn reduce_contacts_json(preset: &str, load_x: f64, load_y: f64) -> String {
    let pts = reduction_preset(preset);
    let res = reduce_manifold_4(&pts, [load_x, load_y]);
    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        "{{\"full_area\":{:.4},\"reduced_area\":{:.4},\"retained_pct\":{:.2},\"supported\":{},\"points\":[",
        res.full_hull_area, res.reduced_area, res.retained_pct, res.load_supported
    );
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{:.3},{:.3},{:.4}]", p.xy[0], p.xy[1], p.depth);
    }
    out.push_str("],\"selected\":[");
    for (i, &idx) in res.selected.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{idx}");
    }
    out.push_str("],\"hull\":[");
    for (i, p) in res.full_hull.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
    }
    out.push_str("],\"quad\":[");
    for (i, p) in res.reduced_poly.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
    }
    out.push_str("]}");
    out
}

/// Live 2D rigid-body world showcasing Union-Find simulation islands and sleeping.
#[wasm_bindgen]
pub struct IslandSim {
    world: IslandWorld,
}

#[wasm_bindgen]
impl IslandSim {
    /// Creates a new multi-stack island simulation.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(with_bridge: bool) -> Self {
        Self {
            world: IslandWorld::new(with_bridge),
        }
    }

    /// Toggles whether static bodies wrongly merge islands.
    #[wasm_bindgen(js_name = setMergeStatic)]
    pub fn set_merge_static(&mut self, value: bool) {
        self.world.merge_through_static = value;
    }

    /// Launches a waking impulse into the stack nearest `x`.
    #[wasm_bindgen(js_name = pokeStack)]
    pub fn poke_stack(&mut self, x: f64, vx: f64, vy: f64) {
        self.world.poke_stack(x, vx, vy);
    }

    /// Advances the simulation by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        self.world.step(dt.clamp(0.002, 0.03));
    }

    /// Exports bodies, contact edges, and island stats as JSON.
    #[wasm_bindgen(js_name = stateJson)]
    #[must_use]
    pub fn state_json(&self) -> String {
        let mut out = String::with_capacity(2048);
        let _ = write!(
            out,
            "{{\"islands\":{},\"sleeping\":{},\"bodies\":[",
            self.world.island_count, self.world.sleeping_islands
        );
        for (i, b) in self.world.bodies.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let id = if b.is_static { -1 } else { b.island_id as i32 };
            let _ = write!(
                out,
                "{{\"x\":{:.3},\"y\":{:.3},\"hx\":{:.3},\"hy\":{:.3},\"static\":{},\"island\":{},\"sleep\":{}}}",
                b.pos[0], b.pos[1], b.half[0], b.half[1], b.is_static, id, b.sleeping
            );
        }
        out.push_str("],\"edges\":[");
        for (i, e) in self.world.contacts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{},{}]", e.a, e.b);
        }
        out.push_str("]}");
        out
    }
}
