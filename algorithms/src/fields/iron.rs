//! Soft iron, which is a magnet only as long as another magnet is close.
//!
//! The iron is cut into small grains. A field turns each grain into a dipole, and these dipoles have
//! fields of their own, which change all the others. In the end, every grain fits to the field from
//! outside plus that of all other grains,
//!
//! ```text
//! mᵢ / αᵢ = B(xᵢ) + Σⱼ Bⱼ(xᵢ)        α = 3 V / μ₀ · (μ − 1) / (μ + 2)
//! ```
//!
//! where V is the volume of the grain, Bⱼ the field of the dipole mⱼ, and μ says how many times
//! better iron carries a field than air. The formula for α is that of a ball. These are three
//! equations for each grain, and [`magnetize`] solves them with conjugate gradients.
//!
//! The idea to replace a body by dipoles that answer to each other is from Purcell and Pennypacker,
//! *Scattering and absorption of light by nonspherical dielectric grains*, 1973.

use super::magnetic::PERMEABILITY;
use super::magnets::dipole_field;
use super::vector::{add, dot, length, scale, sub};

/// The strongest that iron gets, in teslas. More field from outside changes nothing then.
pub const SATURATION: f64 = 2.1;

/// A small piece of iron.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grain {
    /// Its middle, in meters.
    pub place: [f64; 3],
    /// In cubic meters.
    pub volume: f64,
    /// What it has become, in A·m².
    pub moment: [f64; 3],
}

impl Grain {
    /// Iron that no magnet has touched yet.
    #[must_use]
    pub fn new(place: [f64; 3], volume: f64) -> Self {
        Self {
            place,
            volume,
            moment: [0.0; 3],
        }
    }

    /// Two neighbors count as at least this far apart. Two cubes side by side are a little weaker for
    /// each other than two points in their middles, by the factor that Aharoni's formula for a block
    /// of 2 : 1 : 1 gives (*Demagnetizing factors for rectangular ferromagnetic prisms*, 1998).
    fn width(&self) -> f64 {
        1.06 * self.volume.cbrt()
    }
}

/// Turns the grains into magnets in the field `outside`, which is given at the middle of each one.
///
/// `softness` is the relative permeability μ. That of iron is in the thousands, but above 100 the
/// result hardly changes any more. Returns the number of rounds that it took, at most `rounds`.
///
/// # Examples
///
/// ```
/// use algorithms::fields::iron::{Grain, magnetize};
///
/// // Two balls side by side in a field along their line help each other.
/// let ball = |x| Grain::new([x, 0.0, 0.0], 1e-6);
/// let mut pair = [ball(0.0), ball(0.013)];
/// magnetize(&mut pair, &[[0.1, 0.0, 0.0]; 2], 100.0, 20);
/// let mut alone = [ball(0.0)];
/// magnetize(&mut alone, &[[0.1, 0.0, 0.0]], 100.0, 20);
/// // Each ball sees the applied field plus the axial field of its neighbor.
/// let coupling = 3.0 * 1e-6 * (99.0 / 102.0) / (std::f64::consts::TAU * 0.013_f64.powi(3));
/// assert!((pair[0].moment[0] / alone[0].moment[0] - 1.0 / (1.0 - coupling)).abs() < 1e-10);
/// ```
pub fn magnetize(
    grains: &mut [Grain],
    outside: &[[f64; 3]],
    softness: f64,
    rounds: usize,
) -> usize {
    let answer = 3.0 / PERMEABILITY * (softness - 1.0) / (softness + 2.0);
    // With this scale, one round is enough for grains that are far apart.
    let size: Vec<f64> = grains.iter().map(|g| (answer * g.volume).sqrt()).collect();
    // What grain j does to grain i, as a matrix with the entries xx, xy, xz, yy, yz and zz.
    let mut pairs = Vec::with_capacity(grains.len() * grains.len().saturating_sub(1) / 2);
    for i in 0..grains.len() {
        for j in 0..i {
            let offset = sub(grains[i].place, grains[j].place);
            let closest = grains[i].width().max(grains[j].width());
            let both = size[i] * size[j];
            let of = |axis: [f64; 3]| scale(dipole_field(axis, offset, closest), both);
            let ([xx, xy, xz], [_, yy, yz]) = (of([1.0, 0.0, 0.0]), of([0.0, 1.0, 0.0]));
            pairs.push([xx, xy, xz, yy, yz, of([0.0, 0.0, 1.0])[2]]);
        }
    }
    let apply = |x: &[[f64; 3]]| {
        let mut out = x.to_vec();
        let mut pairs = pairs.iter();
        for i in 0..x.len() {
            let (before, own) = x.split_at(i);
            let ([a, b, c], mut sum) = (own[0], [0.0; 3]);
            for (([d, e, f], out), [xx, xy, xz, yy, yz, zz]) in
                before.iter().zip(&mut out).zip(&mut pairs)
            {
                sum[0] += xx * d + xy * e + xz * f;
                sum[1] += xy * d + yy * e + yz * f;
                sum[2] += xz * d + yz * e + zz * f;
                out[0] -= xx * a + xy * b + xz * c;
                out[1] -= xy * a + yy * b + yz * c;
                out[2] -= xz * a + yz * b + zz * c;
            }
            out[i] = sub(out[i], sum);
        }
        out
    };
    let product =
        |a: &[[f64; 3]], b: &[[f64; 3]]| a.iter().zip(b).map(|(a, b)| dot(*a, *b)).sum::<f64>();
    let start = outside.iter().zip(&size);
    let mut rest: Vec<[f64; 3]> = start.map(|(field, size)| scale(*field, *size)).collect();
    let mut way = rest.clone();
    let mut x = vec![[0.0; 3]; rest.len()];
    let mut error = product(&rest, &rest);
    let good = 1e-6 * error;
    let mut used = 0;
    while used < rounds && error > good {
        let image = apply(&way);
        let bend = product(&way, &image);
        if bend <= 0.0 {
            break;
        }
        let step = error / bend;
        for i in 0..x.len() {
            x[i] = add(x[i], scale(way[i], step));
            rest[i] = sub(rest[i], scale(image[i], step));
        }
        let next = product(&rest, &rest);
        for (way, rest) in way.iter_mut().zip(&rest) {
            *way = add(*rest, scale(*way, next / error));
        }
        (error, used) = (next, used + 1);
    }
    for ((grain, x), size) in grains.iter_mut().zip(x).zip(size) {
        let most = SATURATION / PERMEABILITY * grain.volume;
        let moment = scale(x, size);
        grain.moment = scale(moment, (most / length(moment).max(1e-30)).min(1.0));
    }
    used
}
