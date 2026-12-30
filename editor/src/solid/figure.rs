//! A stick figure whose limbs follow its muscles.

use super::build::Place;
use super::document::Kind;
use crate::viewport::math::{Z, about};

const fn limb(radius: f32, height: f32) -> Kind {
    Kind::Capsule { radius, height }
}

/// Hip, chest, head, arms and legs.
pub const PARTS: [Kind; 7] = [
    Kind::Box {
        size: [0.32, 0.16, 0.22],
    },
    limb(0.12, 0.56),
    Kind::Sphere { radius: 0.18 },
    limb(0.07, 0.52),
    limb(0.07, 0.52),
    limb(0.08, 0.64),
    limb(0.08, 0.64),
];

/// Where the parts are at a time, seen from the middle of the figure.
pub fn poses(time: f32, arm: f32, leg: f32, stiffness: f32) -> [Place; 7] {
    let strength = (stiffness / 42.0).clamp(0.4, 1.8);
    let arm_angle = 28.0 + arm * 65.0 * strength + (2.4 * time).sin() * 14.0 * arm.abs();
    let leg_angle = 12.0 + leg * 38.0 * strength + (2.0 * time).cos() * 10.0 * leg.abs();
    let hip = -0.12 - (0.16 * leg.max(0.0)).min(0.22);
    let part = |x: f32, y: f32, degrees: f32| Place {
        at: [x, hip + y, 0.0],
        q: about(Z, degrees.to_radians()),
    };
    let (arm_sin, arm_cos) = arm_angle.to_radians().sin_cos();
    let (leg_sin, leg_cos) = leg_angle.to_radians().sin_cos();
    let (arm_x, arm_y) = (0.18 + 0.25 * arm_sin, 0.56 - 0.25 * arm_cos);
    let (leg_x, leg_y) = (0.14 + 0.30 * leg_sin, -0.36 * leg_cos);
    [
        part(0.0, 0.0, 0.0),
        part(0.0, 0.36, 0.0),
        part(0.0, 0.88, 0.0),
        part(-arm_x, arm_y, -arm_angle),
        part(arm_x, arm_y, arm_angle),
        part(-leg_x, leg_y, -leg_angle),
        part(leg_x, leg_y, leg_angle),
    ]
}
