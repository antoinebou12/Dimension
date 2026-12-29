//! Cloth in space that never goes through itself or through anything else.
//!
//! [`super::ogc`] shows the idea with threads in the plane. In space, two surfaces can meet in two
//! ways: a corner comes to a triangle, or two edges come to each other. Every point gets a ball, less
//! than half as large as the smallest distance of all such pairs that it belongs to. Nobody leaves its
//! ball before all distances are measured again, so no pair can ever get through.
//!
//! Source: A. H. Chen, J. Hsu, Z. Liu, M. Macklin, Y. Yang and C. Yuksel, *Offset Geometric
//! Contact*, 2025. The place on a triangle follows C. Ericson, *Real-Time Collision Detection*, 2005.

use std::collections::HashMap;

use super::ogc::{Method, SHARE, push};
use super::rigid_body::{length, sub};
use crate::robots::pose::{add, cross, dot, scaled as scale};
use crate::simulation::capsules;
use crate::simulation::hash_grid::HashGrid;

/// A place or an arrow in space.
pub type Vec3 = [f64; 3];

/// Shares of the three corners that make up the closest place on a triangle. A corner that has
/// nothing to do with it has the share 0.
///
/// ```
/// use algorithms::mechanics::ogc_3d::closest_on_triangle;
///
/// let triangle = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 0.0, 4.0]];
/// assert_eq!(closest_on_triangle([1.0, 5.0, 1.0], triangle), [0.5, 0.25, 0.25]);
/// assert_eq!(closest_on_triangle([2.0, 5.0, -1.0], triangle), [0.5, 0.5, 0.0]);
/// assert_eq!(closest_on_triangle([-1.0, 0.0, -1.0], triangle), [1.0, 0.0, 0.0]);
/// ```
#[must_use]
pub fn closest_on_triangle(p: Vec3, [a, b, c]: [Vec3; 3]) -> [f64; 3] {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let to = |corner: Vec3| {
        let way = sub(p, corner);
        [dot(ab, way), dot(ac, way)]
    };
    let ([a1, a2], [b1, b2], [c1, c2]) = (to(a), to(b), to(c));
    if a1 <= 0.0 && a2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    if b1 >= 0.0 && b2 <= b1 {
        return [0.0, 1.0, 0.0];
    }
    if c2 >= 0.0 && c1 <= c2 {
        return [0.0, 0.0, 1.0];
    }
    let beyond_ab = a1 * b2 - b1 * a2;
    if beyond_ab <= 0.0 && a1 >= 0.0 && b1 <= 0.0 {
        let t = a1 / (a1 - b1);
        return [1.0 - t, t, 0.0];
    }
    let beyond_ac = c1 * a2 - a1 * c2;
    if beyond_ac <= 0.0 && a2 >= 0.0 && c2 <= 0.0 {
        let t = a2 / (a2 - c2);
        return [1.0 - t, 0.0, t];
    }
    let beyond_bc = b1 * c2 - c1 * b2;
    if beyond_bc <= 0.0 && b2 >= b1 && c1 >= c2 {
        let t = (b2 - b1) / ((b2 - b1) + (c1 - c2));
        return [0.0, 1.0 - t, t];
    }
    let all = beyond_ab + beyond_ac + beyond_bc;
    let (v, w) = (beyond_ac / all, beyond_ab / all);
    [1.0 - v - w, v, w]
}

/// The place where a line from `p` to `q` goes through a triangle.
///
/// It only compares volumes and knows nothing about distances, so it can check the rest of this module.
#[must_use]
pub fn crossing([p, q]: [Vec3; 2], [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let volume = |a, b, c, d| dot(cross(sub(b, a), sub(c, a)), sub(d, a));
    let (from, to) = (volume(a, b, c, p), volume(a, b, c, q));
    if from * to >= 0.0 {
        return None;
    }
    let around = [volume(p, q, a, b), volume(p, q, b, c), volume(p, q, c, a)];
    let inside = around.iter().all(|v| *v > 0.0) || around.iter().all(|v| *v < 0.0);
    inside.then(|| add(p, scale(sub(q, p), from / (from - to))))
}

/// Energy of a single point with its slope and its curvature `[xx, xy, xz, yy, yz, zz]`.
#[derive(Debug, Clone, Copy, Default)]
struct Block {
    slope: Vec3,
    curvature: [f64; 6],
}

impl Block {
    fn round(&mut self, strength: f64) {
        for k in [0, 3, 5] {
            self.curvature[k] += strength;
        }
    }

    fn along(&mut self, [x, y, z]: Vec3, strength: f64) {
        for (sum, product) in
            self.curvature
                .iter_mut()
                .zip([x * x, x * y, x * z, y * y, y * z, z * z])
        {
            *sum += strength * product;
        }
    }

    fn attract(&mut self, at: Vec3, goal: Vec3, strength: f64) {
        self.slope = add(self.slope, scale(sub(at, goal), strength));
        self.round(strength);
    }

    fn spring(&mut self, at: Vec3, other: Vec3, rest: f64, stiffness: f64) {
        let way = sub(at, other);
        let long = length(way);
        if long < 1e-12 {
            return self.round(stiffness);
        }
        let along = scale(way, 1.0 / long);
        self.slope = add(self.slope, scale(along, stiffness * (long - rest)));
        // A pressed spring would rather buckle, and its negative curvature is left out.
        let side = (stiffness * (1.0 - rest / long)).max(0.0);
        self.round(side);
        self.along(along, stiffness - side);
    }

    fn downhill(&self) -> Vec3 {
        let [xx, xy, xz, yy, yz, zz] = self.curvature;
        let rows = [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]];
        let sides = [
            cross(rows[1], rows[2]),
            cross(rows[2], rows[0]),
            cross(rows[0], rows[1]),
        ];
        let determinant = dot(rows[0], sides[0]);
        if determinant <= 0.0 {
            return [0.0; 3];
        }
        sides.map(|side| -dot(side, self.slope) / determinant)
    }
}

/// A corner with a triangle, or two edges.
#[derive(Debug, Clone, Copy)]
struct Pair {
    ends: [usize; 4],
    /// Numbers of the corner and the triangle, or of the two edges.
    which: [usize; 2],
    face: bool,
}

/// Where the two parts of a pair are closest. The gap is the sum of the four points times `shares`.
struct Meeting {
    shares: [f64; 4],
    distance: f64,
    normal: Vec3,
}

#[derive(Debug, Clone, Copy)]
struct Spring {
    ends: [usize; 2],
    rest: f64,
    bends: bool,
}

/// Sheets of cloth, and walls that do not move, all made of triangles.
///
/// ```
/// use algorithms::mechanics::ogc::Method;
/// use algorithms::mechanics::ogc_3d::Sheets;
///
/// let square = |y: f64| [[-1.0, y, -1.0], [1.0, y, -1.0], [1.0, y, 1.0], [-1.0, y, 1.0]];
/// let mut scene = Sheets::new(0.1);
/// scene.add(&square(0.0), &[[0, 2, 1], [0, 3, 2]], true);
/// scene.add(&square(1.0).map(|[x, y, z]| [0.5 * x, y, 0.5 * z]), &[[0, 2, 1], [0, 3, 2]], false);
/// (4..8).for_each(|point| scene.throw(point, [0.0, -500.0, 0.0]));
/// scene.step(0.02, Method { rounds: 20, circles: true });
/// assert!(scene.points()[4][1] > 0.0 && scene.crossings().is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct Sheets {
    points: Vec<Vec3>,
    speeds: Vec<Vec3>,
    fixed: Vec<bool>,
    held: Vec<Option<Vec3>>,
    triangles: Vec<[usize; 3]>,
    /// For each corner of a triangle the triangle behind the opposite edge, and its third corner.
    behind: Vec<[Option<[usize; 2]>; 3]>,
    edges: Vec<[usize; 2]>,
    /// The third corners of the triangles at each edge.
    beside: Vec<Vec<usize>>,
    springs: Vec<Spring>,
    around: Vec<Vec<usize>>,
    neighbors: Vec<Vec<usize>>,
    first: Vec<usize>,
    pairs: Vec<Pair>,
    by_point: Vec<Vec<u32>>,
    centers: Vec<Vec3>,
    balls: Vec<f64>,
    gap: f64,
    reach: f64,
    checks: usize,
    /// Kilograms of each point.
    pub mass: f64,
    /// Newtons that make a thread one meter longer.
    pub stiffness: f64,
    /// The same for the springs that resist a fold.
    pub bending: f64,
    /// Newtons per meter of the zone around the cloth.
    pub contact: f64,
    /// Coefficient of friction.
    pub friction: f64,
    /// Share of the speed that the air takes in one second.
    pub air: f64,
    /// Meters per second squared, downward.
    pub gravity: f64,
}

impl Sheets {
    /// An empty scene. Surfaces push each other as soon as they are closer than `reach` meters, which
    /// must be less than half of an edge.
    #[must_use]
    pub const fn new(reach: f64) -> Self {
        Self {
            points: Vec::new(),
            speeds: Vec::new(),
            fixed: Vec::new(),
            held: Vec::new(),
            triangles: Vec::new(),
            behind: Vec::new(),
            edges: Vec::new(),
            beside: Vec::new(),
            springs: Vec::new(),
            around: Vec::new(),
            neighbors: Vec::new(),
            first: Vec::new(),
            pairs: Vec::new(),
            by_point: Vec::new(),
            centers: Vec::new(),
            balls: Vec::new(),
            gap: f64::INFINITY,
            reach,
            checks: 0,
            mass: 2.5e-4,
            stiffness: 60.0,
            bending: 0.15,
            contact: 60.0,
            friction: 0.3,
            air: 0.5,
            gravity: 9.81,
        }
    }

    /// Adds a surface that does not touch what is there. A `wall` never moves.
    ///
    /// # Panics
    ///
    /// If a triangle names a point that is not in `points`.
    pub fn add(&mut self, points: &[Vec3], triangles: &[[usize; 3]], wall: bool) {
        let (start, first) = (self.points.len(), self.triangles.len());
        let count = start + points.len();
        self.points.extend(points);
        self.speeds.resize(count, [0.0; 3]);
        self.fixed.resize(count, wall);
        self.held.resize(count, None);
        self.around.resize(count, Vec::new());
        self.neighbors.resize(count, Vec::new());
        self.by_point.resize(count, Vec::new());
        self.first.resize(count, usize::MAX);
        self.triangles
            .extend(triangles.iter().map(|t| t.map(|i| i + start)));
        self.behind.resize(self.triangles.len(), [None; 3]);

        let mut sides: HashMap<[usize; 2], [usize; 2]> = HashMap::new();
        for t in first..self.triangles.len() {
            let corners = self.triangles[t];
            for k in 0..3 {
                let [tip, a, b] = [0, 1, 2].map(|i| corners[(k + i) % 3]);
                self.first[tip] = self.first[tip].min(t);
                let ends = [a.min(b), a.max(b)];
                let Some([edge, code]) = sides.insert(ends, [self.edges.len(), 3 * t + k]) else {
                    self.edges.push(ends);
                    self.beside.push(vec![tip]);
                    self.neighbors[a].push(b);
                    self.neighbors[b].push(a);
                    self.tie(ends, false, wall);
                    continue;
                };
                sides.insert(ends, [edge, code]);
                let (other, corner) = (code / 3, code % 3);
                let far = self.triangles[other][corner];
                self.beside[edge].push(tip);
                self.behind[t][k] = Some([other, far]);
                self.behind[other][corner] = Some([t, tip]);
                self.tie([tip, far], true, wall);
            }
        }
        self.check();
    }

    fn tie(&mut self, ends: [usize; 2], bends: bool, wall: bool) {
        if wall {
            return;
        }
        let [a, b] = ends.map(|i| self.points[i]);
        for end in ends {
            self.around[end].push(self.springs.len());
        }
        self.springs.push(Spring {
            ends,
            rest: length(sub(a, b)),
            bends,
        });
    }

    /// Positions of all points in meters.
    #[must_use]
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// The three corners of each triangle.
    #[must_use]
    pub fn triangles(&self) -> &[[usize; 3]] {
        &self.triangles
    }

    /// Radius of the ball that each point must not leave before the next measuring.
    #[must_use]
    pub fn balls(&self) -> &[f64] {
        &self.balls
    }

    /// The smallest distance at the last measuring. Pairs that are far apart do not count.
    #[must_use]
    pub const fn smallest_gap(&self) -> f64 {
        self.gap
    }

    pub fn pairs(&self) -> String {
        format!(
            "{} close, {} faces",
            self.pairs.len(),
            self.pairs.iter().filter(|p| p.face).count()
        )
    }

    /// How often the last step measured all distances.
    #[must_use]
    pub const fn checks(&self) -> usize {
        self.checks
    }

    /// Gives a point a speed in meters per second.
    pub fn throw(&mut self, point: usize, speed: Vec3) {
        if !self.fixed[point] {
            self.speeds[point] = speed;
        }
    }

    /// Pulls a point toward a place with a strong spring, or lets it go.
    pub fn hold(&mut self, point: usize, place: Option<Vec3>) {
        self.held[point] = place;
    }

    fn meet(&self, pair: &Pair, at: impl Fn(usize) -> Vec3) -> Meeting {
        let [a, b, c, d] = pair.ends.map(at);
        let shares = if pair.face {
            let [u, v, w] = closest_on_triangle(a, [b, c, d]);
            [1.0, -u, -v, -w]
        } else {
            let [s, t] = capsules::closest([a, b], [c, d]).along;
            [1.0 - s, s, t - 1.0, -t]
        };
        let gap = [0, 1, 2]
            .map(|k| shares[0] * a[k] + shares[1] * b[k] + shares[2] * c[k] + shares[3] * d[k]);
        let distance = length(gap);
        Meeting {
            shares,
            distance,
            normal: scale(gap, 1.0 / distance.max(1e-300)),
        }
    }

    /// Whether a pair pushes, so that no part of a surface pushes twice.
    ///
    /// The closest place can be on an edge or a corner that several triangles share. Then the push has
    /// to point away from all of them, and only the first triangle gives it.
    fn pushes(&self, pair: &Pair, meeting: &Meeting, at: impl Fn(usize) -> Vec3) -> bool {
        let Meeting { shares, normal, .. } = meeting;
        let ends = pair.ends.map(&at);
        let away = |from: Vec3, others: &[usize], sign: f64| {
            others
                .iter()
                .all(|&other| sign * dot(*normal, sub(at(other), from)) <= 0.0)
        };
        if !pair.face {
            if shares.contains(&0.0) {
                return false;
            }
            let on = |a: Vec3, b: Vec3, t: f64| add(a, scale(sub(b, a), t));
            return away(
                on(ends[0], ends[1], shares[1]),
                &self.beside[pair.which[0]],
                -1.0,
            ) && away(
                on(ends[2], ends[3], -shares[3]),
                &self.beside[pair.which[1]],
                1.0,
            );
        }
        let triangle = pair.which[1];
        let corner = |k: usize| pair.ends[k + 1];
        match [0, 1, 2].map(|k| shares[k + 1] != 0.0) {
            [true, true, true] => true,
            [true, false, false] => self.at_corner(corner(0), triangle, &away, ends[1]),
            [false, true, false] => self.at_corner(corner(1), triangle, &away, ends[2]),
            [false, false, true] => self.at_corner(corner(2), triangle, &away, ends[3]),
            on => {
                let tip = on.iter().position(|used| !used).unwrap_or(0);
                let edge = ends[1 + (tip + 1) % 3];
                self.behind[triangle][tip]
                    .is_none_or(|[other, far]| triangle < other && away(edge, &[far], 1.0))
            }
        }
    }

    fn at_corner(
        &self,
        corner: usize,
        triangle: usize,
        away: &impl Fn(Vec3, &[usize], f64) -> bool,
        place: Vec3,
    ) -> bool {
        self.first[corner] == triangle && away(place, &self.neighbors[corner], 1.0)
    }

    /// Calls `visit` for all pairs whose boxes are closer than `far`.
    fn visit_near(&self, far: f64, mut visit: impl FnMut(Pair)) {
        let small = |p: Vec3| p.map(|x| x as f32);
        let middle = |ends: &[usize]| {
            let sum = ends.iter().fold([0.0; 3], |s, &i| add(s, self.points[i]));
            scale(sum, 1.0 / ends.len() as f64)
        };
        let radius = |center: Vec3, ends: &[usize]| {
            let far = ends.iter().map(|&i| length(sub(self.points[i], center)));
            far.fold(0.0, f64::max)
        };
        let still = |ends: &[usize]| ends.iter().all(|&i| self.fixed[i]);
        let mut grid = HashGrid::default();

        let faces: Vec<(Vec3, f64)> = self
            .triangles
            .iter()
            .map(|t| {
                let center = middle(t);
                (center, radius(center, t))
            })
            .collect();
        let largest = faces.iter().fold(0.0, |most: f64, f| most.max(f.1));
        let places: Vec<[f32; 3]> = self.points.iter().map(|&p| small(p)).collect();
        grid.rebuild(&places, (1.001 * (largest + far)) as f32);
        for (t, (corners, &(center, radius))) in self.triangles.iter().zip(&faces).enumerate() {
            let wall = still(corners);
            grid.visit_near(small(center), |point| {
                let point = point as usize;
                let away = sub(self.points[point], center);
                if dot(away, away) < (radius + far).powi(2)
                    && !(wall && self.fixed[point])
                    && !corners.contains(&point)
                {
                    let [a, b, c] = *corners;
                    visit(Pair {
                        ends: [point, a, b, c],
                        which: [point, t],
                        face: true,
                    });
                }
            });
        }

        let halves: Vec<(Vec3, f64)> = self
            .edges
            .iter()
            .map(|e| {
                let center = middle(e);
                (center, radius(center, e))
            })
            .collect();
        let largest = halves.iter().fold(0.0, |most: f64, e| most.max(e.1));
        let places: Vec<[f32; 3]> = halves.iter().map(|e| small(e.0)).collect();
        grid.rebuild(&places, (1.001 * (2.0 * largest + far)) as f32);
        for (i, (ends, &(center, radius))) in self.edges.iter().zip(&halves).enumerate() {
            let wall = still(ends);
            grid.visit_near(small(center), |j| {
                let j = j as usize;
                if j <= i {
                    return;
                }
                let (there, other) = halves[j];
                let away = sub(there, center);
                let [[a, b], [c, d]] = [*ends, self.edges[j]];
                if dot(away, away) < (radius + other + far).powi(2)
                    && !(wall && still(&[c, d]))
                    && a != c
                    && a != d
                    && b != c
                    && b != d
                {
                    visit(Pair {
                        ends: [a, b, c, d],
                        which: [i, j],
                        face: false,
                    });
                }
            });
        }
    }

    /// Measures all distances, gives each point a new ball and finds the pairs that may push.
    pub fn check(&mut self) {
        // Nobody goes farther than `most`, so pairs that are more than `far` apart now are still
        // `reach` apart at the next measuring.
        let far = 2.5 * self.reach;
        let most = 0.5 * (far - self.reach);
        let mut nearest = vec![f64::INFINITY; self.points.len()];
        let mut pairs = std::mem::take(&mut self.pairs);
        pairs.clear();
        self.visit_near(far, |pair| {
            let distance = self.meet(&pair, |i| self.points[i]).distance;
            if distance < far {
                for end in pair.ends {
                    nearest[end] = nearest[end].min(distance);
                }
                pairs.push(pair);
            }
        });
        self.by_point.iter_mut().for_each(Vec::clear);
        for (i, pair) in pairs.iter().enumerate() {
            for end in pair.ends {
                if !self.fixed[end] {
                    self.by_point[end].push(i as u32);
                }
            }
        }
        self.pairs = pairs;
        self.gap = nearest.iter().copied().fold(f64::INFINITY, f64::min);
        self.balls = nearest.iter().map(|d| (SHARE * d).min(most)).collect();
        self.centers.clone_from(&self.points);
        self.checks += 1;
    }

    /// The forces on one point while all others hold still.
    fn block(&self, point: usize, goal: Vec3, start: &[Vec3], time: f64) -> Block {
        let at = self.points[point];
        let mut block = Block::default();
        block.attract(at, goal, self.mass / (time * time));
        if let Some(place) = self.held[point] {
            block.attract(at, place, 10.0 * self.stiffness);
        }
        for &i in &self.around[point] {
            let Spring { ends, rest, bends } = self.springs[i];
            let other = self.points[ends[usize::from(ends[0] == point)]];
            let stiffness = if bends { self.bending } else { self.stiffness };
            block.spring(at, other, rest, stiffness);
        }
        for &i in &self.by_point[point] {
            let pair = &self.pairs[i as usize];
            let meeting = self.meet(pair, |i| self.points[i]);
            let share = (0..4)
                .find(|&k| pair.ends[k] == point)
                .map_or(0.0, |k| meeting.shares[k]);
            if share == 0.0
                || meeting.distance >= self.reach
                || !self.pushes(pair, &meeting, |i| self.points[i])
            {
                continue;
            }
            let [_, slope, curvature] = push(meeting.distance, self.reach, self.contact);
            let normal = meeting.normal;
            block.slope = add(block.slope, scale(normal, share * slope));
            block.along(normal, share * share * curvature);

            // Friction works against the way that both sides have moved along each other in this step.
            let moved = (0..4).fold([0.0; 3], |sum, k| {
                let end = pair.ends[k];
                add(
                    sum,
                    scale(sub(self.points[end], start[end]), meeting.shares[k]),
                )
            });
            let slide = sub(moved, scale(normal, dot(moved, normal)));
            let rub = -slope * self.friction / length(slide).max(0.01 * time);
            block.slope = add(block.slope, scale(slide, share * rub));
            block.round(share * share * rub);
            block.along(normal, -share * share * rub);
        }
        block
    }

    /// Moves everything by `time` seconds. The circles of [`Method`] are balls here.
    pub fn step(&mut self, time: f64, method: Method) {
        let start = self.points.clone();
        let fall = [0.0, -time * time * self.gravity, 0.0];
        let goals: Vec<Vec3> = (0..start.len())
            .map(|i| add(add(start[i], scale(self.speeds[i], time)), fall))
            .collect();
        self.checks = 0;
        self.check();
        let mut outside = 0;
        for round in 0..method.rounds {
            let again = if method.circles {
                100 * outside > start.len()
            } else {
                round % 3 == 2
            };
            if again {
                self.check();
            }
            outside = 0;
            for point in 0..start.len() {
                if self.fixed[point] {
                    continue;
                }
                let from = self.points[point];
                let mut to = if round == 0 {
                    goals[point]
                } else {
                    add(
                        from,
                        self.block(point, goals[point], &start, time).downhill(),
                    )
                };
                if method.circles {
                    let way = sub(to, self.centers[point]);
                    let long = length(way);
                    if long > self.balls[point] {
                        to = add(self.centers[point], scale(way, self.balls[point] / long));
                        outside += 1;
                    }
                }
                self.points[point] = to;
            }
        }
        let keep = (-self.air * time).exp() / time;
        for ((speed, now), before) in self.speeds.iter_mut().zip(&self.points).zip(&start) {
            *speed = scale(sub(*now, *before), keep);
        }
    }

    /// All places where an edge goes through a triangle.
    #[must_use]
    pub fn crossings(&self) -> Vec<Vec3> {
        let corners = |t: &[usize; 3]| t.map(|i| self.points[i]);
        let boxes = |points: &[Vec3]| {
            [f64::min, f64::max].map(|pick| {
                [0, 1, 2].map(|k| points.iter().map(|p| p[k]).reduce(pick).unwrap_or(0.0))
            })
        };
        // Sorted along X, a triangle only meets the edges that start before it ends.
        let mut faces: Vec<_> = self.triangles.iter().map(|t| boxes(&corners(t))).collect();
        let mut order: Vec<usize> = (0..faces.len()).collect();
        order.sort_by(|&a, &b| faces[a][0][0].total_cmp(&faces[b][0][0]));
        faces = order.iter().map(|&t| faces[t]).collect();
        let widest = faces
            .iter()
            .fold(0.0, |most: f64, [low, high]| most.max(high[0] - low[0]));
        let mut found = Vec::new();
        for ends in &self.edges {
            let line = ends.map(|i| self.points[i]);
            let [low, high] = boxes(&line);
            let first = faces.partition_point(|f| f[0][0] < low[0] - widest);
            for (f, &t) in faces[first..].iter().zip(&order[first..]) {
                if f[0][0] > high[0] {
                    break;
                }
                let t = &self.triangles[t];
                if (0..3).all(|k| f[0][k] <= high[k] && low[k] <= f[1][k])
                    && !ends.iter().any(|end| t.contains(end))
                {
                    found.extend(crossing(line, corners(t)));
                }
            }
        }
        found
    }
}
