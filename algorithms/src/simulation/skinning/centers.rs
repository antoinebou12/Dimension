//! Skin whose points each turn around the best center for them.
//!
//! [`spherical_blend`](super::spherical_blend) mixes the turns of the bones and moves the center of
//! the joint by linear blending. That is exact at the joint, but a point farther up the arm turns
//! around the wrong place. Here every point has a center of its own. It is the middle of all parts of
//! the skin that listen to the same bones in the same way, because those parts want to stay
//! together. For an arm, that is a point on its axis, right below the point of the skin.
//!
//! The centers only depend on the skin at rest. So [`centers`] runs once, and each picture after it
//! costs as much as a dual quaternion.
//!
//! B. H. Le and J. K. Hodgins, *Real-time skeletal skinning with optimized centers of rotation*,
//! 2016.

use crate::simulation::joints::{add, cross, length, scale, sub};

/// How much two points want the same movement, from their shares. It is 0 if one of them listens to a
/// single bone, and largest if the shares are the same.
///
/// With a smaller `width`, only points with nearly the same shares count.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::centers::similarity;
///
/// let half = similarity(&[0.5, 0.5], &[0.5, 0.5], 0.1);
/// assert!(half > similarity(&[0.5, 0.5], &[0.6, 0.4], 0.1));
/// assert_eq!(similarity(&[1.0, 0.0], &[0.5, 0.5], 0.1), 0.0);
/// ```
#[must_use]
pub fn similarity(one: &[f64], other: &[f64], width: f64) -> f64 {
    let mut sum = 0.0;
    for j in 0..one.len() {
        for k in 0..j {
            let both = one[j] * one[k] * other[j] * other[k];
            let off = (one[j] * other[k] - one[k] * other[j]) / width;
            // Each pair counts twice, once in each order.
            sum += 2.0 * both * (-off * off).exp();
        }
    }
    sum
}

/// The center for each point of a skin: the mean over all triangles, weighted with their area and
/// their [`similarity`] to the point.
///
/// `shares` has a list for each point, with one number for each bone. A point that listens to a
/// single bone needs no center, so it gets its own place. Takes a time that grows with the number of
/// points times the number of triangles.
///
/// # Panics
///
/// If a triangle names a point that does not exist, or if there are fewer shares than points.
#[must_use]
pub fn centers(
    points: &[[f64; 3]],
    triangles: &[[usize; 3]],
    shares: &[Vec<f64>],
    width: f64,
) -> Vec<[f64; 3]> {
    // Area, middle and mean of the shares of each triangle.
    let parts: Vec<(f64, [f64; 3], Vec<f64>)> = triangles
        .iter()
        .map(|&[a, b, c]| {
            let [p, q, r] = [points[a], points[b], points[c]];
            let area = 0.5 * length(cross(sub(q, p), sub(r, p)));
            let mean = |((x, y), z): ((&f64, &f64), &f64)| (x + y + z) / 3.0;
            let both = shares[a].iter().zip(&shares[b]).zip(&shares[c]);
            (
                area,
                scale(add(add(p, q), r), 1.0 / 3.0),
                both.map(mean).collect(),
            )
        })
        .collect();
    let center = |(point, own): (&[f64; 3], &Vec<f64>)| {
        let (mut sum, mut whole) = ([0.0; 3], 0.0);
        for (area, middle, share) in &parts {
            let weight = area * similarity(own, share, width);
            sum = add(sum, scale(*middle, weight));
            whole += weight;
        }
        if whole > 1e-30 {
            scale(sum, 1.0 / whole)
        } else {
            *point
        }
    };
    points.iter().zip(shares).map(center).collect()
}
