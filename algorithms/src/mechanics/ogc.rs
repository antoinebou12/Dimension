//! Contact between threads that never cross, no matter how fast they move.
//!
//! Every thread has a zone around it, and whatever enters the zone gets pushed out along the
//! shortest way. That alone does not stop a fast point from jumping over a thread. So each point
//! also gets a circle, less than half as large as the distance to the closest other thread, and it
//! must not leave its circle. If two points come toward each other, both circles together are still
//! smaller than the gap, so a crossing is impossible. When points reach the edge of their circle,
//! all distances are measured again, and everybody gets a new circle.
//!
//! The way of each point comes from [vertex block descent](super::vbd). This module
//! lives in the plane and has no friction. [`super::ogc_3d`] does the same with cloth in space.
//!
//! Source: A. H. Chen, J. Hsu, Z. Liu, M. Macklin, Y. Yang and C. Yuksel, *Offset Geometric
//! Contact*, 2025.

use super::ccd::{Way, point_edge_hit};
use super::vbd::{Block, Spring, Vec2, chain};

/// Share of the smallest distance that a point may move. Twice this must be less than 1.
pub const SHARE: f64 = 0.45;

/// Energy, slope and curvature of a push that starts at the distance `radius`.
///
/// It begins like a spring. From half of the radius on, it follows a logarithm and grows without
/// end, and the two parts fit together without a jump, even in the curvature.
///
/// ```
/// use algorithms::mechanics::ogc::push;
///
/// assert_eq!(push(1.0, 1.0, 100.0), [0.0; 3]);
/// assert_eq!(push(0.5, 1.0, 100.0)[1], -50.0);
/// assert_eq!(push(0.005, 1.0, 100.0)[1], -5000.0);
/// ```
#[must_use]
pub fn push(distance: f64, radius: f64, stiffness: f64) -> [f64; 3] {
    let half = 0.5 * radius;
    if distance >= radius {
        [0.0; 3]
    } else if distance >= half {
        let depth = radius - distance;
        [
            0.5 * stiffness * depth * depth,
            -stiffness * depth,
            stiffness,
        ]
    } else {
        let scale = stiffness * half * half;
        let energy = scale * (0.5 - (distance / half).ln());
        [energy, -scale / distance, scale / (distance * distance)]
    }
}

/// The closest place on an edge to a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Closest {
    /// Distance.
    pub distance: f64,
    /// Where on the edge, from 0 to 1.
    pub along: f64,
    /// Direction from the edge to the point, with length 1.
    pub normal: Vec2,
}

/// Finds the closest place to `p` on the edge from `a` to `b`.
#[must_use]
pub fn closest(p: Vec2, a: Vec2, b: Vec2) -> Closest {
    let edge = [b[0] - a[0], b[1] - a[1]];
    let length = edge[0] * edge[0] + edge[1] * edge[1];
    let dot = (p[0] - a[0]) * edge[0] + (p[1] - a[1]) * edge[1];
    let along = if length > 0.0 {
        (dot / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let gap = [p[0] - a[0] - along * edge[0], p[1] - a[1] - along * edge[1]];
    let distance = gap[0].hypot(gap[1]);
    let normal = if distance > 0.0 {
        [gap[0] / distance, gap[1] / distance]
    } else {
        [0.0; 2]
    };
    Closest {
        distance,
        along,
        normal,
    }
}

/// A point and an edge of the zones that touch, or almost do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pair {
    point: usize,
    edge: usize,
}

/// A row of points for [`Threads::add`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A thread with two loose ends.
    Thread,
    /// A ring whose spokes keep it round.
    Ring,
    /// A thread that nothing can move, for walls.
    Wall,
}

/// How [`Threads::step`] works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Method {
    /// Rounds over all points in each step.
    pub rounds: usize,
    /// Whether each point has to stay in its circle. Without it, fast threads cross.
    pub circles: bool,
}

/// Threads, rings and walls in the plane.
///
/// ```
/// use algorithms::mechanics::ogc::{Method, Shape, Threads};
///
/// let mut scene = Threads::new(0.1);
/// scene.add(&[[-1.0, 0.0], [1.0, 0.0]], Shape::Wall);
/// scene.add(&[[-0.2, 1.0], [0.2, 1.0]], Shape::Thread);
/// scene.throw(2, [0.0, -500.0]);
/// scene.throw(3, [0.0, -500.0]);
/// scene.step(0.02, Method { rounds: 20, circles: true });
/// assert!(scene.crossings().is_empty());
/// assert!(scene.points()[2][1] > 0.0);
/// ```
#[derive(Debug, Clone)]
pub struct Threads {
    points: Vec<Vec2>,
    speeds: Vec<Vec2>,
    fixed: Vec<bool>,
    springs: Vec<Spring>,
    around: Vec<Vec<usize>>,
    edges: Vec<[usize; 2]>,
    corners: Vec<Vec<usize>>,
    /// Close pairs with their distance at the last measuring.
    pairs: Vec<(Pair, f64)>,
    by_point: Vec<Vec<usize>>,
    centers: Vec<Vec2>,
    circles: Vec<f64>,
    /// How far each point is from its center.
    moved: Vec<f64>,
    hand: Option<(usize, Vec2)>,
    radius: f64,
    checks: usize,
    /// Kilograms of each point.
    pub mass: f64,
    /// Newtons that make a spring one meter longer.
    pub stiffness: f64,
    /// Newtons per meter of the zone.
    pub contact: f64,
    /// Meters per second squared, downward.
    pub gravity: f64,
}

impl Threads {
    /// An empty scene. The zone around each thread reaches `radius` meters far.
    #[must_use]
    pub const fn new(radius: f64) -> Self {
        Self {
            points: Vec::new(),
            speeds: Vec::new(),
            fixed: Vec::new(),
            springs: Vec::new(),
            around: Vec::new(),
            edges: Vec::new(),
            corners: Vec::new(),
            pairs: Vec::new(),
            by_point: Vec::new(),
            centers: Vec::new(),
            circles: Vec::new(),
            moved: Vec::new(),
            hand: None,
            radius,
            checks: 0,
            mass: 0.02,
            stiffness: 2000.0,
            contact: 4000.0,
            gravity: 9.81,
        }
    }

    /// Adds a row of points and connects them.
    ///
    /// It must not touch what is already there. A ring needs an even number of points.
    pub fn add(&mut self, points: &[Vec2], shape: Shape) {
        let first = self.points.len();
        self.points.extend(points);
        self.speeds.resize(self.points.len(), [0.0; 2]);
        self.fixed.resize(self.points.len(), shape == Shape::Wall);
        let row = first..self.points.len();
        let mut springs = chain(row.clone(), &self.points, shape == Shape::Ring);
        self.corners.resize(self.points.len(), Vec::new());
        for &Spring { ends, .. } in &springs {
            for end in ends {
                self.corners[end].push(self.edges.len());
            }
            self.edges.push(ends);
        }
        if shape == Shape::Ring {
            let half = points.len() / 2;
            springs.extend((first..first + half).map(|i| {
                let [a, b] = [self.points[i], self.points[i + half]];
                Spring {
                    ends: [i, i + half],
                    rest: (a[0] - b[0]).hypot(a[1] - b[1]),
                }
            }));
        }
        self.around.resize(self.points.len(), Vec::new());
        for spring in springs {
            for end in spring.ends {
                self.around[end].push(self.springs.len());
            }
            self.springs.push(spring);
        }
        self.check();
    }

    /// Positions of all points in meters.
    #[must_use]
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    /// The two points of each piece of thread.
    #[must_use]
    pub fn edges(&self) -> &[[usize; 2]] {
        &self.edges
    }

    /// Whether a point belongs to a wall.
    #[must_use]
    pub fn is_fixed(&self, point: usize) -> bool {
        self.fixed[point]
    }

    /// How far the zones reach.
    #[must_use]
    pub const fn radius(&self) -> f64 {
        self.radius
    }

    /// Middle of the circle of each point: where it was when the distances were measured.
    #[must_use]
    pub fn centers(&self) -> &[Vec2] {
        &self.centers
    }

    /// Radius of the circle of each point.
    #[must_use]
    pub fn circles(&self) -> &[f64] {
        &self.circles
    }

    /// How often the last step measured all distances.
    #[must_use]
    pub const fn checks(&self) -> usize {
        self.checks
    }

    /// Gives a point a speed in meters per second.
    pub fn throw(&mut self, point: usize, speed: Vec2) {
        self.speeds[point] = speed;
    }

    /// Pulls a point toward a place, or lets go. Walls stay where they are.
    pub fn pull(&mut self, hand: Option<(usize, Vec2)>) {
        self.hand = hand.filter(|&(point, _)| !self.fixed[point]);
    }

    fn apart(&self, Pair { point, edge }: Pair, at: impl Fn(usize) -> Vec2) -> Closest {
        let [a, b] = self.edges[edge];
        closest(at(point), at(a), at(b))
    }

    /// Every point with every edge that it is not an end of.
    fn all_pairs(&self) -> impl Iterator<Item = Pair> + '_ {
        let edges = self.edges.iter().enumerate();
        edges.flat_map(|(edge, ends)| {
            (0..self.points.len())
                .filter(|point| !ends.contains(point))
                .map(move |point| Pair { point, edge })
        })
    }

    /// Measures all distances, gives each point a new circle and finds what is close.
    ///
    /// A large scene would first sort the edges into a [tree of boxes](https://en.wikipedia.org/wiki/Bounding_volume_hierarchy).
    pub fn check(&mut self) {
        let count = self.points.len();
        let mut nearest = vec![f64::INFINITY; count];
        // The zones of far pairs cannot meet before the next check, because nobody may go farther
        // than its circle, and no circle is larger than this allows.
        let far = 4.0 * self.radius;
        let mut close = Vec::new();
        for pair in self.all_pairs() {
            let [a, b] = self.edges[pair.edge];
            if [pair.point, a, b].iter().all(|&i| self.fixed[i]) {
                continue;
            }
            let distance = self.apart(pair, |i| self.points[i]).distance;
            for i in [pair.point, a, b] {
                nearest[i] = nearest[i].min(distance);
            }
            if distance < far {
                close.push((pair, distance));
            }
        }
        let most = 0.5 * (far - self.radius);
        self.circles = nearest.iter().map(|d| (SHARE * d).min(most)).collect();
        self.centers.clone_from(&self.points);
        self.moved = vec![0.0; count];
        self.by_point = vec![Vec::new(); count];
        for (i, (pair, _)) in close.iter().enumerate() {
            let [a, b] = self.edges[pair.edge];
            for end in [pair.point, a, b] {
                self.by_point[end].push(i);
            }
        }
        self.pairs = close;
        self.checks += 1;
    }

    /// Whether this edge pushes the point.
    ///
    /// Around a corner, only one of its two edges may push. If the point is beside one of them, it
    /// is that one. If the corner itself is the closest place of both, it is the first.
    fn pushes(&self, pair: Pair, near: &Closest, at: impl Fn(usize) -> Vec2 + Copy) -> bool {
        let corner = match near.along {
            t if t <= 0.0 => self.edges[pair.edge][0],
            t if t >= 1.0 => self.edges[pair.edge][1],
            _ => return true,
        };
        self.corners[corner].iter().all(|&edge| {
            let [a, b] = self.edges[edge];
            if edge == pair.edge || [a, b].contains(&pair.point) {
                return true;
            }
            let along = self.apart(Pair { edge, ..pair }, at).along;
            let corner_too = (along <= 0.0 && a == corner) || (along >= 1.0 && b == corner);
            corner_too && pair.edge < edge
        })
    }

    /// Energy of one point at `at`, while all others hold still.
    fn block(&self, point: usize, at: Vec2, goal: Vec2, time: f64) -> Block {
        let mut block = Block::default();
        block.attract(at, goal, self.mass / (time * time));
        if let Some((_, place)) = self.hand.filter(|&(held, _)| held == point) {
            block.attract(at, place, self.stiffness);
        }
        for &i in &self.around[point] {
            let Spring { ends: [a, b], rest } = self.springs[i];
            block.spring(
                at,
                self.points[if a == point { b } else { a }],
                rest,
                self.stiffness,
            );
        }
        let moved = self.way(point, at);
        let far = |i: usize| if i == point { moved } else { self.moved[i] };
        for &i in &self.by_point[point] {
            let (pair, distance) = self.pairs[i];
            let [a, b] = self.edges[pair.edge];
            // Both sides have not moved enough to reach each other.
            if distance - far(pair.point) - far(a).max(far(b)) >= self.radius {
                continue;
            }
            let now = |i: usize| if i == point { at } else { self.points[i] };
            let near = self.apart(pair, now);
            if near.distance >= self.radius || !self.pushes(pair, &near, now) {
                continue;
            }
            let [energy, slope, curvature] = push(near.distance, self.radius, self.contact);
            // How much of the edge's place moves when this end of the edge moves.
            let part = if point == pair.point {
                1.0
            } else if point == a {
                near.along - 1.0
            } else {
                -near.along
            };
            block.energy += energy;
            block.push(near.normal, slope * part, curvature * part * part);
        }
        block
    }

    /// How far a place is from the center of the circle of a point.
    fn way(&self, point: usize, to: Vec2) -> f64 {
        let center = self.centers[point];
        (to[0] - center[0]).hypot(to[1] - center[1])
    }

    /// The part of the way from `from` to `to` that stays in the circle of a point.
    fn keep_in(&self, point: usize, to: Vec2) -> (Vec2, bool) {
        let (center, radius) = (self.centers[point], self.circles[point]);
        let way = [to[0] - center[0], to[1] - center[1]];
        let length = self.way(point, to);
        if length <= radius {
            return (to, false);
        }
        let part = radius / length;
        ([center[0] + part * way[0], center[1] + part * way[1]], true)
    }

    /// Moves everything by `time` seconds.
    pub fn step(&mut self, time: f64, method: Method) {
        let start = self.points.clone();
        let goals: Vec<Vec2> = self
            .points
            .iter()
            .zip(&self.speeds)
            .map(|(p, v)| {
                [
                    p[0] + time * v[0],
                    p[1] + time * (v[1] - time * self.gravity),
                ]
            })
            .collect();
        self.checks = 0;
        self.check();
        let mut outside = 0;
        for round in 0..method.rounds {
            // The paper also waits until more than 1 % of the points are at the edge.
            if (method.circles && 100 * outside > self.points.len())
                || (!method.circles && round > 0)
            {
                self.check();
            }
            outside = 0;
            for point in 0..self.points.len() {
                if self.fixed[point] {
                    continue;
                }
                let from = self.points[point];
                // The first round goes where the point would go without any force.
                let (block, step) = if round == 0 {
                    let goal = goals[point];
                    (None, [goal[0] - from[0], goal[1] - from[1]])
                } else {
                    let block = self.block(point, from, goals[point], time);
                    (Some(block.energy), block.downhill())
                };
                for half in 0..12 {
                    let part = 0.5_f64.powi(half);
                    let wanted = [from[0] + part * step[0], from[1] + part * step[1]];
                    let (to, cut) = if method.circles {
                        self.keep_in(point, wanted)
                    } else {
                        (wanted, false)
                    };
                    if block.is_none_or(|e| self.block(point, to, goals[point], time).energy <= e) {
                        self.moved[point] = self.way(point, to);
                        self.points[point] = to;
                        outside += usize::from(cut);
                        break;
                    }
                }
            }
        }
        for (point, start) in start.iter().enumerate() {
            let p = self.points[point];
            self.speeds[point] = [(p[0] - start[0]) / time, (p[1] - start[1]) / time];
        }
    }

    /// The smallest distance between two pieces of thread that are not neighbors.
    #[must_use]
    pub fn smallest_gap(&self) -> f64 {
        self.all_pairs()
            .map(|pair| self.apart(pair, |i| self.points[i]).distance)
            .fold(f64::INFINITY, f64::min)
    }

    /// All places where two pieces of thread cross.
    #[must_use]
    pub fn crossings(&self) -> Vec<Vec2> {
        let side = |a: Vec2, b: Vec2, p: Vec2| {
            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        };
        let mut places = Vec::new();
        for (i, first) in self.edges.iter().enumerate() {
            for second in &self.edges[..i] {
                if first.iter().any(|end| second.contains(end)) {
                    continue;
                }
                let [[a, b], [c, d]] = [first, second].map(|e| e.map(|k| self.points[k]));
                let (from, to) = (side(c, d, a), side(c, d, b));
                if from * to < 0.0 && side(a, b, c) * side(a, b, d) < 0.0 {
                    let t = from / (from - to);
                    places.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
                }
            }
        }
        places
    }

    /// How far each point may go on its way `moves`, as a share from 0 to 1.
    ///
    /// With `one_for_all`, everybody stops a little before the first collision anywhere, as in older
    /// methods. Otherwise, each point only looks at its own circle.
    #[must_use]
    pub fn shares(&self, moves: &[Vec2], one_for_all: bool) -> Vec<f64> {
        if !one_for_all {
            let share = |(&radius, way): (&f64, &Vec2)| (radius / way[0].hypot(way[1])).min(1.0);
            return self.circles.iter().zip(moves).map(share).collect();
        }
        let way = |i: usize| {
            let (p, m) = (self.points[i], moves[i]);
            Way {
                from: p,
                to: [p[0] + m[0], p[1] + m[1]],
            }
        };
        let hits = self.all_pairs().filter_map(|Pair { point, edge }| {
            point_edge_hit(way(point), self.edges[edge].map(way)).map(|hit| 0.9 * hit.time)
        });
        vec![hits.fold(1.0, f64::min); moves.len()]
    }
}
