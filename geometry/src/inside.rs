//! Tells whether a point is inside a mesh, by its winding number.

use crate::TriMesh;

/// One place where a ray along +X goes through the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// Index of the triangle in the mesh.
    pub triangle: u32,
    /// Where on the X axis.
    pub x: f64,
    /// 1 if the ray leaves through the front of the triangle, -1 if it enters.
    pub turn: i32,
}

/// A piece of a line along X in which the winding number stays the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Where it starts and ends on the X axis.
    pub range: [f64; 2],
    /// The winding number between them.
    pub winding: i32,
}

/// Answers many "is this point inside the mesh?" questions.
///
/// It sends a ray along +X and adds up the faces it leaves through, minus those it enters through.
/// Seen along the ray, every edge is compared in the same way by both of its triangles, so a ray
/// through an edge or a corner still counts exactly one of them.
///
/// The sum is the winding number: how many times the surface wraps around the point. Parts of a
/// mesh may overlap or face inward, and then it can be any whole number.
///
/// # Examples
///
/// ```
/// use geometry::{InsideTest, TriMesh};
/// let ball = TriMesh::icosphere(1.0, 2);
/// let test = InsideTest::new(&ball);
/// assert!(test.contains([0.0, 0.0, 0.0]));
/// assert!(!test.contains([0.0, 1.1, 0.0]));
///
/// // From the left, the ray enters the ball and leaves it again.
/// let turns: i32 = test.crossings([-2.0, 0.0, 0.0]).map(|c| c.turn).sum();
/// assert_eq!((turns, test.winding([0.0; 3])), (0, 1));
/// ```
#[derive(Clone, Debug)]
pub struct InsideTest {
    triangles: Vec<[[f64; 3]; 3]>,
    /// Triangles by where they are in the YZ plane, `side` × `side` cells.
    cells: Vec<Vec<u32>>,
    side: usize,
    low: [f64; 2],
    per_cell: [f64; 2],
}

impl InsideTest {
    /// Prepares a closed mesh whose faces are all turned the same way.
    #[must_use]
    pub fn new(mesh: &TriMesh) -> Self {
        let corner = |i: u32| mesh.positions[i as usize].map(f64::from);
        Self::from_triangles(mesh.indices.iter().map(|t| t.map(corner)).collect())
    }

    pub(crate) fn from_triangles(triangles: Vec<[[f64; 3]; 3]>) -> Self {
        let side = ((triangles.len() as f64).sqrt() as usize).clamp(1, 128);
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in triangles.iter().flatten() {
            for k in 0..2 {
                low[k] = low[k].min(p[k + 1]);
                high[k] = high[k].max(p[k + 1]);
            }
        }
        let per_cell = [0, 1].map(|k| side as f64 / (high[k] - low[k]).max(1e-300));
        let mut test = Self {
            triangles,
            cells: vec![Vec::new(); side * side],
            side,
            low,
            per_cell,
        };
        for (i, t) in test.triangles.iter().enumerate() {
            let [[y0, y1], [z0, z1]] = [0, 1].map(|k| {
                let all = t.map(|p| p[k + 1]);
                let low = all.into_iter().fold(f64::INFINITY, f64::min);
                let high = all.into_iter().fold(f64::NEG_INFINITY, f64::max);
                [test.cell(k, low), test.cell(k, high)]
            });
            for z in z0..=z1 {
                for y in y0..=y1 {
                    test.cells[z * side + y].push(i as u32);
                }
            }
        }
        test
    }

    /// Column or row of a coordinate, moved to the border if it is outside.
    fn cell(&self, k: usize, v: f64) -> usize {
        (((v - self.low[k]) * self.per_cell[k]).max(0.0) as usize).min(self.side - 1)
    }

    /// `true` if `point` is inside, which means that its winding number is not zero. The answer for
    /// a point on the surface is arbitrary.
    #[must_use]
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.winding(point.map(f64::from)) != 0
    }

    /// How many times the surface wraps around the point: 1 inside a mesh with outward faces.
    ///
    /// The mesh must be closed. Next to a hole, the answer depends on what the ray hits; see
    /// [`average_winding`](Self::average_winding).
    #[must_use]
    pub fn winding(&self, point: [f64; 3]) -> i32 {
        self.crossings(point).map(|c| c.turn).sum()
    }

    /// Every place where a ray from `point` along +X goes through the surface, in no particular
    /// order. Their turns add up to the [`winding`](Self::winding) number.
    pub fn crossings(&self, [x, y, z]: [f64; 3]) -> impl Iterator<Item = Crossing> + '_ {
        let near = &self.cells[self.cell(1, z) * self.side + self.cell(0, y)];
        near.iter().filter_map(move |&triangle| {
            let t = &self.triangles[triangle as usize];
            let mut turn = 0;
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if (a[2] > z) == (b[2] > z) {
                    continue;
                }
                let upward = b[2] > z;
                let (low, high) = if upward { (a, b) } else { (b, a) };
                if y < low[1] + (z - low[2]) * (high[1] - low[1]) / (high[2] - low[2]) {
                    turn += if upward { 1 } else { -1 };
                }
            }
            if turn == 0 {
                return None;
            }
            let [a, b, c] = *t;
            let n = cross(sub(b, a), sub(c, a));
            // The plane of the triangle at the height of the point.
            let at = a[0] - (n[1] * (y - a[1]) + n[2] * (z - a[2])) / n[0];
            (n[0] != 0.0 && at > x).then_some(Crossing {
                triangle,
                x: at,
                turn,
            })
        })
    }

    /// The [`crossings`](Self::crossings) of a ray from near to far.
    #[must_use]
    pub fn ordered_crossings(&self, point: [f64; 3]) -> Vec<Crossing> {
        let mut all: Vec<_> = self.crossings(point).collect();
        all.sort_by(|a, b| a.x.total_cmp(&b.x));
        all
    }

    /// The pieces of a line along X at the height (`y`, `z`) that are inside of a closed mesh, from
    /// left to right.
    ///
    /// Between two crossings, the winding number stays the same. So one ray answers for all points
    /// of the line, and a few hundred rays are enough for a picture of a slice.
    ///
    /// # Examples
    ///
    /// ```
    /// use geometry::{InsideTest, TriMesh};
    /// let test = InsideTest::new(&TriMesh::cuboid([1.0, 0.5, 0.5]));
    /// let inside = test.stretches([0.1, 0.2]);
    /// assert_eq!((inside.len(), inside[0].range, inside[0].winding), (1, [-1.0, 1.0], 1));
    /// ```
    #[must_use]
    pub fn stretches(&self, [y, z]: [f64; 2]) -> Vec<Stretch> {
        let crossings = self.ordered_crossings([f64::NEG_INFINITY, y, z]);
        // Passing a crossing takes its turn away from what is still ahead.
        let mut winding: i32 = crossings.iter().map(|c| c.turn).sum();
        let pairs = crossings.windows(2).map(|pair| {
            winding -= pair[0].turn;
            Stretch {
                range: [pair[0].x, pair[1].x],
                winding,
            }
        });
        pairs
            .filter(|s| s.winding != 0 && s.range[1] > s.range[0])
            .collect()
    }

    /// The winding number as the average over rays in all directions, which also works for a mesh
    /// with holes. There it is a fraction that fades from 1 to 0 through the hole.
    ///
    /// Each triangle adds the part of the view that it covers from `point`, its solid angle. This
    /// visits every triangle, so for a closed mesh [`winding`](Self::winding) is much faster.
    ///
    /// Jacobson et al., *Robust inside-outside segmentation using generalized winding numbers*,
    /// 2013, with the solid angle of Van Oosterom and Strackee, 1983.
    ///
    /// # Examples
    ///
    /// ```
    /// use geometry::{InsideTest, TriMesh};
    /// let mut ball = TriMesh::icosphere(1.0, 3);
    /// let half = |t: &[u32; 3]| t.iter().all(|v| ball.positions[*v as usize][1] < 1e-6);
    /// ball.indices = ball.indices.iter().copied().filter(half).collect();
    /// // From the middle of a bowl, half of the view is covered.
    /// let bowl = InsideTest::new(&ball).average_winding([0.0; 3]);
    /// assert!((bowl - 0.5).abs() < 0.05);
    /// ```
    #[must_use]
    pub fn average_winding(&self, point: [f64; 3]) -> f64 {
        let covered = |t: &[[f64; 3]; 3]| {
            let [a, b, c] = t.map(|p| sub(p, point));
            let [la, lb, lc] = [a, b, c].map(|v| dot(v, v).sqrt());
            let volume = dot(a, cross(b, c));
            let rest = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
            2.0 * volume.atan2(rest)
        };
        self.triangles.iter().map(covered).sum::<f64>() / (4.0 * std::f64::consts::PI)
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_through_edges_and_corners_count_once() {
        // With these points, a ray along X passes exactly through corners and diagonals of the box.
        let cube = InsideTest::new(&TriMesh::cuboid([1.0; 3]));
        for y in -3..=3 {
            for z in -3..=3 {
                for x in -3..=3 {
                    let p = [x, y, z].map(|v| 0.5 * v as f32 + 1e-4);
                    let inside = p.iter().all(|v| v.abs() < 1.0);
                    assert_eq!(cube.contains(p), inside, "{p:?}");
                }
            }
        }
        let ball = InsideTest::new(&TriMesh::icosphere(1.0, 3));
        for i in 0..200 {
            let x = 0.01 * i as f32;
            assert_eq!(ball.contains([x, 0.0, 0.0]), x < 0.995, "{x}");
            assert_eq!(ball.contains([0.0, x, 0.0]), x < 0.995, "{x}");
        }
    }

    #[test]
    fn a_hole_is_outside() {
        let ring = InsideTest::new(&TriMesh::torus(1.0, 0.3, 24, 12));
        assert!(!ring.contains([0.0, 0.0, 0.0]));
        assert!(ring.contains([1.0, 0.0, 0.0]) && ring.contains([-0.71, 0.0, 0.71]));
    }

    /// One mesh from two, where the second one may face inward.
    fn joined(a: &TriMesh, b: &TriMesh, inward: bool) -> TriMesh {
        let mut mesh = a.clone();
        let first = a.positions.len() as u32;
        mesh.positions.extend(&b.positions);
        mesh.indices.extend(b.indices.iter().map(|t| {
            let [i, j, k] = t.map(|v| v + first);
            if inward {
                [i, k, j]
            } else {
                [i, j, k]
            }
        }));
        mesh
    }

    fn ball_at(x: f32) -> TriMesh {
        TriMesh::icosphere(1.0, 3).map_positions(|p| [p[0] + x, p[1], p[2]])
    }

    #[test]
    fn overlapping_and_inward_parts_add_up() {
        let points = [-2.5, -1.0, 0.1, 1.0, 2.5].map(|x| [x, 0.05, 0.02]);
        for (inward, want) in [(false, [0, 1, 2, 1, 0]), (true, [0, 1, 0, -1, 0])] {
            let test = InsideTest::new(&joined(&ball_at(-0.7), &ball_at(0.7), inward));
            assert_eq!(points.map(|p| test.winding(p)), want);
            for p in points {
                let average = test.average_winding(p);
                assert!((average - f64::from(test.winding(p))).abs() < 1e-9, "{p:?}");
            }
        }
    }

    #[test]
    fn crossings_lie_on_their_triangles_and_alternate() {
        let mesh = TriMesh::torus(1.0, 0.3, 48, 24);
        let test = InsideTest::new(&mesh);
        let mut found: Vec<_> = test.crossings([-3.0, 0.05, 0.02]).collect();
        found.sort_by(|a, b| a.x.total_cmp(&b.x));
        let turns: Vec<_> = found.iter().map(|c| c.turn).collect();
        assert_eq!(turns, [-1, 1, -1, 1]);
        for c in found {
            let t = mesh.triangle(c.triangle as usize);
            let range =
                |f: fn(f32, f32) -> f32| f64::from(t.iter().map(|p| p[0]).reduce(f).unwrap());
            assert!(
                c.x > range(f32::min) - 1e-6 && c.x < range(f32::max) + 1e-6,
                "{c:?}"
            );
        }
    }

    #[test]
    fn a_hole_makes_rays_disagree_but_not_the_average() {
        // A ball without its right side: the ray along +X leaves through the hole.
        let mut open = TriMesh::icosphere(1.0, 4);
        let positions = open.positions.clone();
        open.indices
            .retain(|t| t.iter().all(|v| positions[*v as usize][0] < 0.5));
        let turned = open.map_positions(|p| [-p[0], p[1], -p[2]]);
        let [ahead, behind] = [&open, &turned].map(InsideTest::new);
        let middle = [0.01, 0.02, 0.03];
        assert_eq!((ahead.winding(middle), behind.winding(middle)), (0, 1));
        // The hole starts at 60 degrees from the axis, which is a quarter of the view.
        let average = ahead.average_winding([0.0; 3]);
        assert!((average - 0.75).abs() < 0.03, "{average}");
        assert!((average - behind.average_winding([0.0; 3])).abs() < 1e-6);
    }
}
