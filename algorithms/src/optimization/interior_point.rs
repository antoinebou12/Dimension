//! Interior point method: walks to the best place of a region without touching its walls.
//!
//! The question is where in a region a cost is lowest. The region has straight or round walls, and
//! the best place is usually on a wall or in a corner. The simplex method walks from corner to
//! corner, see [`corner_walk`]. This method goes through the inside.
//!
//! A barrier keeps it there. Each wall adds `−weight · ln(room)` to the cost, and this number grows
//! without a limit where the room in front of the wall goes to 0. The lowest place of both together
//! has a distance to all walls. If the weight gets smaller, that place moves along a smooth line,
//! the central path, and ends at the best place of the region.
//!
//! [`InteriorPoint`] does not follow the path exactly. Each step is one jump of Newton's method
//! towards the place on the path for the present weight, and stops before the next wall. As soon as
//! the place is close to the path, the weight gets smaller. The method also learns a price for each
//! wall: how much lower the cost would get if the wall moved away a bit. Cost and prices together
//! tell how far the best place can still be away, the gap.
//!
//! Sources:
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2nd edition, 2006, chapter 14 for linear
//!   programs, and sections 19.1 to 19.6 for curved walls and barriers.
//! - S. Boyd and L. Vandenberghe, "Convex Optimization", 2004, section 11.7, for the check of the
//!   length of a step.
//!
//! [`corner_walk`]: super::corner_walk

use super::landscape::Local;
use super::newton::flat_place;

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn along<const N: usize>(a: &[f64; N], b: &[f64; N], part: f64) -> [f64; N] {
    std::array::from_fn(|i| a[i] + part * b[i])
}

/// A wall of a region. The region is on the side where the room is positive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wall<const N: usize> {
    /// Room is left while `out · x < limit`.
    Straight {
        /// The direction in which the wall stops you.
        out: [f64; N],
        /// Where it stops you.
        limit: f64,
    },
    /// Room is left inside of a circle or a ball.
    Round {
        /// Its middle.
        middle: [f64; N],
        /// Its radius.
        radius: f64,
    },
}

impl<const N: usize> Wall<N> {
    /// How much room is left in front of the wall, with slope and curvature.
    ///
    /// Close to a round wall, this is about the distance. The same is true for a straight wall if
    /// `out` has the length 1.
    #[must_use]
    pub fn room(&self, place: &[f64; N]) -> Local<N> {
        match self {
            Self::Straight { out, limit } => Local {
                value: limit - dot(out, place),
                slope: out.map(|o| -o),
                curvature: [[0.0; N]; N],
            },
            Self::Round { middle, radius } => {
                let away = along(place, middle, -1.0);
                let mut curvature = [[0.0; N]; N];
                for (i, row) in curvature.iter_mut().enumerate() {
                    row[i] = -1.0 / radius;
                }
                Local {
                    value: 0.5 * (radius - dot(&away, &away) / radius),
                    slope: away.map(|a| -a / radius),
                    curvature,
                }
            }
        }
    }

    /// Length of the way along `way` until the wall, as a part of `way`.
    #[must_use]
    pub fn distance(&self, place: &[f64; N], way: &[f64; N]) -> f64 {
        self.until(place, way, 0.0)
    }

    /// As [`Self::distance`], but until only this part of the present room is left.
    fn until(&self, place: &[f64; N], way: &[f64; N], left: f64) -> f64 {
        let room = self.room(place);
        // Along a line, the room is a parabola: value + slope · t − bend · t².
        let (slope, value) = (dot(&room.slope, way), (1.0 - left) * room.value);
        let bend = match self {
            Self::Straight { .. } => 0.0,
            Self::Round { radius, .. } => 0.5 * dot(way, way) / radius,
        };
        if bend == 0.0 {
            return if slope < 0.0 {
                -value / slope
            } else {
                f64::INFINITY
            };
        }
        let root = (slope * slope + 4.0 * bend * value).sqrt();
        if slope > 0.0 {
            (slope + root) / (2.0 * bend)
        } else {
            2.0 * value / (root - slope)
        }
    }
}

/// A question: where in the region between the walls is `cost · x` lowest?
#[derive(Debug, Clone, PartialEq)]
pub struct Program<const N: usize> {
    /// How much the cost grows along each axis.
    pub cost: [f64; N],
    /// The walls. All of them count at the same time.
    pub walls: Vec<Wall<N>>,
}

impl<const N: usize> Program<N> {
    /// The cost of a place.
    #[must_use]
    pub fn cost_at(&self, place: &[f64; N]) -> f64 {
        dot(&self.cost, place)
    }

    /// Whether a place is inside and does not touch a wall.
    #[must_use]
    pub fn is_inside(&self, place: &[f64; N]) -> bool {
        self.walls.iter().all(|wall| wall.room(place).value > 0.0)
    }

    /// From a place inside along `way` until the first wall, as a part of `way`.
    #[must_use]
    pub fn first_wall(&self, place: &[f64; N], way: &[f64; N]) -> f64 {
        let walls = self.walls.iter();
        walls.fold(f64::INFINITY, |m, wall| m.min(wall.distance(place, way)))
    }

    /// The cost together with the barrier: `cost · x − weight · Σ ln(room)`.
    ///
    /// Outside of the region, the height is infinite.
    #[must_use]
    pub fn barrier(&self, place: &[f64; N], weight: f64) -> Local<N> {
        let mut sum = Local {
            value: self.cost_at(place),
            slope: self.cost,
            curvature: [[0.0; N]; N],
        };
        for wall in &self.walls {
            let room = wall.room(place);
            if room.value.is_nan() || room.value <= 0.0 {
                sum.value = f64::INFINITY;
                return sum;
            }
            sum.value -= weight * room.value.ln();
            let push = weight / room.value;
            for i in 0..N {
                sum.slope[i] -= push * room.slope[i];
                for j in 0..N {
                    let both = room.slope[i] * room.slope[j] / room.value;
                    sum.curvature[i][j] += push * (both - room.curvature[i][j]);
                }
            }
        }
        sum
    }

    /// The place on the central path for a weight: where cost and barrier together are lowest.
    ///
    /// `start` has to be inside of the region. A start close to the path makes it fast.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::interior_point::{Program, Wall};
    ///
    /// // The numbers from 0 to 1, where a small number is cheap.
    /// let walls = vec![
    ///     Wall::Straight { out: [-1.0], limit: 0.0 },
    ///     Wall::Straight { out: [1.0], limit: 1.0 },
    /// ];
    /// let program = Program { cost: [1.0], walls };
    /// // With a weight, the best place is where 1 = weight / x − weight / (1 − x).
    /// let [x] = program.center([0.5], 0.1);
    /// assert!((0.1 / x - 0.1 / (1.0 - x) - 1.0).abs() < 1e-9);
    /// ```
    #[must_use]
    pub fn center(&self, start: [f64; N], weight: f64) -> [f64; N] {
        let mut place = start;
        for _ in 0..200 {
            let at = self.barrier(&place, weight);
            // The barrier is a bowl everywhere, so Newton's method needs no added curvature.
            let Some(jump) = flat_place(at.slope, at.curvature) else {
                break;
            };
            let Some(part) = self.part_that_falls(&place, &at, &jump, weight) else {
                break;
            };
            place = along(&place, &jump, part);
            // The digits double with each jump, so this one was the last that matters.
            if part == 1.0 && -dot(&at.slope, &jump) < 1e-12 * weight {
                break;
            }
        }
        place
    }

    /// The part of a jump that keeps some room in front of each wall and really goes down.
    fn part_that_falls(
        &self,
        place: &[f64; N],
        at: &Local<N>,
        jump: &[f64; N],
        weight: f64,
    ) -> Option<f64> {
        let promised = dot(&at.slope, jump);
        if promised.is_nan() || promised >= 0.0 {
            return None;
        }
        // Close to the lowest place, the change of the height drowns in rounding.
        let highest = at.value + 1e-14 * at.value.abs();
        let walls = self.walls.iter();
        let walls = walls.map(|wall| wall.until(place, jump, 1.0 - CLOSE));
        let mut part = walls.fold(1.0, f64::min);
        for _ in 0..60 {
            let height = self.barrier(&along(place, jump, part), weight).value;
            if height <= highest + 1e-4 * part * promised {
                return Some(part);
            }
            part *= 0.5;
        }
        None
    }
}

/// A jump stops when this part of the room in front of a wall is used up.
const CLOSE: f64 = 0.99;

/// What one step did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step<const N: usize> {
    /// The weight of the barrier that the step aimed at.
    pub weight: f64,
    /// The whole jump.
    pub jump: [f64; N],
    /// The part of the jump that was taken, so that no wall is touched.
    pub part: f64,
}

/// The walk through the inside of a region.
///
/// # Examples
/// ```
/// use algorithms::optimization::interior_point::{InteriorPoint, Program, Wall};
///
/// // As much x + y as possible in a square with the corner (1, 1).
/// let walls = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
/// let walls = walls.map(|out| Wall::Straight { out, limit: if out[0] + out[1] > 0.0 { 1.0 } else { 0.0 } });
/// let program = Program { cost: [-1.0, -1.0], walls: walls.to_vec() };
/// let mut walk = InteriorPoint::new(&program, [0.2, 0.6], 1.0).unwrap();
/// while walk.gap() > 1e-9 {
///     walk.step(0.1).unwrap();
/// }
/// assert!((walk.place()[0] - 1.0).abs() < 1e-8 && (walk.place()[1] - 1.0).abs() < 1e-8);
/// ```
#[derive(Debug, Clone)]
pub struct InteriorPoint<'a, const N: usize> {
    program: &'a Program<N>,
    place: [f64; N],
    prices: Vec<f64>,
    weight: f64,
}

impl<'a, const N: usize> InteriorPoint<'a, N> {
    /// Starts at a place inside of the region, with prices that fit to this weight.
    ///
    /// `None` if the place is not inside, or if there is no wall.
    #[must_use]
    pub fn new(program: &'a Program<N>, place: [f64; N], weight: f64) -> Option<Self> {
        if !program.is_inside(&place) || program.walls.is_empty() {
            return None;
        }
        let rooms = program.walls.iter().map(|wall| wall.room(&place).value);
        Some(Self {
            program,
            place,
            prices: rooms.map(|room| weight / room).collect(),
            weight,
        })
    }

    /// Where the walk is.
    #[must_use]
    pub fn place(&self) -> [f64; N] {
        self.place
    }

    /// The price of each wall: how much lower the cost would get for each bit of room more.
    #[must_use]
    pub fn prices(&self) -> &[f64] {
        &self.prices
    }

    /// The sum of price times room over all walls.
    ///
    /// Once the prices balance the cost, the cost is at most this much above the lowest one.
    #[must_use]
    pub fn gap(&self) -> f64 {
        let rooms = self.program.walls.iter().zip(&self.prices);
        rooms
            .map(|(wall, price)| price * wall.room(&self.place).value)
            .sum()
    }

    /// The present weight of the barrier.
    #[must_use]
    pub fn weight(&self) -> f64 {
        self.weight
    }

    /// How far the walk is away from the central path at its weight: the forces of the walls do not
    /// balance the cost, and price times room is not the weight.
    fn miss(&self) -> f64 {
        let mut force = self.program.cost;
        let mut sum = 0.0;
        for (wall, price) in self.program.walls.iter().zip(&self.prices) {
            let room = wall.room(&self.place);
            force = along(&force, &room.slope, -price);
            sum += (price * room.value - self.weight).powi(2);
        }
        (sum + dot(&force, &force)).sqrt()
    }

    /// One jump towards the central path.
    ///
    /// If the walk is close to the path already, only this part of the weight stays, and the jump
    /// goes to the place for the smaller weight. Otherwise the weight does not change. Without this
    /// rule, the walk can get stuck at a round wall.
    ///
    /// `None` if rounding leaves nothing to improve. That happens earlier, at a gap of about 1e-7, if
    /// not one place but a whole edge is best.
    pub fn step(&mut self, part_of_weight: f64) -> Option<Step<N>> {
        if self.miss() <= self.weight {
            self.weight *= part_of_weight;
        }
        let weight = self.weight;
        // Newton's method for the place and all prices at once. The prices can be removed from the
        // equations, and what is left looks like the barrier with a different curvature.
        let at = self.program.barrier(&self.place, weight);
        let walls = self.program.walls.iter();
        let rooms: Vec<Local<N>> = walls.map(|wall| wall.room(&self.place)).collect();
        let mut bowl = [[0.0; N]; N];
        for (room, price) in rooms.iter().zip(&self.prices) {
            for (i, row) in bowl.iter_mut().enumerate() {
                for (j, bend) in row.iter_mut().enumerate() {
                    let both = room.slope[i] * room.slope[j] / room.value;
                    *bend += price * (both - room.curvature[i][j]);
                }
            }
        }
        let jump = flat_place(at.slope, bowl)?;
        let part = self
            .program
            .part_that_falls(&self.place, &at, &jump, weight)?;
        self.follow(&rooms, &jump);
        self.place = along(&self.place, &jump, part);
        Some(Step { weight, jump, part })
    }

    /// Moves the prices as the jump of the place demands, and keeps them above 0.
    fn follow(&mut self, rooms: &[Local<N>], jump: &[f64; N]) {
        let change = |(room, price): (&Local<N>, &f64)| {
            (self.weight - price * dot(&room.slope, jump)) / room.value - price
        };
        let changes: Vec<f64> = rooms.iter().zip(&self.prices).map(change).collect();
        let part = self
            .prices
            .iter()
            .zip(&changes)
            .filter(|(_, change)| **change < 0.0)
            .fold(1.0, |m: f64, (price, change)| {
                m.min(-CLOSE * price / change)
            });
        for (price, change) in self.prices.iter_mut().zip(&changes) {
            *price += part * change;
        }
    }
}
