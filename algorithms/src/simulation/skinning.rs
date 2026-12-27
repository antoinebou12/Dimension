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
