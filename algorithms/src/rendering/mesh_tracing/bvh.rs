//! A tree of boxes over triangles, in flat arrays, with four boxes per node.
//!
//! I. Wald, *On Fast Construction of SAH-based Bounding Volume Hierarchies*, 2007; H. Dammertz and
//! others, *Shallow Bounding Volume Hierarchies for Fast SIMD Ray Tracing*, 2008; T. Möller and
//! B. Trumbore, *Fast, Minimum Storage Ray/Triangle Intersection*, 1997.

use crate::rendering::float3::{F3, f3};

const BINS: usize = 16;
/// Deeper than this, boxes are cut in the middle of their list, so that the stack is long enough.
const DEEP: usize = 24;
/// Each level leaves at most three nodes behind.
const STACK: usize = 3 * (DEEP + 28);

#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub origin: F3,
    pub direction: F3,
    inverse: [f32; 3],
    /// Side of a box where the ray comes in, along each axis: 0 for the low one.
    side: [usize; 3],
    /// From 0, where the shutter opens, to 1.
    pub time: f32,
}

impl Ray {
    #[inline]
    pub fn new(origin: F3, direction: F3, time: f32) -> Self {
        // Never zero, so that no box test has to multiply zero with infinity.
        let turn = |d: f32| {
            1.0 / if d.abs() < 1e-18 {
                1e-18_f32.copysign(d)
            } else {
                d
            }
        };
        let inverse = [direction.x, direction.y, direction.z].map(turn);
        Self {
            origin,
            direction,
            inverse,
            side: inverse.map(|d| usize::from(d < 0.0)),
            time,
        }
    }
}

/// Where a ray meets a triangle: the distance, and the weights of the second and third corner.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub distance: f32,
    pub u: f32,
    pub v: f32,
    pub triangle: u32,
}

/// Four boxes side by side, so that the compiler can test all of them at once.
#[derive(Clone, Copy)]
struct Node {
    /// Low and high borders along each axis. An empty place has a box that no ray can enter.
    borders: [[[f32; 4]; 2]; 3],
    /// First triangle of a leaf, or the number of a node.
    first: [u32; 4],
    /// Triangles of a leaf, or 0 for a node.
    count: [u32; 4],
}

impl Node {
    const EMPTY: Self = Self {
        borders: [[[f32::INFINITY; 4], [f32::NEG_INFINITY; 4]]; 3],
        first: [0; 4],
        count: [0; 4],
    };

    /// Distances to the four boxes, or infinity.
    #[inline(always)]
    fn enter(&self, ray: &Ray, limit: f32) -> [f32; 4] {
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z];
        let (mut near, mut far) = ([0.0_f32; 4], [limit; 4]);
        for axis in 0..3 {
            let side = ray.side[axis] & 1;
            let (a, b) = (&self.borders[axis][side], &self.borders[axis][1 - side]);
            let (o, d) = (origin[axis], ray.inverse[axis]);
            for i in 0..4 {
                near[i] = larger((a[i] - o) * d, near[i]);
                far[i] = smaller((b[i] - o) * d, far[i]);
            }
        }
        // The factor covers the rounding of the products, so that no ray slips through an edge.
        std::array::from_fn(|i| {
            if near[i] <= far[i] * 1.000_000_5 {
                near[i]
            } else {
                f32::INFINITY
            }
        })
    }
}

/// A box of the tree with two branches that the one with four is made of.
#[derive(Clone, Copy)]
struct Branch {
    bounds: Bounds,
    first: u32,
    count: u32,
}

#[derive(Clone, Copy)]
struct Triangle {
    corner: F3,
    sides: [F3; 2],
    index: u32,
}

#[derive(Clone, Copy)]
struct Bounds {
    low: F3,
    high: F3,
}

impl Bounds {
    const EMPTY: Self = Self {
        low: f3(f32::INFINITY, f32::INFINITY, f32::INFINITY),
        high: f3(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
    };

    fn add(&mut self, o: Self) {
        self.low = self.low.min(o.low);
        self.high = self.high.max(o.high);
    }

    fn area(&self) -> f32 {
        let d = (self.high - self.low).max(F3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }

    fn middle(&self) -> F3 {
        (self.low + self.high) * 0.5
    }
}

pub(super) struct Bvh {
    bounds: [F3; 2],
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
    /// How the corner and the sides of each triangle change until the shutter closes. Empty if
    /// nothing moves.
    moves: Vec<[F3; 3]>,
}

fn part(v: F3, axis: usize) -> f32 {
    [v.x, v.y, v.z][axis]
}

#[inline(always)]
fn smaller(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline(always)]
fn larger(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

impl Triangle {
    #[inline(always)]
    fn hit(&self, ray: &Ray, limit: f32) -> Option<Hit> {
        let across = ray.direction.cross(self.sides[1]);
        let volume = self.sides[0].dot(across);
        if volume == 0.0 {
            return None;
        }
        let scale = 1.0 / volume;
        let start = ray.origin - self.corner;
        let u = start.dot(across) * scale;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let other = start.cross(self.sides[0]);
        let v = ray.direction.dot(other) * scale;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let distance = self.sides[1].dot(other) * scale;
        (distance > 0.0 && distance < limit).then_some(Hit {
            distance,
            u,
            v,
            triangle: self.index,
        })
    }
}

/// A box around each triangle, large enough for its way while the shutter is open.
fn boxes(points: &[F3], corners: &[[u32; 3]], moves: &[[F3; 2]]) -> Vec<Bounds> {
    let around = |[a, b, c]: [F3; 3]| Bounds {
        low: a.min(b).min(c),
        high: a.max(b).max(c),
    };
    let still = corners
        .iter()
        .map(|t| around(t.map(|i| points[i as usize])));
    if moves.is_empty() {
        return still.collect();
    }
    let end = |i: u32| points[i as usize] + moves[i as usize][0];
    let both = still.zip(corners).map(|(mut all, t)| {
        all.add(around(t.map(end)));
        all
    });
    both.collect()
}

/// How the corner and the sides of each triangle change, in the order of the tree.
fn ways(corners: &[[u32; 3]], moves: &[[F3; 2]], order: &[(Bounds, u32)]) -> Vec<[F3; 3]> {
    if moves.is_empty() {
        return Vec::new();
    }
    let way = |(_, i): &(Bounds, u32)| {
        let [a, b, c] = corners[*i as usize].map(|i| moves[i as usize][0]);
        [a, b - a, c - a]
    };
    order.iter().map(way).collect()
}

impl Bvh {
    /// `moves` has the way of each point while the shutter is open, or nothing.
    pub fn new(points: &[F3], corners: &[[u32; 3]], moves: &[[F3; 2]]) -> Self {
        // The boxes themselves are sorted, because jumping through the memory takes longer.
        let boxes = boxes(points, corners, moves).into_iter();
        let mut order: Vec<(Bounds, u32)> = boxes.zip(0..).collect();
        let empty = Branch {
            bounds: Bounds::EMPTY,
            first: 0,
            count: 0,
        };
        let mut branches = vec![empty];
        let mut todo = vec![(0, 0, corners.len(), 0)];
        while let Some((branch, start, end, depth)) = todo.pop() {
            let mut all = Bounds::EMPTY;
            let mut middles = Bounds::EMPTY;
            for (b, _) in &order[start..end] {
                let m = b.middle();
                all.add(*b);
                middles.add(Bounds { low: m, high: m });
            }
            branches[branch] = Branch {
                bounds: all,
                first: start as u32,
                count: (end - start) as u32,
            };
            let Some(cut) = split(&mut order[start..end], all, middles, depth) else {
                continue;
            };
            let child = branches.len();
            branches[branch].first = child as u32;
            branches[branch].count = 0;
            branches.extend([empty; 2]);
            todo.push((child, start, start + cut, depth + 1));
            todo.push((child + 1, start + cut, end, depth + 1));
        }
        let triangles = order
            .iter()
            .map(|(_, i)| {
                let [a, b, c] = corners[*i as usize].map(|i| points[i as usize]);
                Triangle {
                    corner: a,
                    sides: [b - a, c - a],
                    index: *i,
                }
            })
            .collect();
        let all = branches[0].bounds;
        Self {
            moves: ways(corners, moves, &order),
            bounds: if corners.is_empty() {
                [F3::ZERO; 2]
            } else {
                [all.low, all.high]
            },
            nodes: if corners.is_empty() {
                Vec::new()
            } else {
                join(&branches)
            },
            triangles,
        }
    }

    /// Corners of the box around everything.
    pub fn bounds(&self) -> [F3; 2] {
        self.bounds
    }

    /// Calls `visit` for the triangles that the ray may hit, near boxes first. It gets the limit
    /// and returns the new one, and a negative limit ends the search.
    #[inline(always)]
    fn walk(&self, ray: &Ray, mut limit: f32, mut visit: impl FnMut(&Triangle, f32) -> f32) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = [(0.0_f32, 0_u32, 0_u32); STACK];
        let mut size = 1;
        while size > 0 {
            size -= 1;
            let (distance, first, count) = stack[size];
            if distance > limit {
                continue;
            }
            if count > 0 {
                let all = first as usize..(first + count) as usize;
                if self.moves.is_empty() {
                    for triangle in &self.triangles[all] {
                        limit = visit(triangle, limit);
                        if limit < 0.0 {
                            return;
                        }
                    }
                } else {
                    for (triangle, [corner, a, b]) in
                        self.triangles[all.clone()].iter().zip(&self.moves[all])
                    {
                        let now = Triangle {
                            corner: triangle.corner + *corner * ray.time,
                            sides: [
                                triangle.sides[0] + *a * ray.time,
                                triangle.sides[1] + *b * ray.time,
                            ],
                            index: triangle.index,
                        };
                        limit = visit(&now, limit);
                        if limit < 0.0 {
                            return;
                        }
                    }
                }
                continue;
            }
            let node = &self.nodes[first as usize];
            let distances = node.enter(ray, limit);
            let bottom = size;
            for (i, distance) in distances.into_iter().enumerate() {
                if distance == f32::INFINITY {
                    continue;
                }
                // The nearest box goes on top.
                let mut at = size;
                while at > bottom && stack[at - 1].0 < distance {
                    stack[at] = stack[at - 1];
                    at -= 1;
                }
                stack[at] = (distance, node.first[i], node.count[i]);
                size += 1;
            }
        }
    }

    #[inline]
    pub fn closest(&self, ray: &Ray, limit: f32) -> Option<Hit> {
        let mut best = None;
        self.walk(ray, limit, |triangle, limit| {
            match triangle.hit(ray, limit) {
                Some(hit) => {
                    best = Some(hit);
                    hit.distance
                }
                None => limit,
            }
        });
        best
    }

    /// Whether a triangle before the limit stops the ray. `stops` decides for each one.
    #[inline]
    pub fn blocked(&self, ray: &Ray, limit: f32, mut stops: impl FnMut(Hit) -> bool) -> bool {
        let mut found = false;
        self.walk(ray, limit, |triangle, limit| {
            match triangle.hit(ray, limit) {
                Some(hit) if stops(hit) => {
                    found = true;
                    -1.0
                }
                _ => limit,
            }
        });
        found
    }
}

/// Pulls the children of two levels into nodes with four boxes, the largest boxes first.
fn join(branches: &[Branch]) -> Vec<Node> {
    let mut nodes = vec![Node::EMPTY];
    let mut todo = vec![(0, branches[0])];
    while let Some((node, branch)) = todo.pop() {
        let mut four = vec![branch];
        while four.len() < 4 {
            let area = |i: &usize| four[*i].bounds.area();
            let open = (0..four.len())
                .filter(|i| four[*i].count == 0)
                .max_by(|a, b| area(a).total_cmp(&area(b)));
            let Some(open) = open else { break };
            let child = four.swap_remove(open).first as usize;
            four.extend_from_slice(&branches[child..child + 2]);
        }
        for (i, branch) in four.into_iter().enumerate() {
            for (axis, borders) in nodes[node].borders.iter_mut().enumerate() {
                borders[0][i] = part(branch.bounds.low, axis);
                borders[1][i] = part(branch.bounds.high, axis);
            }
            nodes[node].count[i] = branch.count;
            nodes[node].first[i] = branch.first;
            if branch.count == 0 {
                let place = nodes.len();
                nodes[node].first[i] = place as u32;
                nodes.push(Node::EMPTY);
                todo.push((place, branch));
            }
        }
    }
    nodes
}

/// Sorts the triangles of a node into two groups and returns the size of the first one, or nothing
/// if a leaf is cheaper.
fn split(order: &mut [(Bounds, u32)], all: Bounds, middles: Bounds, depth: usize) -> Option<usize> {
    let count = order.len();
    if count <= 2 {
        return None;
    }
    let size = middles.high - middles.low;
    let mut best = (f32::INFINITY, 0, 0);
    let bin = |axis: usize, middle: F3| {
        let t = (part(middle, axis) - part(middles.low, axis)) / part(size, axis);
        ((t * BINS as f32) as usize).min(BINS - 1)
    };
    if depth < DEEP {
        let wide = [0, 1, 2].map(|axis| part(size, axis) > 0.0);
        let mut all_bins = [[(Bounds::EMPTY, 0_usize); BINS]; 3];
        for (bounds, _) in order.iter() {
            let middle = bounds.middle();
            for axis in (0..3).filter(|axis| wide[*axis]) {
                let bin = &mut all_bins[axis][bin(axis, middle)];
                bin.0.add(*bounds);
                bin.1 += 1;
            }
        }
        for (axis, bins) in all_bins.iter().enumerate() {
            if !wide[axis] {
                continue;
            }
            // A cut behind an empty bin is the same as the cut before it.
            let mut right = [(0.0, 0); BINS];
            let mut sum = (Bounds::EMPTY, 0);
            let mut area = 0.0;
            for k in (1..BINS).rev() {
                if bins[k].1 > 0 {
                    sum.0.add(bins[k].0);
                    sum.1 += bins[k].1;
                    area = sum.0.area();
                }
                right[k] = (area, sum.1);
            }
            let mut sum = (Bounds::EMPTY, 0);
            for k in 1..BINS {
                if bins[k - 1].1 == 0 {
                    continue;
                }
                sum.0.add(bins[k - 1].0);
                sum.1 += bins[k - 1].1;
                if right[k].1 == 0 {
                    break;
                }
                let cost = sum.0.area() * sum.1 as f32 + right[k].0 * right[k].1 as f32;
                if cost < best.0 {
                    best = (cost, axis, k);
                }
            }
        }
    }
    let (cost, axis, edge) = best;
    // One box test costs about as much as one triangle.
    let leaf = all.area() * (count as f32 - 1.0);
    if cost.is_finite() && (cost < leaf || count > 8) {
        let mut cut = 0;
        for i in 0..count {
            if bin(axis, order[i].0.middle()) < edge {
                order.swap(i, cut);
                cut += 1;
            }
        }
        return Some(cut);
    }
    (count > 8).then_some(count / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rendering::float3::f3;
    use crate::statistic::Pcg32;

    #[test]
    fn tree_finds_the_same_triangles_as_a_plain_loop() {
        let mut random = Pcg32::new(7);
        let mut point = |size: f32| {
            let mut one = || size * (2.0 * random.unit_f32() - 1.0);
            f3(one(), one(), one())
        };
        // Many small triangles, and one large floor below them.
        let mut points = vec![
            f3(-9.0, -1.0, -9.0),
            f3(0.0, -1.0, 9.0),
            f3(9.0, -1.0, -9.0),
        ];
        for _ in 0..400 {
            let middle = point(1.0);
            points.extend([
                middle + point(0.1),
                middle + point(0.1),
                middle + point(0.1),
            ]);
        }
        let corners: Vec<[u32; 3]> = (0..points.len() as u32 / 3)
            .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
            .collect();
        let tree = Bvh::new(&points, &corners, &[]);
        let mut hits = 0;
        for i in 0..2000 {
            let mut direction = point(1.0);
            if i % 4 == 0 {
                direction = f3(0.0, -1.0, 0.0);
            }
            let ray = Ray::new(point(2.0), direction, 0.0);
            let mut limit = f32::INFINITY;
            for triangle in &tree.triangles {
                if let Some(hit) = triangle.hit(&ray, limit) {
                    limit = hit.distance;
                }
            }
            let found = tree.closest(&ray, f32::INFINITY);
            let distance = found.map_or(f32::INFINITY, |hit| hit.distance);
            assert_eq!(distance, limit, "ray {i}");
            assert_eq!(tree.blocked(&ray, f32::INFINITY, |_| true), found.is_some());
            hits += usize::from(found.is_some());
        }
        assert!(hits > 500, "{hits}");
    }
}
