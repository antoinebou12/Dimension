//! A way around obstacles for a robot arm, found in the space of its angles.
//!
//! In a room, the arm is long and bends, and that is hard to plan with. But its angles are just a
//! list of numbers, so each pose of the arm is one point in the space of angles, and a motion is a
//! line through this space. Nobody knows the shape of the obstacles there. It is only possible to
//! ask for one point whether the arm bumps into something. RRT-Connect does not need more: it
//! grows one tree of allowed points from the start and one from the goal, always towards random
//! places, until the two meet ([`Planner`]). A round looks at all points of a tree once.
//!
//! Some tasks allow only a thin part of the space, for example all poses that keep a glass
//! upright. No random point ever lies exactly on it. So each new point is moved onto it with a few
//! steps of Newton's method ([`World::project`]).
//!
//! Sources:
//! - J. Kuffner and S. LaValle, "RRT-Connect: An Efficient Approach to Single-Query Path
//!   Planning", 2000, for the two trees.
//! - S. LaValle, "Planning Algorithms", 2006, sections 4.1 for the space of angles and 5.3.4 for
//!   checking a motion between two points.
//! - D. Berenson, S. Srinivasa, D. Ferguson and J. Kuffner, "Manipulation Planning on Constraint
//!   Manifolds", 2009, algorithms 2 to 4, for the projection and the shortcuts.

use crate::statistic::Pcg32;
use std::f64::consts::PI;

/// Something in the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Obstacle {
    /// A round one.
    Circle {
        /// Its middle.
        center: [f64; 2],
        /// Its size.
        radius: f64,
    },
    /// A box that is not turned.
    Box {
        /// The corner with the smallest x and y.
        low: [f64; 2],
        /// The corner with the largest x and y.
        high: [f64; 2],
    },
}

impl Obstacle {
    /// Distance to the straight piece from `a` to `b`, and 0 if they touch.
    #[must_use]
    pub fn distance(&self, a: [f64; 2], b: [f64; 2]) -> f64 {
        match *self {
            Self::Circle { center, radius } => (to_piece(center, a, b) - radius).max(0.0),
            Self::Box { low, high } => {
                if crosses(low, high, a, b) {
                    return 0.0;
                }
                // Outside, the shortest way starts at a corner or at an end of the piece.
                let to_box = |[x, y]: [f64; 2]| {
                    let beside = |v: f64, low: f64, high: f64| (low - v).max(v - high).max(0.0);
                    beside(x, low[0], high[0]).hypot(beside(y, low[1], high[1]))
                };
                let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
                let nearest = corners.map(|corner| to_piece(corner, a, b));
                nearest.into_iter().fold(to_box(a).min(to_box(b)), f64::min)
            }
        }
    }
}

/// Distance from a point to the piece from `a` to `b`.
fn to_piece(point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let from = [point[0] - a[0], point[1] - a[1]];
    let square = along[0] * along[0] + along[1] * along[1];
    let part = if square > 0.0 {
        ((from[0] * along[0] + from[1] * along[1]) / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (from[0] - part * along[0]).hypot(from[1] - part * along[1])
}

/// Whether the piece from `a` to `b` has a point inside of the box.
fn crosses(low: [f64; 2], high: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    // The part of the piece between the two walls of each direction. It is empty if it ends
    // before it starts.
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    for k in 0..2 {
        let along = b[k] - a[k];
        if along == 0.0 {
            if a[k] < low[k] || a[k] > high[k] {
                return false;
            }
            continue;
        }
        let [p, q] = [(low[k] - a[k]) / along, (high[k] - a[k]) / along];
        enter = enter.max(p.min(q));
        leave = leave.min(p.max(q));
    }
    enter <= leave
}

/// An arm in a plane with `N` bones and as many joints. Its foot is at the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arm<const N: usize> {
    /// Length of each bone.
    pub lengths: [f64; N],
    /// Half of the thickness of the bones, which have round ends.
    pub radius: f64,
    /// Smallest and largest angle of each joint in radians.
    pub limits: [[f64; 2]; N],
}

impl<const N: usize> Arm<N> {
    /// The end of each bone. The last one is the hand.
    ///
    /// The first angle counts from the x axis, and each other one from the bone before.
    #[must_use]
    pub fn joints(&self, angles: &[f64; N]) -> [[f64; 2]; N] {
        let (mut at, mut direction) = ([0.0; 2], 0.0);
        std::array::from_fn(|i| {
            direction += angles[i];
            at[0] += self.lengths[i] * direction.cos();
            at[1] += self.lengths[i] * direction.sin();
            at
        })
    }

    /// Where the hand is.
    #[must_use]
    pub fn hand(&self, angles: &[f64; N]) -> [f64; 2] {
        self.joints(angles)[N - 1]
    }
}

impl Arm<2> {
    /// The two poses that bring the hand to a point: one with the elbow to the left, and one with
    /// the elbow to the right. If the point is out of reach, the arm points at it.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::planning::Arm;
    ///
    /// let arm = Arm { lengths: [2.0, 1.0], radius: 0.1, limits: [[-3.0, 3.0]; 2] };
    /// for angles in arm.reach([1.0, 2.0]) {
    ///     let [x, y] = arm.hand(&angles);
    ///     assert!((x - 1.0).abs() < 1e-12 && (y - 2.0).abs() < 1e-12);
    /// }
    /// ```
    #[must_use]
    pub fn reach(&self, [x, y]: [f64; 2]) -> [[f64; 2]; 2] {
        let [a, b] = self.lengths;
        // The law of cosines gives the angle at the elbow.
        let cos = (x * x + y * y - a * a - b * b) / (2.0 * a * b);
        let bend = cos.clamp(-1.0, 1.0).acos();
        [-bend, bend].map(|bend| {
            let first = y.atan2(x) - (b * bend.sin()).atan2(a + b * bend.cos());
            [around(first), bend]
        })
    }
}

/// The same angle between −π and π.
#[must_use]
pub fn around(angle: f64) -> f64 {
    angle - 2.0 * PI * ((angle + PI) / (2.0 * PI)).floor()
}

/// What the hand has to keep up all the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// Nothing.
    Free,
    /// The last bone keeps this direction, so a glass in the hand stays upright.
    Direction(f64),
    /// The hand stays on a line: `normal` · hand = `offset`.
    Line {
        /// Across the line, with length 1.
        normal: [f64; 2],
        /// Distance of the line from the origin.
        offset: f64,
    },
}

/// An error that is smaller than this counts as none, in radians or meters.
pub const TIGHT: f64 = 1e-7;

/// An arm, everything around it, and its task.
#[derive(Debug, Clone, PartialEq)]
pub struct World<const N: usize> {
    /// The arm.
    pub arm: Arm<N>,
    /// Everything that the arm must not touch.
    pub obstacles: Vec<Obstacle>,
    /// What the hand has to keep up.
    pub rule: Rule,
}

impl<const N: usize> World<N> {
    /// Free space around the arm, and the number of the closest obstacle.
    ///
    /// It is 0 or less if they touch.
    #[must_use]
    pub fn clearance(&self, angles: &[f64; N]) -> (f64, usize) {
        let joints = self.arm.joints(angles);
        let mut best = (f64::INFINITY, 0);
        for (i, obstacle) in self.obstacles.iter().enumerate() {
            let mut from = [0.0; 2];
            for to in joints {
                let room = obstacle.distance(from, to) - self.arm.radius;
                if room < best.0 {
                    best = (room, i);
                }
                from = to;
            }
        }
        best
    }

    /// The longest way that a point of the arm can travel from one pose to the other.
    fn travel(&self, a: &[f64; N], b: &[f64; N]) -> f64 {
        let (mut behind, mut sum) = (0.0, 0.0);
        for i in (0..N).rev() {
            behind += self.arm.lengths[i];
            sum += (b[i] - a[i]).abs() * behind;
        }
        sum
    }

    /// Whether the arm can go from one pose to the other, straight in the space of angles, or
    /// along the rule.
    ///
    /// Checking a few poses in between could miss a thin obstacle. Instead: during the motion, no
    /// point of the arm travels more than the sum of each turn times the length behind that joint.
    /// If the arm has more room than that in the middle, all poses on the way are free. If not,
    /// both halves have to be free. On a straight way, the answer is never a wrong yes. It is a
    /// wrong no if the arm gets closer than a millimeter to something.
    #[must_use]
    pub fn way_is_free(&self, a: &[f64; N], b: &[f64; N]) -> bool {
        let straight = between(a, b, 0.5);
        let Some(middle) = self.project(straight) else {
            return false;
        };
        // If the rule bends the way, it bends most in the middle.
        let travel = self.travel(a, &straight) + 2.0 * self.travel(&straight, &middle);
        let (room, _) = self.clearance(&middle);
        if room > travel {
            return true;
        }
        room > 0.0 && travel > 1e-3 && self.way_is_free(a, &middle) && self.way_is_free(&middle, b)
    }

    /// How far a pose is from the rule, and how each angle changes this.
    #[must_use]
    pub fn error(&self, angles: &[f64; N]) -> (f64, [f64; N]) {
        match self.rule {
            Rule::Free => (0.0, [0.0; N]),
            Rule::Direction(wanted) => (angles.iter().sum::<f64>() - wanted, [1.0; N]),
            Rule::Line { normal, offset } => {
                let joints = self.arm.joints(angles);
                let hand = joints[N - 1];
                let slope = std::array::from_fn(|i| {
                    // If only joint i turns, the hand goes around it in a circle.
                    let center = if i == 0 { [0.0; 2] } else { joints[i - 1] };
                    normal[1] * (hand[0] - center[0]) - normal[0] * (hand[1] - center[1])
                });
                (normal[0] * hand[0] + normal[1] * hand[1] - offset, slope)
            }
        }
    }

    /// Moves a pose onto the rule with Newton's method, on the shortest way.
    ///
    /// The slope tells how fast the error changes in each angle. The step along the slope that
    /// makes the error 0, if the slope stayed the same, is `error / slope²`. Returns `None` if it
    /// does not work out, or if the pose ends outside of the limits of the joints.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::planning::{Arm, Rule, World};
    ///
    /// let arm = Arm { lengths: [1.0, 1.0, 0.5], radius: 0.05, limits: [[-3.0, 3.0]; 3] };
    /// // The hand has to stay one meter above the foot.
    /// let rule = Rule::Line { normal: [0.0, 1.0], offset: 1.0 };
    /// let world = World { arm, obstacles: Vec::new(), rule };
    /// let pose = world.project([0.4, 0.3, -0.2]).expect("it is close");
    /// assert!((arm.hand(&pose)[1] - 1.0).abs() < 1e-7);
    /// ```
    #[must_use]
    pub fn project(&self, mut angles: [f64; N]) -> Option<[f64; N]> {
        for _ in 0..20 {
            let (error, slope) = self.error(&angles);
            if error.abs() < TIGHT {
                let inside = angles.iter().zip(&self.arm.limits);
                let inside = inside
                    .into_iter()
                    .all(|(a, [low, high])| a >= low && a <= high);
                return inside.then_some(angles);
            }
            let square: f64 = slope.iter().map(|s| s * s).sum();
            if square < 1e-12 {
                return None;
            }
            for (angle, slope) in angles.iter_mut().zip(slope) {
                *angle -= slope * error / square;
            }
        }
        None
    }

    /// One step from an allowed pose towards another one, or `None` if something is in the way.
    ///
    /// The result is the target itself if it is close enough and allowed.
    #[must_use]
    pub fn advance(&self, from: &[f64; N], target: &[f64; N], step: f64) -> Option<[f64; N]> {
        let far = distance(from, target);
        let straight = if far <= step {
            *target
        } else {
            between(from, target, step / far)
        };
        let next = self.project(straight)?;
        // On a curved surface, the projection can lead back or far to the side.
        let closer = far - distance(&next, target);
        let useful = closer > 0.05 * step.min(far) && distance(from, &next) < 2.0 * step;
        (useful && self.way_is_free(from, &next)).then_some(next)
    }

    /// Steps towards the target as long as it works. Returns all poses after `from`, and whether
    /// the last one is the target.
    #[must_use]
    pub fn walk(&self, from: &[f64; N], target: &[f64; N], step: f64) -> (Vec<[f64; N]>, bool) {
        let mut way: Vec<[f64; N]> = Vec::new();
        let mut at = *from;
        while at != *target {
            let Some(next) = self.advance(&at, target, step) else {
                return (way, false);
            };
            way.push(next);
            at = next;
        }
        (way, true)
    }

    /// Tries one shortcut between two random places of a path. Returns whether it got shorter.
    pub fn shorten(&self, path: &mut Vec<[f64; N]>, step: f64, random: &mut Pcg32) -> bool {
        let whole = length(path);
        if path.len() < 3 {
            return false;
        }
        let mut cuts = [random.unit() * whole, random.unit() * whole];
        cuts.sort_by(f64::total_cmp);
        let [(first, a), (last, b)] = cuts.map(|along| place_on(path, along));
        let (Some(a), Some(b)) = (self.project(a), self.project(b)) else {
            return false;
        };
        let (way, arrived) = self.walk(&a, &b, step);
        if !arrived || !self.way_is_free(&path[first], &a) || !self.way_is_free(&b, &path[last + 1])
        {
            return false;
        }
        let mut shorter = path[..=first].to_vec();
        shorter.push(a);
        shorter.extend(way);
        shorter.extend_from_slice(&path[last + 1..]);
        let better = length(&shorter) < whole - 1e-9;
        if better {
            *path = shorter;
        }
        better
    }

    /// The pose after a part of the path, from 0 for its start to 1 for its end.
    #[must_use]
    pub fn along(&self, path: &[[f64; N]], part: f64) -> [f64; N] {
        let (_, pose) = place_on(path, part.clamp(0.0, 1.0) * length(path));
        self.project(pose).unwrap_or(pose)
    }

    /// The largest [error](Self::error) of the rule at `count` + 1 places along a path, without its
    /// sign.
    #[must_use]
    pub fn worst_error(&self, path: &[[f64; N]], count: u32) -> f64 {
        let errors = (0..=count).map(|i| {
            let pose = self.along(path, f64::from(i) / f64::from(count));
            self.error(&pose).0.abs()
        });
        errors.fold(0.0, f64::max)
    }
}

/// Distance in the space of angles, in radians.
#[must_use]
pub fn distance<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    let squares = a.iter().zip(b).map(|(a, b)| (a - b).powi(2));
    squares.sum::<f64>().sqrt()
}

/// Length of a path in the space of angles.
#[must_use]
pub fn length<const N: usize>(path: &[[f64; N]]) -> f64 {
    path.windows(2)
        .map(|pair| distance(&pair[0], &pair[1]))
        .sum()
}

fn between<const N: usize>(a: &[f64; N], b: &[f64; N], part: f64) -> [f64; N] {
    std::array::from_fn(|i| a[i] + part * (b[i] - a[i]))
}

/// The point after a distance on the path, and the number of the corner before it.
fn place_on<const N: usize>(path: &[[f64; N]], along: f64) -> (usize, [f64; N]) {
    let mut left = along;
    for (i, pair) in path.windows(2).enumerate() {
        let piece = distance(&pair[0], &pair[1]);
        if left <= piece || i + 2 == path.len() {
            let part = if piece > 0.0 { left / piece } else { 0.0 };
            return (i, between(&pair[0], &pair[1], part.min(1.0)));
        }
        left -= piece;
    }
    (0, path[0])
}

/// Poses that can be reached from the first one, each with the pose that it grew from.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree<const N: usize> {
    /// All poses. The first one is the root.
    pub poses: Vec<[f64; N]>,
    /// Number of the pose before. The root has itself.
    pub parents: Vec<usize>,
}

impl<const N: usize> Tree<N> {
    fn new(root: [f64; N]) -> Self {
        Self {
            poses: vec![root],
            parents: vec![0],
        }
    }

    fn add(&mut self, pose: [f64; N], parent: usize) -> usize {
        self.poses.push(pose);
        self.parents.push(parent);
        self.poses.len() - 1
    }

    fn nearest(&self, target: &[f64; N]) -> usize {
        let mut best = (0, f64::INFINITY);
        for (i, pose) in self.poses.iter().enumerate() {
            let far = distance(pose, target);
            if far < best.1 {
                best = (i, far);
            }
        }
        best.0
    }

    /// The poses from one of them back to the root.
    fn way_back(&self, from: usize) -> Vec<[f64; N]> {
        let mut way = vec![self.poses[from]];
        let mut at = from;
        while at != 0 {
            at = self.parents[at];
            way.push(self.poses[at]);
        }
        way
    }
}

/// RRT-Connect: two trees that grow towards each other.
#[derive(Debug, Clone)]
pub struct Planner<const N: usize> {
    /// One tree from the start, and one from the goal.
    pub trees: [Tree<N>; 2],
    /// The tree and the number of each new pose, in the order in which they were found.
    pub order: Vec<(usize, usize)>,
    /// The random pose of the last round.
    pub target: [f64; N],
    /// Longest step in the space of angles, in radians.
    step: f64,
    random: Pcg32,
    turn: usize,
}

impl<const N: usize> Planner<N> {
    /// Starts a search. The same seed always finds the same way.
    #[must_use]
    pub fn new(start: [f64; N], goal: [f64; N], step: f64, seed: u64) -> Self {
        Self {
            trees: [Tree::new(start), Tree::new(goal)],
            order: Vec::new(),
            target: start,
            step,
            random: Pcg32::new(seed),
            turn: 0,
        }
    }

    /// One round. Returns the path from the start to the goal if the trees have met.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::planning::{Arm, Obstacle, Planner, Rule, World};
    ///
    /// let arm = Arm { lengths: [1.0, 1.0], radius: 0.05, limits: [[-3.1, 3.1], [-2.8, 2.8]] };
    /// // A pole to the right of the arm.
    /// let pole = Obstacle::Circle { center: [1.5, 0.0], radius: 0.2 };
    /// let world = World { arm, obstacles: vec![pole], rule: Rule::Free };
    /// let (below, above) = ([-0.8, 0.0], [0.8, 0.0]);
    /// assert!(!world.way_is_free(&below, &above));
    ///
    /// let mut planner = Planner::new(below, above, 0.2, 1);
    /// let path = (0..1000).find_map(|_| planner.grow(&world)).expect("there is a way");
    /// assert!(path.windows(2).all(|pair| world.way_is_free(&pair[0], &pair[1])));
    /// ```
    pub fn grow(&mut self, world: &World<N>) -> Option<Vec<[f64; N]>> {
        let limits = world.arm.limits;
        self.target = limits.map(|[low, high]| low + (high - low) * self.random.unit());
        let (own, other) = (self.turn, 1 - self.turn);
        self.turn = other;

        // One step of one tree towards the random pose. The large empty regions have most of the
        // random poses, so that is where the tree grows.
        let nearest = self.trees[own].nearest(&self.target);
        let from = self.trees[own].poses[nearest];
        let new = world.advance(&from, &self.target, self.step)?;
        let new_index = self.trees[own].add(new, nearest);
        self.order.push((own, new_index));

        // The other tree goes to the new pose as far as it gets.
        let mut last = self.trees[other].nearest(&new);
        let (way, met) = world.walk(&self.trees[other].poses[last], &new, self.step);
        for pose in way {
            last = self.trees[other].add(pose, last);
            self.order.push((other, last));
        }
        if !met {
            return None;
        }
        let mut path = self.trees[own].way_back(new_index);
        path.reverse();
        // Both branches end with the pose where they met.
        path.extend(self.trees[other].way_back(last).into_iter().skip(1));
        if own == 1 {
            path.reverse();
        }
        Some(path)
    }
}
