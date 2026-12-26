//! Electric field of point charges, with Coulomb's law from 1785.
//!
//! Each charge pushes or pulls with a strength that falls with the square of the distance, and the
//! pushes of all charges add up. This gives the force on any other charge, the energy that it costs
//! to bring it there, and the number of field lines through a closed surface.
//!
//! All lengths are in meters, charges in coulombs, fields in volts per meter.

use super::lines::trace;
use super::vector::{add, dot, length, scale, sub};
use std::f64::consts::{PI, TAU};

/// Coulomb's constant in N·m²/C² (CODATA 2022).
pub const COULOMB: f64 = 8.987_551_786_2e9;

/// How much charge makes how many field lines (ε₀, the permittivity of empty space), in C/(V·m).
pub const PERMITTIVITY: f64 = 1.0 / (4.0 * PI * COULOMB);

/// A charge in one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Charge {
    /// Its place in meters.
    pub place: [f64; 3],
    /// Its charge in coulombs.
    pub amount: f64,
}

/// Electric field at a place: the force on a charge there, divided by that charge.
///
/// The field of a charge at its own place has no direction, so it is left out.
///
/// # Examples
///
/// ```
/// use algorithms::fields::electric::{Charge, field};
///
/// // One nanocoulomb, seen from a distance of 10 cm.
/// let charge = Charge { place: [0.0; 3], amount: 1e-9 };
/// let [x, y, z] = field(&[charge], [0.1, 0.0, 0.0]);
/// assert!((x - 898.755).abs() < 1e-3 && y == 0.0 && z == 0.0);
/// ```
#[must_use]
pub fn field(charges: &[Charge], at: [f64; 3]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for charge in charges {
        let away = sub(at, charge.place);
        let distance_squared = dot(away, away);
        if distance_squared > 0.0 {
            let strength = COULOMB * charge.amount / distance_squared;
            sum = add(sum, scale(away, strength / distance_squared.sqrt()));
        }
    }
    sum
}

/// Potential at a place in volts: the energy that it costs to bring a charge there from far away,
/// divided by that charge. It is infinite at the place of a charge.
#[must_use]
pub fn potential(charges: &[Charge], at: [f64; 3]) -> f64 {
    let real = charges.iter().filter(|c| c.amount != 0.0);
    real.map(|c| COULOMB * c.amount / length(sub(at, c.place)))
        .sum()
}

/// Field lines in the plane z = 0, for charges in that plane.
///
/// The strongest charge gets `count` lines, and the others get fewer in proportion. They start
/// evenly around a charge, at the distance `radius`. They end at another charge, or outside of the
/// square around the origin that goes from `-reach` to `reach`. A charge that lines of others have
/// reached only starts lines in the gaps.
///
/// Every line goes away from its first charge, so a line from a negative charge runs against the
/// field.
#[must_use]
pub fn field_lines(
    charges: &[Charge],
    count: usize,
    radius: f64,
    reach: f64,
) -> Vec<Vec<[f64; 3]>> {
    let charges: Vec<Charge> = charges
        .iter()
        .copied()
        .filter(|c| c.amount != 0.0)
        .collect();
    let mut order: Vec<usize> = (0..charges.len()).collect();
    order.sort_by(|&a, &b| charges[b].amount.abs().total_cmp(&charges[a].amount.abs()));
    let nearest = |at: [f64; 3]| {
        let distances = charges.iter().map(|c| length(sub(at, c.place)));
        distances
            .enumerate()
            .fold((0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a })
    };

    let mut lines = Vec::new();
    let mut arrivals: Vec<Vec<f64>> = vec![Vec::new(); charges.len()];
    for &from in &order {
        let Charge { place, amount } = charges[from];
        let share = amount.abs() / charges[order[0]].amount.abs();
        let own = (count as f64 * share).round();
        let gap = TAU / own;
        // Near a charge the field bends quickly, so the steps are short there.
        let step_at = |at: [f64; 3]| {
            let (_, distance) = nearest(at);
            let inside = at[0].abs() < reach && at[1].abs() < reach;
            let step = (0.12 * distance).min(0.05 * reach) * amount.signum();
            (inside && distance > 0.99 * radius).then_some(step)
        };
        for k in 0..own as usize {
            let angle = (k as f64 + 0.5) * gap;
            let turn = |other: &f64| ((other - angle + PI).rem_euclid(TAU) - PI).abs();
            if arrivals[from].iter().any(|other| turn(other) < 0.55 * gap) {
                continue;
            }
            let start = add(place, [radius * angle.cos(), radius * angle.sin(), 0.0]);
            let line = trace(|at| field(&charges, at), start, step_at, 2000);
            let end = line[line.len() - 1];
            let (to, distance) = nearest(end);
            if distance <= radius && to != from {
                let [x, y, _] = sub(end, charges[to].place);
                arrivals[to].push(y.atan2(x));
            }
            lines.push(line);
        }
    }
    lines
}

/// Flux of the field out of a sphere in volt meters, added up patch by patch.
///
/// The sphere is cut into `rings` × 2 `rings` patches of equal area. Each of them adds the part of
/// the field that goes straight out, times its area. The law of Gauss says that the sum is the
/// charge inside divided by [`PERMITTIVITY`], no matter where that charge is.
#[must_use]
pub fn flux_through_sphere(charges: &[Charge], center: [f64; 3], radius: f64, rings: usize) -> f64 {
    let around = 2 * rings;
    let mut sum = 0.0;
    for ring in 0..rings {
        // Slices of a sphere with the same height have the same area, as Archimedes found.
        let z = 1.0 - (2 * ring + 1) as f64 / rings as f64;
        let across = (1.0 - z * z).sqrt();
        for k in 0..around {
            let (sin, cos) = ((k as f64 + 0.5) * TAU / around as f64).sin_cos();
            let out = [across * cos, across * sin, z];
            sum += dot(field(charges, add(center, scale(out, radius))), out);
        }
    }
    sum * 4.0 * PI * radius * radius / (rings * around) as f64
}

/// Sum of the charges inside a sphere, in coulombs.
#[must_use]
pub fn charge_inside(charges: &[Charge], center: [f64; 3], radius: f64) -> f64 {
    let inside = |c: &&Charge| length(sub(c.place, center)) < radius;
    charges.iter().filter(inside).map(|c| c.amount).sum()
}
