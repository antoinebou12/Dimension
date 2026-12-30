//! A chain of five bones with a helper bone that takes a part of the twist.
//!
//! Each bone is placed relative to the one before it, so a turn of the shoulder moves everything
//! after it. That is *forward kinematics*, and [`Skeleton`] does it. If you turn your hand, the whole
//! forearm twists a little everywhere. A single elbow bone would put all of this twist into one place.
//! So characters in games get a helper bone in the middle, which turns by a part of the angle.

use super::arm::tube;
use super::{Movement, Skeleton, bulge_free_dqs, dual_quaternion, linear, shares};
use crate::simulation::joints::{add, length, scale, sub};
use std::f64::consts::TAU;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
/// Radius of the skin.
const RADIUS: f64 = 0.12;
/// Rings along the skin.
const RINGS: usize = 57;
/// Points in each of them.
const AROUND: usize = 18;

/// How the skin of a [`Rig`] follows its bones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigWay {
    /// See [`linear`].
    Linear,
    /// See [`dual_quaternion`].
    DualQuaternion,
    /// See [`bulge_free_dqs`].
    BulgeFree,
}

impl RigWay {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Linear, Self::DualQuaternion, Self::BulgeFree];
}

/// A round skin on the arm of [`Skeleton::humanoid_arm_chain`].
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::rig::{Rig, RigWay};
///
/// let mut rig = Rig::new();
/// // Turn the hand by 150 degrees, once without the helper bone and once with it.
/// let mut thinnest = |share| {
///     rig.pose(0.0, 0.0, 150_f64.to_radians(), share);
///     rig.thinnest(&rig.skin(RigWay::Linear))
/// };
/// assert!(thinnest(0.0) < 0.5);
/// assert!(thinnest(0.5) > 0.7);
/// ```
#[derive(Debug, Clone)]
pub struct Rig {
    /// The bones.
    pub skeleton: Skeleton,
    /// The surface, with corners that are counterclockwise seen from outside.
    pub triangles: Vec<[usize; 3]>,
    /// The part of the twist in radians that is left for the elbow.
    pub step: f64,
    points: Vec<[f64; 3]>,
    shares: Vec<Vec<f64>>,
    /// Both ends of each bone at rest.
    rest: Vec<[[f64; 3]; 2]>,
    /// Where each bone is now.
    world: Vec<Movement>,
    /// What each bone did since rest.
    moved: Vec<Movement>,
}

impl Default for Rig {
    fn default() -> Self {
        Self::new()
    }
}

impl Rig {
    /// The arm at rest.
    #[must_use]
    pub fn new() -> Self {
        let skeleton = Skeleton::humanoid_arm_chain();
        let world = skeleton.forward_kinematics(&[]);
        let ends = world.iter().zip(&skeleton.bones);
        let rest: Vec<_> = ends
            .map(|(place, bone)| [place.shift, add(place.shift, scale(X, bone.length))])
            .collect();
        let [from, to] = [rest[0][0][0], rest[rest.len() - 1][1][0]];
        let mut points = Vec::with_capacity(RINGS * AROUND + 2);
        for ring in 0..RINGS {
            let x = from + (to - from) * ring as f64 / (RINGS - 1) as f64;
            for k in 0..AROUND {
                let (sin, cos) = (TAU * k as f64 / AROUND as f64).sin_cos();
                points.push([x, RADIUS * cos, RADIUS * sin]);
            }
        }
        points.extend([[from, 0.0, 0.0], [to, 0.0, 0.0]]);
        Self {
            triangles: tube(RINGS, AROUND),
            step: 0.0,
            shares: points.iter().map(|p| shares(*p, &rest, 4.0)).collect(),
            points,
            moved: vec![Movement::NONE; rest.len()],
            rest,
            world,
            skeleton,
        }
    }

    /// Turns the shoulder and the elbow, and twists the wrist, all in radians. The helper bone in the
    /// upper arm takes `share` of the twist, from 0 to 1, and the elbow the rest.
    pub fn pose(&mut self, shoulder: f64, elbow: f64, twist: f64, share: f64) {
        let turn = |axis, angle| Movement::around([0.0; 3], axis, angle);
        let helped = twist * share;
        self.step = twist - helped;
        let locals = [
            Movement::NONE,
            turn(Z, shoulder),
            turn(X, helped),
            // The forearm hangs on the helper. Take its twist back, or the elbow would bend to the
            // side.
            turn(X, twist).then(turn(Z, elbow)).then(turn(X, -helped)),
            Movement::NONE,
        ];
        self.world = self.skeleton.forward_kinematics(&locals);
        self.moved = self.skeleton.skinning_palette(&locals);
    }

    /// Where each bone starts, and where the last one ends.
    #[must_use]
    pub fn joints(&self) -> Vec<[f64; 3]> {
        let mut out: Vec<_> = self.world.iter().map(|place| place.shift).collect();
        if let (Some(place), Some(bone)) = (self.world.last(), self.skeleton.bones.last()) {
            out.push(place.apply(scale(X, bone.length)));
        }
        out
    }

    /// Where all points of the skin go.
    #[must_use]
    pub fn skin(&self, way: RigWay) -> Vec<[f64; 3]> {
        let moved = &self.moved;
        let each = self.points.iter().zip(&self.shares);
        let place = |(point, shares): (&[f64; 3], &Vec<f64>)| match way {
            RigWay::Linear => linear(*point, moved, shares),
            RigWay::DualQuaternion => dual_quaternion(*point, moved, shares),
            RigWay::BulgeFree => bulge_free_dqs(*point, moved, shares, &self.rest),
        };
        each.map(place).collect()
    }

    /// The mean distance of a ring from its middle, for the thinnest ring, compared to rest.
    ///
    /// # Panics
    ///
    /// If these are not the points of this skin.
    #[must_use]
    pub fn thinnest(&self, points: &[[f64; 3]]) -> f64 {
        let rings = points.as_chunks::<AROUND>().0[..RINGS].iter();
        let part = 1.0 / AROUND as f64;
        let radius = |ring: &[[f64; 3]; AROUND]| {
            let middle = scale(ring.iter().fold([0.0; 3], |sum, p| add(sum, *p)), part);
            part * ring.iter().map(|p| length(sub(*p, middle))).sum::<f64>()
        };
        rings.map(radius).fold(f64::INFINITY, f64::min) / RADIUS
    }
}
