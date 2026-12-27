//! Vertex block descent: solve a stiff step of time by moving one point after another.
//!
//! A stable step looks for the positions with the least energy: a point wants to go on as it moved
//! before, and the springs want their length back. All points depend on each other, which usually
//! means one large system of equations. This solver instead goes from point to point, holds all
//! others still and moves only this one downhill, so it only ever solves two equations. Points
//! without a common spring can move at the same time, which is what a graphics card needs.
//!
//! Source: A. H. Chen, Z. Liu, Y. Yang and C. Yuksel, *Vertex Block Descent*, 2024.

use std::ops::Range;

/// A place or an arrow in the plane.
pub type Vec2 = [f64; 2];

/// Energy of a single point, with its slope and its curvature there.
///
/// The curvature is a symmetric matrix `[xx, xy, yy]`. Every part that adds to it keeps it
/// positive, so [`Block::downhill`] always has an answer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Block {
    /// Energy.
    pub energy: f64,
    /// Direction in which the energy grows fastest.
    pub slope: Vec2,
    /// How fast the slope changes.
    pub curvature: [f64; 3],
}

impl Block {
    /// Adds `strength / 2 · distance²` for the way from `goal` to `at`.
    pub fn attract(&mut self, at: Vec2, goal: Vec2, strength: f64) {
        let [x, y] = [at[0] - goal[0], at[1] - goal[1]];
        self.energy += 0.5 * strength * (x * x + y * y);
        self.slope[0] += strength * x;
        self.slope[1] += strength * y;
        self.curvature[0] += strength;
        self.curvature[2] += strength;
    }

    /// Adds a spring between `at` and `other`.
    pub fn spring(&mut self, at: Vec2, other: Vec2, rest: f64, stiffness: f64) {
        let [x, y] = [at[0] - other[0], at[1] - other[1]];
        let length = x.hypot(y);
        let stretch = length - rest;
        self.energy += 0.5 * stiffness * stretch * stretch;
        if length < 1e-12 {
            self.curvature[0] += stiffness;
            self.curvature[2] += stiffness;
            return;
        }
        let along = [x / length, y / length];
        self.push(along, stiffness * stretch, stiffness);
        // A pulled spring also resists a move to the side. A pressed one would rather buckle, and
        // its negative curvature could send the point uphill, so it is left out.
        let side = (stiffness * stretch / length).max(0.0);
        self.push([-along[1], along[0]], 0.0, side);
    }

    /// Adds a slope and a curvature along one direction of length 1.
    pub fn push(&mut self, [x, y]: Vec2, slope: f64, curvature: f64) {
        self.slope[0] += slope * x;
        self.slope[1] += slope * y;
        self.curvature[0] += curvature * x * x;
        self.curvature[1] += curvature * x * y;
        self.curvature[2] += curvature * y * y;
    }

    /// The step to the lowest point of a bowl with this slope and curvature.
    ///
    /// ```
    /// use algorithms::mechanics::vbd::Block;
    ///
    /// let mut bowl = Block::default();
    /// bowl.attract([3.0, 1.0], [1.0, 2.0], 5.0);
    /// assert_eq!(bowl.downhill(), [-2.0, 1.0]);
    /// ```
    #[must_use]
    pub fn downhill(&self) -> Vec2 {
        let [a, b, c] = self.curvature;
        let [x, y] = self.slope;
        let determinant = a * c - b * b;
        if determinant > 0.0 {
            [(b * y - c * x) / determinant, (b * x - a * y) / determinant]
        } else {
            [0.0; 2]
        }
    }
}

/// A connection of two points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Numbers of the two points.
    pub ends: [usize; 2],
    /// Length without a force.
    pub rest: f64,
}

/// Groups of points without a common spring. Each group can move at the same time.
#[must_use]
pub fn color(points: usize, springs: &[Spring]) -> Vec<usize> {
    let mut colors = vec![usize::MAX; points];
    for point in 0..points {
        let taken = |c: usize| {
            springs.iter().any(|s| {
                (s.ends[0] == point && colors[s.ends[1]] == c)
                    || (s.ends[1] == point && colors[s.ends[0]] == c)
            })
        };
        colors[point] = (0..).find(|&c| !taken(c)).unwrap_or(0);
    }
    colors
}

/// One move of [`Net::solve_point`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// Number of the point.
    pub point: usize,
    /// Where it was before.
    pub from: Vec2,
    /// Energy of the whole net after the move.
    pub energy: f64,
}

/// A net of springs with weight that hangs from its upper corners.
#[derive(Debug, Clone)]
pub struct Net {
    points: Vec<Vec2>,
    speeds: Vec<Vec2>,
    /// Part of gravity that made each point faster in the last step, from 0 to all of it.
    falls: Vec<f64>,
    start: Vec<Vec2>,
    goals: Vec<Vec2>,
    fixed: Vec<bool>,
    springs: Vec<Spring>,
    around: Vec<Vec<usize>>,
    colors: Vec<usize>,
    order: Vec<usize>,
    /// Kilograms of each point.
    pub mass: f64,
    /// Newtons that make a spring one meter longer.
    pub stiffness: f64,
    /// Meters per second squared, downward.
    pub gravity: f64,
    time: f64,
}

impl Net {
    /// A net of `columns × rows` points, `spacing` meters apart, with its middle at the top at 0.
    ///
    /// # Panics
    ///
    /// If there are fewer than two columns or rows.
    #[must_use]
    pub fn new(columns: usize, rows: usize, spacing: f64) -> Self {
        assert!(
            columns > 1 && rows > 1,
            "a net needs two columns and two rows"
        );
        let at = |i: usize| {
            let (column, row) = ((i % columns) as f64, (i / columns) as f64);
            [
                (column - 0.5 * (columns - 1) as f64) * spacing,
                -row * spacing,
            ]
        };
        let count = columns * rows;
        let points: Vec<Vec2> = (0..count).map(at).collect();
        let right = (0..count)
            .filter(|i| i % columns + 1 < columns)
            .map(|i| [i, i + 1]);
        let down = (columns..count).map(|i| [i - columns, i]);
        let springs: Vec<Spring> = right
            .chain(down)
            .map(|ends| Spring {
                ends,
                rest: spacing,
            })
            .collect();
        let mut around = vec![Vec::new(); count];
        for (i, spring) in springs.iter().enumerate() {
            for end in spring.ends {
                around[end].push(i);
            }
        }
        let colors = color(count, &springs);
        let mut net = Self {
            speeds: vec![[0.0; 2]; count],
            falls: vec![0.0; count],
            start: points.clone(),
            goals: points.clone(),
            fixed: (0..count).map(|i| i == 0 || i == columns - 1).collect(),
            order: Vec::new(),
            points,
            springs,
            around,
            colors,
            mass: 0.05,
            stiffness: 400.0,
            gravity: 9.81,
            time: 1.0 / 60.0,
        };
        net.sort();
        net
    }

    fn sort(&mut self) {
        self.order = (0..self.points.len()).filter(|&i| !self.fixed[i]).collect();
        self.order.sort_by_key(|&i| self.colors[i]);
    }

    /// Positions of all points in meters.
    #[must_use]
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    /// Where the points would go without springs.
    #[must_use]
    pub fn goals(&self) -> &[Vec2] {
        &self.goals
    }

    /// The connections.
    #[must_use]
    pub fn springs(&self) -> &[Spring] {
        &self.springs
    }

    /// Group of each point, see [`color`].
    #[must_use]
    pub fn colors(&self) -> &[usize] {
        &self.colors
    }

    /// The points that can move, group by group.
    #[must_use]
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Whether something holds a point.
    #[must_use]
    pub fn is_fixed(&self, point: usize) -> bool {
        self.fixed[point]
    }

    /// Puts a point somewhere.
    pub fn place(&mut self, point: usize, at: Vec2) {
        self.points[point] = at;
    }

    /// Holds a point where it is, or lets it go.
    pub fn hold(&mut self, point: usize, held: bool) {
        if self.fixed[point] != held {
            self.fixed[point] = held;
            self.speeds[point] = [0.0; 2];
            self.falls[point] = 0.0;
            self.sort();
        }
    }

    /// Starts a step of `time` seconds: finds where the points would go without springs, and guesses
    /// where they will be.
    ///
    /// The guess is that a point keeps its speed and falls as much faster as in the step before. The
    /// more rounds follow, the less it matters. But if every point started where it was, its
    /// neighbors would hold it back, and with few rounds the net would move as if in honey.
    pub fn begin(&mut self, time: f64) {
        self.time = time;
        for i in 0..self.points.len() {
            let ([x, y], [vx, vy]) = (self.points[i], self.speeds[i]);
            self.start[i] = [x, y];
            self.goals[i] = [x + time * vx, y + time * (vy - time * self.gravity)];
            if !self.fixed[i] {
                self.points[i] = [x + time * vx, y + time * (vy - time * self.falls[i])];
            }
        }
    }

    /// Energy of one point at `at`, while all others hold still.
    #[must_use]
    pub fn block(&self, point: usize, at: Vec2) -> Block {
        let mut block = Block::default();
        block.attract(at, self.goals[point], self.mass / (self.time * self.time));
        for &i in &self.around[point] {
            let Spring { ends: [a, b], rest } = self.springs[i];
            let other = self.points[if a == point { b } else { a }];
            block.spring(at, other, rest, self.stiffness);
        }
        block
    }

    /// Moves one point to the lowest place it can find.
    pub fn solve_point(&mut self, point: usize) -> Vec2 {
        let from = self.points[point];
        let block = self.block(point, from);
        let step = block.downhill();
        // The bowl is only a guess, because springs are not bowls. If the energy grew, go half way.
        self.points[point] = (0..30)
            .map(|half| 0.5_f64.powi(half))
            .map(|part| [from[0] + part * step[0], from[1] + part * step[1]])
            .find(|&at| self.block(point, at).energy <= block.energy)
            .unwrap_or(from);
        from
    }

    /// Moves every point once.
    pub fn round(&mut self) {
        for i in 0..self.order.len() {
            self.solve_point(self.order[i]);
        }
    }

    /// Like `rounds` times [`round`](Self::round), but tells about each move.
    pub fn watch(&mut self, rounds: usize) -> Vec<Move> {
        let order = self.order.clone();
        let moves = order.iter().cycle().take(rounds * order.len());
        moves
            .map(|&point| Move {
                point,
                from: self.solve_point(point),
                energy: self.energy(),
            })
            .collect()
    }

    /// Ends a step: the way of each point gives its new speed.
    pub fn finish(&mut self) {
        for i in 0..self.points.len() {
            if !self.fixed[i] {
                let (p, s) = (self.points[i], self.start[i]);
                let speed = [0, 1].map(|k| (p[k] - s[k]) / self.time);
                let faster = (self.speeds[i][1] - speed[1]) / self.time;
                self.falls[i] = faster.clamp(0.0, self.gravity.max(0.0));
                self.speeds[i] = speed;
            }
        }
    }

    /// Moves the net by `time` seconds with `rounds` rounds over all points.
    pub fn step(&mut self, time: f64, rounds: usize) {
        self.begin(time);
        for _ in 0..rounds {
            self.round();
        }
        self.finish();
    }

    /// The energy that a step makes small.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let weight = 0.5 * self.mass / (self.time * self.time);
        let inertia = self.order.iter().map(|&i| {
            let (p, g) = (self.points[i], self.goals[i]);
            weight * ((p[0] - g[0]).powi(2) + (p[1] - g[1]).powi(2))
        });
        let springs = self
            .stretches()
            .map(|(length, rest)| 0.5 * self.stiffness * (length - rest).powi(2));
        inertia.sum::<f64>() + springs.sum::<f64>()
    }

    /// How much longer the longest spring is than without a force, as a share of its length.
    #[must_use]
    pub fn stretch(&self) -> f64 {
        self.stretches()
            .map(|(length, rest)| length / rest - 1.0)
            .fold(0.0, f64::max)
    }

    fn stretches(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.springs.iter().map(|s| {
            let [a, b] = s.ends.map(|i| self.points[i]);
            ((a[0] - b[0]).hypot(a[1] - b[1]), s.rest)
        })
    }
}

/// Springs along a row of points, and from the last to the first if it is `closed`.
#[must_use]
pub fn chain(row: Range<usize>, points: &[Vec2], closed: bool) -> Vec<Spring> {
    let next = |i: usize| if i + 1 < row.end { i + 1 } else { row.start };
    let last = if closed { row.end } else { row.end - 1 };
    (row.start..last)
        .map(|i| [i, next(i)])
        .map(|ends| {
            let [a, b] = ends.map(|i| points[i]);
            Spring {
                ends,
                rest: (a[0] - b[0]).hypot(a[1] - b[1]),
            }
        })
        .collect()
}
