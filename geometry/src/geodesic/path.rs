//! The shortest way between two points of a surface.
//!
//! The way along the edges is easy to find with Dijkstra's algorithm, but it zigzags. So it is only
//! a start. It tells which triangles to go through, and in between there is nothing but flat ground:
//! unfold the triangles into the plane, one next to the other, and pull a rope through them. That
//! is the funnel algorithm (Lee and Preparata, *Euclidean shortest paths in the presence of
//! rectilinear barriers*, 1984).
//!
//! The rope may still hang on a vertex. If the surface on the other side of this vertex has less
//! than half a turn, the way is shorter there, so the triangles on that side replace the ones on
//! this side. When no vertex is left to go around, the way is a geodesic: straight in every
//! triangle and across every edge.

use super::{length, sub, Sheet, SurfacePoint, SymmetricMatrix, NONE, P2, P3};
use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::PI;

/// A way over a surface.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacePath {
    /// The way as a line with corners. It is empty if there is none.
    pub points: Vec<P3>,
    /// How long it is. Infinite if there is no way.
    pub length: f64,
}

impl SurfacePath {
    fn through(points: Vec<P3>) -> Self {
        let length = points.windows(2).map(|p| length(sub(p[0], p[1]))).sum();
        Self { points, length }
    }

    fn none() -> Self {
        Self {
            points: Vec::new(),
            length: f64::INFINITY,
        }
    }
}

/// Finds ways between points of one mesh.
///
/// # Examples
///
/// ```
/// use geometry::geodesic::{HeatMethod, SurfacePaths, SurfacePoint};
/// use geometry::TriMesh;
/// // From the middle of one side of a box to the middle of the next one, over the edge.
/// let block = TriMesh::cuboid([1.0; 3]);
/// let place = |eye: [f64; 3]| SurfacePoint::under_ray(&block, eye, eye.map(|v| -v)).unwrap();
/// let (from, to) = (place([5.0, 0.0, 0.0]), place([0.0, 5.0, 0.0]));
///
/// let distance = HeatMethod::new(&block)?.distances(&[from])?.distance;
/// let paths = SurfacePaths::new(&block)?;
/// assert!((paths.shortest(from, to, &distance)?.length - 2.0).abs() < 1e-9);
/// assert!(paths.along_edges(from, to)?.length > 2.8);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SurfacePaths {
    sheet: Sheet,
    /// Only its pattern matters: each row lists the neighbors of a node.
    neighbors: SymmetricMatrix,
    /// For each side of each triangle, the triangle behind it, or `NONE` at a border.
    across: Vec<[u32; 3]>,
    /// One vertex of the mesh for each node.
    vertex_of: Vec<u32>,
}

/// One triangle on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    triangle: u32,
    /// The side of the triangle before through which the way comes.
    through: usize,
}

/// A side between two triangles of the way, unfolded into the plane.
#[derive(Clone, Copy, Debug)]
struct Gate {
    /// Nodes and places of the two ends, the left one first.
    nodes: [u32; 2],
    ends: [P2; 2],
}

/// The unfolded triangles between two points.
struct Unfolded {
    start: P2,
    goal: P2,
    gates: Vec<Gate>,
}

/// Where the rope hangs on an end of a gate.
#[derive(Clone, Copy, Debug)]
struct Bend {
    gate: usize,
    /// 0 for the left end, 1 for the right end.
    side: usize,
}

impl SurfacePaths {
    /// Prepares a mesh.
    ///
    /// # Errors
    /// Returns `GeometryError::EmptyInput` if the mesh has no triangles, and
    /// `GeometryError::DegenerateMesh` or `GeometryError::InvalidTopology` if it is broken.
    pub fn new(mesh: &TriMesh) -> Result<Self, GeometryError> {
        let sheet = Sheet::new(mesh)?;
        let sides = |t: &[u32; 3]| [0, 1, 2].map(|k| [t[k], t[(k + 1) % 3]]);
        // The triangle at each directed side, or none where several share it.
        let mut owner: FastMap<[u32; 2], Option<u32>> = FastMap::default();
        for (i, t, _) in sheet.proper() {
            for side in sides(t) {
                let shared = owner.entry(side).and_modify(|e| *e = None);
                shared.or_insert(Some(i as u32));
            }
        }
        let mut across = vec![[NONE; 3]; sheet.triangles.len()];
        for (i, t, _) in sheet.proper() {
            across[i] = sides(t).map(|[a, b]| match (owner[&[a, b]], owner.get(&[b, a])) {
                (Some(_), Some(Some(other))) => *other,
                _ => NONE,
            });
        }
        let mut vertex_of = vec![0; sheet.places.len()];
        for (v, node) in sheet.node_of.iter().enumerate() {
            if *node != NONE {
                vertex_of[*node as usize] = v as u32;
            }
        }
        Ok(Self {
            neighbors: sheet.stiffness(),
            sheet,
            across,
            vertex_of,
        })
    }

    /// The shortest way that only uses edges, apart from its first and its last piece (Dijkstra).
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if a point is not on the mesh.
    pub fn along_edges(
        &self,
        from: SurfacePoint,
        to: SurfacePoint,
    ) -> Result<SurfacePath, GeometryError> {
        let (start, goal) = (self.place(&from)?, self.place(&to)?);
        if from.triangle == to.triangle {
            return Ok(SurfacePath::through(vec![start, goal]));
        }
        Ok(match self.edges(start, &from, goal, &to) {
            Some(nodes) => self.corners(start, &nodes, goal),
            None => SurfacePath::none(),
        })
    }

    /// The shortest way over the triangles.
    ///
    /// `distance` tells for each vertex of the mesh how far it is from `from`, as found by
    /// [`HeatMethod::distances`](super::HeatMethod::distances). One way starts at `to` and goes
    /// from vertex to vertex, always to where the rest is shortest. Another one is the shortest way
    /// along the edges. Both are pulled tight, and the shorter one wins. Small errors in `distance`
    /// do not matter for its length.
    ///
    /// Pulling does not move a way to the other side of a hill or a hole. If two ways around it
    /// are almost equally long, the result can be the one that is a little longer.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if a point is not on the mesh or `distance` does
    /// not have one number per vertex.
    pub fn shortest(
        &self,
        from: SurfacePoint,
        to: SurfacePoint,
        distance: &[f64],
    ) -> Result<SurfacePath, GeometryError> {
        if distance.len() != self.sheet.node_of.len() {
            return Err(GeometryError::InvalidParameter(format!(
                "{} distances for {} vertices",
                distance.len(),
                self.sheet.node_of.len()
            )));
        }
        let (start, goal) = (self.place(&from)?, self.place(&to)?);
        if from.triangle == to.triangle {
            return Ok(SurfacePath::through(vec![start, goal]));
        }
        let along = self.edges(start, &from, goal, &to);
        let ways = [along, self.downhill(goal, &from, &to, distance)];
        let tight = ways.into_iter().flatten().map(|nodes| {
            // Without a strip, the triangles around some vertex are not connected.
            let strip = self.strip(&from, &nodes, &to);
            strip.map_or_else(
                || self.corners(start, &nodes, goal),
                |strip| {
                    let line = self.tighten(&from, strip, &to);
                    SurfacePath::through([vec![start], line, vec![goal]].concat())
                },
            )
        });
        let best = tight.min_by(|a, b| a.length.total_cmp(&b.length));
        Ok(best.unwrap_or_else(SurfacePath::none))
    }

    fn place(&self, point: &SurfacePoint) -> Result<P3, GeometryError> {
        point.check(&self.sheet.triangles)?;
        let t = self
            .triangle(point.triangle as u32)
            .map(|v| self.sheet.places[v as usize]);
        Ok([0, 1, 2].map(|k| (0..3).map(|i| point.weights[i] * t[i][k]).sum()))
    }

    fn triangle(&self, i: u32) -> [u32; 3] {
        self.sheet.triangles[i as usize]
    }

    fn between(&self, v: u32, w: u32) -> f64 {
        let [p, q] = [v, w].map(|v| self.sheet.places[v as usize]);
        length(sub(p, q))
    }

    fn corners(&self, start: P3, nodes: &[u32], goal: P3) -> SurfacePath {
        let mut points = vec![start];
        points.extend(nodes.iter().map(|v| self.sheet.places[*v as usize]));
        points.push(goal);
        SurfacePath::through(points)
    }

    /// Nodes on the shortest way along the edges.
    fn edges(
        &self,
        start: P3,
        from: &SurfacePoint,
        goal: P3,
        to: &SurfacePoint,
    ) -> Option<Vec<u32>> {
        let places = &self.sheet.places;
        let mut far = vec![f64::INFINITY; places.len()];
        let mut before = vec![NONE; places.len()];
        // The bits of numbers above zero have the same order as the numbers.
        let mut waiting = BinaryHeap::new();
        for v in self.triangle(from.triangle as u32) {
            far[v as usize] = length(sub(places[v as usize], start));
            waiting.push(Reverse((far[v as usize].to_bits(), v)));
        }
        let ends = self.triangle(to.triangle as u32);
        let mut open = ends.to_vec();
        while let Some(Reverse((bits, v))) = waiting.pop() {
            let d = f64::from_bits(bits);
            if d > far[v as usize] {
                continue;
            }
            open.retain(|w| *w != v);
            if open.is_empty() {
                break;
            }
            for (w, _) in self.neighbors.row(v as usize) {
                let new = d + self.between(v, w as u32);
                if new < far[w] {
                    far[w] = new;
                    before[w] = v;
                    waiting.push(Reverse((new.to_bits(), w as u32)));
                }
            }
        }
        let whole = |v: &u32| far[*v as usize] + length(sub(places[*v as usize], goal));
        let mut v = ends
            .into_iter()
            .min_by(|v, w| whole(v).total_cmp(&whole(w)))?;
        if far[v as usize] == f64::INFINITY {
            return None;
        }
        let mut nodes = vec![v];
        while before[v as usize] != NONE {
            v = before[v as usize];
            nodes.push(v);
        }
        nodes.reverse();
        Some(nodes)
    }

    /// Nodes on a way that always goes where the rest is shortest, or `None` if it gets stuck.
    fn downhill(
        &self,
        goal: P3,
        from: &SurfacePoint,
        to: &SurfacePoint,
        distance: &[f64],
    ) -> Option<Vec<u32>> {
        let far = |v: u32| distance[self.vertex_of[v as usize] as usize];
        let whole = |v: &u32| far(*v) + length(sub(self.sheet.places[*v as usize], goal));
        let mut v = self
            .triangle(to.triangle as u32)
            .into_iter()
            .min_by(|v, w| whole(v).total_cmp(&whole(w)))?;
        let source = self.triangle(from.triangle as u32);
        let mut nodes = vec![v];
        while !source.contains(&v) {
            let rest = |w: &u32| far(*w) + self.between(v, *w);
            v = self
                .neighbors
                .row(v as usize)
                .map(|(w, _)| w as u32)
                .filter(|w| far(*w) < far(v))
                .min_by(|v, w| rest(v).total_cmp(&rest(w)))?;
            nodes.push(v);
        }
        nodes.reverse();
        Some(nodes)
    }

    /// The next triangle around a node, to the left or to the right.
    fn turn(&self, triangle: u32, node: u32, left: bool) -> Option<Step> {
        let corner = self.triangle(triangle).iter().position(|v| *v == node)?;
        let through = if left { (corner + 2) % 3 } else { corner };
        let next = self.across[triangle as usize][through];
        (next != NONE).then_some(Step {
            triangle: next,
            through,
        })
    }

    /// Triangles around a node, after the first one and up to one that is `done`.
    fn around(
        &self,
        first: u32,
        node: u32,
        left: bool,
        done: impl Fn(u32) -> bool,
    ) -> Option<Vec<Step>> {
        let mut steps = Vec::new();
        let mut at = first;
        while !done(at) {
            let step = self.turn(at, node, left)?;
            at = step.triangle;
            if at == first {
                return None;
            }
            steps.push(step);
        }
        Some(steps)
    }

    /// Triangles along a line of nodes.
    fn strip(&self, from: &SurfacePoint, nodes: &[u32], to: &SurfacePoint) -> Option<Vec<Step>> {
        let mut strip = vec![Step {
            triangle: from.triangle as u32,
            through: 0,
        }];
        for (i, &v) in nodes.iter().enumerate() {
            let at = strip.last().expect("it starts with one").triangle;
            let done = |t: u32| match nodes.get(i + 1) {
                Some(next) => self.triangle(t).contains(next),
                None => t as usize == to.triangle,
            };
            let ways = [true, false].map(|left| self.around(at, v, left, done));
            strip.extend(ways.into_iter().flatten().min_by_key(Vec::len)?);
        }
        self.leave_out_detours(&mut strip);
        Some(strip)
    }

    /// Going into a triangle and back through the same side is no way at all.
    fn leave_out_detours(&self, strip: &mut Vec<Step>) {
        let mut k = 1;
        while k + 1 < strip.len() {
            let [before, step, after] = [strip[k - 1], strip[k], strip[k + 1]];
            // The side runs the other way in the second triangle, so it starts where it ended.
            let entered = self.triangle(before.triangle)[(step.through + 1) % 3];
            let left = self.triangle(step.triangle)[after.through];
            if before.triangle == after.triangle && entered == left {
                strip.drain(k..=k + 1);
                k = (k - 1).max(1);
            } else {
                k += 1;
            }
        }
    }

    /// Lays the triangles next to each other in the plane.
    fn unfold(&self, strip: &[Step], from: &SurfacePoint, to: &SurfacePoint) -> Unfolded {
        let inside = |corners: &[P2; 3], weights: [f64; 3]| {
            [0, 1].map(|k| (0..3).map(|i| weights[i] * corners[i][k]).sum())
        };
        let mut corners = self.sheet.flat[from.triangle].corners;
        let start = inside(&corners, from.weights);
        let mut gates = Vec::with_capacity(strip.len());
        for pair in strip.windows(2) {
            let Step { triangle, through } = pair[1];
            let t = self.triangle(pair[0].triangle);
            let next = (through + 1) % 3;
            let (right, left) = (corners[through], corners[next]);
            gates.push(Gate {
                nodes: [t[next], t[through]],
                ends: [left, right],
            });
            // The same side seen from the other triangle, where it runs from left to right.
            let u = self.triangle(triangle);
            let k = (0..3)
                .find(|&k| u[k] == t[next] && u[(k + 1) % 3] == t[through])
                .expect("both triangles have this side");
            let flat = &self.sheet.flat[triangle as usize];
            let (side, back) = (flat.side(k), flat.side((k + 2) % 3));
            let size = side[0] * side[0] + side[1] * side[1];
            // Place of the third corner, along the side and to its left.
            let along = -(side[0] * back[0] + side[1] * back[1]) / size;
            let away = 2.0 * flat.area / size;
            let [x, y] = [right[0] - left[0], right[1] - left[1]];
            corners[k] = left;
            corners[(k + 1) % 3] = right;
            corners[(k + 2) % 3] = [
                left[0] + along * x - away * y,
                left[1] + along * y + away * x,
            ];
        }
        Unfolded {
            start,
            goal: inside(&corners, to.weights),
            gates,
        }
    }

    /// Pulls the rope, changes to the other side of a node where that is shorter, and repeats.
    /// Returns the line between the two points.
    fn tighten(&self, from: &SurfacePoint, mut strip: Vec<Step>, to: &SurfacePoint) -> Vec<P3> {
        // Every change makes the way shorter, so this ends. The limit is for rounding errors.
        let mut changes = 100 + 10 * strip.len();
        loop {
            let flat = self.unfold(&strip, from, to);
            let bends = flat.pull();
            match self.other_side(&strip, &flat, &bends) {
                Some(better) if changes > 0 => strip = better,
                _ => return flat.line(&bends, &self.sheet.places),
            }
            changes -= 1;
        }
    }

    /// Goes around the bend with the most to gain on its other side. `None` if there is none.
    fn other_side(&self, strip: &[Step], flat: &Unfolded, bends: &[Bend]) -> Option<Vec<Step>> {
        let gates = &flat.gates;
        let end_of = |b: &Bend| gates[b.gate].ends[b.side];
        let mut best = None;
        let mut least = PI - 1e-9;
        for (i, bend) in bends.iter().enumerate() {
            let side = bend.side;
            let node = gates[bend.gate].nodes[side];
            let here = |g: &usize| gates[*g].nodes[side] == node;
            // All gates that end at this node: the rope turns around it there.
            let first = (0..=bend.gate).rev().take_while(here).last()?;
            let last = (bend.gate..gates.len()).take_while(here).last()?;
            let (a, b) = (strip[first].triangle, strip[last + 1].triangle);
            let Some(whole) = self.angle_around(node, a) else {
                continue; // At a border there is no other side.
            };

            // Angle on this side: from the rope to the first gate, over all gates, to the rope.
            let middle = end_of(bend);
            let toward = |p: P2| [p[0] - middle[0], p[1] - middle[1]];
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let ahead =
                |p: P2, q: P2| sign * (p[0] * q[1] - p[1] * q[0]).atan2(p[0] * q[0] + p[1] * q[1]);
            let before = i.checked_sub(1).map_or(flat.start, |i| end_of(&bends[i]));
            let after = bends.get(i + 1).map_or(flat.goal, end_of);
            let mut rest = whole;
            let mut direction = toward(before);
            for gate in &gates[first..=last] {
                let next = toward(gate.ends[1 - side]);
                rest -= ahead(direction, next);
                direction = next;
            }
            rest -= ahead(direction, toward(after));
            if rest >= least {
                continue;
            }
            // This side goes to the left around a node on the left, so the other one to the right.
            if let Some(detour) = self.around(a, node, side == 1, |t| t == b) {
                least = rest;
                best = Some((first, last, detour));
            }
        }
        let (first, last, detour) = best?;
        let mut new = [&strip[..=first], &detour, &strip[last + 2..]].concat();
        self.leave_out_detours(&mut new);
        Some(new)
    }

    /// Sum of all angles at a node, or `None` at a border.
    fn angle_around(&self, node: u32, first: u32) -> Option<f64> {
        let mut sum = 0.0;
        let mut at = first;
        loop {
            let corner = self.triangle(at).iter().position(|v| *v == node)?;
            // The angle whose cotangent this is, from 0 to half a turn.
            sum += 1.0_f64.atan2(self.sheet.flat[at as usize].cotangents[corner]);
            at = self.turn(at, node, true)?.triangle;
            if at == first {
                return Some(sum);
            }
        }
    }
}

impl Unfolded {
    /// Bends of the shortest line through all gates.
    fn pull(&self) -> Vec<Bend> {
        // Above zero if c is to the left of the line from a to b.
        let left_of =
            |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let count = self.gates.len();
        let ends = |i: usize| self.gates.get(i).map_or([self.goal; 2], |g| g.ends);
        let mut bends = Vec::new();
        let mut apex = self.start;
        // The funnel: the gates that limit the view from the apex on both sides.
        let mut limit = [0; 2];
        let mut i = 1;
        while i <= count {
            let mut closed = None;
            for (side, sign) in [(0, 1.0), (1, -1.0)] {
                let new = ends(i)[side];
                let own = ends(limit[side])[side];
                let opposite = ends(limit[1 - side])[1 - side];
                if own != apex && sign * left_of(apex, own, new) > 0.0 {
                    continue; // The view gets wider here, so the old limit stays.
                }
                if own == apex || sign * left_of(apex, opposite, new) >= 0.0 {
                    limit[side] = i;
                } else {
                    // This side crosses the other one, and the rope hangs on the end there.
                    closed = Some(Bend {
                        gate: limit[1 - side],
                        side: 1 - side,
                    });
                    break;
                }
            }
            if let Some(bend) = closed {
                apex = ends(bend.gate)[bend.side];
                if apex == self.goal {
                    break;
                }
                bends.push(bend);
                limit = [bend.gate + 1; 2];
                i = bend.gate + 1;
            }
            i += 1;
        }
        bends
    }

    /// The line in space, with a corner on every side that it crosses.
    fn line(&self, bends: &[Bend], places: &[P3]) -> Vec<P3> {
        let mut points: Vec<P3> = Vec::with_capacity(self.gates.len());
        let mut from = self.start;
        let mut bends = bends.iter().peekable();
        for (i, gate) in self.gates.iter().enumerate() {
            let share = if let Some(bend) = bends.next_if(|b| b.gate == i) {
                from = gate.ends[bend.side];
                bend.side as f64
            } else {
                let to = bends
                    .peek()
                    .map_or(self.goal, |b| self.gates[b.gate].ends[b.side]);
                let across = |p: P2, q: P2| {
                    (to[0] - from[0]) * (q[1] - p[1]) - (to[1] - from[1]) * (q[0] - p[0])
                };
                let [left, right] = gate.ends;
                let share = across(left, from) / across(left, right);
                if !share.is_finite() {
                    continue; // The line runs along this side.
                }
                share.clamp(0.0, 1.0)
            };
            let [left, right] = gate.nodes.map(|v| places[v as usize]);
            points.push([0, 1, 2].map(|k| left[k] + share * (right[k] - left[k])));
        }
        points
    }
}
