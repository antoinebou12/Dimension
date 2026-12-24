//! Tells whether a point is inside a closed mesh.

use crate::TriMesh;

/// Answers many "is this point inside the mesh?" questions.
///
/// It sends a ray along +X and adds up the faces it leaves through, minus those it enters through.
/// Seen along the ray, every edge is compared in the same way by both of its triangles, so a ray
/// through an edge or a corner still counts exactly one of them.
///
/// # Examples
///
/// ```
/// use geometry::{InsideTest, TriMesh};
/// let ball = TriMesh::icosphere(1.0, 2);
/// let test = InsideTest::new(&ball);
/// assert!(test.contains([0.0, 0.0, 0.0]));
/// assert!(!test.contains([0.0, 1.1, 0.0]));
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

    /// `true` if `point` is inside. The answer for a point on the surface is arbitrary.
    #[must_use]
    pub fn contains(&self, point: [f32; 3]) -> bool {
        self.winding(point.map(f64::from)) != 0
    }

    /// How many times the surface wraps around the point: 1 inside a mesh with outward faces.
    pub(crate) fn winding(&self, [x, y, z]: [f64; 3]) -> i32 {
        let mut total = 0;
        for &i in &self.cells[self.cell(1, z) * self.side + self.cell(0, y)] {
            let t = &self.triangles[i as usize];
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
                continue;
            }
            let [a, b, c] = t;
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            // The plane of the triangle at the height of the point.
            if n[0] != 0.0 && a[0] - (n[1] * (y - a[1]) + n[2] * (z - a[2])) / n[0] > x {
                total += turn;
            }
        }
        total
    }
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
}
