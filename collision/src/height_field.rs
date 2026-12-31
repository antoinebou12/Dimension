//! Height field: a terrain with one height for each corner of a grid.
//!
//! Each cell of the grid is two triangles, and everything below them is solid. The cell under a point
//! follows from its x and z, so a query looks at a few triangles however large the terrain is.
//!
//! A solid touches the terrain with a corner, at a peak, or where an edge of it crosses a ridge.
//! It cannot catch on the edges between triangles of the same slope, which happens when each triangle
//! is a solid of its own.

use crate::patch::Patch;
use crate::triangle_mesh::{sweep_all, touch_all, turned_box, Triangle, FLAT};
use crate::vec3::{add, closest_on_segment, cross, dot, len, mul_add, neg, normalize_or, sub, V3};
use crate::MAX_MANIFOLD_POINTS;
use crate::{Aabb, Capsule, CastHit, Manifold, Motion, PlacedPolyhedron, Sphere, Support};
use std::sync::Arc;

const UP: V3 = [0.0, 1.0, 0.0];

/// A terrain in the space of its body, with its middle at x = 0 and z = 0.
///
/// # Examples
///
/// ```
/// use collision::HeightField;
/// // A slope that rises by 1 m for each meter along x.
/// let slope = HeightField::from_fn([3, 3], [1.0, 1.0], |x, _| x).unwrap();
/// assert_eq!(slope.height([0.25, 0.7]), Some(0.25));
/// assert_eq!(slope.height([5.0, 0.0]), None);
/// let (gap, normal) = slope.closest([0.0, 1.0, 0.0]);
/// assert!((gap - 0.5_f32.sqrt()).abs() < 1e-6 && normal[0] < 0.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HeightField {
    /// Corners along x and z.
    count: [usize; 2],
    /// Distance between corners along x and z.
    spacing: [f32; 2],
    /// Row after row, each one along x.
    heights: Vec<f32>,
    /// Lowest and highest corner.
    range: [f32; 2],
}

/// One triangle with its plane.
#[derive(Clone, Copy, Debug)]
struct Side {
    corners: [V3; 3],
    normal: V3,
}

impl HeightField {
    /// Takes the heights row after row, each row along x.
    ///
    /// Returns `None` if there are fewer than two rows or columns, if the number of heights does not
    /// fit, or if a number is not finite.
    #[must_use]
    pub fn new(count: [usize; 2], spacing: [f32; 2], heights: Vec<f32>) -> Option<Self> {
        let fits = count[0] >= 2 && count[1] >= 2 && heights.len() == count[0] * count[1];
        let wide = spacing.iter().all(|s| s.is_finite() && *s > 0.0);
        if !fits || !wide || !heights.iter().all(|h| h.is_finite()) {
            return None;
        }
        let range = heights.iter().fold([f32::MAX, f32::MIN], |[low, high], h| {
            [low.min(*h), high.max(*h)]
        });
        Some(Self {
            count,
            spacing,
            heights,
            range,
        })
    }

    /// Asks for the height at the x and z of each corner.
    #[must_use]
    pub fn from_fn(
        count: [usize; 2],
        spacing: [f32; 2],
        height: impl Fn(f32, f32) -> f32,
    ) -> Option<Self> {
        let at = |k: usize, i: usize| (i as f32 - 0.5 * (count[k] as f32 - 1.0)) * spacing[k];
        let heights = (0..count[0] * count[1])
            .map(|i| height(at(0, i % count[0]), at(1, i / count[0])))
            .collect();
        Self::new(count, spacing, heights)
    }

    /// Corners along x and z.
    #[must_use]
    pub fn count(&self) -> [usize; 2] {
        self.count
    }

    /// Distance between corners along x and z.
    #[must_use]
    pub fn spacing(&self) -> [f32; 2] {
        self.spacing
    }

    /// The heights, row after row along x.
    #[must_use]
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }

    /// The corner in column `i` and row `j`.
    #[must_use]
    pub fn corner(&self, i: usize, j: usize) -> V3 {
        let at =
            |k: usize, i: usize| (i as f32 - 0.5 * (self.count[k] as f32 - 1.0)) * self.spacing[k];
        [at(0, i), self.heights[j * self.count[0] + i], at(1, j)]
    }

    /// Bounds of the surface. The solid below it has no end.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let half = [0, 1].map(|k| 0.5 * (self.count[k] as f32 - 1.0) * self.spacing[k]);
        let [low, high] = self.range;
        Aabb::new([-half[0], low, -half[1]], [half[0], high, half[1]])
    }

    /// Radius around the origin that holds the surface.
    #[must_use]
    pub fn radius(&self) -> f32 {
        let b = self.aabb();
        len([0, 1, 2].map(|k| b.min[k].abs().max(b.max[k].abs())))
    }

    /// Three corners of each triangle, counter-clockwise from above, as numbers of heights.
    pub fn triangles(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        let wide = self.count[0];
        let cells = (0..self.count[1] - 1).flat_map(move |j| (0..wide - 1).map(move |i| (i, j)));
        cells.flat_map(move |(i, j)| {
            let a = j * wide + i;
            [[a, a + wide, a + 1], [a + 1, a + wide, a + wide + 1]]
        })
    }

    /// Column and row of the cell at x and z, and the place in it from 0 to 1.
    fn cell(&self, [x, z]: [f32; 2]) -> ([usize; 2], [f32; 2]) {
        let at = [x, z];
        let whole = [0, 1].map(|k| {
            let most = self.count[k] as f32 - 1.0;
            (at[k] / self.spacing[k] + 0.5 * most).clamp(0.0, most)
        });
        let cell = [0, 1].map(|k| (whole[k] as usize).min(self.count[k] - 2));
        (cell, [0, 1].map(|k| whole[k] - cell[k] as f32))
    }

    fn side(&self, [i, j]: [usize; 2], upper: bool) -> Side {
        let corners = if upper {
            [(i + 1, j), (i, j + 1), (i + 1, j + 1)]
        } else {
            [(i, j), (i, j + 1), (i + 1, j)]
        };
        let [a, b, c] = corners.map(|(i, j)| self.corner(i, j));
        Side {
            corners: [a, b, c],
            normal: normalize_or(cross(sub(b, a), sub(c, a)), UP),
        }
    }

    /// The edges of a triangle that stick out or end, one bit for each.
    fn open_edges(&self, [i, j]: [usize; 2], upper: bool) -> u8 {
        let side = self.side([i, j], upper);
        let across = if upper {
            [Some([i, j]), Some([i, j + 1]), Some([i + 1, j])]
        } else {
            let left = i.checked_sub(1).map(|i| [i, j]);
            [left, Some([i, j]), j.checked_sub(1).map(|j| [i, j])]
        };
        let sticks_out = |cell: Option<[usize; 2]>| {
            let inside = |c: &[usize; 2]| c[0] + 1 < self.count[0] && c[1] + 1 < self.count[1];
            let Some(cell) = cell.filter(inside) else {
                return true;
            };
            let other = self.side(cell, !upper);
            let middle = other.corners.into_iter().fold([0.0; 3], add);
            let behind = dot(side.normal, mul_add(middle, side.corners[0], -3.0)) < 0.0;
            behind && dot(side.normal, other.normal) < FLAT
        };
        (0..3).map(|k| u8::from(sticks_out(across[k])) << k).sum()
    }

    /// The triangle above or below a point. Outside of the terrain, it is the nearest one.
    fn under(&self, x: f32, z: f32) -> Side {
        let (cell, [u, v]) = self.cell([x, z]);
        self.side(cell, u + v > 1.0)
    }

    fn holds(&self, x: f32, z: f32) -> bool {
        let b = self.aabb();
        x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2]
    }

    /// Height of the surface at x and z, or `None` outside of the terrain.
    #[must_use]
    pub fn height(&self, [x, z]: [f32; 2]) -> Option<f32> {
        self.holds(x, z).then(|| {
            let side = self.under(x, z);
            let [a, ..] = side.corners;
            a[1] - (side.normal[0] * (x - a[0]) + side.normal[2] * (z - a[2])) / side.normal[1]
        })
    }

    /// Distance from the plane of the triangle under `p`, and its normal. It is exact where the
    /// ground is flat around `p`, and never too large. Outside of the terrain there is no ground.
    #[must_use]
    pub fn closest(&self, p: V3) -> (f32, V3) {
        if !self.holds(p[0], p[2]) {
            return (f32::INFINITY, UP);
        }
        let side = self.under(p[0], p[2]);
        (dot(sub(p, side.corners[0]), side.normal), side.normal)
    }

    /// Column and row of each cell above or below a box, unless the box is higher than all land.
    pub fn cells(&self, bounds: &Aabb) -> impl Iterator<Item = [usize; 2]> + use<> {
        let own = self.aabb();
        let over = |k: usize| bounds.min[k] <= own.max[k] && bounds.max[k] >= own.min[k];
        let near = over(0) && over(2) && bounds.min[1] <= own.max[1];
        let ([i0, j0], _) = self.cell([bounds.min[0], bounds.min[2]]);
        let ([i1, j1], _) = self.cell([bounds.max[0], bounds.max[2]]);
        let rows = if near { j0..j1 + 1 } else { 0..0 };
        rows.flat_map(move |j| (i0..=i1).map(move |i| [i, j]))
    }

    /// Whether some land below or beside a ball is as high as its lowest point. If not, the ball
    /// cannot touch the terrain.
    #[must_use]
    pub fn near(&self, center: V3, radius: f32) -> bool {
        let low = center[1] - radius;
        if low <= self.range[0] {
            return true;
        }
        let bounds = Aabb::new(center.map(|c| c - radius), center.map(|c| c + radius));
        let wide = self.count[0];
        self.cells(&bounds).any(|[i, j]| {
            let a = j * wide + i;
            let [h, k] = [
                &self.heights[a..a + 2],
                &self.heights[a + wide..a + wide + 2],
            ];
            h[0].max(h[1]).max(k[0]).max(k[1]) >= low
        })
    }

    fn sides(&self, bounds: &Aabb) -> impl Iterator<Item = Side> + '_ {
        self.cells(bounds)
            .flat_map(|cell| [false, true].map(|upper| self.side(cell, upper)))
    }

    /// Distance along `dir` at which a ray enters the terrain.
    #[must_use]
    pub fn ray_intersect(&self, origin: &V3, dir: &V3) -> Option<f32> {
        if self.closest(*origin).0 <= 0.0 {
            return Some(0.0);
        }
        // The part of the ray above the terrain and in its range of heights.
        let own = self.aabb();
        let (mut near, mut far) = (0.0_f32, f32::MAX);
        for k in 0..3 {
            let [a, b] = [own.min[k], own.max[k]].map(|side| (side - origin[k]) / dir[k]);
            if dir[k].abs() > 1e-12 {
                (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
            } else if origin[k] < own.min[k] || origin[k] > own.max[k] {
                return None;
            }
        }
        // From cell to cell, in the order of the ray.
        let ([mut i, mut j], _) = self.cell([origin[0] + dir[0] * near, origin[2] + dir[2] * near]);
        while near <= far {
            let hits = [false, true].map(|upper| self.side([i, j], upper).hit(*origin, *dir));
            if let Some(t) = hits.into_iter().flatten().min_by(f32::total_cmp) {
                return Some(t);
            }
            let next = |k: usize, cell: usize| {
                let border = cell as f32 + if dir[k] > 0.0 { 1.0 } else { 0.0 };
                let at = (border - 0.5 * (self.count[k / 2] as f32 - 1.0)) * self.spacing[k / 2];
                if dir[k].abs() > 1e-12 {
                    (at - origin[k]) / dir[k]
                } else {
                    f32::INFINITY
                }
            };
            let (tx, tz) = (next(0, i), next(2, j));
            let (cell, k) = if tx < tz { (&mut i, 0) } else { (&mut j, 1) };
            near = tx.min(tz);
            if dir[2 * k] > 0.0 && *cell + 2 < self.count[k] {
                *cell += 1;
            } else if dir[2 * k] < 0.0 && *cell > 0 {
                *cell -= 1;
            } else {
                return None;
            }
        }
        None
    }

    /// Calls `found` with the contacts of a solid, at least one for each slope that it touches. The
    /// solid is in the space of the terrain, and the normals point from it into the terrain.
    ///
    /// Both surfaces consist of flat pieces, so the gap between them is smallest at a corner of one
    /// of them, or where two edges cross. All these places are used. A choice of the deepest four
    /// would change from step to step, and a body at rest would tremble.
    pub fn touch_polyhedron(
        &self,
        solid: &PlacedPolyhedron,
        margin: f32,
        found: &mut dyn FnMut(&Manifold),
    ) {
        let mut slopes: Vec<(V3, Vec<(V3, f32)>)> = Vec::new();
        let mut touch = |normal: V3, place: V3, gap: f32| {
            // A side of the solid that looks up cannot rest on the ground.
            if gap <= margin && normal[1] < -0.3 {
                match slopes.iter_mut().find(|(n, _)| dot(*n, normal) > 0.999) {
                    Some((_, hits)) => hits.push((place, gap)),
                    None => slopes.push((normal, vec![(place, gap)])),
                }
            }
        };
        let vertices = solid.solid.vertices();
        let corners: Vec<V3> = vertices.iter().map(|v| solid.to_world(*v)).collect();
        for p in &corners {
            let (gap, normal) = self.closest(*p);
            touch(neg(normal), *p, gap);
        }
        let ridges = self.ridges(&solid.aabb(), margin);
        let mut peaks: Vec<V3> = Vec::new();
        for p in ridges.iter().flatten() {
            if !peaks.contains(p) {
                peaks.push(*p);
                let (gap, normal) = solid.closest(*p);
                touch(normal, mul_add(*p, normal, -gap), gap);
            }
        }
        let edges = if ridges.is_empty() {
            Vec::new()
        } else {
            lower_edges(solid, &corners)
        };
        for [a, b] in edges {
            for [c, d] in &ridges {
                let (edge, ridge, way) = (sub(b, a), sub(*d, *c), sub(*c, a));
                let flat = |p: V3, q: V3| p[0] * q[2] - p[2] * q[0];
                let size = flat(edge, ridge);
                let (s, t) = (flat(way, ridge) / size, flat(way, edge) / size);
                if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                    let normal = normalize_or(cross(edge, ridge), UP);
                    let normal = if normal[1] > 0.0 { neg(normal) } else { normal };
                    let place = mul_add(a, edge, s);
                    let gap = (c[1] + t * ridge[1] - place[1]) * normal[1];
                    touch(normal, place, gap);
                }
            }
        }
        for (normal, hits) in slopes {
            if hits.len() <= 16 {
                let parts = hits.chunks(MAX_MANIFOLD_POINTS);
                parts
                    .filter_map(|part| Manifold::reduce(normal, part))
                    .for_each(|m| found(&m));
                continue;
            }
            // A quarter of the patch at a time.
            let sum = hits.iter().fold([0.0; 3], |s, (p, _)| add(s, *p));
            let middle = sum.map(|c| c / hits.len() as f32);
            for quarter in 0..4 {
                let is_in = |(p, _): &&(V3, f32)| {
                    let [right, _, near] = sub(*p, middle);
                    usize::from(right > 0.0) + 2 * usize::from(near > 0.0) == quarter
                };
                let part: Vec<_> = hits.iter().filter(is_in).copied().collect();
                if let Some(manifold) = Manifold::reduce(normal, &part) {
                    found(&manifold);
                }
            }
        }
    }

    /// Edges in the columns of a box where the ground bends down on both sides, or ends.
    fn ridges(&self, bounds: &Aabb, margin: f32) -> Vec<[V3; 2]> {
        let mut ridges = Vec::new();
        for [i, j] in self.cells(bounds) {
            let lower = self.side([i, j], false);
            let [a, up, right] = lower.corners;
            let far = self.corner(i + 1, j + 1);
            let last = [i + 2 == self.count[0], j + 2 == self.count[1]];
            // Each edge with the corner on its other side.
            let edges = [
                ([up, right], Some(far)),
                ([a, right], (j > 0).then(|| self.corner(i + 1, j - 1))),
                ([a, up], (i > 0).then(|| self.corner(i - 1, j + 1))),
            ];
            ridges.extend(last[0].then_some([right, far]));
            ridges.extend(last[1].then_some([up, far]));
            for (edge, other) in edges {
                let bends = other.is_none_or(|p| dot(sub(p, a), lower.normal) < -1e-4);
                let high = edge[0][1].max(edge[1][1]) >= bounds.min[1] - margin;
                if bends && high {
                    ridges.push(edge);
                }
            }
        }
        ridges
    }

    /// Like [`Self::touch_polyhedron`], for a ball.
    pub fn touch_sphere(&self, ball: &Sphere, margin: f32, found: &mut dyn FnMut(&Manifold)) {
        let (gap, normal) = self.closest(ball.center);
        if gap <= 0.0 {
            // The middle is already in the ground, so the way out is up.
            let place = mul_add(ball.center, normal, -ball.radius);
            found(&Manifold::single(neg(normal), place, gap - ball.radius));
            return;
        }
        let mut normals: Vec<V3> = Vec::new();
        for side in self.sides(&ball.aabb()) {
            let away = sub(ball.center, side.nearest(ball.center));
            let distance = len(away);
            let normal = normalize_or(away, side.normal);
            let new = normals.iter().all(|n| dot(*n, normal) < 0.995);
            if distance - ball.radius <= margin && new {
                normals.push(normal);
                let place = mul_add(ball.center, normal, -ball.radius);
                found(&Manifold::single(
                    neg(normal),
                    place,
                    distance - ball.radius,
                ));
            }
        }
    }

    /// Like [`Self::touch_polyhedron`], for a capsule: a ball at both ends and some between them.
    pub fn touch_capsule(&self, capsule: &Capsule, margin: f32, found: &mut dyn FnMut(&Manifold)) {
        let way = sub(capsule.b, capsule.a);
        let finest = self.spacing[0]
            .min(self.spacing[1])
            .max(0.5 * capsule.radius);
        let steps = ((len(way) / finest).ceil() as usize).clamp(1, 32);
        for i in 0..=steps {
            let center = mul_add(capsule.a, way, i as f32 / steps as f32);
            self.touch_sphere(&Sphere::new(center, capsule.radius), margin, found);
        }
    }
}

/// The edges of the faces that look down, each one once.
fn lower_edges(solid: &PlacedPolyhedron, corners: &[V3]) -> Vec<[V3; 2]> {
    let mut known: Vec<[u32; 2]> = Vec::new();
    for face in solid.solid.faces() {
        let [a, b, c] = [0, 1, 2].map(|k| corners[face.corners[k] as usize]);
        if cross(sub(b, a), sub(c, a))[1] < 0.0 {
            let next = face.corners.iter().cycle().skip(1);
            for (a, b) in face.corners.iter().zip(next) {
                let edge = [*a.min(b), *a.max(b)];
                if !known.contains(&edge) {
                    known.push(edge);
                }
            }
        }
    }
    let place = |edge: [u32; 2]| edge.map(|i| corners[i as usize]);
    known.into_iter().map(place).collect()
}

/// A [`HeightField`] placed in the world. Everything below its surface is solid.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedHeightField {
    /// The terrain, which copies share.
    pub field: Arc<HeightField>,
    /// Where its origin is.
    pub center: V3,
    /// Orientation `[w, x, y, z]`.
    pub q: [f32; 4],
}

impl PlacedHeightField {
    /// A direction of the world in the space of the terrain, or the other way with `back`.
    fn turned(&self, v: V3, back: bool) -> V3 {
        let [w, x, y, z] = self.q;
        let axis = if back { [x, y, z] } else { [-x, -y, -z] };
        let t = cross(axis, v).map(|c| 2.0 * c);
        add(mul_add(v, t, w), cross(axis, t))
    }

    fn local(&self, p: V3) -> V3 {
        self.turned(sub(p, self.center), false)
    }

    /// Bounds in the world. They reach some way below the surface, so that a body which got under it
    /// is still found.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let mut own = self.field.aabb();
        own.min[1] -= 0.25 * self.field.radius();
        let corners = (0..8).map(|i| {
            let corner = [0, 1, 2].map(|k| {
                if i >> k & 1 == 0 {
                    own.min[k]
                } else {
                    own.max[k]
                }
            });
            add(self.center, self.turned(corner, true))
        });
        corners.fold(Aabb::new([f32::MAX; 3], [f32::MIN; 3]), |b, p| {
            Aabb::new(
                [0, 1, 2].map(|k| b.min[k].min(p[k])),
                [0, 1, 2].map(|k| b.max[k].max(p[k])),
            )
        })
    }

    /// See [`HeightField::near`].
    #[must_use]
    pub fn near(&self, center: V3, radius: f32) -> bool {
        self.field.near(self.local(center), radius)
    }

    /// See [`HeightField::closest`].
    #[must_use]
    pub fn closest(&self, p: V3) -> (f32, V3) {
        let (gap, normal) = self.field.closest(self.local(p));
        (gap, self.turned(normal, true))
    }

    /// Distance along `dir` at which a ray enters the terrain.
    #[must_use]
    pub fn ray_intersect(&self, origin: &V3, dir: &V3) -> Option<f32> {
        let (origin, dir) = (self.local(*origin), self.turned(*dir, false));
        self.field.ray_intersect(&origin, &dir)
    }

    fn to_world(&self, m: &Manifold) -> Manifold {
        let place = |p: V3| add(self.center, self.turned(p, true));
        m.mapped(self.turned(m.normal, true), place)
    }

    /// Calls `found` with each contact of a ball. The normals point into the terrain.
    pub fn touch_sphere(&self, ball: &Sphere, margin: f32, found: &mut dyn FnMut(&Manifold)) {
        let ball = Sphere::new(self.local(ball.center), ball.radius);
        self.field
            .touch_sphere(&ball, margin, &mut |m| found(&self.to_world(m)));
    }

    /// Calls `found` with each contact of a capsule. The normals point into the terrain.
    pub fn touch_capsule(&self, c: &Capsule, margin: f32, found: &mut dyn FnMut(&Manifold)) {
        let capsule = Capsule::new(self.local(c.a), self.local(c.b), c.radius);
        self.field
            .touch_capsule(&capsule, margin, &mut |m| found(&self.to_world(m)));
    }

    /// Calls `found` with each contact of a convex solid. The normals point into the terrain.
    pub fn touch_polyhedron(
        &self,
        solid: &PlacedPolyhedron,
        margin: f32,
        found: &mut dyn FnMut(&Manifold),
    ) {
        let r = &solid.rotation;
        let columns = [0, 3, 6].map(|i| self.turned([r[i], r[i + 1], r[i + 2]], false));
        let solid = PlacedPolyhedron {
            solid: solid.solid.clone(),
            center: self.local(solid.center),
            rotation: std::array::from_fn(|i| columns[i / 3][i % 3]),
        };
        self.field
            .touch_polyhedron(&solid, margin, &mut |m| found(&self.to_world(m)));
    }

    /// Calls `visit` with the triangles above and below a box, without those that are lower.
    fn visit(&self, bounds: &Aabb, visit: &mut dyn FnMut(Triangle)) {
        let bounds = turned_box(bounds, |p| self.local(p));
        for cell in self.field.cells(&bounds) {
            for upper in [false, true] {
                let side = self.field.side(cell, upper);
                if side.corners.iter().all(|c| c[1] < bounds.min[1]) {
                    continue;
                }
                visit(Triangle {
                    corners: side.corners.map(|c| add(self.center, self.turned(c, true))),
                    normal: self.turned(side.normal, true),
                    active: self.field.open_edges(cell, upper),
                });
            }
        }
    }

    /// Calls `found` with each contact of a cylinder or another solid with round sides. `bounds`
    /// must contain it, and its middle must be above the ground. The normals point into the terrain.
    pub fn touch_round(
        &self,
        solid: &impl Patch,
        bounds: &Aabb,
        margin: f32,
        found: &mut dyn FnMut(&Manifold),
    ) {
        touch_all(solid, bounds, margin, found, |b, visit| {
            self.visit(b, visit)
        });
    }

    /// Moves a solid inside of `bounds` by `motion` and returns where it first touches the ground.
    #[must_use]
    pub fn sweep(&self, solid: &impl Support, bounds: &Aabb, motion: &Motion) -> Option<CastHit> {
        sweep_all(solid, bounds, motion, |b, visit| self.visit(b, visit))
    }
}

impl Side {
    fn hit(&self, origin: V3, dir: V3) -> Option<f32> {
        let along = dot(self.normal, dir);
        if along > -1e-12 {
            return None;
        }
        let t = dot(sub(self.corners[0], origin), self.normal) / along;
        let p = mul_add(origin, dir, t);
        (t >= 0.0 && self.over(p, 1e-4)).then_some(t)
    }

    /// Whether `p` is above or below the triangle.
    fn over(&self, p: V3, slack: f32) -> bool {
        (0..3).all(|k| {
            let (a, b) = (self.corners[k], self.corners[(k + 1) % 3]);
            let edge = sub(b, a);
            let turn = edge[2] * (p[0] - a[0]) - edge[0] * (p[2] - a[2]);
            turn >= -slack * (edge[0] * edge[0] + edge[2] * edge[2])
        })
    }

    fn nearest(&self, p: V3) -> V3 {
        let below = mul_add(p, self.normal, -dot(sub(p, self.corners[0]), self.normal));
        if self.over(below, 0.0) {
            return below;
        }
        let edges =
            (0..3).map(|k| closest_on_segment(p, self.corners[k], self.corners[(k + 1) % 3]).0);
        edges
            .min_by(|a, b| len(sub(p, *a)).total_cmp(&len(sub(p, *b))))
            .unwrap_or(below)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_never_misses_a_ball_that_touches() {
        let gorge = |x: f32, _| if x.abs() < 0.5 { 0.0 } else { 2.0 };
        let gorge = HeightField::from_fn([41, 21], [0.2, 0.3], gorge).unwrap();
        let radius = 0.15_f32;
        let mut clear = 0;
        for i in 0..1200 {
            let p = [0.1 * (i % 40) as f32 - 2.0, 0.1 * (i / 40) as f32, 0.1];
            let touches = (0..625).any(|k| {
                let [x, z] = [k % 25, k / 25].map(|n| (n as f32 / 12.0 - 1.0) * radius);
                let deep = radius * radius - x * x - z * z;
                let land = gorge.height([p[0] + x, p[2] + z]).unwrap();
                deep >= 0.0 && land >= p[1] - deep.sqrt()
            });
            let near = gorge.near(p, radius);
            assert!(near || !touches, "a ball at {p:?}");
            clear += usize::from(!near);
        }
        assert!(clear > 300, "only {clear} balls are left out");
    }

    #[test]
    fn a_ray_ends_on_the_surface_and_nowhere_before() {
        let hills = HeightField::from_fn([33, 21], [0.25, 0.4], |x, z| {
            0.6 * (1.7 * x).sin() * (1.3 * z).cos()
        });
        let hills = hills.unwrap();
        for i in 0..200 {
            let turn = i as f32 * 0.61;
            let origin = [3.0 * turn.cos(), 1.5, 3.0 * turn.sin()];
            let way = sub([0.8 * (3.0 * turn).sin(), -1.0, 0.5 * turn.cos()], origin);
            let dir = normalize_or(way, UP);
            let Some(t) = hills.ray_intersect(&origin, &dir) else {
                panic!("ray {i} misses");
            };
            let over = |t: f32| {
                let p = mul_add(origin, dir, t);
                p[1] - hills.height([p[0], p[2]]).unwrap()
            };
            assert!(over(t).abs() < 1e-4, "ray {i} ends {} m above", over(t));
            assert!(
                (0..50).all(|k| over(t * k as f32 / 50.0) > -1e-4),
                "ray {i}"
            );
        }
    }
}
