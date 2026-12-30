//! Cuts a body into Voronoi cells: each piece has all places that are nearer to its seed than to any
//! other seed. A cell starts as the whole box, and the plane in the middle between its seed and each
//! neighbor cuts something off (Sutherland and Hodgman, 1974).

use super::super::rigid_body::{RigidBody, length, sub};
use crate::robots::pose::{add, cross, dot, scaled};
use crate::statistic::random::Pcg32;

/// The flat side of a piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// Its corners, counterclockwise from outside.
    pub corners: Vec<usize>,
    /// The piece behind it, or `None` for the surface of the body.
    pub behind: Option<usize>,
}

/// A convex piece of a body.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its corners.
    pub points: Vec<[f64; 3]>,
    /// All its sides.
    pub sides: Vec<Side>,
}

impl Piece {
    /// A box between two corners.
    #[must_use]
    pub fn block(low: [f64; 3], high: [f64; 3]) -> Self {
        let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 0 { low[k] } else { high[k] });
        let sides = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        Self {
            points: (0..8).map(corner).collect(),
            sides: sides
                .map(|corners| Side {
                    corners: corners.into(),
                    behind: None,
                })
                .into(),
        }
    }

    /// Cuts off everything with `normal` · place > `limit`. The new side belongs to `behind`.
    fn cut(&mut self, normal: [f64; 3], limit: f64, behind: usize) {
        let out: Vec<_> = self
            .points
            .iter()
            .map(|&p| dot(p, normal) - limit)
            .collect();
        if out.iter().all(|&d| d <= 0.0) {
            return;
        }
        let mut crossings: Vec<([usize; 2], usize)> = Vec::new();
        let mut next: Vec<(usize, usize)> = Vec::new();
        for side in &mut self.sides {
            let (mut kept, mut left, mut came) = (Vec::new(), None, None);
            for (k, &a) in side.corners.iter().enumerate() {
                let b = side.corners[(k + 1) % side.corners.len()];
                if out[a] <= 0.0 {
                    kept.push(a);
                }
                if (out[a] <= 0.0) == (out[b] <= 0.0) {
                    continue;
                }
                let edge = [a.min(b), a.max(b)];
                let known = crossings.iter().find(|c| c.0 == edge).map(|c| c.1);
                let new = known.unwrap_or_else(|| {
                    let [p, q] = edge.map(|i| self.points[i]);
                    let t = out[edge[0]] / (out[edge[0]] - out[edge[1]]);
                    self.points.push(add(p, scaled(sub(q, p), t)));
                    crossings.push((edge, self.points.len() - 1));
                    self.points.len() - 1
                });
                kept.push(new);
                if out[a] <= 0.0 {
                    left = Some(new);
                } else {
                    came = Some(new);
                }
            }
            side.corners = kept;
            // The new side runs along the same edge the other way around.
            next.extend(came.zip(left));
        }
        self.sides.retain(|side| side.corners.len() > 2);
        let mut corners: Vec<usize> = next.first().map(|n| n.0).into_iter().collect();
        while let Some(&(_, to)) = next.iter().find(|n| Some(&n.0) == corners.last())
            && to != corners[0]
            && corners.len() <= next.len()
        {
            corners.push(to);
        }
        if corners.len() > 2 {
            let behind = Some(behind);
            self.sides.push(Side { corners, behind });
        }
        self.forget_unused_points();
    }

    fn forget_unused_points(&mut self) {
        let mut names = vec![usize::MAX; self.points.len()];
        let mut points = Vec::new();
        for i in self.sides.iter_mut().flat_map(|side| &mut side.corners) {
            if names[*i] == usize::MAX {
                names[*i] = points.len();
                points.push(self.points[*i]);
            }
            *i = names[*i];
        }
        self.points = points;
    }

    /// All sides as triangles. Two pieces split the side between them in the same way.
    pub fn triangles(&self) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
        self.sides.iter().flat_map(|side| fan(&self.outline(side)))
    }

    /// The corners of a side as places.
    #[must_use]
    pub fn outline(&self, side: &Side) -> Vec<[f64; 3]> {
        side.corners.iter().map(|&i| self.points[i]).collect()
    }

    /// The volume in cubic meters.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.triangles()
            .map(|[a, b, c]| dot(a, cross(b, c)) / 6.0)
            .sum()
    }

    /// A body at rest with this shape, for a density in kg/m³.
    #[must_use]
    pub fn body(&self, density: f64) -> RigidBody {
        // The volume, and the integrals of x and of x·y over tetrahedra that start at a corner.
        let origin = self.points[0];
        let (mut volume, mut first, mut second) = (0.0, [0.0; 3], [[0.0; 3]; 3]);
        for corners in self.triangles() {
            let [a, b, c] = corners.map(|p| sub(p, origin));
            let part = dot(a, cross(b, c)) / 6.0;
            let sum = add(add(a, b), c);
            volume += part;
            first = add(first, scaled(sum, part / 4.0));
            for (i, row) in second.iter_mut().enumerate() {
                for (k, value) in row.iter_mut().enumerate() {
                    *value +=
                        part / 20.0 * (a[i] * a[k] + b[i] * b[k] + c[i] * c[k] + sum[i] * sum[k]);
                }
            }
        }
        let middle = scaled(first, 1.0 / volume);
        let spread = |i: usize, k: usize| density * (second[i][k] - volume * middle[i] * middle[k]);
        let all = spread(0, 0) + spread(1, 1) + spread(2, 2);
        let inertia = [0, 1, 2].map(|i| {
            [0, 1, 2].map(|k| {
                if i == k {
                    all - spread(i, i)
                } else {
                    -spread(i, k)
                }
            })
        });
        RigidBody::new(add(origin, middle), density * volume, inertia)
    }
}

/// Triangles of a flat outline. They start at its lowest corner, so that both sides of a cut agree.
fn fan(outline: &[[f64; 3]]) -> Vec<[[f64; 3]; 3]> {
    let count = outline.len();
    let order = |a: &[f64; 3], b: &[f64; 3]| {
        let far = (0..3).find(|&k| (a[k] - b[k]).abs() > 1e-9).unwrap_or(0);
        a[far].total_cmp(&b[far])
    };
    let first = (0..count)
        .min_by(|&i, &j| order(&outline[i], &outline[j]))
        .unwrap_or(0);
    let at = |i: usize| outline[(first + i) % count];
    (1..count - 1).map(|i| [at(0), at(i), at(i + 1)]).collect()
}

/// The Voronoi cells of seeds in a box. With `around`, the box closes to a ring in the x direction,
/// so that the first cells are neighbors of the last ones.
#[must_use]
pub fn cells(seeds: &[[f64; 3]], low: [f64; 3], high: [f64; 3], around: bool) -> Vec<Piece> {
    let wide = high[0] - low[0];
    let copies = if around {
        vec![0.0, -wide, wide]
    } else {
        vec![0.0]
    };
    let one = |&seed: &[f64; 3]| {
        let mut others: Vec<_> = seeds
            .iter()
            .enumerate()
            .flat_map(|(i, s)| copies.iter().map(move |x| (i, [s[0] + x, s[1], s[2]])))
            .filter(|(_, place)| *place != seed)
            .map(|(i, place)| (length(sub(place, seed)), i, place))
            .collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut from, mut to) = (low, high);
        if around {
            (from[0], to[0]) = (seed[0] - 0.5 * wide, seed[0] + 0.5 * wide);
        }
        let mut piece = Piece::block(from, to);
        for (far, i, place) in others {
            let reach = piece.points.iter().map(|&p| length(sub(p, seed)));
            if far > 2.0 * reach.fold(0.0, f64::max) {
                break;
            }
            let normal = sub(place, seed);
            let middle = scaled(add(place, seed), 0.5);
            piece.cut(normal, dot(normal, middle), i);
        }
        piece
    };
    seeds.iter().map(one).collect()
}

/// Seeds with even gaps between two corners: each new one is the best of some random places (Mitchell,
/// 1991). `size` tells how large the pieces around a place shall be, compared to the others.
#[must_use]
pub fn seeds(
    count: usize,
    low: [f64; 3],
    high: [f64; 3],
    seed: u64,
    size: impl Fn([f64; 3]) -> f64,
) -> Vec<[f64; 3]> {
    let mut random = Pcg32::new(seed);
    let mut found: Vec<[f64; 3]> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut best = (f64::NEG_INFINITY, low);
        for _ in 0..24 {
            let place = [0, 1, 2].map(|k| low[k] + random.unit() * (high[k] - low[k]));
            let near = found.iter().map(|&p| length(sub(p, place)));
            let gap = near.fold(1e9, f64::min) / size(place);
            if gap > best.0 {
                best = (gap, place);
            }
        }
        found.push(best.1);
    }
    found
}
