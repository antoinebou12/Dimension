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

/// The box around a corner, an edge or a triangle.
struct Part {
    number: usize,
    low: Vec3,
    high: Vec3,
    still: bool,
}

/// Where the two parts of a pair are closest. The gap is the sum of the four points times `shares`.
///
/// It stays the same until the next measuring. The balls are so small that the distance along `normal`
/// keeps a tenth of its size until then.
#[derive(Debug, Clone, Copy)]
struct Meeting {
    ends: [usize; 4],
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
    /// Pairs that were not far apart when the points were at these `places`.
    near: Vec<Pair>,
    places: Vec<Vec3>,
    meetings: Vec<Meeting>,
    by_point: Vec<Vec<u32>>,
    centers: Vec<Vec3>,
    balls: Vec<f64>,
    gap: f64,
    reach: f64,
    checks: usize,
    /// Height of a flat ground, if there is one.
    pub floor: Option<f64>,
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
            near: Vec::new(),
            places: Vec::new(),
            meetings: Vec::new(),
            by_point: Vec::new(),
            centers: Vec::new(),
            balls: Vec::new(),
            gap: f64::INFINITY,
            reach,
            checks: 0,
            floor: None,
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

    /// The distance at which surfaces start to push.
    #[must_use]
    pub const fn reach(&self) -> f64 {
        self.reach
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

    fn meet(&self, pair: &Pair) -> Meeting {
        let [a, b, c, d] = pair.ends.map(|i| self.points[i]);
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
            ends: pair.ends,
            shares,
            distance,
            normal: scale(gap, 1.0 / distance.max(1e-300)),
        }
    }

    /// Whether a pair pushes, so that no part of a surface pushes twice.
    ///
    /// The closest place can be on an edge or a corner that several triangles share. Then the push has
    /// to point away from all of them, and only the first triangle gives it.
    fn pushes(&self, pair: &Pair, meeting: &Meeting) -> bool {
        let Meeting { shares, normal, .. } = meeting;
        let ends = pair.ends.map(|i| self.points[i]);
        let away = |from: Vec3, others: &[usize], sign: f64| {
            // Corners of the pair itself do not count, or a fold would never push itself open.
            let mut others = others.iter().filter(|other| !pair.ends.contains(other));
            others.all(|&other| sign * dot(*normal, sub(self.points[other], from)) <= 0.0)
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

    /// The boxes of some corners, edges or triangles, sorted along the first axis.
    fn boxes<const N: usize>(&self, all: impl Iterator<Item = [usize; N]>) -> Vec<Part> {
        let mut parts: Vec<Part> = all
            .enumerate()
            .map(|(number, ends)| {
                let pick = |of: fn(f64, f64) -> f64| {
                    let places = ends.iter().map(|&i| self.points[i]);
                    places
                        .reduce(|a, b| [0, 1, 2].map(|k| of(a[k], b[k])))
                        .unwrap_or_default()
                };
                Part {
                    number,
                    low: pick(f64::min),
                    high: pick(f64::max),
                    still: ends.iter().all(|&i| self.fixed[i]),
                }
            })
            .collect();
        parts.sort_unstable_by(|a, b| a.low[0].total_cmp(&b.low[0]));
        parts
    }

    /// Calls `visit` for all pairs whose boxes are closer than `far`.
    fn visit_near(&self, far: f64, mut visit: impl FnMut(Pair)) {
        let near = |a: &Part, b: &Part| {
            !(a.still && b.still)
                && (1..3).all(|k| a.low[k] - far < b.high[k] && b.low[k] - far < a.high[k])
        };
        let faces = self.boxes(self.triangles.iter().copied());
        let widest = faces
            .iter()
            .fold(0.0, |most: f64, f| most.max(f.high[0] - f.low[0]));
        for corner in self.boxes((0..self.points.len()).map(|i| [i])) {
            let x = corner.low[0];
            let first = faces.partition_point(|f| f.low[0] < x - far - widest);
            for face in faces[first..].iter().take_while(|f| f.low[0] < x + far) {
                let [a, b, c] = self.triangles[face.number];
                let point = corner.number;
                if near(&corner, face) && ![a, b, c].contains(&point) {
                    visit(Pair {
                        ends: [point, a, b, c],
                        which: [point, face.number],
                        face: true,
                    });
                }
            }
        }
        let edges = self.boxes(self.edges.iter().copied());
        for (i, one) in edges.iter().enumerate() {
            let rest = edges[i + 1..].iter();
            for other in rest.take_while(|e| e.low[0] < one.high[0] + far) {
                let ([a, b], [c, d]) = (self.edges[one.number], self.edges[other.number]);
                if near(one, other) && ![c, d].contains(&a) && ![c, d].contains(&b) {
                    visit(Pair {
                        ends: [a, b, c, d],
                        which: [one.number, other.number],
                        face: false,
                    });
                }
            }
        }
    }

    /// Measures all distances, gives each point a new ball and finds the pairs that may push.
    pub fn check(&mut self) {
        // Nobody goes farther than `most`, so pairs that are more than `far` apart now are still
        // `reach` apart at the next measuring.
        let far = 2.0 * self.reach;
        let most = 0.5 * (far - self.reach);
        let mut nearest = vec![f64::INFINITY; self.points.len()];
        let mut balls = nearest.clone();
        let mut meetings = std::mem::take(&mut self.meetings);
        meetings.clear();
        let mut near = std::mem::take(&mut self.near);
        let mut keep = |pair: &Pair, meeting: Meeting| {
            if meeting.distance < far {
                for end in pair.ends {
                    nearest[end] = nearest[end].min(meeting.distance);
                }
                if self.pushes(pair, &meeting) {
                    meetings.push(meeting);
                }
            }
        };
        // The search costs more than the distances, so its result also serves the next measurings.
        let margin = 0.4 * self.reach;
        let gone = |(now, then): (&Vec3, &Vec3)| length(sub(*now, *then)) > margin;
        if self.places.len() != self.points.len() || self.points.iter().zip(&self.places).any(gone)
        {
            let wide = far + 2.0 * margin;
            near.clear();
            self.visit_near(wide, |pair| {
                let meeting = self.meet(&pair);
                if meeting.distance < wide {
                    near.push(pair);
                    keep(&pair, meeting);
                }
            });
            self.places.clone_from(&self.points);
        } else {
            near.iter().for_each(|pair| keep(pair, self.meet(pair)));
        }
        self.near = near;
        for ((ball, near), place) in balls.iter_mut().zip(&nearest).zip(&self.points) {
            *ball = (SHARE * near).min(most);
            if let Some(floor) = self.floor {
                *ball = ball.min(2.0 * SHARE * (place[1] - floor).max(0.0));
            }
        }
        self.by_point.iter_mut().for_each(Vec::clear);
        for (i, meeting) in meetings.iter().enumerate() {
            for (end, share) in meeting.ends.into_iter().zip(meeting.shares) {
                if share != 0.0 && !self.fixed[end] {
                    self.by_point[end].push(i as u32);
                }
            }
        }
        self.meetings = meetings;
        self.gap = nearest.iter().copied().fold(f64::INFINITY, f64::min);
        self.balls = balls;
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
            let Meeting {
                ends,
                shares,
                normal,
                ..
            } = self.meetings[i as usize];
            let sum = |of: &[Vec3]| {
                (0..4).fold([0.0; 3], |sum, k| add(sum, scale(of[ends[k]], shares[k])))
            };
            let gap = sum(&self.points);
            let height = dot(normal, gap);
            if height.abs() >= self.reach {
                continue;
            }
            // Without the balls, a point may have jumped over. Then it is pushed out on the wrong side.
            let normal = scale(normal, height.signum());
            let share = (0..4)
                .find(|&k| ends[k] == point)
                .map_or(0.0, |k| shares[k]);
            let [_, slope, curvature] = push(height.abs().max(1e-12), self.reach, self.contact);
            block.slope = add(block.slope, scale(normal, share * slope));
            block.along(normal, share * share * curvature);
            let moved = sub(gap, sum(start));
            self.rub(&mut block, share, normal, moved, -slope, time);
        }
        if let Some(height) = self.floor.map(|floor| at[1] - floor)
            && height < self.reach
        {
            let up = [0.0, 1.0, 0.0];
            // What is below the ground also has to come up again.
            let [_, slope, curvature] =
                push(height.max(0.02 * self.reach), self.reach, self.contact);
            block.slope[1] += slope;
            block.along(up, curvature);
            self.rub(&mut block, 1.0, up, sub(at, start[point]), -slope, time);
        }
        block
    }

    /// Friction against the way that both sides have `moved` along each other in this step.
    fn rub(&self, block: &mut Block, share: f64, normal: Vec3, moved: Vec3, press: f64, time: f64) {
        let slide = sub(moved, scale(normal, dot(moved, normal)));
        let strength = press * self.friction / length(slide).max(0.01 * time);
        block.slope = add(block.slope, scale(slide, share * strength));
        block.round(share * share * strength);
        block.along(normal, -share * share * strength);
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
                let way = sub(to, self.centers[point]);
                let long = length(way);
                if method.circles && long > self.balls[point] {
                    to = add(self.centers[point], scale(way, self.balls[point] / long));
                    outside += 1;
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
