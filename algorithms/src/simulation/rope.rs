//! A rope that can be tied into a knot, because it feels itself.
//!
//! The rope is a chain of points with a capsule between each two of them. Links keep the points at
//! their distance, and more links work against bending. For self-collision, a grid finds the pieces
//! that are near each other. Two of them that overlap are pushed apart, and friction slows down how
//! they rub. Pieces that follow each other along the rope always overlap, so they are skipped. A
//! step takes a time that grows with the number of pieces.
//!
//! Points have no direction, so this rope does not know how much it is twisted.
//!
//! Müller, Heidelberger, Hennix, Ratcliff, *Position Based Dynamics*, 2007, with the softness of
//! Macklin, Müller, Chentanez, *XPBD*, 2016.

use super::capsules::{Closest, closest};
use super::hash_grid::HashGrid;
use super::joints::{add, dot, length, scale, sub};
use std::f64::consts::PI;

/// Something that pulls a point of the rope to a place, but not with more than its strength.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    /// The number of the point.
    pub point: usize,
    /// Where it should go.
    pub target: [f64; 3],
    /// The largest force.
    pub strength: f64,
}

/// The pull in the link between two points, while all of them are computed.
#[derive(Debug, Clone, Copy)]
struct Pull {
    /// From one end to the other, with length 1.
    way: [f64; 3],
    /// How much of this pull the link before it adds to its own.
    back: f64,
    /// How much the length answers to the pull.
    whole: f64,
    size: f64,
}

impl Default for Pull {
    /// The missing link before the first one.
    fn default() -> Self {
        Self {
            way: [0.0; 3],
            back: 0.0,
            whole: 1.0,
            size: 0.0,
        }
    }
}

/// A chain of points that holds together, and feels itself.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::rope::{Hand, Rope, loose_knot};
///
/// // Pull on both ends of a loose knot.
/// let mut rope = Rope::new(loose_knot(0.02, 0.1, 0.012, 0.3), 0.01, 0.2);
/// rope.gravity = [0.0; 3];
/// let last = rope.points.len() - 1;
/// rope.hands = [(0, -9.0), (last, 9.0)]
///     .map(|(point, x)| Hand { point, target: [x, 0.0, 0.0], strength: 3.0 })
///     .to_vec();
/// for _ in 0..60 {
///     rope.step(1.0 / 60.0);
/// }
/// // The knot becomes tight, and no piece is inside of another one.
/// assert!(rope.span() < 0.95 * rope.full_length());
/// assert!(rope.deepest_overlap() < 0.2 * rope.radius);
/// ```
#[derive(Debug, Clone)]
pub struct Rope {
    /// Where the points are.
    pub points: Vec<[f64; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 3]>,
    /// Half of the thickness.
    pub radius: f64,
    /// Mass of one point.
    pub mass: f64,
    /// How strongly it works against bending: the force for each meter that a point is away from
    /// the middle between its neighbors.
    pub stiffness: f64,
    /// How well the surface grips: 0 is ice, and 1 is rough.
    pub friction: f64,
    /// Whether the pieces feel each other.
    pub self_collision: bool,
    /// Acceleration of all points.
    pub gravity: [f64; 3],
    /// The part of the speed that the air takes away in a second.
    pub drag: f64,
    /// Height of the floor.
    pub floor: Option<f64>,
    /// How many small steps one step has.
    pub substeps: usize,
    /// What pulls on the rope.
    pub hands: Vec<Hand>,
    /// The pairs of pieces that touched in the last small step.
    pub contacts: Vec<[usize; 2]>,
    /// Distance between two points.
    piece: f64,
    /// Where the points were at the start of the small step.
    before: Vec<[f64; 3]>,
    pulls: Vec<Pull>,
    grid: HashGrid,
}

fn middle(a: [f64; 3], b: [f64; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| (0.5 * (a[k] + b[k])) as f32)
}

impl Rope {
    /// A rope through points that all have the same distance.
    ///
    /// # Panics
    ///
    /// With fewer than two points.
    #[must_use]
    pub fn new(points: Vec<[f64; 3]>, radius: f64, mass: f64) -> Self {
        assert!(points.len() > 1, "a rope needs two points");
        Self {
            piece: length(sub(points[1], points[0])),
            velocities: vec![[0.0; 3]; points.len()],
            before: points.clone(),
            mass: mass / points.len() as f64,
            points,
            radius,
            stiffness: 0.0,
            friction: 0.3,
            self_collision: true,
            gravity: [0.0, -9.81, 0.0],
            drag: 0.0,
            floor: None,
            substeps: 20,
            hands: Vec::new(),
            contacts: Vec::new(),
            pulls: Vec::new(),
            grid: HashGrid::default(),
        }
    }

    /// Moves everything by one step, which has many small steps inside.
    pub fn step(&mut self, time: f64) {
        let step = time / self.substeps.max(1) as f64;
        for _ in 0..self.substeps.max(1) {
            self.move_freely(step);
            self.pull_by_hands(step);
            self.keep_distances();
            self.straighten(step);
            self.contacts.clear();
            if self.self_collision {
                for pair in self.near_pairs() {
                    if !self.are_neighbors(pair) && self.push_apart(pair) {
                        self.contacts.push(pair);
                    }
                }
            }
            self.push_out_of_floor();
            for ((v, now), old) in self
                .velocities
                .iter_mut()
                .zip(&self.points)
                .zip(&self.before)
            {
                *v = scale(sub(*now, *old), 1.0 / step);
            }
        }
    }

    fn move_freely(&mut self, step: f64) {
        self.before.clone_from(&self.points);
        // Two pieces that move by less than their radius can not jump over each other.
        let fastest = 0.5 * self.radius / step;
        let keep = (1.0 - self.drag * step).max(0.0);
        for (x, v) in self.points.iter_mut().zip(&mut self.velocities) {
            *v = scale(add(*v, scale(self.gravity, step)), keep);
            *v = scale(*v, (fastest / length(*v).max(1e-300)).min(1.0));
            *x = add(*x, scale(*v, step));
        }
    }

    fn pull_by_hands(&mut self, step: f64) {
        for hand in &self.hands {
            let gap = sub(hand.target, self.points[hand.point]);
            let largest = hand.strength * step * step / self.mass;
            let share = (largest / length(gap).max(1e-300)).min(1.0);
            self.points[hand.point] = add(self.points[hand.point], scale(gap, share));
        }
    }

    /// Brings all neighbors back to their distance, all at the same time.
    ///
    /// The pull in one link also moves the ends of the two links beside it. So each pull depends on
    /// two others only, and one walk forwards and one back find them all (the Thomas algorithm).
    /// Correcting one link after the other is simpler, but then the rope stretches like rubber.
    fn keep_distances(&mut self) {
        self.pulls.clear();
        let mut last = Pull::default();
        for ends in self.points.windows(2) {
            let way = sub(ends[1], ends[0]);
            let now = length(way).max(1e-300);
            let way = scale(way, 1.0 / now);
            let straight = dot(last.way, way);
            let back = straight / last.whole;
            let whole = 2.0 - straight * back;
            last = Pull {
                way,
                back,
                whole,
                size: (now - self.piece + straight * last.size) / whole,
            };
            self.pulls.push(last);
        }
        let (mut size, mut back) = (0.0, 0.0);
        for (i, link) in self.pulls.iter().enumerate().rev() {
            size = link.size + back * size;
            back = link.back;
            let pull = scale(link.way, size);
            self.points[i] = add(self.points[i], pull);
            self.points[i + 1] = sub(self.points[i + 1], pull);
        }
    }

    /// Pulls each point towards the middle between its neighbors, like a soft spring.
    fn straighten(&mut self, step: f64) {
        if self.stiffness <= 0.0 {
            return;
        }
        // The point itself moves by one part, and its neighbors by half a part in the other
        // direction. So the spring feels 1 + ¼ + ¼ parts of 1 / mass.
        let softness = self.mass / (self.stiffness * step * step);
        for i in 1..self.points.len() - 1 {
            let [a, b, c] = [i - 1, i, i + 1].map(|j| self.points[j]);
            let bend = sub(scale(add(a, c), 0.5), b);
            let push = scale(bend, 1.0 / (1.5 + softness));
            self.points[i] = add(b, push);
            self.points[i - 1] = sub(a, scale(push, 0.5));
            self.points[i + 1] = sub(c, scale(push, 0.5));
        }
    }

    /// All pairs of pieces that are close enough to touch, with the neighbors along the rope.
    #[must_use]
    pub fn near_pairs(&mut self) -> Vec<[usize; 2]> {
        let middles: Vec<_> = self.points.windows(2).map(|p| middle(p[0], p[1])).collect();
        // Two pieces touch when their middles are at most one piece and one thickness apart. Links
        // stretch a little, so there is some room.
        let reach = (1.1 * self.piece + 2.0 * self.radius) as f32;
        self.grid.rebuild(&middles, reach);
        let mut pairs = Vec::new();
        self.grid.visit_pairs(&middles, reach, |a, b| {
            pairs.push([a.min(b) as usize, a.max(b) as usize]);
        });
        pairs
    }

    /// Whether two pieces are so near along the rope that they always overlap.
    ///
    /// A rope can not bend tighter than a circle with its own radius. Half of this circle is
    /// π · radius long, and only then its two ends are one thickness apart.
    #[must_use]
    pub fn are_neighbors(&self, [a, b]: [usize; 2]) -> bool {
        let between = (a.abs_diff(b) as f64 - 1.0) * self.piece;
        between < PI * self.radius
    }

    /// Where two pieces are nearest to each other.
    #[must_use]
    pub fn closest(&self, pair: [usize; 2]) -> Closest {
        let [a, b] = pair.map(|i| [self.points[i], self.points[i + 1]]);
        closest(a, b)
    }

    /// Pushes two pieces apart if they overlap, and slows down how they rub along each other.
    fn push_apart(&mut self, pair: [usize; 2]) -> bool {
        let near = self.closest(pair);
        let depth = 2.0 * self.radius - near.distance;
        if depth <= 0.0 || near.distance == 0.0 {
            return false;
        }
        let normal = scale(sub(near.places[1], near.places[0]), 1.0 / near.distance);
        // The place on a piece is a mix of its two points. A push on it is shared in the same way.
        let [s, t] = near.along;
        let shares = [
            (pair[0], s - 1.0),
            (pair[0] + 1, -s),
            (pair[1], 1.0 - t),
            (pair[1] + 1, t),
        ];
        let give: f64 = shares.iter().map(|(_, share)| share * share).sum();
        self.push(shares, scale(normal, depth / give));

        // How far the two places have moved against each other in this small step.
        let moved = shares.map(|(i, share)| scale(sub(self.points[i], self.before[i]), share));
        let slip = moved.into_iter().fold([0.0; 3], add);
        let slip = sub(slip, scale(normal, dot(slip, normal)));
        let size = length(slip);
        if size > 0.0 {
            let stop = (size / give).min(self.friction * depth / give);
            self.push(shares, scale(slip, -stop / size));
        }
        true
    }

    fn push(&mut self, shares: [(usize, f64); 4], push: [f64; 3]) {
        for (i, share) in shares {
            self.points[i] = add(self.points[i], scale(push, share));
        }
    }

    fn push_out_of_floor(&mut self) {
        let Some(floor) = self.floor else {
            return;
        };
        for (x, old) in self.points.iter_mut().zip(&self.before) {
            let depth = floor + self.radius - x[1];
            if depth > 0.0 {
                x[1] += depth;
                let slip = [x[0] - old[0], 0.0, x[2] - old[2]];
                let stop = (self.friction * depth / length(slip).max(1e-300)).min(1.0);
                *x = sub(*x, scale(slip, stop));
            }
        }
    }

    /// How far the two ends are apart.
    #[must_use]
    pub fn span(&self) -> f64 {
        length(sub(self.points[self.points.len() - 1], self.points[0]))
    }

    /// The length of the rope when it is straight.
    #[must_use]
    pub fn full_length(&self) -> f64 {
        self.piece * (self.points.len() - 1) as f64
    }

    /// How deep the worst piece is inside of another one, whether they feel each other or not.
    #[must_use]
    pub fn deepest_overlap(&self) -> f64 {
        let mut deepest: f64 = 0.0;
        for b in 1..self.points.len() - 1 {
            for a in 0..b {
                if !self.are_neighbors([a, b]) {
                    let distance = self.closest([a, b]).distance;
                    deepest = deepest.max(2.0 * self.radius - distance);
                }
            }
        }
        deepest
    }
}

/// Where the rope of the knot meets itself, and whether it is above there (+1) or below (−1). Every
/// place comes twice, because two parts of the rope cross there.
const CROSSINGS: [(f64, f64); 6] = [
    (-1.932, -1.0),
    (-1.732, 1.0),
    (-0.518, -1.0),
    (0.518, 1.0),
    (1.732, -1.0),
    (1.932, 1.0),
];

/// Points of a loose overhand knot, the first half of a shoelace knot. All distances between
/// neighbors are `piece`.
///
/// The knot lies almost flat, with one `scale` for its size and a `height` for the rope that passes
/// over itself. A straight `tail` follows on both sides. Seen from above, the loop is the curve
/// (t³ − 3t, t⁴ − 4t²) of A. R. Shastri, *Polynomial representations of knots*, 1992.
///
/// # Panics
///
/// If a distance is not positive.
#[must_use]
pub fn loose_knot(piece: f64, scale: f64, height: f64, tail: f64) -> Vec<[f64; 3]> {
    assert!(piece > 0.0 && scale > 0.0, "a rope needs a size");
    // Up and down between the crossings, and back to the middle at both ends.
    let lift = |t: f64| {
        let mut last = (-2.3, 0.0);
        for next in CROSSINGS.into_iter().chain([(2.3, 0.0)]) {
            if t <= next.0 {
                let part = ((t - last.0) / (next.0 - last.0)).clamp(0.0, 1.0);
                let smooth = part * part * (3.0 - 2.0 * part);
                return height * (last.1 + smooth * (next.1 - last.1));
            }
            last = next;
        }
        0.0
    };
    let end: f64 = 2.05;
    let on_loop = |t: f64| {
        let (x, y) = (t.powi(3) - 3.0 * t, t.powi(4) - 4.0 * t * t);
        [scale * x, scale * y, lift(t)]
    };
    // From the end of the loop, an arc leads to the level direction of the tail.
    let slope = (4.0 * end.powi(3) - 8.0 * end).atan2(3.0 * end * end - 3.0);
    let bend = 0.8;
    let arc = scale * bend * slope;
    let last = on_loop(end);
    let on_tail = |way: f64| {
        let turned = slope * (1.0 - (way / arc).min(1.0));
        let straight = (way - arc).max(0.0);
        [
            last[0] + scale * bend * (slope.sin() - turned.sin()) + straight,
            last[1] + scale * bend * (turned.cos() - slope.cos()),
            lift(end + 0.25 * (way / arc).min(1.0)),
        ]
    };
    // Many short lines, from the middle of the loop to the right end. The left half is the right one
    // after half a turn around the y axis.
    let steps = 1000;
    let parts = || (1..=steps).map(|i| f64::from(i) / f64::from(steps));
    let loop_part = parts().map(|share| on_loop(end * share));
    let tail_part = parts().map(|share| on_tail((arc + tail) * share));
    let right: Vec<_> = loop_part.chain(tail_part).collect();
    let left = right.iter().rev().map(|[x, y, z]| [-x, *y, -z]);
    let curve: Vec<_> = left.chain([[0.0; 3]]).chain(right.clone()).collect();
    even(&curve, piece)
}

/// Walks along a curve and puts a point each time the last one is `piece` away.
fn even(curve: &[[f64; 3]], piece: f64) -> Vec<[f64; 3]> {
    let mut points = vec![curve[0]];
    let mut last = curve[0];
    for &next in &curve[1..] {
        let here = points[points.len() - 1];
        // The first place on this short line with the right distance.
        if length(sub(next, here)) >= piece {
            let (way, start) = (sub(next, last), sub(last, here));
            let (a, b) = (dot(way, way), dot(way, start));
            let c = dot(start, start) - piece * piece;
            let share = ((b * b - a * c).max(0.0).sqrt() - b) / a;
            points.push(add(last, scale(way, share)));
        }
        last = next;
    }
    points
}
