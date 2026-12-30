//! Skin that is made smooth first, and gets its details back after.
//!
//! *Delta mush* starts with the skin of linear blending. It smooths this skin until all details and
//! all dents are gone. The same smoothing at rest tells which detail each point had, and this detail
//! is added again. It is stored in a small frame at each point, which turns with the skin. So the
//! shares may be rough, and nobody has to paint them carefully. But the smoothing takes many rounds
//! for each picture.
//!
//! *Direct delta mush* gives nearly the same skin without any smoothing in the picture. Smoothing is
//! a weighted mean over neighbors, so all rounds together are one sum over the bones, with 10
//! numbers for each point and bone that never change. Each point then looks for the turn that fits
//! best to how its neighborhood moved.
//!
//! J. Mancewicz, M. L. Derksen, H. Rijpkema and C. A. Wilson, *Delta Mush: smoothing deformations
//! while preserving detail*, 2014. B. H. Le and J. P. Lewis, *Direct delta mush skinning and variants*, 2019. They
//! smooth with a system of equations, and we do it in rounds.

use super::Movement;
use crate::simulation::joints::{add, cross, dot, length, rotate, scale, sub};

/// The points that are connected to each point by a triangle.
#[must_use]
pub fn neighbors(points: usize, triangles: &[[usize; 3]]) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); points];
    for [a, b, c] in triangles {
        for [p, q] in [[a, b], [b, c], [c, a], [b, a], [c, b], [a, c]] {
            if !out[*p].contains(q) {
                out[*p].push(*q);
            }
        }
    }
    out
}

/// Moves each value closer to the mean of its neighbors, several times. With a `strength` of 1 it
/// takes this mean, and with 0 it stays.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::mush::smooth;
///
/// // Two values that know each other meet in the middle.
/// let mut values = vec![[0.0], [1.0]];
/// smooth(&mut values, &[vec![1], vec![0]], 1, 0.5);
/// assert_eq!(values, [[0.5], [0.5]]);
/// ```
pub fn smooth<const N: usize>(
    values: &mut Vec<[f64; N]>,
    neighbors: &[Vec<usize>],
    rounds: usize,
    strength: f64,
) {
    let mut next = values.clone();
    for _ in 0..rounds {
        for ((new, old), around) in next.iter_mut().zip(values.iter()).zip(neighbors) {
            if around.is_empty() {
                continue;
            }
            let part = strength / around.len() as f64;
            *new = old.map(|x| (1.0 - strength) * x);
            for other in around {
                for (sum, x) in new.iter_mut().zip(&values[*other]) {
                    *sum += part * x;
                }
            }
        }
        std::mem::swap(values, &mut next);
    }
}

/// Delta mush: smooths a posed skin and puts the details back.
#[derive(Debug, Clone)]
pub struct Mush {
    neighbors: Vec<Vec<usize>>,
    triangles: Vec<[usize; 3]>,
    rounds: usize,
    strength: f64,
    /// The way from the smooth skin to the real one, in the frame of each point.
    details: Vec<[f64; 3]>,
}

impl Mush {
    /// Stores the details of a skin at rest that go away in this many rounds of [`smooth`].
    #[must_use]
    pub fn new(
        points: &[[f64; 3]],
        triangles: &[[usize; 3]],
        rounds: usize,
        strength: f64,
    ) -> Self {
        let mut mush = Self {
            neighbors: neighbors(points.len(), triangles),
            triangles: triangles.to_vec(),
            rounds,
            strength,
            details: Vec::new(),
        };
        let (soft, frames) = mush.soften(points);
        let lost = points.iter().zip(&soft).map(|(p, soft)| sub(*p, *soft));
        let detail = |(way, frame): ([f64; 3], &[[f64; 3]; 3])| frame.map(|axis| dot(way, axis));
        mush.details = lost.zip(&frames).map(detail).collect();
        mush
    }

    /// The smooth skin, and three directions at each of its points: out of the skin, to the first
    /// neighbor, and across both.
    fn soften(&self, points: &[[f64; 3]]) -> (Vec<[f64; 3]>, Vec<[[f64; 3]; 3]>) {
        let soft = self.smoothed(points);
        let mut normals = vec![[0.0; 3]; soft.len()];
        for triangle in &self.triangles {
            let [a, b, c] = triangle.map(|p| soft[p]);
            let out = cross(sub(b, a), sub(c, a));
            for p in triangle {
                normals[*p] = add(normals[*p], out);
            }
        }
        let frame = |(p, normal): (usize, &[f64; 3])| {
            let out = unit(*normal);
            let way = self.neighbors[p]
                .first()
                .map_or([1.0, 0.0, 0.0], |n| sub(soft[*n], soft[p]));
            let side = unit(sub(way, scale(out, dot(way, out))));
            [out, side, cross(out, side)]
        };
        let frames = normals.iter().enumerate().map(frame).collect();
        (soft, frames)
    }

    /// The skin after the smoothing alone, without its details.
    #[must_use]
    pub fn smoothed(&self, points: &[[f64; 3]]) -> Vec<[f64; 3]> {
        let mut soft = points.to_vec();
        smooth(&mut soft, &self.neighbors, self.rounds, self.strength);
        soft
    }

    /// The skin for points that come from another method, such as [`linear`](super::linear).
    #[must_use]
    pub fn repair(&self, points: &[[f64; 3]]) -> Vec<[f64; 3]> {
        let (soft, frames) = self.soften(points);
        let mut out = soft;
        for ((point, frame), detail) in out.iter_mut().zip(&frames).zip(&self.details) {
            for (axis, part) in frame.iter().zip(detail) {
                *point = add(*point, scale(*axis, *part));
            }
        }
        out
    }
}

fn unit(way: [f64; 3]) -> [f64; 3] {
    scale(way, 1.0 / length(way).max(1e-30))
}

/// Where a pair of indices is in the 6 numbers of a symmetric table with 3 rows.
const PLACES: [[usize; 3]; 3] = [[0, 1, 2], [1, 3, 4], [2, 4, 5]];

/// Direct delta mush: the same idea as [`Mush`], with all the smoothing done before.
#[derive(Debug, Clone)]
pub struct DirectMush {
    points: Vec<[f64; 3]>,
    /// For each point and bone: products of the coordinates, the coordinates, and the share, all of
    /// them smoothed.
    parts: Vec<Vec<[f64; 10]>>,
}

impl DirectMush {
    /// Prepares a skin at rest. `shares` has a list for each point, with one number for each bone.
    #[must_use]
    pub fn new(
        points: &[[f64; 3]],
        triangles: &[[usize; 3]],
        shares: &[Vec<f64>],
        rounds: usize,
        strength: f64,
    ) -> Self {
        let around = neighbors(points.len(), triangles);
        let bones = shares.first().map_or(0, Vec::len);
        let mut parts = vec![Vec::with_capacity(bones); points.len()];
        for bone in 0..bones {
            let own = |([x, y, z], share): (&[f64; 3], &Vec<f64>)| {
                [x * x, x * y, x * z, y * y, y * z, z * z, *x, *y, *z, 1.0].map(|v| share[bone] * v)
            };
            let mut values: Vec<_> = points.iter().zip(shares).map(own).collect();
            smooth(&mut values, &around, rounds, strength);
            for (parts, value) in parts.iter_mut().zip(values) {
                parts.push(value);
            }
        }
        Self {
            points: points.to_vec(),
            parts,
        }
    }

    /// The skin for these movements of the bones.
    ///
    /// # Panics
    ///
    /// If there are fewer movements than bones.
    #[must_use]
    pub fn posed(&self, bones: &[Movement]) -> Vec<[f64; 3]> {
        let each = self.points.iter().zip(&self.parts);
        each.map(|(point, parts)| place(*point, parts, bones))
            .collect()
    }
}

/// Finds the movement that fits best to the neighborhood of a point, and applies it.
fn place(point: [f64; 3], parts: &[[f64; 10]], bones: &[Movement]) -> [f64; 3] {
    // The middle of the neighborhood at rest and now, and the products between both.
    let (mut before, mut now) = ([0.0; 3], [0.0; 3]);
    let mut both = [[0.0; 3]; 3];
    for (part, bone) in parts.iter().zip(bones) {
        let middle = [part[6], part[7], part[8]];
        before = add(before, middle);
        now = add(
            now,
            add(rotate(bone.turn, middle), scale(bone.shift, part[9])),
        );
        for (k, places) in PLACES.iter().enumerate() {
            // The sum of place now times coordinate k at rest.
            let column = rotate(bone.turn, places.map(|i| part[i]));
            let column = add(column, scale(bone.shift, middle[k]));
            for (row, value) in both.iter_mut().zip(column) {
                row[k] += value;
            }
        }
    }
    for (row, y) in both.iter_mut().zip(now) {
        for (cell, x) in row.iter_mut().zip(before) {
            *cell -= y * x;
        }
    }
    add(now, rotate(best_turn(both), sub(point, before)))
}

/// The turn that fits best to a table of products, which holds the sum of the places after the turn
/// (rows) times the places before it (columns). It never mirrors.
///
/// The best turn is a quaternion for which a sum of squares is largest, and that is an eigenvector of
/// a symmetric table with four rows (P. B. Davenport, 1968).
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::mush::best_turn;
///
/// // A quarter turn around z sends x to y, and y to minus x.
/// let [w, x, y, z] = best_turn([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
/// assert!(x.abs() < 1e-12 && y.abs() < 1e-12);
/// assert!((w.abs() - 0.5_f64.sqrt()).abs() < 1e-12 && (w - z).abs() < 1e-12);
/// ```
#[must_use]
pub fn best_turn(b: [[f64; 3]; 3]) -> [f64; 4] {
    let sum = b[0][0] + b[1][1] + b[2][2];
    let [x, y, z] = [b[2][1] - b[1][2], b[0][2] - b[2][0], b[1][0] - b[0][1]];
    let [xy, xz, yz] = [b[0][1] + b[1][0], b[0][2] + b[2][0], b[1][2] + b[2][1]];
    largest([
        [sum, x, y, z],
        [x, 2.0 * b[0][0] - sum, xy, xz],
        [y, xy, 2.0 * b[1][1] - sum, yz],
        [z, xz, yz, 2.0 * b[2][2] - sum],
    ])
}

/// The eigenvector of the largest eigenvalue of a symmetric table whose diagonal adds up to zero.
/// Newton's method finds the eigenvalue from above, and the cofactors have the eigenvector in each
/// row (D. L. Theobald, 2005).
fn largest(mut table: [[f64; 4]; 4]) -> [f64; 4] {
    let squares: f64 = table.iter().flatten().map(|x| x * x).sum();
    let three: f64 = (0..4).map(|k| cofactor(&table, k, k)).sum();
    let four: f64 = (0..4).map(|k| table[0][k] * cofactor(&table, 0, k)).sum();
    let mut x = squares.sqrt();
    for _ in 0..40 {
        // x⁴ − squares / 2 · x² − three · x + four
        let value = ((x * x - 0.5 * squares) * x - three) * x + four;
        let slope = (4.0 * x * x - squares) * x - three;
        let step = value / slope;
        if step.is_nan() || step <= 1e-15 * x {
            break;
        }
        x -= step;
    }
    for (k, row) in table.iter_mut().enumerate() {
        row[k] -= x;
    }
    let own = [0, 1, 2, 3].map(|k| cofactor(&table, k, k).abs());
    let best = (0..4).max_by(|a, b| own[*a].total_cmp(&own[*b]));
    let row = [0, 1, 2, 3].map(|k| cofactor(&table, best.unwrap_or(0), k));
    let size = row.iter().map(|x| x * x).sum::<f64>().sqrt();
    if size > 0.0 {
        row.map(|x| x / size)
    } else {
        [1.0, 0.0, 0.0, 0.0]
    }
}

/// The determinant without a row and a column, with its sign.
fn cofactor(table: &[[f64; 4]; 4], row: usize, column: usize) -> f64 {
    let [a, b, c] = [1, 2, 3].map(|k| table[(row + k) % 4]);
    let [x, y, z] = [1, 2, 3].map(|k| (column + k) % 4);
    let sum = a[x] * (b[y] * c[z] - b[z] * c[y])
        + a[y] * (b[z] * c[x] - b[x] * c[z])
        + a[z] * (b[x] * c[y] - b[y] * c[x]);
    if (row + column).is_multiple_of(2) {
        sum
    } else {
        -sum
    }
}
