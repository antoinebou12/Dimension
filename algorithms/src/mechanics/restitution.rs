//! Balls on a floor that is bouncy at some places and dull at others.
//!
//! When a ball hits the floor with the speed `v`, it leaves with the speed `e v`. This share `e` is
//! the coefficient of restitution of Isaac Newton. The energy of motion goes with the square of the
//! speed, so a ball that falls from the height `h` comes back up to `e² h`. Usually, a simulation has
//! one number `e` for each pair of materials. Here, the floor has a map of them, and the ball asks it
//! at the place that it hits.
//!
//! Between two hits, a ball flies along a parabola, and its formula also gives the moment of the
//! next hit. So a step goes from one event to the next and never computes a ball below the floor.
//! This way the energy only changes in the hits, whatever the length of the step is.
//!
//! Left out: the balls have no spin and there is neither friction nor air. In truth, `e` also gets a
//! bit smaller for fast hits. The walls and other balls give back all energy.
//!
//! Source: W. J. Stronge, *Impact Mechanics*, 2018.

/// The coefficient of restitution of each cell of a floor.
///
/// ```
/// use algorithms::mechanics::restitution::BounceMap;
///
/// let mut map = BounceMap::new([4.0, 2.0], [8, 4], |x, _| if x < 2.0 { 0.9 } else { 0.3 });
/// assert_eq!(map.at(1.0, 1.0), 0.9);
/// map.paint([1.0, 1.0], 0.4, 0.5);
/// assert_eq!((map.at(1.0, 1.0), map.at(3.0, 1.0)), (0.5, 0.3));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct BounceMap {
    size: [f64; 2],
    cells: [usize; 2],
    values: Vec<f64>,
}

impl BounceMap {
    /// A floor from the origin to `size`, in meters along X and Z. `value` gets the middle of each
    /// cell and gives its coefficient, which is kept between 0 and 1.
    ///
    /// # Panics
    ///
    /// If there is no cell, or if the floor has no area.
    #[must_use]
    pub fn new(size: [f64; 2], cells: [usize; 2], value: impl Fn(f64, f64) -> f64) -> Self {
        assert!(size.iter().all(|s| *s > 0.0), "a floor needs an area");
        assert!(cells.iter().all(|c| *c > 0), "a floor needs cells");
        let mut map = Self {
            size,
            cells,
            values: Vec::new(),
        };
        map.values = (0..cells[0] * cells[1])
            .map(|cell| map.middle(cell))
            .map(|[x, z]| value(x, z).clamp(0.0, 1.0))
            .collect();
        map
    }

    /// Meters along X and Z.
    #[must_use]
    pub const fn size(&self) -> [f64; 2] {
        self.size
    }

    /// Cells along X and Z.
    #[must_use]
    pub const fn cells(&self) -> [usize; 2] {
        self.cells
    }

    /// The coefficients of all cells, row by row along X.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    fn middle(&self, cell: usize) -> [f64; 2] {
        let place = [cell % self.cells[0], cell / self.cells[0]];
        [0, 1].map(|k| (place[k] as f64 + 0.5) / self.cells[k] as f64 * self.size[k])
    }

    /// The coefficient at a place. Outside of the floor, it is the one of the closest cell.
    #[must_use]
    pub fn at(&self, x: f64, z: f64) -> f64 {
        let [column, row] = [0, 1].map(|k| {
            let cell = [x, z][k] / self.size[k] * self.cells[k] as f64;
            (cell.max(0.0) as usize).min(self.cells[k] - 1)
        });
        self.values[row * self.cells[0] + column]
    }

    /// Changes all cells whose middle is not farther than `radius` from a place.
    pub fn paint(&mut self, [x, z]: [f64; 2], radius: f64, value: f64) {
        for cell in 0..self.values.len() {
            let [cx, cz] = self.middle(cell);
            if (cx - x).hypot(cz - z) <= radius {
                self.values[cell] = value.clamp(0.0, 1.0);
            }
        }
    }
}

/// A ball that has hit the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// When it happened, in seconds.
    pub time: f64,
    /// Where, along X and Z.
    pub place: [f64; 2],
    /// The coefficient of the floor there.
    pub restitution: f64,
    /// How high the ball can come after it, in meters above the place where it touches the floor.
    pub height: f64,
}

/// A ball in a [`Room`]. All balls have the same mass.
#[derive(Debug, Clone, PartialEq)]
pub struct Ball {
    /// Where its middle is, with Y up.
    pub place: [f64; 3],
    /// Meters per second.
    pub velocity: [f64; 3],
    /// Meters from its middle to its surface.
    pub radius: f64,
    /// All hits on the floor until now.
    pub hits: Vec<Hit>,
    /// Where its middle was at the top of each flight. The first one is the start.
    pub tops: Vec<[f64; 3]>,
    /// Whether it has stopped bouncing.
    pub rests: bool,
}

impl Ball {
    /// A ball at a place, and how fast it moves.
    #[must_use]
    pub fn new(place: [f64; 3], velocity: [f64; 3], radius: f64) -> Self {
        Self {
            place,
            velocity,
            radius,
            hits: Vec::new(),
            tops: vec![place],
            rests: false,
        }
    }

    /// How high it can still come without another hit: the energy of its motion up and down, divided
    /// by its weight.
    #[must_use]
    pub fn reach(&self, gravity: f64) -> f64 {
        self.place[1] - self.radius + self.velocity[1].powi(2) / (2.0 * gravity)
    }

    /// Goes along its parabola, and remembers the top if it comes by there.
    fn fly(&mut self, time: f64, gravity: f64) {
        let [vx, vy, vz] = self.velocity;
        let at = |t: f64| {
            let [x, y, z] = self.place;
            [x + t * vx, y + t * (vy - 0.5 * gravity * t), z + t * vz]
        };
        let top = vy / gravity;
        let highest = (vy > 0.0 && top <= time).then(|| at(top));
        self.place = at(time);
        self.velocity[1] -= gravity * time;
        self.tops.extend(highest);
    }
}

/// A ball that leaves the floor slower than this, in m/s, stays there. It would come less than a
/// hundredth of a millimeter high.
const SLOWEST: f64 = 0.01;

/// Meters that a ball needs between two walls. With less, it would hit them without end in one step.
const ROOM: f64 = 1e-6;

/// A room with walls and without a ceiling, a floor with a [`BounceMap`], and balls. A ball that has
/// no room between two walls does not move from one to the other.
///
/// ```
/// use algorithms::mechanics::restitution::{Ball, BounceMap, Room};
///
/// let mut room = Room::new(BounceMap::new([1.0, 1.0], [1, 1], |_, _| 0.8));
/// room.balls.push(Ball::new([0.5, 2.1, 0.5], [0.0; 3], 0.1));
/// room.step(1.5);
/// // It fell from 2 m and came back to 0.8² · 2 m.
/// assert!((room.balls[0].tops[1][1] - 0.1 - 1.28).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    /// The floor at the height 0. Its edges are the walls.
    pub floor: BounceMap,
    /// The balls.
    pub balls: Vec<Ball>,
    /// Meters per second squared, downward.
    pub gravity: f64,
    time: f64,
}

impl Room {
    /// An empty room with the gravity of the Earth.
    #[must_use]
    pub const fn new(floor: BounceMap) -> Self {
        Self {
            floor,
            balls: Vec::new(),
            gravity: 9.81,
            time: 0.0,
        }
    }

    /// Seconds since the start.
    #[must_use]
    pub const fn time(&self) -> f64 {
        self.time
    }

    /// Moves all balls by `time` seconds.
    ///
    /// The floor and the walls are exact for any step. Balls only notice each other at the end of a
    /// step, so it should be short if they can meet.
    pub fn step(&mut self, time: f64) {
        for i in 0..self.balls.len() {
            self.move_ball(i, time);
        }
        self.time += time;
        self.meet();
    }

    fn move_ball(&mut self, index: usize, time: f64) {
        let Self {
            floor,
            balls,
            gravity,
            time: start,
        } = self;
        let ball = &mut balls[index];
        for k in [0, 2] {
            if floor.size[k / 2] - 2.0 * ball.radius < ROOM {
                ball.velocity[k] = 0.0;
            }
        }
        let mut left = time;
        loop {
            // The next event: the floor, a wall, or the end of the step.
            let depth = (ball.place[1] - ball.radius).max(0.0);
            let fall = ball.velocity[1];
            let floor_in = if ball.rests {
                f64::INFINITY
            } else {
                (fall + (fall * fall + 2.0 * *gravity * depth).sqrt()) / *gravity
            };
            let wall_in = |k: usize| {
                let (x, v) = (ball.place[k], ball.velocity[k]);
                let end = if v > 0.0 {
                    floor.size[k / 2] - ball.radius
                } else {
                    ball.radius
                };
                if v == 0.0 {
                    f64::INFINITY
                } else {
                    ((end - x) / v).max(0.0)
                }
            };
            let walls = [wall_in(0), wall_in(2)];
            let next = floor_in.min(walls[0]).min(walls[1]);
            if ball.rests {
                let way = next.min(left);
                ball.place[0] += way * ball.velocity[0];
                ball.place[2] += way * ball.velocity[2];
            } else {
                ball.fly(next.min(left), *gravity);
            }
            if next >= left {
                return;
            }
            left -= next;
            for (k, wall) in [0, 2].into_iter().zip(walls) {
                if wall == next {
                    ball.velocity[k] = -ball.velocity[k];
                }
            }
            if floor_in == next {
                let place = [ball.place[0], ball.place[2]];
                let restitution = floor.at(place[0], place[1]);
                let speed = -restitution * ball.velocity[1];
                ball.rests = speed < SLOWEST;
                ball.place[1] = ball.radius;
                ball.velocity[1] = if ball.rests { 0.0 } else { speed };
                ball.hits.push(Hit {
                    time: *start + time - left,
                    place,
                    restitution,
                    height: ball.reach(*gravity),
                });
            }
        }
    }

    /// Balls that touch and come closer exchange their speeds along the line between them. This keeps
    /// both the momentum and the energy.
    fn meet(&mut self) {
        for i in 1..self.balls.len() {
            let (before, after) = self.balls.split_at_mut(i);
            let b = &mut after[0];
            for a in before {
                let gap = [0, 1, 2].map(|k| b.place[k] - a.place[k]);
                let distance = gap.iter().map(|g| g * g).sum::<f64>().sqrt();
                if distance >= a.radius + b.radius || distance == 0.0 {
                    continue;
                }
                let closing: f64 = (0..3)
                    .map(|k| (b.velocity[k] - a.velocity[k]) * gap[k] / distance)
                    .sum();
                if closing >= 0.0 {
                    continue;
                }
                for k in 0..3 {
                    let change = closing * gap[k] / distance;
                    a.velocity[k] += change;
                    b.velocity[k] -= change;
                }
                for ball in [&mut *a, &mut *b] {
                    ball.rests &= ball.velocity[1] == 0.0;
                }
            }
        }
    }

    /// Energy of all balls in joules for each kilogram of a ball: height and motion together.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let one = |ball: &Ball| {
            let motion: f64 = ball.velocity.iter().map(|v| v * v).sum();
            self.gravity * (ball.place[1] - ball.radius) + 0.5 * motion
        };
        self.balls.iter().map(one).sum()
    }
}

/// The heights `h`, `e² h`, `e⁴ h`, … of a ball on a floor that is the same everywhere.
///
/// ```
/// use algorithms::mechanics::restitution::heights;
///
/// assert_eq!(heights(4.0, 0.5, 4), [4.0, 1.0, 0.25, 0.0625]);
/// ```
#[must_use]
pub fn heights(first: f64, restitution: f64, count: usize) -> Vec<f64> {
    let share = restitution * restitution;
    std::iter::successors(Some(first), |h| Some(h * share))
        .take(count)
        .collect()
}

/// Seconds until a ball that starts at rest at `height` has stopped bouncing, for a coefficient below 1.
///
/// The ball hits the floor without end, but each flight is shorter than the one before, and all of
/// them together take a limited time.
#[must_use]
pub fn stops_after(height: f64, restitution: f64, gravity: f64) -> f64 {
    (2.0 * height / gravity).sqrt() * (1.0 + restitution) / (1.0 - restitution)
}
