//! Skin that follows a skeleton.
//!
//! Each bone turns and moves, and each point of the skin listens to the bones near it. With *linear
//! blending*, every bone says where the point should go, and the skin takes the mean of these
//! places. It is what most games do, but the mean of two places on a circle is inside of the circle:
//! a twisted arm gets thin like a candy wrapper. *Dual quaternions* take the mean of the movements
//! instead of the places. The mean of two turns is a turn, so the arm keeps its thickness.
//!
//! Both are a formula for each point, without a memory: nothing swings, and nothing is pushed away.
//! See `flesh` for a skin with mass.
//!
//! Magnenat-Thalmann, Laperrière, Thalmann, *Joint-dependent local deformations*, 1988. Kavan,
//! Collins, Žára, O'Sullivan, *Skinning with dual quaternions*, 2007.

use super::joints::{add, cross, dot, length, multiply, rotate, scale, sub};

/// How a bone moved since the skin was drawn around it: first a turn around the origin, then a
/// shift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Movement {
    /// As a quaternion with length 1.
    pub turn: [f64; 4],
    /// In meters.
    pub shift: [f64; 3],
}

impl Movement {
    /// No movement.
    pub const NONE: Self = Self {
        turn: [1.0, 0.0, 0.0, 0.0],
        shift: [0.0; 3],
    };

    /// A turn by an angle around a line through a point.
    #[must_use]
    pub fn around(point: [f64; 3], axis: [f64; 3], angle: f64) -> Self {
        let [x, y, z] = scale(axis, (0.5 * angle).sin() / length(axis));
        let turn = [(0.5 * angle).cos(), x, y, z];
        Self {
            turn,
            shift: sub(point, rotate(turn, point)),
        }
    }

    /// First this movement, and then another one.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self {
            turn: multiply(next.turn, self.turn),
            shift: next.apply(self.shift),
        }
    }

    /// Where a point of the bone went.
    #[must_use]
    pub fn apply(self, point: [f64; 3]) -> [f64; 3] {
        add(rotate(self.turn, point), self.shift)
    }

    /// The second half of a dual quaternion, which holds the shift.
    fn dual(self) -> [f64; 4] {
        let [x, y, z] = self.shift;
        multiply([0.0, x, y, z], self.turn).map(|part| 0.5 * part)
    }
}

/// How strongly a point listens to each bone, from the distances. All shares together are 1.
///
/// A bone is a line between two joints. With a larger `sharpness`, the nearest bone wins more
/// clearly.
///
/// ```
/// use algorithms::simulation::skinning::shares;
///
/// let bones = [[[-1.0, 0.0, 0.0], [0.0; 3]], [[0.0; 3], [1.0, 0.0, 0.0]]];
/// // A point above the joint listens to both.
/// assert_eq!(shares([0.0, 0.2, 0.0], &bones, 4.0), [0.5, 0.5]);
/// assert!(shares([0.8, 0.2, 0.0], &bones, 4.0)[1] > 0.99);
/// ```
#[must_use]
pub fn shares(point: [f64; 3], bones: &[[[f64; 3]; 2]], sharpness: f64) -> Vec<f64> {
    let each = bones.iter().map(|[from, to]| {
        let (way, out) = (sub(*to, *from), sub(point, *from));
        let along = (dot(out, way) / dot(way, way)).clamp(0.0, 1.0);
        let distance = length(sub(out, scale(way, along)));
        distance.max(1e-9).powf(-sharpness)
    });
    let each: Vec<_> = each.collect();
    let whole: f64 = each.iter().sum();
    each.iter().map(|share| share / whole).collect()
}

/// The mean of the places to which the bones send the point.
#[must_use]
pub fn linear(point: [f64; 3], bones: &[Movement], shares: &[f64]) -> [f64; 3] {
    let each = bones.iter().zip(shares);
    each.fold([0.0; 3], |sum, (bone, share)| {
        add(sum, scale(bone.apply(point), *share))
    })
}

/// The mean of the movements of the bones, applied to the point.
#[must_use]
pub fn dual_quaternion(point: [f64; 3], bones: &[Movement], shares: &[f64]) -> [f64; 3] {
    let (mut turn, mut dual) = ([0.0; 4], [0.0; 4]);
    for (bone, share) in bones.iter().zip(shares) {
        // A quaternion and its negative are the same turn. Take the one on the side of the first
        // bone, so that the mean goes the short way.
        let same: f64 = (0..4).map(|k| bone.turn[k] * bones[0].turn[k]).sum();
        let share = if same < 0.0 { -share } else { *share };
        let half = bone.dual();
        for k in 0..4 {
            turn[k] += share * bone.turn[k];
            dual[k] += share * half[k];
        }
    }
    let long = turn.iter().map(|x| x * x).sum::<f64>().sqrt();
    let turn = turn.map(|x| x / long);
    let [w, x, y, z] = dual.map(|x| x / long);
    let [u, v] = [[turn[1], turn[2], turn[3]], [x, y, z]];
    // The shift is twice the second half times the turn back.
    let shift = add(sub(scale(v, turn[0]), scale(u, w)), cross(u, v));
    add(rotate(turn, point), scale(shift, 2.0))
}

fn slerp_unit(q0: [f64; 4], mut q1: [f64; 4], t: f64) -> [f64; 4] {
    let mut c: f64 = (0..4).map(|k| q0[k] * q1[k]).sum();
    if c < 0.0 {
        c = -c;
        q1 = q1.map(|v| -v);
    }
    if c > 0.999_5 {
        let mut q = [0.0; 4];
        for k in 0..4 {
            q[k] = q0[k] + t * (q1[k] - q0[k]);
        }
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        return q.map(|v| v / n);
    }
    let theta = c.clamp(-1.0, 1.0).acos();
    let sin_t = theta.sin();
    let w0 = ((1.0 - t) * theta).sin() / sin_t;
    let w1 = (t * theta).sin() / sin_t;
    [
        w0 * q0[0] + w1 * q1[0],
        w0 * q0[1] + w1 * q1[1],
        w0 * q0[2] + w1 * q1[2],
        w0 * q0[3] + w1 * q1[3],
    ]
}

/// Spherical Blend Skinning (Kavan and Zara, 2005): separates the blended rotation around a joint
/// pivot from the linearly blended translation of that pivot.
#[must_use]
pub fn spherical_blend(
    point: [f64; 3],
    bones: &[Movement],
    shares: &[f64],
    pivot: [f64; 3],
) -> [f64; 3] {
    if bones.is_empty() {
        return point;
    }
    let q_blend = if bones.len() == 2 {
        let total = (shares[0] + shares[1]).max(1e-12);
        slerp_unit(
            bones[0].turn,
            bones[1].turn,
            (shares[1] / total).clamp(0.0, 1.0),
        )
    } else {
        let mut q = [0.0; 4];
        for (bone, share) in bones.iter().zip(shares) {
            let same: f64 = (0..4).map(|k| bone.turn[k] * bones[0].turn[k]).sum();
            let w = if same < 0.0 { -share } else { *share };
            for k in 0..4 {
                q[k] += w * bone.turn[k];
            }
        }
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        q.map(|v| v / n)
    };
    let center_out = linear(pivot, bones, shares);
    add(center_out, rotate(q_blend, sub(point, pivot)))
}

fn closest_on_segment(point: [f64; 3], a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    let ab = sub(b, a);
    let denom = dot(ab, ab);
    if denom < 1e-12 {
        return a;
    }
    let t = (dot(sub(point, a), ab) / denom).clamp(0.0, 1.0);
    add(a, scale(ab, t))
}

/// Bulge-Free Dual Quaternion Skinning (Kim and Han, 2014): keeps DQS's twist volume preservation
/// while clamping outward elbow/knee bulge back toward the rest-pose radial distance.
#[must_use]
pub fn bulge_free_dqs(
    point: [f64; 3],
    bones: &[Movement],
    shares: &[f64],
    rest_bones: &[[[f64; 3]; 2]],
) -> [f64; 3] {
    let p_dqs = dual_quaternion(point, bones, shares);
    if bones.len() < 2 || rest_bones.len() != bones.len() {
        return p_dqs;
    }
    // Rest axis center blended by bone weights.
    let mut c_rest = [0.0; 3];
    for ([a, b], share) in rest_bones.iter().zip(shares) {
        c_rest = add(c_rest, scale(closest_on_segment(point, *a, *b), *share));
    }
    let r_rest = length(sub(point, c_rest));
    let c_def = dual_quaternion(c_rest, bones, shares);
    let v = sub(p_dqs, c_def);
    let r_dqs = length(v);
    if r_dqs <= r_rest || r_dqs < 1e-9 {
        return p_dqs;
    }
    // Apply smooth bulge correction proportional to joint blend overlap (4 * w0 * w1).
    let w0 = shares[0].clamp(0.0, 1.0);
    let w1 = shares[1].clamp(0.0, 1.0);
    let blend = (4.0 * w0 * w1).clamp(0.0, 1.0);
    let target_r = r_dqs + blend * (r_rest - r_dqs);
    add(c_def, scale(v, target_r / r_dqs))
}

/// One hierarchical bone in an Unreal-style skeletal rig.
#[derive(Debug, Clone, Copy)]
pub struct Bone {
    /// Human-readable bone label (`Shoulder`, `UpperArm`, `UpperTwist`, `Forearm`, `Hand`).
    pub name: &'static str,
    /// Optional index of parent bone in `Skeleton::bones`.
    pub parent: Option<usize>,
    /// Rest-pose local transform relative to parent (`shift` + unit quaternion `turn`).
    pub rest_local: Movement,
    /// Segment length used for drawing bone gizmos.
    pub length: f64,
}

/// Minimal hierarchical skeleton storing rest bones and inverse bind matrices (`inv_bind`).
#[derive(Debug, Clone)]
pub struct Skeleton {
    /// Bones ordered topologically from root to leaves.
    pub bones: Vec<Bone>,
    /// Precomputed inverse bind-pose transforms `world_bind[i]^(-1)`.
    pub inv_bind: Vec<Movement>,
}

impl Movement {
    /// Inverse rigid transform `M^(-1)` such that `M.then(M.inverse()) == Movement::NONE`.
    #[must_use]
    pub fn inverse(self) -> Self {
        let inv_turn = [self.turn[0], -self.turn[1], -self.turn[2], -self.turn[3]];
        let inv_shift = scale(rotate(inv_turn, self.shift), -1.0);
        Self {
            turn: inv_turn,
            shift: inv_shift,
        }
    }
}

impl Skeleton {
    /// Builds a skeleton and precomputes its inverse bind-pose transforms.
    #[must_use]
    pub fn new(bones: Vec<Bone>) -> Self {
        let identity = vec![Movement::NONE; bones.len()];
        let mut skel = Self {
            bones,
            inv_bind: Vec::new(),
        };
        let bind_world = skel.forward_kinematics(&identity);
        skel.inv_bind = bind_world.into_iter().map(Movement::inverse).collect();
        skel
    }

    /// 5-bone Unreal-style humanoid arm with a dedicated `UpperTwist` driver bone.
    #[must_use]
    pub fn humanoid_arm_chain() -> Self {
        let bone = |name, parent, dx: f64, length: f64| Bone {
            name,
            parent,
            rest_local: Movement {
                turn: [1.0, 0.0, 0.0, 0.0],
                shift: [dx, 0.0, 0.0],
            },
            length,
        };
        Self::new(vec![
            bone("Shoulder", None, -1.0, 0.35),
            bone("UpperArm", Some(0), 0.35, 0.55),
            bone("UpperTwist", Some(1), 0.30, 0.30),
            bone("Forearm", Some(2), 0.30, 0.65),
            bone("Hand", Some(3), 0.65, 0.25),
        ])
    }

    /// Forward kinematics from root to leaves combining rest local transform with local pose delta.
    #[must_use]
    pub fn forward_kinematics(&self, local_poses: &[Movement]) -> Vec<Movement> {
        let mut world = Vec::with_capacity(self.bones.len());
        for (i, bone) in self.bones.iter().enumerate() {
            let delta = local_poses.get(i).copied().unwrap_or(Movement::NONE);
            // Apply local animation delta in the bone's frame, then place at rest offset in parent.
            let local = delta.then(bone.rest_local);
            let w = match bone.parent {
                Some(p) => local.then(world[p]),
                None => local,
            };
            world.push(w);
        }
        world
    }

    /// Computes the skinning transform palette `inv_bind[i] -> world[i]` (exact Unreal Engine 5 bone matrix array).
    #[must_use]
    pub fn skinning_palette(&self, local_poses: &[Movement]) -> Vec<Movement> {
        let world = self.forward_kinematics(local_poses);
        self.inv_bind
            .iter()
            .zip(world)
            .map(|(inv, w)| inv.then(w))
            .collect()
    }
}

/// Output snapshot for the Unreal-style hierarchical skeleton & twist-bone demo.
#[derive(Debug, Clone)]
pub struct RigSnapshot {
    /// World positions of the 5 bone origins `[x, y, z]`.
    pub joints: Vec<[f64; 3]>,
    /// Bone labels in hierarchy order.
    pub names: Vec<&'static str>,
    /// Local twist delta applied across the elbow seam (degrees).
    pub elbow_twist_step_deg: f64,
    /// Cross-section top/bottom silhouette curves for each skinning algorithm.
    pub linear_top: Vec<[f64; 2]>,
    /// Bottom edge for LBS.
    pub linear_bot: Vec<[f64; 2]>,
    /// Top edge for DQS.
    pub dual_top: Vec<[f64; 2]>,
    /// Bottom edge for DQS.
    pub dual_bot: Vec<[f64; 2]>,
    /// Top edge for SBS.
    pub sbs_top: Vec<[f64; 2]>,
    /// Bottom edge for SBS.
    pub sbs_bot: Vec<[f64; 2]>,
    /// Top edge for Bulge-Free DQS.
    pub bf_top: Vec<[f64; 2]>,
    /// Bottom edge for Bulge-Free DQS.
    pub bf_bot: Vec<[f64; 2]>,
}

/// Evaluates the 5-bone Unreal-style arm rig with PoseDriver-style twist distribution.
#[must_use]
pub fn evaluate_unreal_rig(
    shoulder_deg: f64,
    elbow_deg: f64,
    twist_deg: f64,
    twist_share: f64,
    aim_lift_deg: f64,
) -> RigSnapshot {
    let skel = Skeleton::humanoid_arm_chain();
    let x_axis = [1.0, 0.0, 0.0];
    let z_axis = [0.0, 0.0, 1.0];
    let share = twist_share.clamp(0.0, 1.0);
    let twist_rad = twist_deg.to_radians();
    let distributed = twist_rad * share;
    let remaining = twist_rad - distributed;

    let local_poses = [
        Movement::around([0.0; 3], z_axis, aim_lift_deg.to_radians()),
        Movement::around([0.0; 3], z_axis, shoulder_deg.to_radians()),
        Movement::around([0.0; 3], x_axis, distributed),
        Movement::around([0.0; 3], x_axis, remaining).then(Movement::around(
            [0.0; 3],
            z_axis,
            elbow_deg.to_radians(),
        )),
        Movement::around([0.0; 3], z_axis, 0.15 * elbow_deg.to_radians()),
    ];

    let world = skel.forward_kinematics(&local_poses);
    let palette = skel.skinning_palette(&local_poses);
    let joints: Vec<[f64; 3]> = world.iter().map(|m| m.shift).collect();
    let bind_world = skel.forward_kinematics(&vec![Movement::NONE; skel.bones.len()]);
    let rest_segs: Vec<[[f64; 3]; 2]> = skel
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| {
            [
                bind_world[i].shift,
                add(bind_world[i].shift, [b.length, 0.0, 0.0]),
            ]
        })
        .collect();

    let eval_curve = |y_off: f64| {
        let mut l_pts = Vec::with_capacity(19);
        let mut d_pts = Vec::with_capacity(19);
        let mut s_pts = Vec::with_capacity(19);
        let mut b_pts = Vec::with_capacity(19);
        for ri in 0..19 {
            let x = -0.95 + 1.75 * (ri as f64 / 18.0);
            let p = [x, y_off, 0.0];
            let w = shares(p, &rest_segs, 4.0);
            let pl = linear(p, &palette, &w);
            let pd = dual_quaternion(p, &palette, &w);
            let ps = spherical_blend(p, &palette, &w, bind_world[3].shift);
            let pb = bulge_free_dqs(p, &palette, &w, &rest_segs);
            l_pts.push([pl[0], pl[1]]);
            d_pts.push([pd[0], pd[1]]);
            s_pts.push([ps[0], ps[1]]);
            b_pts.push([pb[0], pb[1]]);
        }
        (l_pts, d_pts, s_pts, b_pts)
    };
    let (linear_top, dual_top, sbs_top, bf_top) = eval_curve(0.14);
    let (linear_bot, dual_bot, sbs_bot, bf_bot) = eval_curve(-0.14);

    RigSnapshot {
        joints,
        names: skel.bones.iter().map(|b| b.name).collect(),
        elbow_twist_step_deg: remaining.to_degrees().abs(),
        linear_top,
        linear_bot,
        dual_top,
        dual_bot,
        sbs_top,
        sbs_bot,
        bf_top,
        bf_bot,
    }
}
