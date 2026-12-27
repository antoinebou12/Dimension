//! Flesh around bones: a soft body whose inside is tied to a skeleton.
//!
//! The space between bone and skin is filled with tetrahedra. The points on the bones go where the
//! bones go. All others have a mass, and follow because the edges of the tetrahedra want their length
//! back, and each tetrahedron wants its volume back. So the flesh bulges when it is squeezed, swings
//! when the arm stops, and the skin of a bent elbow pushes itself away. No point needs a share of
//! each bone.
//!
//! A step takes a time that grows with the number of edges and tetrahedra.
//!
//! Simplified: the flesh does not slide along the bones.
//!
//! Macklin, Müller, Chentanez, *XPBD*, 2016, for the soft constraints. Komaritzan, Botsch,
//! *Projective Skinning*, 2018, for the idea to put a soft body between skeleton and skin.

use super::hash_grid::HashGrid;
use super::joints::{add, cross, dot, length, scale, sub};
use super::skinning::{Movement, dual_quaternion, shares};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy)]
struct Edge {
    ends: [usize; 2],
    long: f64,
    /// How soft it is: meters for each newton.
    softness: f64,
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    corners: [usize; 4],
    /// Six times its volume at rest.
    volume: f64,
}

/// An arm out of two bones with a joint at the origin, and flesh around them.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::flesh::Flesh;
/// use algorithms::simulation::skinning::Movement;
///
/// let mut arm = Flesh::arm([0.3, 0.04, 0.012], [20, 12, 2], 5e3);
/// let before = arm.volume();
/// // Bend the elbow by a right angle within half a second.
/// for frame in 1..=30 {
///     let angle = std::f64::consts::FRAC_PI_2 * f64::from(frame) / 30.0;
///     let forearm = Movement::around([0.0; 3], [0.0, 0.0, 1.0], angle);
///     arm.step(1.0 / 60.0, [Movement::NONE, forearm]);
/// }
/// // The flesh has moved, but there is still as much of it.
/// assert!((arm.volume() / before - 1.0).abs() < 0.02);
/// ```
#[derive(Debug, Clone)]
pub struct Flesh {
    /// Where the points are.
    pub points: Vec<[f64; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 3]>,
    /// The points when the arm is straight.
    pub start: Vec<[f64; 3]>,
    /// The triangles of the skin.
    pub skin: Vec<[usize; 3]>,
    /// Acceleration of all points.
    pub gravity: [f64; 3],
    /// The part of the speed that is lost in a second.
    pub drag: f64,
    /// How many small steps one step has.
    pub substeps: usize,
    /// Points of the skin that are far from each other along the arm keep this distance. With 0, they
    /// go through each other.
    pub gap: f64,
    /// How strongly each point listens to both bones.
    pub shares: Vec<[f64; 2]>,
    /// Whether a point is on the bone.
    on_bone: Vec<bool>,
    masses: Vec<f64>,
    edges: Vec<Edge>,
    cells: Vec<Cell>,
    grid: HashGrid,
}

impl Flesh {
    /// A straight arm along the x axis, with its length, its radius and the radius of the bones.
    ///
    /// The flesh has a number of pieces along the arm, around it and from the bone to the skin.
    /// `stiffness` is its Young's modulus in pascals: a relaxed muscle has about 5000.
    #[must_use]
    pub fn arm(
        [long, radius, bone]: [f64; 3],
        [along, around, layers]: [usize; 3],
        stiffness: f64,
    ) -> Self {
        let number = |i: usize, j: usize, k: usize| (i * (layers + 1) + j) * around + k % around;
        let (mut points, mut on_bone) = (Vec::new(), Vec::new());
        for i in 0..=along {
            for j in 0..=layers {
                for k in 0..around {
                    let out = bone + (radius - bone) * j as f64 / layers as f64;
                    let (sine, cosine) = (TAU * k as f64 / around as f64).sin_cos();
                    let x = long * (i as f64 / along as f64 - 0.5);
                    points.push([x, out * cosine, out * sine]);
                    // The cut surfaces at both ends are held too.
                    on_bone.push(j == 0 || i == 0 || i == along);
                }
            }
        }
        let mut cells = Vec::new();
        let mut skin = Vec::new();
        let mut sides = BTreeSet::new();
        for i in 0..along {
            for k in 0..around {
                for j in 0..layers {
                    // Six tetrahedra fill a box: one for each order in which you can walk along its
                    // three directions from one corner to the opposite one.
                    for order in [
                        [0, 1, 2],
                        [1, 2, 0],
                        [2, 0, 1],
                        [0, 2, 1],
                        [2, 1, 0],
                        [1, 0, 2],
                    ] {
                        let mut place = [i, j, k];
                        let mut corners = [number(i, j, k); 4];
                        for (corner, axis) in corners[1..].iter_mut().zip(order) {
                            place[axis] += 1;
                            *corner = number(place[0], place[1], place[2]);
                        }
                        if six_volumes(corners.map(|c| points[c])) < 0.0 {
                            corners.swap(2, 3);
                        }
                        for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
                            let [a, b] = [corners[a], corners[b]];
                            sides.insert([a.min(b), a.max(b)]);
                        }
                        let volume = six_volumes(corners.map(|c| points[c]));
                        cells.push(Cell { corners, volume });
                    }
                }
                let [a, b] = [number(i, layers, k), number(i, layers, k + 1)];
                let [c, d] = [number(i + 1, layers, k), number(i + 1, layers, k + 1)];
                skin.extend([[a, d, c], [a, b, d]]);
            }
        }
        // A kilogram in a liter, as water.
        let mut masses = vec![0.0; points.len()];
        for cell in &cells {
            for corner in cell.corners {
                masses[corner] += 1000.0 * cell.volume / 24.0;
            }
        }
        // All edges at a place together are as stiff as the material: each one stands for a bar with
        // a part of the volume.
        let whole: f64 = cells.iter().map(|cell| cell.volume / 6.0).sum();
        let part = whole / sides.len() as f64;
        let edges = sides.into_iter().map(|ends| {
            let long = length(sub(points[ends[1]], points[ends[0]]));
            // A net of equal springs in all directions, which can not change its volume, has a fifth
            // of their stiffness.
            let softness = long * long / (5.0 * stiffness * part);
            Edge {
                ends,
                long,
                softness,
            }
        });
        let bones = [-0.5, 0.5].map(|end| [[0.0; 3], [end * long, 0.0, 0.0]]);
        let shares = points.iter().map(|p| {
            let each = shares(*p, &bones, 4.0);
            [each[0], each[1]]
        });
        Self {
            velocities: vec![[0.0; 3]; points.len()],
            shares: shares.collect(),
            edges: edges.collect(),
            start: points.clone(),
            gravity: [0.0; 3],
            drag: 1.0,
            substeps: 10,
            gap: 0.8 * (long / along as f64).min(TAU * radius / around as f64),
            grid: HashGrid::default(),
            points,
            skin,
            on_bone,
            masses,
            cells,
        }
    }

    /// Moves the bones to a new place, and lets the flesh follow.
    pub fn step(&mut self, time: f64, bones: [Movement; 2]) {
        let step = time / self.substeps as f64;
        let keep = (-self.drag * step).exp();
        // The points on the bones go there on a straight way.
        let goals: Vec<_> = (0..self.points.len())
            .map(|i| {
                let goal = self.on_bone[i]
                    .then(|| dual_quaternion(self.start[i], &bones, &self.shares[i]));
                goal.map(|goal| scale(sub(goal, self.points[i]), 1.0 / self.substeps as f64))
            })
            .collect();
        let pairs = self.near_pairs();
        for _ in 0..self.substeps {
            let before = self.points.clone();
            for i in 0..self.points.len() {
                let way = goals[i].unwrap_or_else(|| {
                    let faster = add(self.velocities[i], scale(self.gravity, step));
                    scale(faster, step * keep)
                });
                self.points[i] = add(self.points[i], way);
            }
            for edge in 0..self.edges.len() {
                self.keep_length(self.edges[edge], step);
            }
            for cell in 0..self.cells.len() {
                self.keep_volume(self.cells[cell]);
            }
            for &[a, b] in &pairs {
                self.keep_apart(a, b);
            }
            for (i, old) in before.into_iter().enumerate() {
                self.velocities[i] = scale(sub(self.points[i], old), 1.0 / step);
            }
        }
    }

    /// How easily a point moves. Points on the bones do not listen to the flesh.
    fn ease(&self, i: usize) -> f64 {
        if self.on_bone[i] {
            0.0
        } else {
            1.0 / self.masses[i]
        }
    }

    fn keep_length(&mut self, edge: Edge, step: f64) {
        let [a, b] = edge.ends;
        let [p, q] = [self.ease(a), self.ease(b)];
        let way = sub(self.points[b], self.points[a]);
        let long = length(way);
        if p + q == 0.0 || long == 0.0 {
            return;
        }
        let push = (long - edge.long) / (p + q + edge.softness / (step * step));
        let push = scale(way, push / long);
        self.points[a] = add(self.points[a], scale(push, p));
        self.points[b] = sub(self.points[b], scale(push, q));
    }

    fn keep_volume(&mut self, cell: Cell) {
        let places = cell.corners.map(|i| self.points[i]);
        let ease = cell.corners.map(|i| self.ease(i));
        // The volume grows fastest when a corner moves away from the opposite side.
        let [a, b, c, d] = places;
        let ways = [
            cross(sub(d, b), sub(c, b)),
            cross(sub(c, a), sub(d, a)),
            cross(sub(d, a), sub(b, a)),
            cross(sub(b, a), sub(c, a)),
        ];
        let give: f64 = (0..4).map(|k| ease[k] * dot(ways[k], ways[k])).sum();
        if give == 0.0 {
            return;
        }
        let push = (cell.volume - six_volumes(places)) / give;
        for k in 0..4 {
            let i = cell.corners[k];
            self.points[i] = add(self.points[i], scale(ways[k], push * ease[k]));
        }
    }

    /// Points of the skin that are near each other now, but not in the straight arm.
    fn near_pairs(&mut self) -> Vec<[usize; 2]> {
        let mut pairs = Vec::new();
        if self.gap > 0.0 {
            let mut skin: Vec<_> = self.skin.iter().flatten().copied().collect();
            skin.sort_unstable();
            skin.dedup();
            let place = |i: &usize| self.points[*i].map(|x| x as f32);
            let places: Vec<_> = skin.iter().map(place).collect();
            let reach = 1.5 * self.gap as f32;
            self.grid.rebuild(&places, reach);
            self.grid.visit_pairs(&places, reach, |a, b| {
                let [a, b] = [a, b].map(|i| skin[i as usize]);
                if length(sub(self.start[a], self.start[b])) > 2.5 * self.gap {
                    pairs.push([a, b]);
                }
            });
        }
        pairs
    }

    fn keep_apart(&mut self, a: usize, b: usize) {
        let way = sub(self.points[b], self.points[a]);
        let distance = length(way);
        let [p, q] = [self.ease(a), self.ease(b)];
        if distance >= self.gap || distance == 0.0 || p + q == 0.0 {
            return;
        }
        let push = scale(way, (self.gap - distance) / (distance * (p + q)));
        self.points[a] = sub(self.points[a], scale(push, p));
        self.points[b] = add(self.points[b], scale(push, q));
    }

    /// The volume of the flesh.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.volume_at(&self.points)
    }

    /// The volume that the flesh has with its points at other places.
    #[must_use]
    pub fn volume_at(&self, points: &[[f64; 3]]) -> f64 {
        let each = self.cells.iter();
        each.map(|cell| six_volumes(cell.corners.map(|i| points[i])) / 6.0)
            .sum()
    }
}

/// Six times the volume of a tetrahedron. It is negative if it is inside out.
fn six_volumes([a, b, c, d]: [[f64; 3]; 4]) -> f64 {
    dot(cross(sub(b, a), sub(c, a)), sub(d, a))
}
