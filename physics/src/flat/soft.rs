//! Soft bodies and strips of cloth: springs along the edges, and triangles that keep their area.
//!
//! XPBD (Macklin, Müller and Chentanez 2016) with one round per substep. A blade splits the
//! triangles that it goes through completely, and then separates each point of the cut whose
//! triangles hold together only across the blade.

use super::FlatError;
use super::math::{Rot, Vec2, sin_cos, vec2};
use mathlib::DisjointSet;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

/// Everything about a new soft body.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftDef {
    /// Nodes in the world.
    pub points: Vec<Vec2>,
    /// Triangles between the nodes, counterclockwise.
    pub triangles: Vec<[usize; 3]>,
    /// Springs besides the ones along the triangles.
    pub links: Vec<[usize; 2]>,
    /// Weaker springs that keep a strip straight.
    pub bends: Vec<[usize; 2]>,
    /// Nodes that never move.
    pub pinned: Vec<usize>,
    /// Radius of the nodes in contacts.
    pub radius: f32,
    /// Mass of everything in kilograms.
    pub mass: f32,
    /// Stiffness of the springs in N/m.
    pub stiffness: f32,
    /// How much a triangle resists a change of its area, in N/m.
    pub area_stiffness: f32,
    /// Share of `stiffness` in the bending springs.
    pub bending: f32,
    /// Time in seconds in which the springs lose their swing.
    pub damping: f32,
    /// Friction on bodies.
    pub friction: f32,
}

impl Default for SoftDef {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            triangles: Vec::new(),
            links: Vec::new(),
            bends: Vec::new(),
            pinned: Vec::new(),
            radius: 0.05,
            mass: 1.0,
            stiffness: 4e4,
            area_stiffness: 4e4,
            bending: 0.1,
            damping: 0.01,
            friction: 0.6,
        }
    }
}

impl SoftDef {
    /// A box from its center, half size and angle, with nodes at about `spacing`.
    pub fn block(center: Vec2, half: Vec2, angle: f32, spacing: f32) -> Self {
        let radius = 0.5 * spacing;
        let inner = half - vec2(radius, radius);
        let count = |size: f32| ((2.0 * size / spacing).round() as usize).clamp(1, 60) + 1;
        let (nx, ny) = (count(inner.x), count(inner.y));
        let turn = Rot::new(angle);
        let points = (0..nx * ny)
            .map(|i| {
                let at = |i: usize, n: usize, h: f32| h * (2.0 * i as f32 / (n - 1) as f32 - 1.0);
                center + turn.apply(vec2(at(i % nx, nx, inner.x), at(i / nx, ny, inner.y)))
            })
            .collect();
        let mut triangles = Vec::with_capacity(2 * (nx - 1) * (ny - 1));
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let a = y * nx + x;
                let [a, b, c, d] = [a, a + 1, a + nx + 1, a + nx];
                if (x + y) % 2 == 0 {
                    triangles.extend([[a, b, c], [a, c, d]]);
                } else {
                    triangles.extend([[a, b, d], [b, c, d]]);
                }
            }
        }
        Self {
            points,
            triangles,
            radius,
            ..Self::default()
        }
    }

    /// A disc in rings of nodes.
    pub fn disc(center: Vec2, radius: f32, spacing: f32) -> Self {
        let node = 0.5 * spacing;
        let outer = (radius - node).max(node);
        let rings = ((outer / spacing).round() as usize).clamp(1, 30);
        let mut points = vec![center];
        // Ring k has 6k nodes and starts at 1 + 3k(k − 1).
        let first = |k: usize| if k == 0 { 0 } else { 1 + 3 * k * (k - 1) };
        for k in 1..=rings {
            let r = outer * k as f32 / rings as f32;
            points.extend((0..6 * k).map(|i| {
                let (sin, cos) = sin_cos(TAU * i as f32 / (6 * k) as f32);
                center + vec2(cos, sin) * r
            }));
        }
        let mut triangles = Vec::new();
        for k in 1..=rings {
            for side in 0..6 {
                let out = |i: usize| first(k) + (side * k + i) % (6 * k);
                let inn = |i: usize| {
                    if k == 1 {
                        0
                    } else {
                        first(k - 1) + (side * (k - 1) + i) % (6 * (k - 1))
                    }
                };
                for i in 0..k {
                    triangles.push([inn(i), out(i), out(i + 1)]);
                    if i + 1 < k {
                        triangles.push([inn(i), out(i + 1), inn(i + 1)]);
                    }
                }
            }
        }
        Self {
            points,
            triangles,
            radius: node,
            ..Self::default()
        }
    }

    /// A strip of cloth, seen from its side, from `a` to `b`.
    pub fn strip(a: Vec2, b: Vec2, thickness: f32) -> Self {
        let radius = 0.5 * thickness;
        let count = (((b - a).length() / thickness).ceil() as usize).clamp(1, 400) + 1;
        Self {
            points: (0..count)
                .map(|i| a.lerp(b, i as f32 / (count - 1) as f32))
                .collect(),
            links: (1..count).map(|i| [i - 1, i]).collect(),
            bends: (2..count).map(|i| [i - 2, i]).collect(),
            radius,
            ..Self::default()
        }
    }

    pub(super) fn check(&self) -> Result<(), FlatError> {
        let n = self.points.len();
        let numbers = [
            self.radius,
            self.mass,
            self.stiffness,
            self.area_stiffness,
            self.bending,
            self.damping,
            self.friction,
        ];
        if !self.points.iter().all(|p| p.is_finite()) || !numbers.iter().all(|v| v.is_finite()) {
            return Err(FlatError::NotFinite("soft body"));
        }
        let known = self.triangles.iter().flatten().all(|&i| i < n)
            && self
                .links
                .iter()
                .chain(&self.bends)
                .flatten()
                .all(|&i| i < n)
            && self.pinned.iter().all(|&i| i < n);
        if !known || n < 2 || self.radius <= 0.0 || self.mass <= 0.0 || self.stiffness <= 0.0 {
            return Err(FlatError::Empty);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Edge {
    pub ends: [u32; 2],
    pub rest: f32,
    /// One over the stiffness.
    pub compliance: f32,
}

/// A soft body in a world.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftBody {
    /// Numbers of its grains in [`Grains`](super::Grains).
    pub nodes: Vec<usize>,
    /// Place of each node when nothing pulls on it.
    pub rest: Vec<Vec2>,
    /// Triangles between the nodes.
    pub triangles: Vec<[usize; 3]>,
    /// Springs besides the ones along the triangles.
    pub links: Vec<[usize; 2]>,
    /// Weaker springs.
    pub bends: Vec<[usize; 2]>,
    /// Stiffness of the springs in N/m. Call [`SoftBody::refresh`] after a change.
    pub stiffness: f32,
    /// How much a triangle resists a change of its area, in N/m.
    pub area_stiffness: f32,
    /// Share of `stiffness` in the bending springs.
    pub bending: f32,
    /// Time in seconds in which the springs lose their swing.
    pub damping: f32,
    /// Friction on bodies.
    pub friction: f32,
    /// Radius of the nodes.
    pub radius: f32,
    pub(super) edges: Vec<Edge>,
    pub(super) areas: Vec<([u32; 3], f32)>,
}

fn sorted(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

fn sides([a, b, c]: [usize; 3]) -> [[usize; 2]; 3] {
    [[a, b], [b, c], [c, a]]
}

impl SoftBody {
    pub(super) fn new(def: &SoftDef, first: usize) -> Self {
        let mut new = Self {
            nodes: (first..first + def.points.len()).collect(),
            rest: def.points.clone(),
            triangles: def.triangles.clone(),
            links: def.links.clone(),
            bends: def.bends.clone(),
            stiffness: def.stiffness,
            area_stiffness: def.area_stiffness,
            bending: def.bending,
            damping: def.damping,
            friction: def.friction,
            radius: def.radius,
            edges: Vec::new(),
            areas: Vec::new(),
        };
        new.refresh();
        new
    }

    fn area(&self, [a, b, c]: [usize; 3]) -> f32 {
        0.5 * (self.rest[b] - self.rest[a]).cross(self.rest[c] - self.rest[a])
    }

    /// Share of the mass of each node, before the first cut or after it.
    pub(super) fn shares(&self) -> Vec<f32> {
        let mut shares = vec![0.0; self.nodes.len()];
        for &t in &self.triangles {
            for i in t {
                shares[i] += self.area(t) / 3.0;
            }
        }
        for &[a, b] in &self.links {
            let half = 0.5 * (self.rest[b] - self.rest[a]).length() * 2.0 * self.radius;
            shares[a] += half;
            shares[b] += half;
        }
        shares
    }

    /// Computes the springs again from the shape at rest and the stiffness.
    pub fn refresh(&mut self) {
        let mut pairs: BTreeSet<[usize; 2]> = self
            .triangles
            .iter()
            .flat_map(|&t| sides(t).map(|[a, b]| sorted(a, b)))
            .collect();
        pairs.extend(self.links.iter().map(|&[a, b]| sorted(a, b)));
        let edge = |[a, b]: [usize; 2], stiffness: f32| Edge {
            ends: [self.nodes[a] as u32, self.nodes[b] as u32],
            rest: (self.rest[a] - self.rest[b]).length(),
            compliance: 1.0 / stiffness.max(1e-3),
        };
        let bends = self
            .bends
            .iter()
            .filter(|_| self.bending > 0.0)
            .map(|&ends| edge(ends, self.stiffness * self.bending));
        self.edges = pairs
            .iter()
            .map(|&ends| edge(ends, self.stiffness))
            .chain(bends)
            .collect();
        self.areas = self
            .triangles
            .iter()
            .map(|&t| (t.map(|i| self.nodes[i] as u32), self.area(t)))
            .collect();
    }

    /// Edges on the border as pairs of grains, with the body on their left.
    pub fn border(&self) -> Vec<[usize; 2]> {
        let mut count: BTreeMap<[usize; 2], (usize, [usize; 2])> = BTreeMap::new();
        for &t in &self.triangles {
            for [a, b] in sides(t) {
                count.entry(sorted(a, b)).or_insert((0, [a, b])).0 += 1;
            }
        }
        count
            .into_values()
            .filter(|(n, _)| *n == 1)
            .map(|(_, ends)| ends.map(|i| self.nodes[i]))
            .collect()
    }

    /// Lengths along the blade at which it goes into and out of the body.
    pub(super) fn reach(&self, x: &[Vec2], from: Vec2, along: Vec2) -> Option<[f32; 2]> {
        let mut found: Option<[f32; 2]> = None;
        let all = self.edges.iter().map(|e| e.ends.map(|i| x[i as usize]));
        for [a, b] in all {
            if let Some((_, t)) = crossing(a, b, from, along) {
                let [low, high] = found.unwrap_or([t, t]);
                found = Some([low.min(t), high.max(t)]);
            }
        }
        found
    }
}

/// Where the edge `ab` crosses a line: the share of the edge, and the length along the line.
fn crossing(a: Vec2, b: Vec2, from: Vec2, along: Vec2) -> Option<(f32, f32)> {
    let (sa, sb) = (along.cross(a - from), along.cross(b - from));
    ((sa >= 0.0) != (sb >= 0.0)).then(|| {
        let share = sa / (sa - sb);
        (share, along.dot(a.lerp(b, share) - from))
    })
}

/// A node that a cut makes: on the edge between two others.
pub(super) struct NewNode {
    pub ends: [usize; 2],
    pub share: f32,
}

/// Cuts a body along a line between the lengths `range`. Returns the new nodes, whose grains get
/// the numbers from `next` on, and the loose pieces.
pub(super) fn cut(
    body: &SoftBody,
    x: &[Vec2],
    from: Vec2,
    along: Vec2,
    range: [f32; 2],
    next: usize,
) -> Option<(Vec<NewNode>, Vec<SoftBody>)> {
    let at = |i: usize| x[body.nodes[i]];
    let inside = |t: f32| (range[0]..=range[1]).contains(&t);
    // Nodes next to the line count as on it. Cuts beside them would leave splinters.
    let near = 0.3 * body.radius;
    let on_line: Vec<bool> = (0..body.nodes.len())
        .map(|i| {
            let p = at(i) - from;
            along.cross(p).abs() < near && inside(along.dot(p))
        })
        .collect();
    let hit = |[a, b]: [usize; 2]| {
        crossing(at(a), at(b), from, along)
            .filter(|&(_, t)| inside(t) && !on_line[a] && !on_line[b])
    };
    let old = body.nodes.len();
    let mut new: Vec<NewNode> = Vec::new();
    let mut on_edge: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    let mut triangles = Vec::with_capacity(body.triangles.len());
    let mut blade: BTreeSet<[usize; 2]> = BTreeSet::new();
    for &t in &body.triangles {
        let cuts = sides(t).map(|[a, b]| {
            let ends = sorted(a, b);
            if let Some(&node) = on_edge.get(&ends) {
                return Some(node);
            }
            hit(ends).map(|(share, _)| {
                new.push(NewNode { ends, share });
                on_edge.insert(ends, old + new.len() - 1);
                old + new.len() - 1
            })
        });
        let [a, b, c] = t;
        // Turned so that the corner between the two cut edges comes first.
        let two = match cuts {
            [Some(p), None, Some(q)] => Some(([a, b, c], p, q)),
            [Some(q), Some(p), None] => Some(([b, c, a], p, q)),
            [None, Some(q), Some(p)] => Some(([c, a, b], p, q)),
            _ => None,
        };
        if let Some(([a, b, c], p, q)) = two {
            triangles.extend([[a, p, q], [p, b, c], [p, c, q]]);
            blade.insert(sorted(p, q));
            continue;
        }
        let one = match cuts {
            [Some(p), None, None] => Some(([a, b, c], p)),
            [None, Some(p), None] => Some(([b, c, a], p)),
            [None, None, Some(p)] => Some(([c, a, b], p)),
            _ => None,
        };
        if let Some(([a, b, c], p)) = one {
            triangles.extend([[a, p, c], [p, b, c]]);
            // Without this corner, the blade ends in the triangle.
            if on_line[c] {
                blade.insert(sorted(p, c));
            }
            continue;
        }
        triangles.push(t);
        if t.iter().filter(|&&i| on_line[i]).count() == 2 {
            blade.extend(
                sides(t)
                    .into_iter()
                    .filter(|e| e.iter().all(|&i| on_line[i]))
                    .map(|[a, b]| sorted(a, b)),
            );
        }
    }
    let links: Vec<_> = body
        .links
        .iter()
        .copied()
        .filter(|&l| hit(l).is_none())
        .collect();
    let bends: Vec<_> = body
        .bends
        .iter()
        .copied()
        .filter(|&l| hit(l).is_none())
        .collect();
    // Separates the points of the cut.
    let on_blade: BTreeSet<usize> = blade.iter().flatten().copied().collect();
    for node in on_blade {
        let around: Vec<usize> = (0..triangles.len())
            .filter(|&t| triangles[t].contains(&node))
            .collect();
        let mut fans = DisjointSet::new(around.len());
        for i in 0..around.len() {
            for j in 0..i {
                let joined = triangles[around[i]]
                    .iter()
                    .filter(|&&v| v != node && triangles[around[j]].contains(&v))
                    .any(|&v| !blade.contains(&sorted(v, node)));
                if joined {
                    fans.union(i, j);
                }
            }
        }
        let mut copies: Vec<(usize, usize)> = vec![(fans.find(0), node)];
        for (i, &t) in around.iter().enumerate() {
            let fan = fans.find(i);
            let copy = match copies.iter().find(|(f, _)| *f == fan) {
                Some(&(_, copy)) => copy,
                None => {
                    let (ends, share) = match node.checked_sub(old) {
                        Some(k) => (new[k].ends, new[k].share),
                        None => ([node; 2], 0.0),
                    };
                    new.push(NewNode { ends, share });
                    copies.push((fan, old + new.len() - 1));
                    old + new.len() - 1
                }
            };
            for v in &mut triangles[t] {
                if *v == node {
                    *v = copy;
                }
            }
        }
        // The blade has edges for the copies too.
        let edges: Vec<_> = blade
            .iter()
            .copied()
            .filter(|e| e.contains(&node))
            .collect();
        for [p, q] in edges {
            let other = if p == node { q } else { p };
            blade.extend(copies.iter().map(|&(_, copy)| sorted(copy, other)));
        }
    }

    if new.is_empty() && links.len() == body.links.len() {
        return None;
    }
    let mut nodes = body.nodes.clone();
    nodes.extend(next..next + new.len());
    let mut rest = body.rest.clone();
    rest.extend(
        new.iter()
            .map(|n| body.rest[n.ends[0]].lerp(body.rest[n.ends[1]], n.share)),
    );
    let mut sets = DisjointSet::new(nodes.len());
    for t in &triangles {
        sets.union(t[0], t[1]);
        sets.union(t[0], t[2]);
    }
    for l in &links {
        sets.union(l[0], l[1]);
    }
    let roots: Vec<usize> = (0..nodes.len()).map(|i| sets.find(i)).collect();
    let mut order: Vec<usize> = Vec::new();
    for &root in &roots {
        if !order.contains(&root) {
            order.push(root);
        }
    }
    let pieces = order
        .into_iter()
        .map(|root| {
            let mine: Vec<usize> = (0..nodes.len()).filter(|&i| roots[i] == root).collect();
            let mut place = vec![usize::MAX; nodes.len()];
            for (k, &i) in mine.iter().enumerate() {
                place[i] = k;
            }
            let pairs = |all: &[[usize; 2]]| {
                all.iter()
                    .filter(|l| roots[l[0]] == root && roots[l[1]] == root)
                    .map(|l| l.map(|i| place[i]))
                    .collect()
            };
            let mut piece = SoftBody {
                nodes: mine.iter().map(|&i| nodes[i]).collect(),
                rest: mine.iter().map(|&i| rest[i]).collect(),
                triangles: triangles
                    .iter()
                    .filter(|t| roots[t[0]] == root)
                    .map(|t| t.map(|i| place[i]))
                    .collect(),
                links: pairs(&links),
                bends: pairs(&bends),
                edges: Vec::new(),
                areas: Vec::new(),
                ..body.clone()
            };
            piece.refresh();
            piece
        })
        .collect();
    Some((new, pieces))
}

/// One round over the springs and the areas of a body.
pub(super) fn solve_soft(
    body: &SoftBody,
    x: &mut [Vec2],
    before: &[Vec2],
    inv_mass: &[f32],
    h: f32,
) {
    let loss = body.damping.max(0.0) / h;
    let per_step = 1.0 / (h * h);
    for edge in &body.edges {
        let [a, b] = edge.ends.map(|i| i as usize);
        let (wa, wb) = (inv_mass[a], inv_mass[b]);
        let d = x[b] - x[a];
        let length = d.length();
        if wa + wb == 0.0 || length < 1e-9 {
            continue;
        }
        let n = d * (1.0 / length);
        let moved = ((x[b] - before[b]) - (x[a] - before[a])).dot(n);
        let k = (1.0 + loss) * (wa + wb) + edge.compliance * per_step;
        let push = n * (-(length - edge.rest + loss * moved) / k);
        x[a] -= push * wa;
        x[b] += push * wb;
    }
    for &(corners, rest) in &body.areas {
        let [a, b, c] = corners.map(|i| i as usize);
        // Slopes of the area.
        let slopes = [
            (x[c] - x[b]).left() * 0.5,
            (x[a] - x[c]).left() * 0.5,
            (x[b] - x[a]).left() * 0.5,
        ];
        let area = 0.5 * (x[b] - x[a]).cross(x[c] - x[a]);
        let k: f32 = [a, b, c]
            .iter()
            .zip(&slopes)
            .map(|(&i, s)| inv_mass[i] * s.dot(*s))
            .sum();
        let compliance = rest / body.area_stiffness.max(1e-3);
        let push = -(area - rest) / (k + compliance * per_step).max(1e-20);
        for (i, slope) in [a, b, c].into_iter().zip(slopes) {
            x[i] += slope * (push * inv_mass[i]);
        }
    }
}
