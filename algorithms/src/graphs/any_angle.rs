//! The shortest way at any angle, and ellipses that show where to look for it.
//!
//! On a grid, A* only knows eight directions, so its ways have corners that nobody would walk. The
//! real shortest way is a tight rope: straight, except where it bends around the corner of a wall.
//!
//! Each way through a point is at least as long as the line from the start to the point and on to
//! the goal. All points for which this sum is at most `L` form an ellipse with the start and the
//! goal as its foci. So a search for a way of length `L` can forget everything outside. *Zeta\**
//! starts with a thin ellipse and lets it grow until it holds a way.
//!
//! [`Method::Nested`] goes one step further. It is an idea of this crate and not part of the paper:
//! each corner that was reached gets an ellipse of its own, from the corner to the goal. It has to
//! hold only what is left of the way, so it always lies inside of the large one.
//!
//! Sources: Y. Zou and C. Borst, *Optimal any-angle path planning in static and dynamic
//! environments*, 2026, for Zeta\* with inverted scanning; K. Daniel, A. Nash, S. Koenig and
//! A. Felner, *Theta\*: Any-Angle Path Planning on Grids*, 2010.

use super::Soon;
use crate::statistic::Pcg32;
use std::collections::BinaryHeap;
use std::f64::consts::SQRT_2;

/// A crossing of the grid lines, as column and row. Ways lead from one to another.
pub type Spot = [i32; 2];

/// How to search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// A* with steps to the eight neighbors.
    Grid,
    /// Theta\*: like A*, but each spot tries to connect straight to the one before the last. Its
    /// ways look right, but some are a bit too long.
    Theta,
    /// Zeta\*: only corners of walls, in the order in which a growing ellipse reaches them.
    Zeta,
    /// An ellipse for each corner that was reached, from there to the goal.
    Nested,
}

/// What a search did in one step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// It looked around at a spot, but only inside of an ellipse. One focus is the goal. The other
    /// one is the start for [`Method::Zeta`], and the spot itself for [`Method::Nested`].
    Look {
        /// Where it looked around.
        at: Spot,
        /// Sum of the distances to both foci on the rim of the ellipse.
        size: f64,
    },
    /// It knows the shortest way to a spot.
    Reach {
        /// The spot.
        at: Spot,
        /// The spot before it on that way.
        from: Spot,
    },
}

/// What [`Walls::search`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// The spots where the way bends, with the start and the goal, or nothing if there is no way.
    pub way: Vec<Spot>,
    /// Length of the way, or infinity.
    pub length: f64,
    /// Everything that the search did.
    pub steps: Vec<Step>,
    /// How often it had to check whether a cell is a wall.
    pub reads: usize,
}

/// A map of square cells that are free or part of a wall. All around it is a wall, too.
///
/// A way may touch walls, but it does not fit between two cells that only touch at a corner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Walls {
    width: i32,
    height: i32,
    blocked: Vec<bool>,
}

/// A spot where a way can start, bend or end.
#[derive(Debug, Clone, Copy)]
struct Place {
    at: Spot,
    /// Direction of the only cell around it that is a wall. A way can only bend around that one.
    wall: Option<Spot>,
}

const fn cross(a: Spot, b: Spot) -> i64 {
    a[0] as i64 * b[1] as i64 - a[1] as i64 * b[0] as i64
}

const fn common_divisor(a: i32, b: i32) -> i32 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

const fn minus(a: Spot, b: Spot) -> Spot {
    [a[0] - b[0], a[1] - b[1]]
}

fn distance(a: Spot, b: Spot) -> f64 {
    let [x, y] = minus(a, b);
    f64::from(x).hypot(f64::from(y))
}

/// Whether a tight rope in this direction can touch the wall at a corner without going into it.
const fn slides(wall: Option<Spot>, direction: Spot) -> bool {
    match wall {
        Some([x, y]) => (direction[0].signum() * direction[1].signum()) * (x * y) <= 0,
        None => true,
    }
}

/// Whether a rope that comes in one direction and leaves in another one stays tight at a corner.
const fn tight(incoming: Spot, wall: Option<Spot>, outgoing: Spot) -> bool {
    let turn = cross(incoming, outgoing).signum();
    let Some(wall) = wall else {
        return turn == 0;
    };
    if turn == 0 {
        // Straight on, but not back.
        return incoming[0] * outgoing[0] >= 0 && incoming[1] * outgoing[1] >= 0;
    }
    cross(incoming, wall).signum() == turn && cross(outgoing, wall).signum() == turn
}

/// The ellipse with two foci, a bit larger so that it holds the middle of each cell that it touches.
#[derive(Debug, Clone, Copy)]
struct Ellipse {
    foci: [Spot; 2],
    size: f64,
    center: [f64; 2],
    /// All points with `a·x² + 2·b·x·y + c·y² ≤ 1`, seen from the center.
    form: [f64; 3],
}

impl Ellipse {
    fn new(foci: [Spot; 2], size: f64) -> Self {
        let [[ax, ay], [bx, by]] = foci.map(|f| f.map(f64::from));
        let apart = distance(foci[0], foci[1]);
        // A cell reaches √½ from its middle, and that counts twice, once for each focus.
        let half = 0.5 * (size + SQRT_2 + 1e-9);
        let long = half * half;
        let short = long - 0.25 * apart * apart;
        let (x, y) = if apart > 0.0 {
            ((bx - ax) / apart, (by - ay) / apart)
        } else {
            (1.0, 0.0)
        };
        Self {
            foci,
            size,
            center: [0.5 * (ax + bx), 0.5 * (ay + by)],
            form: [
                x * x / long + y * y / short,
                x * y * (1.0 / long - 1.0 / short),
                y * y / long + x * x / short,
            ],
        }
    }

    fn holds(&self, spot: Spot) -> bool {
        distance(self.foci[0], spot) + distance(spot, self.foci[1]) <= self.size + 1e-9
    }

    /// First and last cell of a row that count as inside.
    fn row(&self, row: i32) -> Option<[i32; 2]> {
        let y = f64::from(row) + 0.5 - self.center[1];
        let [a, b, c] = self.form;
        let root = b * b * y * y - a * (c * y * y - 1.0);
        if root < 0.0 {
            return None;
        }
        let middle = self.center[0] - b * y / a - 0.5;
        let half = root.sqrt() / a;
        Some([
            (middle - half).ceil() as i32,
            (middle + half).floor() as i32,
        ])
    }
}

/// One edge of a beam of light, as a direction in its quarter of the plane.
#[derive(Debug, Clone, Copy)]
struct Ray {
    x: i64,
    y: i64,
}

impl Ray {
    /// Negative if this ray is steeper than the other one.
    const fn compare(self, other: Self) -> i64 {
        self.x * other.y - other.x * self.y
    }
}

/// Where the light may go.
#[derive(Debug, Clone, Copy)]
struct Limits {
    ellipse: Ellipse,
    /// Direction from which the rope comes. Then only directions that keep it tight get light.
    incoming: Option<Spot>,
}

impl Walls {
    /// A map from its cells, row by row. `true` is a wall.
    ///
    /// # Panics
    ///
    /// If the cells do not fill whole rows.
    #[must_use]
    pub fn new(width: usize, blocked: Vec<bool>) -> Self {
        assert!(
            width > 0 && blocked.len().is_multiple_of(width),
            "the rows must be complete"
        );
        Self {
            width: width as i32,
            height: (blocked.len() / width) as i32,
            blocked,
        }
    }

    /// Reads a map from a picture, in which `#` is a wall.
    ///
    /// ```
    /// use algorithms::graphs::any_angle::{Method, Walls};
    ///
    /// let walls = Walls::parse("....\n.##.\n....");
    /// let search = walls.search([0, 1], [4, 2], Method::Zeta);
    /// // Two corners of the wall, and straight lines in between.
    /// assert_eq!(search.way, [[0, 1], [3, 1], [4, 2]]);
    /// assert!((search.length - (3.0 + 2f64.sqrt())).abs() < 1e-12);
    /// ```
    ///
    /// # Panics
    ///
    /// See [`Walls::new`].
    #[must_use]
    pub fn parse(picture: &str) -> Self {
        let width = picture
            .lines()
            .next()
            .map_or(0, |line| line.chars().count());
        let cells = picture.lines().flat_map(str::chars);
        Self::new(width, cells.map(|letter| letter == '#').collect())
    }

    /// A square map with walls at random, on about `percent` of 100 cells.
    ///
    /// # Panics
    ///
    /// If the size is 0.
    #[must_use]
    pub fn scattered(size: usize, percent: u32, random: &mut Pcg32) -> Self {
        let cells = (0..size * size).map(|_| random.below(100) < percent);
        Self::new(size, cells.collect())
    }

    /// Builds walls through a square map, so that it has rooms that are `room` − 1 wide. Each wall
    /// between two rooms gets a door that is two cells wide, somewhere at random.
    ///
    /// # Panics
    ///
    /// If the map is not a square, or if the rooms are smaller than 7.
    pub fn add_rooms(&mut self, room: usize, random: &mut Pcg32) {
        let size = self.width();
        assert_eq!(size, self.height(), "the map must be a square");
        assert!(room >= 7, "a wall of a room needs space for a door");
        let walls = || (room - 1..size.saturating_sub(1)).step_by(room);
        for wall in walls() {
            for i in 0..size {
                self.set(wall, i, true);
                self.set(i, wall, true);
            }
        }
        for wall in walls() {
            for first in (0..size).step_by(room) {
                let left = size - first;
                let mut door = || {
                    if left < room {
                        // The rest at the end of the map is too narrow for a choice.
                        first
                    } else {
                        first + 2 + random.below(room as u32 - 6) as usize
                    }
                };
                let doors = [door(), door()];
                for i in 0..left.min(2) {
                    self.set(wall, doors[0] + i, false);
                    self.set(doors[1] + i, wall, false);
                }
            }
        }
    }

    /// Cells in a row.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width as usize
    }

    /// Number of rows.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height as usize
    }

    /// Whether a cell is a wall. Outside of the map, all are.
    #[must_use]
    pub fn is_wall(&self, x: i32, y: i32) -> bool {
        let inside = x >= 0 && x < self.width && y >= 0 && y < self.height;
        !inside || self.blocked[(y * self.width + x) as usize]
    }

    /// Builds or removes a wall.
    ///
    /// # Panics
    ///
    /// If the cell is not on the map.
    pub fn set(&mut self, x: usize, y: usize, wall: bool) {
        assert!(x < self.width(), "the cell must be on the map");
        let width = self.width();
        self.blocked[y * width + x] = wall;
    }

    /// Whether a straight line leads from one spot to another.
    #[must_use]
    pub fn sees(&self, from: Spot, to: Spot) -> bool {
        self.sees_counted(from, to, &mut 0)
    }

    fn sees_counted(&self, from: Spot, to: Spot, reads: &mut usize) -> bool {
        let [dx, dy] = minus(to, from);
        let pieces = common_divisor(dx.abs(), dy.abs());
        if pieces == 0 {
            return true;
        }
        let mut free = false;
        self.follow(from, [dx / pieces, dy / pieces], reads, |spot| {
            free = spot == to;
            !free
        });
        free
    }

    /// Goes from spot to spot in one direction, until a wall is in the way or `visit` returns
    /// `false`. The step must not have another spot on it.
    fn follow(
        &self,
        from: Spot,
        step: Spot,
        reads: &mut usize,
        mut visit: impl FnMut(Spot) -> bool,
    ) {
        let mut at = from;
        while self.step_is_free(at, step, reads) {
            at = [at[0] + step[0], at[1] + step[1]];
            if !visit(at) || self.pinched(at, reads) {
                return;
            }
        }
    }

    fn step_is_free(&self, from: Spot, [dx, dy]: Spot, reads: &mut usize) -> bool {
        if dx == 0 || dy == 0 {
            // Along a wall is fine, but not between two of them.
            *reads += 2;
            let (x, y) = (from[0] + dx.min(0), from[1] + dy.min(0));
            return !self.is_wall(x, y) || !self.is_wall(x - dy.abs(), y - dx.abs());
        }
        let quarter = [dx.signum(), dy.signum()];
        let (nx, ny) = (i64::from(dx.abs()), i64::from(dy.abs()));
        let (mut x, mut y) = (0, 0);
        loop {
            *reads += 1;
            if self.wall_in_quarter(from, quarter, x, y) {
                return false;
            }
            // Which side of the cell does the line leave through?
            let side = (x + 1) * ny - (y + 1) * nx;
            if side == 0 {
                return true;
            }
            x += i64::from(side < 0);
            y += i64::from(side > 0);
        }
    }

    /// The cell at `x`, `y` in a quarter of the plane around a spot.
    fn wall_in_quarter(&self, around: Spot, quarter: Spot, x: i64, y: i64) -> bool {
        let cell = |i: usize, along: i64| {
            let along = along as i32;
            around[i] + if quarter[i] > 0 { along } else { -1 - along }
        };
        self.is_wall(cell(0, x), cell(1, y))
    }

    /// All spots that a straight line reaches from here, in no order. Some can be there twice.
    ///
    /// ```
    /// use algorithms::graphs::any_angle::Walls;
    ///
    /// let room = Walls::parse("..#\n...");
    /// let seen = room.view([0, 2]);
    /// assert!(seen.contains(&[2, 0]));
    /// // The wall is in the way.
    /// assert!(!seen.contains(&[3, 0]));
    /// ```
    #[must_use]
    pub fn view(&self, from: Spot) -> Vec<Spot> {
        let lamp = Place {
            at: from,
            wall: None,
        };
        let limits = Limits {
            ellipse: Ellipse::new([from; 2], 4.0 * f64::from(self.width + self.height)),
            incoming: None,
        };
        let mut seen = Vec::new();
        self.light(lamp, &limits, &mut 0, |spot| seen.push(spot));
        seen
    }

    /// The only cell around a spot that is a wall, as a direction, or nothing if there are more.
    fn corner(&self, [x, y]: Spot) -> Option<Spot> {
        let mut walls = [[-1, -1], [1, -1], [-1, 1], [1, 1]]
            .into_iter()
            .filter(|&[dx, dy]| self.is_wall(x + dx.min(0), y + dy.min(0)));
        walls.next().filter(|_| walls.next().is_none())
    }

    /// Whether two walls touch only at this spot. Nobody fits through there.
    fn pinched(&self, [x, y]: Spot, reads: &mut usize) -> bool {
        *reads += 4;
        let [a, b, c, d] =
            [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].map(|(x, y)| self.is_wall(x, y));
        a == d && b == c && a != b
    }

    /// Shows all spots that a lamp lights up. Returns whether the ellipse cut off some light.
    ///
    /// The light goes through the cells row by row. At each wall it splits into narrower beams.
    fn light(
        &self,
        lamp: Place,
        limits: &Limits,
        reads: &mut usize,
        mut seen: impl FnMut(Spot),
    ) -> bool {
        let mut cut = false;
        let fits = |direction: Spot| {
            slides(lamp.wall, direction)
                && limits.incoming.is_none_or(|incoming| {
                    // A start has no wall, but it has no way before it, either.
                    tight(incoming, lamp.wall, direction)
                })
        };
        for direction in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            if fits(direction) {
                self.follow(lamp.at, direction, reads, |spot| {
                    let inside = limits.ellipse.holds(spot);
                    cut |= !inside;
                    if inside {
                        seen(spot);
                    }
                    inside
                });
            }
        }
        let mut beams = Vec::new();
        for quarter in [[1, 1], [-1, 1], [1, -1], [-1, -1]] {
            // Steep edge first: it goes along the columns, and the flat edge along the rows.
            let mut edges = [Ray { x: 0, y: 1 }, Ray { x: 1, y: 0 }];
            let inside = limits
                .incoming
                .filter(|a| a[0] * quarter[0] > 0 && a[1] * quarter[1] > 0);
            if let Some(a) = inside {
                let steep = fits([0, quarter[1]]);
                if !steep && !fits([quarter[0], 0]) {
                    continue;
                }
                edges[usize::from(steep)] = Ray {
                    x: i64::from(a[0].abs()),
                    y: i64::from(a[1].abs()),
                };
            } else if !fits(quarter) {
                continue;
            }
            beams.push((0, edges));
            while let Some((y, [steep, flat])) = beams.pop() {
                let row = lamp.at[1]
                    + if quarter[1] > 0 {
                        y as i32
                    } else {
                        -1 - y as i32
                    };
                let [low, high] = limits.ellipse.row(row).map_or([1, 0], |[low, high]| {
                    let from = |cell: i32| i64::from(cell - lamp.at[0]);
                    if quarter[0] > 0 {
                        [from(low), from(high)]
                    } else {
                        [-1 - from(high), -1 - from(low)]
                    }
                });
                let first = steep.x * y / steep.y;
                let end = if flat.y == 0 {
                    i64::MAX
                } else {
                    (flat.x * (y + 1) + flat.y - 1) / flat.y
                };
                // Cells outside of the ellipse are dark, like walls.
                let (from, to) = (first.max(low), end.min(high + 1));
                cut |= from > first || (to < end && end != i64::MAX) || from >= to;
                if from >= to {
                    continue;
                }
                let mut left = if from > first {
                    Ray { x: from, y }
                } else {
                    steep
                };
                let mut open = false;
                let mut x = from;
                while x <= to {
                    let outside = x == to;
                    let wall = !outside && {
                        *reads += 1;
                        self.wall_in_quarter(lamp.at, quarter, x, y)
                    };
                    if (outside || wall) && open {
                        let edge = Ray { x, y: y + 1 };
                        let cuts = (wall || to < end) && edge.compare(flat) <= 0;
                        let right = if cuts { edge } else { flat };
                        cut |= outside && end == i64::MAX;
                        match left.compare(right) {
                            1.. => {}
                            // Only a single ray gets through.
                            0 => {
                                let (x, y) = (right.x as i32, right.y as i32);
                                let pieces = common_divisor(x, y);
                                let step = [quarter[0] * (x / pieces), quarter[1] * (y / pieces)];
                                self.follow(lamp.at, step, reads, |spot| {
                                    let inside = limits.ellipse.holds(spot);
                                    cut |= !inside;
                                    if inside {
                                        seen(spot);
                                    }
                                    inside
                                });
                            }
                            _ => {
                                let y = y + 1;
                                let first = (left.x * y + left.y - 1) / left.y;
                                for x in first.max(1)..=right.x * y / right.y {
                                    seen([
                                        lamp.at[0] + quarter[0] * x as i32,
                                        lamp.at[1] + quarter[1] * y as i32,
                                    ]);
                                }
                                beams.push((y, [left, right]));
                            }
                        }
                    }
                    if wall {
                        // Behind a wall in the first row, everything is dark.
                        if y == 0 {
                            break;
                        }
                        let edge = Ray { x: x + 1, y };
                        if edge.compare(left) > 0 {
                            left = edge;
                        }
                    }
                    open = !wall;
                    x += 1;
                }
            }
        }
        cut
    }

    /// Searches the shortest way between two spots.
    ///
    /// All methods except [`Method::Grid`] may go in any direction, and [`Method::Zeta`] and
    /// [`Method::Nested`] find the shortest way of all.
    ///
    /// # Panics
    ///
    /// If one of the spots is not on the map.
    #[must_use]
    pub fn search(&self, start: Spot, goal: Spot, method: Method) -> Search {
        for [x, y] in [start, goal] {
            assert!(
                (0..=self.width).contains(&x) && (0..=self.height).contains(&y),
                "start and goal must be on the map"
            );
        }
        if start == goal {
            return Search {
                way: vec![start],
                length: 0.0,
                steps: Vec::new(),
                reads: 0,
            };
        }
        match method {
            Method::Grid => self.step_by_step(start, goal, false),
            Method::Theta => self.step_by_step(start, goal, true),
            Method::Zeta => self.zeta(start, goal),
            Method::Nested => self.nested(start, goal),
        }
    }

    const fn number(&self, [x, y]: Spot) -> usize {
        (y * (self.width + 1) + x) as usize
    }

    const fn spots(&self) -> usize {
        ((self.width + 1) * (self.height + 1)) as usize
    }

    /// A* and Theta\*, which go from a spot to its eight neighbors.
    fn step_by_step(&self, start: Spot, goal: Spot, straighten: bool) -> Search {
        let mut found = Tree::new(self.spots(), start, self.number(start));
        let mut open = BinaryHeap::from([Soon {
            key: distance(start, goal),
            item: start,
        }]);
        while let Some(Soon { item: at, .. }) = open.pop() {
            let here = self.number(at);
            if std::mem::replace(&mut found.done[here], true) {
                continue;
            }
            found.steps.push(Step::Reach {
                at,
                from: found.from[here],
            });
            if at == goal {
                break;
            }
            // Each step is free here, but two of them could lead through the gap.
            if at != start && self.pinched(at, &mut found.reads) {
                continue;
            }
            for [dx, dy] in (0..9).map(|i| [i % 3 - 1, i / 3 - 1]) {
                let next = [at[0] + dx, at[1] + dy];
                let on_map =
                    (0..=self.width).contains(&next[0]) && (0..=self.height).contains(&next[1]);
                if !on_map || found.done[self.number(next)] {
                    continue;
                }
                if !self.sees_counted(at, next, &mut found.reads) {
                    continue;
                }
                let before = found.from[here];
                let straight = straighten && self.sees_counted(before, next, &mut found.reads);
                let from = if straight { before } else { at };
                let there = self.number(next);
                let walked = found.walked[self.number(from)] + distance(from, next);
                if walked < found.walked[there] {
                    found.walked[there] = walked;
                    found.from[there] = from;
                    open.push(Soon {
                        key: walked + distance(next, goal),
                        item: next,
                    });
                }
            }
        }
        found.finish(start, goal, |spot| self.number(spot))
    }

    /// The start, the goal and all corners, and for each spot of the map its number in this list.
    fn places(&self, start: Spot, goal: Spot) -> (Vec<Place>, Vec<usize>) {
        let mut places = vec![
            Place {
                at: start,
                wall: None,
            },
            Place {
                at: goal,
                wall: None,
            },
        ];
        let mut numbers = vec![usize::MAX; self.spots()];
        for y in 0..=self.height {
            for x in 0..=self.width {
                let at = [x, y];
                if at == start || at == goal {
                    continue;
                }
                if let wall @ Some(_) = self.corner(at) {
                    numbers[self.number(at)] = places.len();
                    places.push(Place { at, wall });
                }
            }
        }
        numbers[self.number(goal)] = 1;
        numbers[self.number(start)] = 0;
        (places, numbers)
    }

    /// Zeta\* with inverted scanning.
    fn zeta(&self, start: Spot, goal: Spot) -> Search {
        let (places, numbers) = self.places(start, goal);
        let mut found = Tree::new(places.len(), start, 0);
        let through =
            |place: usize| distance(start, places[place].at) + distance(places[place].at, goal);
        // The order in which the growing ellipse reaches the places. The start is the first one.
        let mut outside: Vec<(f64, usize)> = (1..places.len()).map(|p| (through(p), p)).collect();
        outside.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        let mut inside = vec![false; places.len()];
        let mut links = vec![Vec::new(); places.len()];
        let mut open = BinaryHeap::new();
        (inside[0], found.done[0]) = (true, true);
        let visit =
            |found: &mut Tree, open: &mut BinaryHeap<Soon<usize>>, from: usize, to: usize| {
                let walked = found.walked[from] + distance(places[from].at, places[to].at);
                let incoming = minus(places[from].at, found.from[from]);
                let outgoing = minus(places[to].at, places[from].at);
                if walked < found.walked[to]
                    && (from == 0 || tight(incoming, places[from].wall, outgoing))
                {
                    found.walked[to] = walked;
                    found.from[to] = places[from].at;
                    open.push(Soon {
                        key: walked + distance(places[to].at, goal),
                        item: to,
                    });
                }
            };
        loop {
            // Let the ellipse grow to the length of the best way that is still possible.
            let length = open
                .peek()
                .map_or(f64::INFINITY, |next: &Soon<usize>| next.key);
            if let Some(&(size, place)) = outside.last().filter(|next| next.0 <= length) {
                outside.pop();
                inside[place] = true;
                let lamp = places[place];
                found.steps.push(Step::Look { at: lamp.at, size });
                let limits = Limits {
                    ellipse: Ellipse::new([start, goal], size),
                    incoming: None,
                };
                let mut seen = Vec::new();
                self.light(lamp, &limits, &mut found.reads, |spot| {
                    let other = numbers[self.number(spot)];
                    if other != usize::MAX
                        && inside[other]
                        && slides(places[other].wall, minus(spot, lamp.at))
                    {
                        seen.push(other);
                    }
                });
                for other in seen {
                    if found.done[other] {
                        visit(&mut found, &mut open, other, place);
                    } else {
                        links[other].push(place);
                        links[place].push(other);
                    }
                }
                continue;
            }
            let Some(Soon { item: place, .. }) = open.pop() else {
                break;
            };
            if std::mem::replace(&mut found.done[place], true) {
                continue;
            }
            found.steps.push(Step::Reach {
                at: places[place].at,
                from: found.from[place],
            });
            if place == 1 {
                break;
            }
            for next in std::mem::take(&mut links[place]) {
                if !found.done[next] {
                    visit(&mut found, &mut open, place, next);
                }
            }
        }
        found.finish(start, goal, |spot| numbers[self.number(spot)])
    }

    /// An ellipse for each corner. It starts thin, and grows only if nothing better is left.
    fn nested(&self, start: Spot, goal: Spot) -> Search {
        /// How much longer than the straight line a way may be in the first ellipse, in cells.
        const FIRST: f64 = 1.0;
        /// How much this grows each time. Four times as much gives twice the area.
        const GROWTH: f64 = 4.0;
        #[derive(Clone, Copy)]
        enum Next {
            /// Go to a place.
            Reach(usize),
            /// Look around at a place that was reached, with this much more than the straight line.
            Look(usize, f64),
        }
        let (places, numbers) = self.places(start, goal);
        let mut found = Tree::new(places.len(), start, 0);
        found.done[0] = true;
        let mut open = BinaryHeap::from([Soon {
            key: distance(start, goal),
            item: Next::Look(0, FIRST),
        }]);
        while let Some(Soon { item, key }) = open.pop() {
            match item {
                Next::Reach(place) => {
                    if std::mem::replace(&mut found.done[place], true) {
                        continue;
                    }
                    found.steps.push(Step::Reach {
                        at: places[place].at,
                        from: found.from[place],
                    });
                    if place == 1 {
                        break;
                    }
                    open.push(Soon {
                        key,
                        item: Next::Look(place, FIRST),
                    });
                }
                Next::Look(place, more) => {
                    let lamp = places[place];
                    let size = distance(lamp.at, goal) + more;
                    found.steps.push(Step::Look { at: lamp.at, size });
                    let limits = Limits {
                        ellipse: Ellipse::new([lamp.at, goal], size),
                        incoming: (place != 0).then(|| minus(lamp.at, found.from[place])),
                    };
                    let mut reads = 0;
                    let cut = self.light(lamp, &limits, &mut reads, |spot| {
                        let next = numbers[self.number(spot)];
                        if next == usize::MAX
                            || found.done[next]
                            || !slides(places[next].wall, minus(spot, lamp.at))
                        {
                            return;
                        }
                        let walked = found.walked[place] + distance(lamp.at, spot);
                        if walked < found.walked[next] {
                            found.walked[next] = walked;
                            found.from[next] = lamp.at;
                            open.push(Soon {
                                key: walked + distance(spot, goal),
                                item: Next::Reach(next),
                            });
                        }
                    });
                    found.reads += reads;
                    // Every way over a place outside of the ellipse is at least this long.
                    if cut {
                        open.push(Soon {
                            key: found.walked[place] + size,
                            item: Next::Look(place, GROWTH * more),
                        });
                    }
                }
            }
        }
        found.finish(start, goal, |spot| numbers[self.number(spot)])
    }
}

/// The best way to each place so far.
struct Tree {
    walked: Vec<f64>,
    from: Vec<Spot>,
    done: Vec<bool>,
    steps: Vec<Step>,
    reads: usize,
}

impl Tree {
    fn new(places: usize, start: Spot, number: usize) -> Self {
        let mut walked = vec![f64::INFINITY; places];
        walked[number] = 0.0;
        Self {
            walked,
            from: vec![start; places],
            done: vec![false; places],
            steps: Vec::new(),
            reads: 0,
        }
    }

    /// Follows the way back from the goal, and leaves out places at which it does not turn.
    fn finish(self, start: Spot, goal: Spot, number: impl Fn(Spot) -> usize) -> Search {
        let length = self.walked[number(goal)];
        let mut way = Vec::new();
        if length.is_finite() {
            way.push(goal);
            let mut at = goal;
            while at != start {
                at = self.from[number(at)];
                if let [.., before, last] = way[..]
                    && cross(minus(last, before), minus(at, last)) == 0
                {
                    way.pop();
                }
                way.push(at);
            }
            way.reverse();
        }
        Search {
            way,
            length,
            steps: self.steps,
            reads: self.reads,
        }
    }
}
