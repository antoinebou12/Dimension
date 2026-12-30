//! Least squares conformal maps: a chart gets flat, and its angles change as little as possible.
//!
//! A flat triangle keeps its angles if `u + iv` is a complex linear function on it. That is one
//! complex equation per triangle. A curved chart cannot fulfill all of them, so the squares of what
//! is left are minimized. Two corners stay fixed, or everything would shrink to a point.

use super::{cross, dot, length, square, sub, P2, P3};

/// A triangle thinner than this counts less, because rounding decides about its shape.
const THIN: f64 = 1e-4;

pub(super) struct Flattening<'a> {
    corners: &'a [[u32; 3]],
    /// Factor of each corner in the equation of each triangle, as a complex number.
    factors: Vec<[P2; 3]>,
    /// Sum of the squared factors of each vertex, and 0 for the two that stay.
    weights: Vec<f64>,
    pub uvs: Vec<P2>,
    residual: Vec<P2>,
    direction: Vec<P2>,
    /// How steep the way down is, and when that no longer matters.
    steepness: f64,
    enough: f64,
}

fn times([a, b]: P2, [c, d]: P2) -> P2 {
    [a * c - b * d, a * d + b * c]
}

fn add(a: P2, b: P2, s: f64) -> P2 {
    [a[0] + s * b[0], a[1] + s * b[1]]
}

fn unit(a: P3) -> P3 {
    let size = length(a);
    a.map(|v| if size > 0.0 { v / size } else { 0.0 })
}

/// Two directions in the plane across `normal`, so that `right × up = normal`.
pub(super) fn plane(normal: P3) -> [P3; 2] {
    let flattest = (0..3).min_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()));
    let mut other = [0.0; 3];
    other[flattest.unwrap_or(0)] = 1.0;
    let right = unit(cross(other, normal));
    [right, cross(normal, right)]
}

impl<'a> Flattening<'a> {
    /// Starts with the shadow of the chart on a plane, which is already the answer for a flat chart.
    pub fn new(points: &[P3], corners: &'a [[u32; 3]]) -> Self {
        let mut normal = [0.0; 3];
        let mut factors = Vec::with_capacity(corners.len());
        let mut weights = vec![0.0; points.len()];
        for c in corners {
            let [p, q, r] = c.map(|v| points[v as usize]);
            let (pq, pr) = (sub(q, p), sub(r, p));
            let n = cross(pq, pr);
            normal = [0, 1, 2].map(|k| normal[k] + n[k]);
            // The triangle in its own plane: p at the origin and q on the first axis.
            let base = length(pq);
            let (q, r) = ([base, 0.0], [dot(pq, pr) / base, length(n) / base]);
            let longest = square(q).max(square(r)).max(square(add(r, q, -1.0)));
            let scale = 1.0 / length(n).max(THIN * longest).sqrt();
            let f = [add(r, q, -1.0), [-r[0], -r[1]], q].map(|w| w.map(|v| v * scale));
            for k in 0..3 {
                weights[c[k] as usize] += square(f[k]);
            }
            factors.push(f);
        }

        let farthest = |from: P3| {
            let way = |v: &usize| length(sub(points[*v], from));
            let last = (0..points.len()).max_by(|a, b| way(a).total_cmp(&way(b)));
            last.unwrap_or(0)
        };
        let first = farthest(points[0]);
        let second = farthest(points[first]);
        let [right, up] = plane(unit(normal));
        let shadow = |p: P3| {
            let p = sub(p, points[first]);
            [dot(p, right), dot(p, up)]
        };
        // Turned and scaled so that the two fixed corners keep their distance in space.
        let apart = length(sub(points[second], points[first]));
        let [x, y] = shadow(points[second]);
        let short = x * x + y * y;
        let turn = if short > 0.0 {
            [x * apart / short, -y * apart / short]
        } else {
            [1.0, 0.0]
        };
        let mut uvs: Vec<P2> = points.iter().map(|p| times(shadow(*p), turn)).collect();
        uvs[second] = [apart, 0.0];
        (weights[first], weights[second]) = (0.0, 0.0);

        let size: f64 = uvs.iter().zip(&weights).map(|(p, w)| w * square(*p)).sum();
        let mut new = Self {
            corners,
            factors,
            weights,
            uvs,
            residual: Vec::new(),
            direction: Vec::new(),
            steepness: 0.0,
            enough: 1e-16 * size,
        };
        let left = new.equations(&new.uvs);
        new.residual = left.iter().map(|r| [-r[0], -r[1]]).collect();
        (new.direction, new.steepness) = new.slope();
        new
    }

    /// The left side of the equation of each triangle.
    fn equations(&self, uvs: &[P2]) -> Vec<P2> {
        let row = |(c, f): (&[u32; 3], &[P2; 3])| {
            (0..3).fold([0.0; 2], |sum, k| {
                add(sum, times(f[k], uvs[c[k] as usize]), 1.0)
            })
        };
        self.corners.iter().zip(&self.factors).map(row).collect()
    }

    /// The way down for each vertex, divided by its weight, and how steep it is.
    fn slope(&self) -> (Vec<P2>, f64) {
        let mut slope = vec![[0.0; 2]; self.uvs.len()];
        for ((c, f), r) in self.corners.iter().zip(&self.factors).zip(&self.residual) {
            for k in 0..3 {
                let own = &mut slope[c[k] as usize];
                *own = add(*own, times([f[k][0], -f[k][1]], *r), 1.0);
            }
        }
        let mut steepness = 0.0;
        for (s, w) in slope.iter_mut().zip(&self.weights) {
            if *w > 0.0 {
                steepness += square(*s) / w;
                *s = s.map(|v| v / w);
            } else {
                *s = [0.0; 2];
            }
        }
        (slope, steepness)
    }

    /// One round of conjugate gradients. Returns `false` when nothing is left to do.
    pub fn round(&mut self) -> bool {
        if self.steepness <= self.enough {
            return false;
        }
        let change = self.equations(&self.direction);
        let size: f64 = change.iter().map(|c| square(*c)).sum();
        if size <= 0.0 {
            return false;
        }
        let step = self.steepness / size;
        for (p, d) in self.uvs.iter_mut().zip(&self.direction) {
            *p = add(*p, *d, step);
        }
        for (r, c) in self.residual.iter_mut().zip(change) {
            *r = add(*r, c, -step);
        }
        let (slope, steepness) = self.slope();
        let keep = steepness / self.steepness;
        for (d, s) in self.direction.iter_mut().zip(slope) {
            *d = add(s, *d, keep);
        }
        self.steepness = steepness;
        true
    }

    /// Sum of the squares that are left, which is 0 if all angles are right.
    pub fn energy(&self) -> f64 {
        self.residual.iter().map(|r| square(*r)).sum()
    }
}
