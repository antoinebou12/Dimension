//! Random trees that find a way without any grid, and an ellipse that tells them where to try.
//!
//! A robot arm or a drone moves through a space that is too large for a map of cells. So the
//! search throws in random points and connects each one to a tree that grows from the start (RRT).
//! If each new point also looks for better connections around it, the way gets shorter and shorter
//! (RRT\*). But most points can no longer help once there is a way: only those inside the ellipse
//! with the start and the goal as its foci and the length of the best way as its size. *Informed
//! RRT\** picks its points right there, and each better way makes the ellipse smaller.
//!
//! [`Rule::pull`] also pulls each new way tight and then tries every second point close to one of
//! its bends, as in RRT\*-Smart. A shorter way at an early time means a smaller ellipse for all
//! points that follow. The distance to the bend is anything from the length of a branch to a
//! thousandth of it, so the bends settle quickly at the corners of the walls.
//!
//! Sources: S. Karaman and E. Frazzoli, *Sampling-based Algorithms for Optimal Motion Planning*,
//! 2011; J. D. Gammell, S. S. Srinivasa and T. D. Barfoot, *Informed RRT\*: Optimal Sampling-based
//! Path Planning Focused via Direct Sampling of an Admissible Ellipsoidal Heuristic*, 2014;
//! F. Islam, J. Nasir, U. Malik, Y. Ayaz and O. Hasan, *RRT\*-Smart*, 2012.

use crate::more_statistic::random::Pcg32;
use std::f64::consts::PI;

/// A point in the plane.
pub type Point = [f64; 2];

/// Something in the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Obstacle {
    /// A round one.
    Disc {
        /// Its middle.
        center: Point,
        /// Its radius.
        radius: f64,
    },
    /// A box with sides along the axes.
    Block {
        /// Its corner with the smallest coordinates.
        min: Point,
        /// Its corner with the largest coordinates.
        max: Point,
    },
}

impl Obstacle {
    /// Whether the line between two points goes through it. To touch it is fine.
    #[must_use]
    pub fn hits(&self, a: Point, b: Point) -> bool {
        let along = [b[0] - a[0], b[1] - a[1]];
        match *self {
            Self::Disc { center, radius } => {
                let to = [center[0] - a[0], center[1] - a[1]];
                let length = along[0] * along[0] + along[1] * along[1];
                let t = if length > 0.0 {
                    ((to[0] * along[0] + to[1] * along[1]) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (to[0] - t * along[0]).hypot(to[1] - t * along[1]) < radius
            }
            Self::Block { min, max } => {
                let (mut enter, mut leave) = (0.0f64, 1.0f64);
                for i in 0..2 {
                    if along[i] == 0.0 {
                        if a[i] <= min[i] || a[i] >= max[i] {
                            return false;
                        }
                    } else {
                        let (p, q) = ((min[i] - a[i]) / along[i], (max[i] - a[i]) / along[i]);
                        enter = enter.max(p.min(q));
                        leave = leave.min(p.max(q));
                    }
                }
                enter < leave
            }
        }
    }
}

/// How a [`Tree`] grows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Longest branch.
    pub reach: f64,
    /// Whether new points look for better connections around them. Without this it is a plain RRT.
    pub improve: bool,
    /// Whether new points come from the ellipse as soon as there is a way.
    pub informed: bool,
    /// Whether each better way is pulled tight at once, and every second point improves a bend.
    pub pull: bool,
}

/// The region that can still hold a shorter way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse {
    /// Its middle.
    pub center: Point,
    /// Half of its length and half of its width.
    pub half: [f64; 2],
    /// Direction of its long axis, in radians.
    pub angle: f64,
}

impl Ellipse {
    /// All points over which a way between two points has at most this length.
    ///
    /// ```
    /// use algorithms::graphs::informed_trees::Ellipse;
    ///
    /// let ellipse = Ellipse::new([-3.0, 0.0], [3.0, 0.0], 10.0);
    /// assert_eq!(ellipse.half, [5.0, 4.0]);
    /// ```
    #[must_use]
    pub fn new(a: Point, b: Point, length: f64) -> Self {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let long = 0.5 * length;
        Self {
            center: [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])],
            half: [long, (long * long - 0.25 * (x * x + y * y)).max(0.0).sqrt()],
            angle: y.atan2(x),
        }
    }

    /// Turns a point of the unit disc into one of the ellipse. Even points stay even.
    #[must_use]
    pub fn from_disc(&self, [x, y]: Point) -> Point {
        let (sin, cos) = self.angle.sin_cos();
        let (x, y) = (self.half[0] * x, self.half[1] * y);
        [
            self.center[0] + cos * x - sin * y,
            self.center[1] + sin * x + cos * y,
        ]
    }

    /// Its area.
    #[must_use]
    pub fn area(&self) -> f64 {
        PI * self.half[0] * self.half[1]
    }
}

/// A tree of ways from the start. Point 0 is the start, and point 1 is the goal.
#[derive(Debug, Clone)]
pub struct Tree {
    size: Point,
    obstacles: Vec<Obstacle>,
    rule: Rule,
    random: Pcg32,
    points: Vec<Point>,
    parents: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    walked: Vec<f64>,
    tries: usize,
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The square of the distance. It is much quicker, and good enough to compare.
fn square(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

impl Tree {
    /// A tree in a room from the origin to `size`.
    ///
    /// ```
    /// use algorithms::graphs::informed_trees::{Obstacle, Rule, Tree};
    ///
    /// let wall = Obstacle::Block { min: [4.0, 0.0], max: [6.0, 7.0] };
    /// let rule = Rule { reach: 1.0, improve: true, informed: true, pull: true };
    /// let mut tree = Tree::new([10.0, 10.0], vec![wall], [1.0, 2.0], [9.0, 2.0], rule, 7);
    /// tree.grow(2000);
    /// // Up to the wall, along its top and down again.
    /// let best = 2.0 * 3f64.hypot(5.0) + 2.0;
    /// assert!(tree.length() >= best && tree.length() < 1.02 * best);
    /// ```
    ///
    /// # Panics
    ///
    /// If the longest branch is not positive.
    #[must_use]
    pub fn new(
        size: Point,
        obstacles: Vec<Obstacle>,
        start: Point,
        goal: Point,
        rule: Rule,
        seed: u64,
    ) -> Self {
        assert!(rule.reach > 0.0, "a branch needs a length");
        let mut tree = Self {
            size,
            obstacles,
            rule,
            random: Pcg32::new(seed),
            points: vec![start, goal],
            parents: vec![None; 2],
            children: vec![Vec::new(); 2],
            walked: vec![0.0, f64::INFINITY],
            tries: 0,
        };
        tree.try_goal(0);
        tree
    }

    /// Tries this many random points. Those that lead into an obstacle are lost.
    pub fn grow(&mut self, tries: usize) {
        for _ in 0..tries {
            self.tries += 1;
            self.add_one();
        }
    }

    fn is_free(&self, a: Point, b: Point) -> bool {
        !self.obstacles.iter().any(|obstacle| obstacle.hits(a, b))
    }

    fn pick(&mut self) -> Point {
        let ellipse = self.ellipse().filter(|_| self.rule.informed);
        // Before there is a way, a few tries go right to the goal.
        if self.length().is_infinite() && self.random.below(20) == 0 {
            return self.points[1];
        }
        if self.rule.pull && self.tries.is_multiple_of(2) {
            let way = self.way();
            if way.len() > 2 {
                let bend = way[1 + self.random.below(way.len() as u32 - 2) as usize];
                let away = self.rule.reach * 1000f64.powf(-self.random.unit());
                let (sin, cos) = (2.0 * PI * self.random.unit()).sin_cos();
                let limit = |i: usize, x: f64| x.clamp(0.0, self.size[i]);
                return [
                    limit(0, bend[0] + away * cos),
                    limit(1, bend[1] + away * sin),
                ];
            }
        }
        loop {
            let [a, b] = [(); 2].map(|()| self.random.unit());
            let Some(ellipse) = ellipse else {
                return [a * self.size[0], b * self.size[1]];
            };
            let (sin, cos) = (2.0 * PI * b).sin_cos();
            let point = ellipse.from_disc([a.sqrt() * cos, a.sqrt() * sin]);
            // The start and the goal are in the room, so a part of the ellipse always is.
            if (0..2).all(|i| (0.0..=self.size[i]).contains(&point[i])) {
                return point;
            }
        }
    }

    fn add_one(&mut self) {
        let aim = self.pick();
        // The goal is a leaf. Nothing grows from there.
        let near = |i: &usize| square(self.points[*i], aim);
        let nearest = (0..self.points.len())
            .filter(|&i| i != 1)
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .unwrap_or(0);
        let from = self.points[nearest];
        let away = distance(from, aim);
        if away == 0.0 {
            return;
        }
        let part = (self.rule.reach / away).min(1.0);
        let new = [0, 1].map(|i| from[i] + part * (aim[i] - from[i]));
        let [start, goal] = [self.points[0], self.points[1]];
        let hopeless = distance(start, new) + distance(new, goal) >= self.length();
        if (self.rule.informed && hopeless) || !self.is_free(from, new) {
            return;
        }
        // The best parent is not always the nearest one.
        let around = if self.rule.improve {
            self.around(new)
        } else {
            Vec::new()
        };
        let mut parent = nearest;
        let through = |tree: &Self, i: usize| tree.walked[i] + distance(tree.points[i], new);
        for &i in &around {
            if through(self, i) < through(self, parent) && self.is_free(self.points[i], new) {
                parent = i;
            }
        }
        let number = self.points.len();
        self.points.push(new);
        self.parents.push(Some(parent));
        self.children.push(Vec::new());
        self.walked.push(through(self, parent));
        self.children[parent].push(number);
        let before = self.length();
        // And the new point may be a better parent for the points around it.
        for i in around {
            let shorter = self.walked[number] + distance(new, self.points[i]) < self.walked[i];
            if shorter && self.is_free(new, self.points[i]) {
                self.move_below(i, number);
            }
        }
        self.try_goal(number);
        if self.rule.pull && self.length() < before {
            self.pull_tight();
        }
    }

    /// The points in a circle that gets smaller while the tree gets denser.
    fn around(&self, point: Point) -> Vec<usize> {
        let count = self.points.len() as f64;
        let room = self.size[0] * self.size[1];
        let area = self
            .ellipse()
            .filter(|_| self.rule.informed)
            .map_or(room, |ellipse| ellipse.area().min(room));
        // The smallest factor for which the ways still get as short as possible.
        let factor = 2.0 * (1.5 * area / PI).sqrt();
        let radius = (factor * (count.ln() / count).sqrt()).min(self.rule.reach);
        (0..self.points.len())
            .filter(|&i| i != 1 && square(self.points[i], point) <= radius * radius)
            .collect()
    }

    fn try_goal(&mut self, from: usize) {
        let away = distance(self.points[from], self.points[1]);
        if away <= self.rule.reach
            && self.walked[from] + away < self.walked[1]
            && self.is_free(self.points[from], self.points[1])
        {
            self.move_below(1, from);
        }
    }

    /// Gives a point a new parent, and tells all points behind it about the shorter way.
    fn move_below(&mut self, point: usize, parent: usize) {
        if let Some(old) = self.parents[point] {
            self.children[old].retain(|&child| child != point);
        }
        self.parents[point] = Some(parent);
        self.children[parent].push(point);
        let mut changed = vec![point];
        while let Some(point) = changed.pop() {
            if let Some(parent) = self.parents[point] {
                self.walked[point] =
                    self.walked[parent] + distance(self.points[parent], self.points[point]);
            }
            changed.extend(&self.children[point]);
        }
    }

    /// Lets each point of the best way start as early on it as it can see.
    fn pull_tight(&mut self) {
        let mut point = 1;
        while point != 0 {
            let mut before = Vec::new();
            let mut at = point;
            while let Some(parent) = self.parents[at] {
                before.push(parent);
                at = parent;
            }
            let first = before
                .iter()
                .rev()
                .find(|&&early| self.is_free(self.points[early], self.points[point]));
            let Some(&first) = first else {
                return;
            };
            if self.parents[point] != Some(first) {
                self.move_below(point, first);
            }
            point = first;
        }
    }

    /// Length of the best way so far, or infinity.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.walked[1]
    }

    /// The best way so far, or nothing.
    #[must_use]
    pub fn way(&self) -> Vec<Point> {
        if self.length().is_infinite() {
            return Vec::new();
        }
        let before = |&point: &usize| self.parents[point];
        let mut way: Vec<_> = std::iter::successors(Some(1), before)
            .map(|i| self.points[i])
            .collect();
        way.reverse();
        way
    }

    /// The region that can hold a shorter way, once there is one.
    #[must_use]
    pub fn ellipse(&self) -> Option<Ellipse> {
        let length = self.length();
        length
            .is_finite()
            .then(|| Ellipse::new(self.points[0], self.points[1], length))
    }

    /// All points of the tree.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// For each point, the one before it on its way from the start.
    #[must_use]
    pub fn parents(&self) -> &[Option<usize>] {
        &self.parents
    }

    /// Random points so far, with the lost ones.
    #[must_use]
    pub const fn tries(&self) -> usize {
        self.tries
    }
}
