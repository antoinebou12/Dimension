//! Discrete oriented polytope (k-DOP): a convex bound made of `k` planes with fixed normals.
//!
//! An AABB is the 6-DOP: three axes, two planes each. Adding diagonal axes cuts the corners off
//! and fits round or slanted shapes more tightly, while an overlap test stays a handful of
//! interval comparisons because both polytopes use the *same* axes.
//!
//! | Type | Axes | Extra planes |
//! |------|------|--------------|
//! | [`Dop6`] | 3 | none (an AABB) |
//! | [`Dop14`] | 7 | cuts the 8 corners |
//! | [`Dop18`] | 9 | cuts the 12 edges |
//! | [`Dop26`] | 13 | cuts both |

use crate::vec3::{
    add, any_perpendicular, cross, dot, len, len_sq, mul_add, normalize_or, scale, sub, V3,
};
use crate::Aabb;

const FACES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const CORNERS: [V3; 4] = [
    [1.0, 1.0, 1.0],
    [1.0, 1.0, -1.0],
    [1.0, -1.0, 1.0],
    [1.0, -1.0, -1.0],
];
const EDGES: [V3; 6] = [
    [1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, 1.0, -1.0],
];

/// k-DOP with `N` axes and therefore `k = 2 * N` planes.
///
/// Use the aliases [`Dop6`], [`Dop14`], [`Dop18`], and [`Dop26`]. Bounds are stored as
/// projections onto [`AXES`](Self::AXES), which are deliberately not unit length: `(1, 1, 0) · p`
/// is one addition.
///
/// # Examples
///
/// ```
/// use collision::{Dop14, Dop6};
/// // Two corner-to-corner octahedra: their AABBs overlap, the shapes do not.
/// let octa = |c: f32| {
///     [[c + 1.0, c, c], [c - 1.0, c, c], [c, c + 1.0, c], [c, c - 1.0, c], [c, c, c + 1.0], [c, c, c - 1.0]]
/// };
/// let (a, b) = (octa(0.0), octa(0.9));
/// assert!(Dop6::from_points(&a).intersects(&Dop6::from_points(&b)));
/// assert!(!Dop14::from_points(&a).intersects(&Dop14::from_points(&b)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KDop<const N: usize> {
    /// Smallest projection of the content onto each axis.
    pub min: [f32; N],
    /// Largest projection of the content onto each axis.
    pub max: [f32; N],
}

/// 6-DOP: an axis-aligned box.
pub type Dop6 = KDop<3>;
/// 14-DOP: a box with its 8 corners cut.
pub type Dop14 = KDop<7>;
/// 18-DOP: a box with its 12 edges cut.
pub type Dop18 = KDop<9>;
/// 26-DOP: a box with corners and edges cut.
pub type Dop26 = KDop<13>;

impl<const N: usize> KDop<N> {
    /// The slab axes. The three coordinate axes always come first.
    pub const AXES: [[f32; 3]; N] = {
        assert!(
            N == 3 || N == 7 || N == 9 || N == 13,
            "supported k-DOPs have 3, 7, 9, or 13 axes"
        );
        let mut axes = [[0.0; 3]; N];
        let mut i = 0;
        while i < N {
            axes[i] = if i < 3 {
                FACES[i]
            } else if N == 9 {
                EDGES[i - 3]
            } else if i < 7 {
                CORNERS[i - 3]
            } else {
                EDGES[i - 7]
            };
            i += 1;
        }
        axes
    };

    /// A k-DOP that contains nothing. It is the identity of [`union`](Self::union).
    pub const EMPTY: Self = Self {
        min: [f32::INFINITY; N],
        max: [f32::NEG_INFINITY; N],
    };

    /// Tightest k-DOP around a set of points.
    #[must_use]
    pub fn from_points(points: &[[f32; 3]]) -> Self {
        let mut out = Self::EMPTY;
        for &p in points {
            out.insert(p);
        }
        out
    }

    /// Tightest k-DOP around an AABB.
    #[must_use]
    pub fn from_aabb(aabb: &Aabb) -> Self {
        Self::from_points(&aabb.corners())
    }

    /// Grows the k-DOP to contain `p`.
    pub fn insert(&mut self, p: [f32; 3]) {
        for i in 0..N {
            let d = dot(Self::AXES[i], p);
            self.min[i] = self.min[i].min(d);
            self.max[i] = self.max[i].max(d);
        }
    }

    /// Smallest k-DOP that contains both.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }

    /// The same k-DOP moved by `offset`. Costs one dot product per axis.
    #[must_use]
    pub fn translated(&self, offset: [f32; 3]) -> Self {
        let d: [f32; N] = std::array::from_fn(|i| dot(Self::AXES[i], offset));
        Self {
            min: std::array::from_fn(|i| self.min[i] + d[i]),
            max: std::array::from_fn(|i| self.max[i] + d[i]),
        }
    }

    /// Index of the first axis on which the two are apart, or `None` if they may overlap.
    #[must_use]
    pub fn separating_axis(&self, other: &Self) -> Option<usize> {
        (0..N).find(|&i| self.min[i] > other.max[i] || other.min[i] > self.max[i])
    }

    /// Returns `true` if the intervals overlap on every axis.
    ///
    /// Conservative, like any bounding volume: `false` proves the contents are apart, `true`
    /// means they might touch.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.separating_axis(other).is_none()
    }

    /// Returns `true` if `p` is inside or on the surface.
    #[must_use]
    pub fn contains_point(&self, p: [f32; 3]) -> bool {
        (0..N).all(|i| {
            let d = dot(Self::AXES[i], p);
            self.min[i] <= d && d <= self.max[i]
        })
    }

    /// The bounding box of the k-DOP: its first three slabs.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        Aabb::new(
            [self.min[0], self.min[1], self.min[2]],
            [self.max[0], self.max[1], self.max[2]],
        )
    }

    /// Ray intersection (slab method). Returns the entry distance, or `0` from the inside.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<f32> {
        let mut enter = 0.0_f32;
        let mut exit = f32::INFINITY;
        for i in 0..N {
            let o = dot(Self::AXES[i], *origin);
            let d = dot(Self::AXES[i], *dir);
            if d.abs() < 1e-8 {
                if o < self.min[i] || o > self.max[i] {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((self.min[i] - o) / d, (self.max[i] - o) / d);
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
        }
        (enter <= exit).then_some(enter)
    }

    /// Polygons that bound the k-DOP, for drawing. Planes that only touch it are left out.
    #[must_use]
    pub fn faces(&self) -> Vec<Vec<[f32; 3]>> {
        self.faces_with_normals().map(|(_, poly)| poly).collect()
    }

    /// Enclosed volume. Useful to compare how tightly different `N` fit the same points.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{Aabb, Dop26};
    /// let d = Dop26::from_aabb(&Aabb::new([0.0; 3], [2.0, 1.0, 1.0]));
    /// assert!((d.volume() - 2.0).abs() < 1e-3);
    /// ```
    #[must_use]
    pub fn volume(&self) -> f32 {
        let center = self.aabb().center();
        self.faces_with_normals()
            .map(|(n, poly)| {
                let mut area = [0.0; 3];
                for k in 1..poly.len() - 1 {
                    area = add(
                        area,
                        cross(sub(poly[k], poly[0]), sub(poly[k + 1], poly[0])),
                    );
                }
                dot(sub(poly[0], center), n) * len(area) / 6.0
            })
            .sum()
    }

    /// Each face as `(unit normal, polygon)`: a huge square on the plane, clipped by all others.
    fn faces_with_normals(&self) -> impl Iterator<Item = (V3, Vec<V3>)> + '_ {
        let aabb = self.aabb();
        let center = aabb.center();
        let size = len(sub(aabb.max, aabb.min)).max(1e-6);
        let planes = (0..2 * N).map(move |k| {
            let inv = 1.0 / len(Self::AXES[k / 2]);
            let axis = scale(Self::AXES[k / 2], inv);
            if k % 2 == 0 {
                (axis, self.max[k / 2] * inv)
            } else {
                (scale(axis, -1.0), -self.min[k / 2] * inv)
            }
        });
        let all: Vec<(V3, f32)> = planes.collect();
        (0..2 * N).filter_map(move |k| {
            let (n, d) = all[k];
            let u = any_perpendicular(n);
            let v = cross(n, u);
            let on_plane = mul_add(center, n, d - dot(n, center));
            let corner = |a: f32, b: f32| mul_add(mul_add(on_plane, u, a * size), v, b * size);
            let mut poly = vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ];
            for (j, &(m, e)) in all.iter().enumerate() {
                if j != k {
                    poly = clip(&poly, m, e + 1e-6 * size);
                }
            }
            poly.dedup_by(|a, b| len_sq(sub(*a, *b)) < 1e-9 * size * size);
            let area = (1..poly.len().max(2) - 1).fold([0.0; 3], |s, i| {
                add(s, cross(sub(poly[i], poly[0]), sub(poly[i + 1], poly[0])))
            });
            (poly.len() >= 3 && len(area) > 1e-5 * size * size).then(|| (normalize_or(n, n), poly))
        })
    }
}

/// Keeps the part of a convex polygon with `n · p <= d`.
fn clip(poly: &[V3], n: V3, d: f32) -> Vec<V3> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (i, &p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (dp, dq) = (dot(n, p) - d, dot(n, q) - d);
        if dp <= 0.0 {
            out.push(p);
        }
        if dp * dq < 0.0 {
            out.push(mul_add(p, sub(q, p), dp / (dp - dq)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball_points(n: usize) -> Vec<V3> {
        (0..n)
            .map(|i| {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
                let r = (1.0 - y * y).sqrt();
                let a = i as f32 * 2.399_963;
                [r * a.cos(), y, r * a.sin()]
            })
            .collect()
    }

    #[test]
    fn more_planes_fit_a_ball_more_tightly() {
        let pts = ball_points(2000);
        let v6 = Dop6::from_points(&pts).volume();
        let v14 = Dop14::from_points(&pts).volume();
        let v18 = Dop18::from_points(&pts).volume();
        let v26 = Dop26::from_points(&pts).volume();
        assert!((v6 - 8.0).abs() < 0.1, "{v6}");
        assert!(v14 < v6 && v18 < v14 && v26 < v18, "{v6} {v14} {v18} {v26}");
        assert!(v26 > 4.0 / 3.0 * std::f32::consts::PI * 0.98);
    }

    #[test]
    fn contains_its_points_and_agrees_with_the_aabb() {
        let pts = ball_points(100);
        let d = Dop26::from_points(&pts);
        assert!(pts.iter().all(|&p| d.contains_point(p)));
        assert!(!d.contains_point([0.99, 0.99, 0.0]));
        assert_eq!(d.aabb(), Dop6::from_points(&pts).aabb());
    }

    #[test]
    fn face_counts_match_the_solids() {
        let pts = ball_points(5000);
        assert_eq!(Dop6::from_points(&pts).faces().len(), 6);
        assert_eq!(Dop14::from_points(&pts).faces().len(), 14);
        assert_eq!(Dop18::from_points(&pts).faces().len(), 18);
        assert_eq!(Dop26::from_points(&pts).faces().len(), 26);
    }

    #[test]
    fn translation_moves_every_slab() {
        let pts = ball_points(50);
        let moved: Vec<V3> = pts.iter().map(|&p| add(p, [3.0, -1.0, 2.0])).collect();
        let a = Dop14::from_points(&pts).translated([3.0, -1.0, 2.0]);
        let b = Dop14::from_points(&moved);
        for i in 0..7 {
            assert!((a.min[i] - b.min[i]).abs() < 1e-5 && (a.max[i] - b.max[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn ray_hits_the_cut_corner_later_than_the_box() {
        let d = Dop14::from_points(&ball_points(5000));
        let s = normalize_or([1.0; 3], [1.0; 3]);
        let t = d.ray_intersect(&scale(s, 5.0), &scale(s, -1.0)).unwrap();
        assert!((t - 4.0).abs() < 0.01, "{t}");
        assert_eq!(d.ray_intersect(&[0.0; 3], &s), Some(0.0));
        assert!(d.ray_intersect(&scale(s, 5.0), &s).is_none());
    }
}
