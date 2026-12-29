//! An arm with two bones: skin from a formula, and flesh with mass.

use super::check;
use algorithms::simulation::flesh::Flesh;
use algorithms::simulation::skinning::{
    Movement, bulge_free_dqs, dual_quaternion, evaluate_unreal_rig, linear,
    shares as weight_shares, spherical_blend,
};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// The movement of a forearm: first it twists around itself, then the elbow bends.
fn forearm(elbow: f64, twist: f64) -> Movement {
    let twisted = Movement::around([0.0; 3], X, twist);
    twisted.then(Movement::around([0.0; 3], Z, elbow))
}

/// Where a point goes that listens to the forearm with a share, and to the upper arm with the rest.
///
/// Returns four places: where the upper arm sends it, where the forearm sends it, and the answers of
/// linear blending and of dual quaternions.
#[wasm_bindgen(js_name = blendPoint)]
pub fn blend_point(point: &[f64], elbow: f64, twist: f64, share: f64) -> Result<Vec<f64>, String> {
    let point: [f64; 3] = point.try_into().map_err(|_| "a point has three numbers")?;
    let share = check("the share", share, 0.0..=1.0)?;
    let bones = [Movement::NONE, forearm(elbow, twist)];
    let shares = [1.0 - share, share];
    Ok([
        point,
        bones[1].apply(point),
        linear(point, &bones, &shares),
        dual_quaternion(point, &bones, &shares),
    ]
    .concat())
}

/// An arm. See `algorithms::simulation::skinning` and `algorithms::simulation::flesh`.
#[wasm_bindgen]
pub struct ArmLab {
    flesh: Flesh,
    bones: [Movement; 2],
    volume: f64,
}

#[wasm_bindgen]
impl ArmLab {
    /// A straight arm with a length, a radius and the radius of its bones, and the stiffness of the
    /// flesh.
    #[wasm_bindgen(constructor)]
    pub fn new(
        long: f64,
        radius: f64,
        bone: f64,
        along: usize,
        around: usize,
        layers: usize,
        stiffness: f64,
    ) -> Result<ArmLab, String> {
        check("the pieces along the arm", along as f64, 4.0..=60.0)?;
        check("the points around it", around as f64, 5.0..=40.0)?;
        check("the number of layers", layers as f64, 1.0..=6.0)?;
        check("the stiffness", stiffness, 1.0..=1e9)?;
        check("the length", long, 1e-3..=10.0)?;
        check("the radius of the bone", bone, 1e-4..=0.9 * radius)?;
        let flesh = Flesh::arm([long, radius, bone], [along, around, layers], stiffness);
        Ok(Self {
            volume: flesh.volume(),
            bones: [Movement::NONE; 2],
            flesh,
        })
    }

    /// Bends the elbow, twists the forearm, and lifts the whole arm.
    #[wasm_bindgen(js_name = setPose)]
    pub fn set_pose(&mut self, elbow: f64, twist: f64, lift: f64) {
        let shift = Movement {
            shift: [0.0, lift, 0.0],
            ..Movement::NONE
        };
        self.bones = [shift, forearm(elbow, twist).then(shift)];
    }

    /// Acceleration downwards, small steps in one step, and whether the skin feels itself.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gravity: f64, substeps: usize, gap: f64) {
        self.flesh.gravity = [0.0, -gravity, 0.0];
        self.flesh.substeps = substeps.clamp(1, 200);
        self.flesh.gap = gap.max(0.0);
    }

    /// The distance that the parts of the skin keep at first.
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> f64 {
        self.flesh.gap
    }

    /// Lets the flesh follow the bones.
    pub fn step(&mut self, time: f64) {
        self.flesh.step(time.clamp(1e-6, 0.1), self.bones);
    }

    /// The triangles of the skin.
    pub fn skin(&self) -> Vec<u32> {
        let all = self.flesh.skin.iter().flatten();
        all.map(|i| *i as u32).collect()
    }

    /// The share of the forearm for each point.
    pub fn shares(&self) -> Vec<f64> {
        self.flesh.shares.iter().map(|each| each[1]).collect()
    }

    fn skinned(&self, way: &str) -> Result<Vec<[f64; 3]>, String> {
        let rest_bones = [[[-0.5, 0.0, 0.0], [0.0; 3]], [[0.0; 3], [0.5, 0.0, 0.0]]];
        let each = self.flesh.start.iter().zip(&self.flesh.shares);
        Ok(match way {
            "flesh" => self.flesh.points.clone(),
            "linear" => each.map(|(p, s)| linear(*p, &self.bones, s)).collect(),
            "dual" => each
                .map(|(p, s)| dual_quaternion(*p, &self.bones, s))
                .collect(),
            "sbs" => each
                .map(|(p, s)| spherical_blend(*p, &self.bones, s, [0.0; 3]))
                .collect(),
            "bulge_free" => each
                .map(|(p, s)| bulge_free_dqs(*p, &self.bones, s, &rest_bones))
                .collect(),
            _ => return Err(format!("there is no skin called {way}")),
        })
    }

    /// All points, three numbers for each: with "linear", "dual", "sbs", "bulge_free" or "flesh".
    pub fn positions(&self, way: &str) -> Result<Vec<f32>, String> {
        let points = self.skinned(way)?;
        Ok(points.iter().flatten().map(|x| *x as f32).collect())
    }

    /// The volume, as a part of the one of the straight arm.
    pub fn volume(&self, way: &str) -> Result<f64, String> {
        Ok(self.flesh.volume_at(&self.skinned(way)?) / self.volume)
    }
}

/// Compares Linear, Dual Quaternion, Spherical Blend, and Bulge-Free DQS profiles as JSON.
#[wasm_bindgen(js_name = skinningCompareJson)]
#[must_use]
pub fn skinning_compare_json(elbow_deg: f64, twist_deg: f64) -> String {
    let elbow = elbow_deg.to_radians();
    let twist = twist_deg.to_radians();
    let bones = [Movement::NONE, forearm(elbow, twist)];
    let rest_bones = [[[-1.0, 0.0, 0.0], [0.0; 3]], [[0.0; 3], [1.0, 0.0, 0.0]]];
    let rest_r = 0.22;
    let rings = 17usize;
    let slices = 16usize;

    let mut out = String::with_capacity(8192);
    out.push_str("{\"methods\":{");
    for (mi, name) in ["linear", "dual", "sbs", "bulge_free"].iter().enumerate() {
        if mi > 0 {
            out.push(',');
        }
        let eval_pt = |p: [f64; 3]| -> [f64; 3] {
            let s = weight_shares(p, &rest_bones, 4.0);
            match *name {
                "linear" => linear(p, &bones, &s),
                "dual" => dual_quaternion(p, &bones, &s),
                "sbs" => spherical_blend(p, &bones, &s, [0.0; 3]),
                _ => bulge_free_dqs(p, &bones, &s, &rest_bones),
            }
        };

        // Top and bottom silhouette edges in XY.
        let mut top = Vec::with_capacity(rings);
        let mut bot = Vec::with_capacity(rings);
        let mut waist_min_r = f64::INFINITY;
        let mut outer_max_r = 0.0_f64;
        for ri in 0..rings {
            let x = -0.92 + 1.84 * (ri as f64 / (rings - 1) as f64);
            let pt = eval_pt([x, rest_r, 0.0]);
            let pb = eval_pt([x, -rest_r, 0.0]);
            top.push([pt[0], pt[1]]);
            bot.push([pb[0], pb[1]]);
            if x.abs() < 0.16 {
                let r_b = pb[0].hypot(pb[1]);
                outer_max_r = outer_max_r.max(r_b);
            }
        }

        // Cross-section circle right at the joint (x = 0) to expose candy-wrapper twist pinch.
        let mut ring_yz = Vec::with_capacity(slices);
        let mut sum_r = 0.0_f64;
        for si in 0..slices {
            let a = std::f64::consts::TAU * si as f64 / slices as f64;
            let p = eval_pt([0.0, rest_r * a.cos(), rest_r * a.sin()]);
            let r = p[1].hypot(p[2]);
            sum_r += r;
            waist_min_r = waist_min_r.min(r);
            ring_yz.push([p[1], p[2]]);
        }
        let twist_keep_pct = (sum_r / slices as f64) / rest_r * 100.0;
        let bulge_pct = ((outer_max_r / rest_r) - 1.0) * 100.0;

        let _ = write!(
            out,
            "\"{name}\":{{\"twist_pct\":{twist_keep_pct:.1},\"bulge_pct\":{bulge_pct:.1},\"top\":["
        );
        for (i, p) in top.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
        }
        out.push_str("],\"bot\":[");
        for (i, p) in bot.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
        }
        out.push_str("],\"ring\":[");
        for (i, p) in ring_yz.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
        }
        out.push_str("]}");
    }
    out.push_str("}}");
    out
}

/// Evaluates the 5-bone Unreal-style arm rig with twist distribution and returns JSON.
#[wasm_bindgen(js_name = unrealRigJson)]
#[must_use]
pub fn unreal_rig_json(
    shoulder_deg: f64,
    elbow_deg: f64,
    twist_deg: f64,
    twist_share: f64,
    aim_lift_deg: f64,
) -> String {
    let snap = evaluate_unreal_rig(
        shoulder_deg,
        elbow_deg,
        twist_deg,
        twist_share,
        aim_lift_deg,
    );
    let mut out = String::with_capacity(4096);
    let _ = write!(
        out,
        "{{\"elbow_twist_step_deg\":{:.2},\"names\":[",
        snap.elbow_twist_step_deg
    );
    for (i, name) in snap.names.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "\"{name}\"");
    }
    out.push_str("],\"joints\":[");
    for (i, p) in snap.joints.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{:.4},{:.4},{:.4}]", p[0], p[1], p[2]);
    }
    let write_curve = |out: &mut String, key: &str, pts: &[[f64; 2]]| {
        let _ = write!(out, "],\"{key}\":[");
        for (i, p) in pts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.4},{:.4}]", p[0], p[1]);
        }
    };
    write_curve(&mut out, "linear_top", &snap.linear_top);
    write_curve(&mut out, "linear_bot", &snap.linear_bot);
    write_curve(&mut out, "dual_top", &snap.dual_top);
    write_curve(&mut out, "dual_bot", &snap.dual_bot);
    write_curve(&mut out, "sbs_top", &snap.sbs_top);
    write_curve(&mut out, "sbs_bot", &snap.sbs_bot);
    write_curve(&mut out, "bf_top", &snap.bf_top);
    write_curve(&mut out, "bf_bot", &snap.bf_bot);
    out.push_str("]}");
    out
}
