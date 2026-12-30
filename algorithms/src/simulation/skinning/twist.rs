//! Skin at a joint with two bones, where the twist and the bend are two different things.
//!
//! Linear blending fails when a bone twists around itself, and dual quaternions make a bent elbow too
//! thick. Each one is good at what the other one can not do. So take the turn of the joint apart:
//! first a *twist* around the bone, then a *bend* to the side. The twist goes evenly from one end to
//! the other, like in dual quaternions, and the bend is a linear mix.
//!
//! This is the main idea of L. Kavan and O. Sorkine, *Elasticity-inspired deformers for character
//! articulation*, 2012. They also adjust the shares so that the skin comes close to a rubber one,
//! which is left out here.

use super::Movement;
use crate::simulation::joints::{add, dot, inverse, length, multiply, rotate, scale, sub};

/// Takes a turn apart: first a twist around an axis by an angle in radians, then the rest, which
/// bends the axis to the side.
///
/// # Panics
///
/// If the axis has no length.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::{Movement, twist::take_apart};
///
/// let x = [1.0, 0.0, 0.0];
/// let twist = Movement::around([0.0; 3], x, 0.8);
/// let bend = Movement::around([0.0; 3], [0.0, 0.0, 1.0], 1.2);
/// let (angle, rest) = take_apart(twist.then(bend).turn, x);
/// assert!((angle - 0.8).abs() < 1e-12);
/// assert!((0..4).all(|k| (rest[k] - bend.turn[k]).abs() < 1e-12));
/// ```
#[must_use]
pub fn take_apart(turn: [f64; 4], axis: [f64; 3]) -> (f64, [f64; 4]) {
    let far = length(axis);
    assert!(far > 0.0, "an axis needs a length");
    let axis = scale(axis, 1.0 / far);
    let [w, x, y, z] = turn;
    let along = dot([x, y, z], axis);
    // The same turn with the sign for which the angle is at most half a turn.
    let sign = if w < 0.0 { -1.0 } else { 1.0 };
    let angle = 2.0 * (sign * along).atan2(sign * w);
    let twist = Movement::around([0.0; 3], axis, angle).turn;
    let bend = multiply(turn, inverse(twist));
    (angle, bend.map(|part| sign * part))
}

/// Where a point goes that listens to the second of two bones with `share`, and to the first one
/// with the rest.
///
/// `joint` is the place at rest where both bones meet, and `axis` the direction of the second one.
///
/// # Panics
///
/// If the axis has no length.
#[must_use]
pub fn twist_and_bend(
    point: [f64; 3],
    bones: [Movement; 2],
    share: f64,
    joint: [f64; 3],
    axis: [f64; 3],
) -> [f64; 3] {
    // What the second bone does, seen from the first one.
    let own = bones[1].then(bones[0].inverse());
    let (angle, bend) = take_apart(own.turn, axis);
    let twisted = rotate(
        Movement::around([0.0; 3], axis, share * angle).turn,
        sub(point, joint),
    );
    let still = add(joint, twisted);
    let bent = add(own.apply(joint), rotate(bend, twisted));
    let mixed = add(scale(still, 1.0 - share), scale(bent, share));
    bones[0].apply(mixed)
}
