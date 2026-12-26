//! From an exact solid to triangles.
//!
//! Every face is cut without a look at its neighbors, so a corner of one face can be in the middle
//! of a side of the next one. A closed mesh needs that corner in both. All questions about it are
//! still exact, and the positions are rounded only after they are answered.

use super::{open_sides, ExactSolid, Face, Point};
use crate::hash::FastMap;
use crate::TriMesh;
use collision::{Aabb, BvhTree};

impl ExactSolid {
    /// The surface as a closed triangle mesh, with positions rounded to `f32`.
    ///
    /// Triangles that are thinner than the rounding can lose their area or turn over. The mesh stays
    /// closed all the same, because neighbors still share their corners.
    #[must_use]
    pub fn to_mesh(&self) -> TriMesh {
        let mut mesh = TriMesh::default();
        let mut index: FastMap<u32, u32> = FastMap::default();
        for outline in self.outlines() {
            let mut vertex = |point: u32| {
                *index.entry(point).or_insert_with(|| {
                    let near = self.points[point as usize].near();
                    mesh.positions.push(self.grid.position(near));
                    mesh.positions.len() as u32 - 1
                })
            };
            // A fan of triangles from one corner. If there are extra points on both sides of every
            // corner, some of these triangles would have no area. Then the fan starts in the middle.
            let n = outline.len();
            let is_free =
                |k: usize| outline[k].1 && outline[(k + 1) % n].1 && outline[(k + n - 1) % n].1;
            if let Some(start) = (0..n).find(|&k| is_free(k)) {
                let loop_at = |k: usize| outline[(start + k) % n].0;
                for k in 1..n - 1 {
                    let triangle = [loop_at(0), loop_at(k), loop_at(k + 1)];
                    let triangle = triangle.map(&mut vertex);
                    mesh.indices.push(triangle);
                }
            } else {
                let around: Vec<u32> = outline.iter().map(|&(point, _)| vertex(point)).collect();
                let mut middle = [0.0; 3];
                for (point, _) in &outline {
                    let near = self.points[*point as usize].near();
                    for k in 0..3 {
                        middle[k] += near[k] / n as f64;
                    }
                }
                mesh.positions.push(self.grid.position(middle));
                let tip = mesh.positions.len() as u32 - 1;
                mesh.indices
                    .extend((0..n).map(|k| [tip, around[k], around[(k + 1) % n]]));
            }
        }
        mesh
    }

    /// Number of sides without a partner, decided with the exact corners. It is always 0, unless a
    /// mesh that crosses itself went in.
    #[must_use]
    pub fn open_edges(&self) -> usize {
        let outlines: Vec<Vec<u32>> = self
            .outlines()
            .into_iter()
            .map(|outline| outline.into_iter().map(|(point, _)| point).collect())
            .collect();
        open_sides(outlines.iter().map(Vec::as_slice))
    }

    /// The points around every face, counter-clockwise, and if the face has a corner there. Points
    /// at the same place have the same index, and no side goes past a point of another face.
    fn outlines(&self) -> Vec<Vec<(u32, bool)>> {
        let same = self.join_points();
        let name = |face: Face, k: usize| {
            same[self.corners_of(face)[k % face.count as usize].point as usize]
        };
        // Sides that already have a partner need nothing.
        let mut balance: FastMap<[u32; 2], i32> = FastMap::default();
        for &face in &self.faces {
            for k in 0..face.count as usize {
                let (p, q) = (name(face, k), name(face, k + 1));
                *balance.entry([p.min(q), p.max(q)]).or_default() += if p < q { 1 } else { -1 };
            }
        }
        balance.retain(|_, sum| *sum != 0);
        let mut loose: Vec<u32> = balance.keys().flatten().copied().collect();
        loose.sort_unstable();
        loose.dedup();
        let boxes = loose
            .iter()
            .map(|&p| (p, bounds(&[self.points[p as usize]])));
        let tree = BvhTree::build(&boxes.collect::<Vec<_>>());

        self.faces
            .iter()
            .map(|&face| {
                let mut outline = Vec::with_capacity(face.count as usize);
                for k in 0..face.count as usize {
                    let (p, q) = (name(face, k), name(face, k + 1));
                    outline.push((p, true));
                    if balance.contains_key(&[p.min(q), p.max(q)]) {
                        let between = self.points_between(face, k, &tree);
                        outline.extend(between.into_iter().map(|point| (point, false)));
                    }
                }
                outline
            })
            .collect()
    }

    /// All points of the tree on a side of a face, in the order in which the side passes them.
    fn points_between(&self, face: Face, k: usize, tree: &BvhTree<u32>) -> Vec<u32> {
        let corners = self.corners_of(face);
        let corner = |k: usize| corners[k % corners.len()];
        let plane = |index: u32| &self.planes[index as usize];
        let [from, to] = [corner(k), corner(k + 1)].map(|c| self.points[c.point as usize]);
        let on = [plane(face.plane), plane(corner(k).side)];
        let before = plane(corner(k + corners.len() - 1).side);
        let after = plane(corner(k + 1).side);
        let mut found = Vec::new();
        tree.for_each_overlap(&bounds(&[from, to]), |p| {
            let point = &self.points[p as usize];
            if on.iter().all(|plane| plane.side(point) == 0)
                && before.side(point) > 0
                && after.side(point) > 0
            {
                found.push(p);
            }
        });
        let length = [0, 1, 2].map(|k| (to.near()[k] - from.near()[k]).abs());
        let axis = (0..3)
            .max_by(|&i, &j| length[i].total_cmp(&length[j]))
            .unwrap_or(0);
        let forward = from.compare(&to, axis);
        found.sort_unstable_by(|&p, &q| {
            let order = self.points[p as usize].compare(&self.points[q as usize], axis);
            if forward.is_lt() {
                order
            } else {
                order.reverse()
            }
        });
        found
    }

    /// For each point, the first one at the same place. The same corner of two faces can come from
    /// different planes.
    fn join_points(&self) -> Vec<u32> {
        let mut cells: FastMap<[i64; 3], Vec<u32>> = FastMap::default();
        self.points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let cell = cells.entry(point.cell()).or_default();
                let known = cell
                    .iter()
                    .find(|&&other| self.points[other as usize].is_same(point));
                known.copied().unwrap_or_else(|| {
                    cell.push(index as u32);
                    index as u32
                })
            })
            .collect()
    }
}

/// A box around points, a little larger because it uses rounded numbers.
fn bounds(points: &[Point]) -> Aabb {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for point in points {
        let near = point.near();
        for k in 0..3 {
            low[k] = low[k].min(near[k] as f32 - 8.0);
            high[k] = high[k].max(near[k] as f32 + 8.0);
        }
    }
    Aabb::new(low, high)
}
