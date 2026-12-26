//! Magnetic field of wires with a current, with the law of Biot and Savart from 1820.
//!
//! Each short piece of a wire makes a field that goes around it. For a straight piece, the sum over
//! all its points has a closed formula, so a loop or a coil becomes a chain of straight pieces. The
//! field at one place costs one evaluation for each piece.
//!
//! All lengths are in meters, currents in amperes, fields in teslas.

use super::vector::{add, cross, dot, length, scale, sub};
use std::f64::consts::{PI, TAU};

/// How much field a current makes in empty space (μ₀), in T·m/A (CODATA 2022).
pub const PERMEABILITY: f64 = 1.256_637_061_27e-6;

/// A chain of straight pieces with the same current.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wire {
    /// The corners in meters. The current flows from the first to the last.
    pub path: Vec<[f64; 3]>,
    /// The current in amperes.
    pub current: f64,
}

/// Field of a straight piece of wire from `a` to `b` with a current of one ampere.
///
/// This form of the formula stays exact close to the wire and far away from it. On the wire
/// itself, the field has no direction, and counts as zero.
///
/// Hanson and Hirshman, *Compact expressions for the Biot-Savart fields of a filamentary segment*,
/// 2002.
#[inline]
#[must_use]
pub fn segment_field(a: [f64; 3], b: [f64; 3], at: [f64; 3]) -> [f64; 3] {
    let (from_a, from_b) = (sub(at, a), sub(at, b));
    let (far_a, far_b) = (length(from_a), length(from_b));
    let product = far_a * far_b;
    let bottom = product * (product + dot(from_a, from_b));
    if bottom <= 1e-14 * product * product {
        return [0.0; 3];
    }
    let strength = PERMEABILITY / (4.0 * PI) * (far_a + far_b) / bottom;
    scale(cross(from_a, from_b), strength)
}

/// Field of all wires at a place.
///
/// # Examples
///
/// ```
/// use algorithms::fields::magnetic::{Wire, field, long_wire};
///
/// // One ampere in a long wire, seen from a distance of 1 cm: about 20 microteslas.
/// let wire = Wire { path: vec![[0.0, 0.0, -50.0], [0.0, 0.0, 50.0]], current: 1.0 };
/// let [_, y, _] = field(&[wire], [0.01, 0.0, 0.0]);
/// assert!((y - 20e-6).abs() < 1e-11 && (y - long_wire(0.01, 1.0)).abs() < 1e-11);
/// ```
#[must_use]
pub fn field(wires: &[Wire], at: [f64; 3]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for wire in wires {
        for ends in wire.path.windows(2) {
            let piece = segment_field(ends[0], ends[1], at);
            sum = add(sum, scale(piece, wire.current));
        }
    }
    sum
}

/// A coil around the x axis with its middle at `x`, made of `turns` turns with `sides` straight
/// pieces each. With a `length` of zero, all turns are at the same place.
///
/// The corners lie a little outside of the circle, so that the field in the middle of a turn is the
/// one of a perfect circle.
#[must_use]
pub fn coil(x: f64, radius: f64, length: f64, turns: usize, sides: usize) -> Vec<[f64; 3]> {
    let half = PI / sides as f64;
    let corner = radius * half.tan() / half;
    let count = turns * sides;
    let place = |i: usize| {
        let (sin, cos) = ((i as f64 + 0.5) * TAU / sides as f64).sin_cos();
        let along = i as f64 / count as f64 - 0.5;
        [x + along * length, corner * cos, corner * sin]
    };
    (0..=count).map(place).collect()
}

/// Field on the axis of a flat loop, `μ₀ I R² / 2 (R² + x²)^(3/2)`, at the distance `along` from its
/// middle. In the middle, this is `μ₀ I / 2R`.
#[must_use]
pub fn loop_axis(radius: f64, current: f64, along: f64) -> f64 {
    0.5 * PERMEABILITY * current * radius * radius / radius.hypot(along).powi(3)
}

/// Field at a distance from a wire without ends, `μ₀ I / 2πr`.
#[must_use]
pub fn long_wire(distance: f64, current: f64) -> f64 {
    PERMEABILITY * current / (TAU * distance)
}

/// Field in the middle between two loops that are one radius apart (a Helmholtz pair).
#[must_use]
pub fn helmholtz_center(radius: f64, current: f64) -> f64 {
    0.8_f64.powf(1.5) * PERMEABILITY * current / radius
}

/// Field in the middle of a coil with turns side by side, `μ₀ N I / √(L² + 4R²)`.
#[must_use]
pub fn coil_center(radius: f64, length: f64, turns: usize, current: f64) -> f64 {
    PERMEABILITY * turns as f64 * current / length.hypot(2.0 * radius)
}
