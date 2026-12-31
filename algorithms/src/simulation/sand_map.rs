//! Sand as a map of heights: it gives way, piles up, and slides where it is too steep.
//!
//! There are three rules. Between two neighbors, sand slides down when the slope is steeper than the
//! angle where it starts, and it stops at the slightly flatter angle of rest. A thing that is pressed
//! into the sand pushes it aside, column by column, to the nearest place that is free. And sand carries
//! a thing like a liquid that is many times as heavy. No rule makes or loses sand. One round over n
//! columns costs O(n).
//!
//! Simplified: each place has one height, so there are no caves and nothing gets covered. Slopes are only
//! checked in 8 directions, so a heap has 8 sides. Pressed sand does not get denser.
//!
//! Li, Moshell, *Modeling soil: realtime dynamic models for soil slippage and manipulation*, 1993.
//! Sumner, O'Brien, Hodgins, *Animating Sand, Mud, and Snow*, 1999. Kang et al., *Archimedes' law
//! explains penetration of solids into granular media*, 2018.

use crate::robots::pose::{add, cross, dot, scaled};
use std::f64::consts::{FRAC_PI_4, PI, SQRT_2, TAU};

/// Weight of one cubic meter of dry sand with its gaps, in kilograms.
pub const DENSITY: f64 = 1600.0;
const GRAVITY: f64 = 9.81;
/// Closer to a thing than this counts as touching it, in meters.
const TOUCH: f64 = 1e-6;
/// Bars on the tire of a wheel.
pub const BARS: f64 = 12.0;
/// Half of the 8 directions to a neighbor, with the distance in columns.
const WAYS: [([isize; 2], f64); 4] = [
    ([1, 0], 1.0),
    ([0, 1], 1.0),
    ([1, 1], SQRT_2),
    ([1, -1], SQRT_2),
];

/// How many times more sand carries than a liquid of the same weight, for an angle of rest in degrees:
/// e^(π tan φ) · tan²(45° + φ/2) (Prandtl 1920, Reissner 1924).
#[must_use]
pub fn bearing(angle: f64) -> f64 {
    let angle = angle.to_radians();
    (PI * angle.tan()).exp() * (FRAC_PI_4 + 0.5 * angle).tan().powi(2)
}

/// What presses into the sand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A ball.
    Ball {
        /// Its radius in meters.
        radius: f64,
    },
    /// An upright wheel with bars on its tire.
    Wheel {
        /// Its radius in meters.
        radius: f64,
        /// Its width in meters.
        width: f64,
        /// Where it rolls to: an angle from the x axis toward the z axis, in radians.
        heading: f64,
        /// How far it has turned, in radians.
        turn: f64,
    },
    /// The flat sole of a boot with bars across. Its place is the lower side of the sole.
    Sole {
        /// From the heel to the toes in meters.
        length: f64,
        /// Across the widest part in meters.
        width: f64,
        /// Where the toes point to, like the heading of a wheel.
        heading: f64,
    },
}

/// Half of the width of a sole compared to its length and width of 1, from the heel at -0.5 to the
/// toes at 0.5: a circle for the heel, a larger one for the ball of the foot, and a narrow part
/// between them.
#[must_use]
pub fn sole(along: f64) -> f64 {
    let round = |middle: f64, reach: f64, half: f64| {
        let t = (along - middle) / reach;
        half * (1.0 - t * t).max(0.0).sqrt()
    };
    let heel = round(-0.3, 0.2, 0.36);
    let front = round(0.18, 0.32, 0.5);
    let waist = if (-0.3..=0.18).contains(&along) {
        0.31
    } else {
        0.0
    };
    heel.max(front).max(waist)
}

impl Shape {
    /// Half of its size.
    pub(super) const fn radius(&self) -> f64 {
        match *self {
            Self::Ball { radius } | Self::Wheel { radius, .. } => radius,
            Self::Sole { length, .. } => 0.5 * length,
        }
    }

    /// How far its lower side is below its middle at some way in x and z, and how this changes along
    /// both. `None` beside it.
    fn below(&self, x: f64, z: f64) -> Option<(f64, [f64; 2])> {
        match *self {
            Self::Ball { radius } => {
                let deep = (radius * radius - x * x - z * z).sqrt();
                (deep > 0.0).then_some((deep, [-x / deep, -z / deep]))
            }
            Self::Wheel {
                radius,
                width,
                heading,
                turn,
            } => {
                let (sine, cosine) = heading.sin_cos();
                let (along, across) = (x * cosine + z * sine, z * cosine - x * sine);
                if across.abs() > 0.5 * width || along.abs() >= radius {
                    return None;
                }
                // Bars, 6 % higher than the gaps between them. They stand still where they touch the ground.
                let bar = ((along / radius).asin() + turn) * BARS / TAU;
                let radius = if bar.rem_euclid(1.0) < 0.5 {
                    radius
                } else {
                    0.94 * radius
                };
                let deep = (radius * radius - along * along).sqrt();
                (deep > 0.0).then_some((deep, [-along / deep * cosine, -along / deep * sine]))
            }
            Self::Sole {
                length,
                width,
                heading,
            } => {
                let (sine, cosine) = heading.sin_cos();
                let along = (x * cosine + z * sine) / length;
                let across = (z * cosine - x * sine) / width;
                // Bars that are 2.5 mm higher than the gaps, except below the arch of the foot.
                let arch = (-0.12..0.0).contains(&along);
                let gap = arch || (along * length / 0.012).rem_euclid(1.0) > 0.5;
                let up = if gap { -0.0025 } else { 0.0 };
                (across.abs() < sole(along)).then_some((up, [0.0; 2]))
            }
        }
    }
}

/// A box of sand with one height for each square column.
///
/// ```
/// use algorithms::simulation::sand_map::SandMap;
///
/// let mut sand = SandMap::new(64, 64, 0.005, 0.02);
/// let before = sand.volume();
/// sand.pour([0.16, 0.16], 0.01, 1e-4);
/// sand.settle(5000);
/// assert!(sand.steepest() <= sand.angles()[1]);
/// assert!((sand.volume() - before - 1e-4).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SandMap {
    pub(super) columns: usize,
    pub(super) rows: usize,
    pub(super) spacing: f64,
    pub(super) heights: Vec<f64>,
    /// Where sand stops and where it starts to slide, in degrees and as the tangent.
    angles: [f64; 2],
    pub(super) slopes: [f64; 2],
    /// Pressure in pascals that carries a thing for each meter below the surface.
    pub(super) carries: f64,
    /// If it flows back over a thing that is deep enough.
    pub(super) closes: bool,
    /// The height around the thing that is pressed in.
    level: f64,
    /// Volume of the part of a ball that the ground closed over.
    pub(super) sunk: f64,
    /// Where something has changed: the first and the last column and row.
    busy: Option<[usize; 4]>,
    rounds: usize,
    /// The columns below the thing that is pressed in, and how far away the next free one is.
    pub(super) covered: Vec<usize>,
    pub(super) rings: Vec<u8>,
}

impl SandMap {
    /// Flat sand of a depth. `spacing` is the width of a column. All lengths are in meters.
    ///
    /// # Panics
    ///
    /// If there is no column.
    #[must_use]
    pub fn new(columns: usize, rows: usize, spacing: f64, depth: f64) -> Self {
        assert!(columns > 0 && rows > 0, "sand needs a place");
        let mut new = Self {
            columns,
            rows,
            spacing,
            heights: vec![depth; columns * rows],
            angles: [0.0; 2],
            slopes: [0.0; 2],
            carries: 0.0,
            closes: false,
            level: f64::NEG_INFINITY,
            sunk: 0.0,
            busy: None,
            rounds: 0,
            covered: Vec::new(),
            rings: vec![0; columns * rows],
        };
        new.set_angle(32.0);
        new
    }

    /// Sets the angle of rest in degrees. Sand at rest starts to slide when it is 2 degrees steeper.
    pub fn set_angle(&mut self, rest: f64) {
        self.angles = [rest, rest + 2.0];
        // A bit less than the angle, so that rounding never leaves anything above it.
        self.slopes = self.angles.map(|a| a.to_radians().tan() * (1.0 - 1e-9));
        self.carries = bearing(rest) * DENSITY * GRAVITY;
        self.busy = Some([0, self.columns - 1, 0, self.rows - 1]);
    }

    /// The angles in degrees where sliding sand stops, and where sand at rest starts to slide.
    #[must_use]
    pub fn angles(&self) -> [f64; 2] {
        self.angles
    }

    /// All heights in meters, row by row.
    #[must_use]
    pub fn heights(&self) -> &[f64] {
        &self.heights
    }

    /// All sand in cubic meters.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.heights.iter().sum::<f64>() * self.spacing * self.spacing
    }

    /// The angle in degrees from a column down to its lowest free neighbor, for each column.
    #[must_use]
    pub fn steepness(&self) -> Vec<f64> {
        let mut found = vec![0.0; self.heights.len()];
        for k in 0..found.len() {
            for (way, far) in WAYS {
                if let Some(other) = self.neighbor(k, way) {
                    let slope = (self.heights[k] - self.heights[other]) / (far * self.spacing);
                    let (upper, lower) = if slope > 0.0 { (k, other) } else { (other, k) };
                    if self.rings[lower] == 0 {
                        found[upper] = f64::max(found[upper], slope.abs());
                    }
                }
            }
        }
        found
            .iter()
            .map(|slope| slope.atan().to_degrees())
            .collect()
    }

    /// The steepest slope in degrees.
    #[must_use]
    pub fn steepest(&self) -> f64 {
        self.steepness().into_iter().fold(0.0, f64::max)
    }

    fn neighbor(&self, k: usize, way: [isize; 2]) -> Option<usize> {
        self.beside(k % self.columns, k / self.columns, way)
    }

    #[inline]
    fn beside(&self, i: usize, j: usize, [x, z]: [isize; 2]) -> Option<usize> {
        let (i, j) = (i.checked_add_signed(x)?, j.checked_add_signed(z)?);
        (i < self.columns && j < self.rows).then_some(j * self.columns + i)
    }

    /// The neighbors of a column that are in a ring.
    fn near(&self, k: usize, ring: u8) -> impl Iterator<Item = usize> + '_ {
        around()
            .filter_map(move |way| self.neighbor(k, way))
            .filter(move |&other| self.rings[other] == ring)
    }

    fn touch(&mut self, k: usize) {
        let (i, j) = (k % self.columns, k / self.columns);
        let [a, b, c, d] = self.busy.unwrap_or([i, i, j, j]);
        self.busy = Some([a.min(i), b.max(i), c.min(j), d.max(j)]);
    }

    /// One round over all pairs of neighbors: where it is too steep, sand slides until both are at the
    /// angle of rest, but not below a thing that is pressed in. Returns the volume that has moved.
    pub fn slide(&mut self) -> f64 {
        let Some([a, b, c, d]) = self.busy.take() else {
            return 0.0;
        };
        let [first, last] = [a.saturating_sub(1), (b + 1).min(self.columns - 1)];
        let [top, bottom] = [c.saturating_sub(1), (d + 1).min(self.rows - 1)];
        let (width, height) = (last - first + 1, bottom - top + 1);
        // Another corner first in each round, so that sand does not prefer a direction.
        let turned = self.rounds;
        self.rounds += 1;
        let [stop, start] = self.slopes.map(|s| s * self.spacing);
        let mut moved = 0.0;
        for row in 0..height {
            let j = if turned & 2 == 0 {
                top + row
            } else {
                bottom - row
            };
            for column in 0..width {
                let i = if turned & 1 == 0 {
                    first + column
                } else {
                    last - column
                };
                let k = j * self.columns + i;
                for (way, far) in WAYS {
                    let Some(other) = self.beside(i, j, way) else {
                        continue;
                    };
                    let step = self.heights[k] - self.heights[other];
                    let lower = if step > 0.0 { other } else { k };
                    if step.abs() > start * far && self.rings[lower] == 0 {
                        let part = 0.5 * (step.abs() - stop * far);
                        let part = part.copysign(step);
                        self.heights[k] -= part;
                        self.heights[other] += part;
                        moved += part.abs();
                        self.touch(k);
                        self.touch(other);
                    }
                }
            }
        }
        moved * self.spacing * self.spacing
    }

    /// Slides until nothing is too steep, for at most `rounds` rounds. Returns how many it took.
    pub fn settle(&mut self, rounds: usize) -> usize {
        (0..rounds).find(|_| self.slide() <= 0.0).unwrap_or(rounds)
    }

    /// Lets a volume of sand fall into a circle.
    pub fn pour(&mut self, [x, z]: [f64; 2], radius: f64, volume: f64) {
        let share = |k: usize| {
            let far = (self.middle(k)[0] - x).hypot(self.middle(k)[1] - z) / radius;
            (1.0 - far * far).max(0.0)
        };
        let shares: Vec<_> = (0..self.heights.len()).map(share).collect();
        let all = shares.iter().sum::<f64>() * self.spacing * self.spacing;
        if all <= 0.0 {
            return;
        }
        for (k, share) in shares.into_iter().enumerate().filter(|(_, s)| *s > 0.0) {
            self.heights[k] += share * volume / all;
            self.touch(k);
        }
    }

    /// Makes the sand flat.
    pub fn smooth(&mut self) {
        let mean = self.heights.iter().sum::<f64>() / self.heights.len() as f64;
        self.heights.fill(mean);
    }

    /// The x and z of a column.
    fn middle(&self, k: usize) -> [f64; 2] {
        [k % self.columns, k / self.columns].map(|i| (i as f64 + 0.5) * self.spacing)
    }

    /// The columns below a shape and the height of its lower side there.
    fn under(&self, shape: &Shape, [x, y, z]: [f64; 3]) -> Vec<(usize, f64, [f64; 2])> {
        let reach = shape.radius().hypot(match *shape {
            Shape::Ball { .. } => 0.0,
            Shape::Wheel { width, .. } | Shape::Sole { width, .. } => 0.5 * width,
        });
        let range = |at: f64, end: usize| {
            let from = ((at - reach) / self.spacing).max(0.0) as usize;
            from.min(end)..(((at + reach) / self.spacing).max(0.0) as usize + 1).min(end)
        };
        let mut found = Vec::new();
        for j in range(z, self.rows) {
            for i in range(x, self.columns) {
                let k = j * self.columns + i;
                let [own_x, own_z] = self.middle(k);
                if let Some((deep, slope)) = shape.below(own_x - x, own_z - z) {
                    // The slope of the lower side is the other way around.
                    found.push((k, y - deep, slope.map(|s| -s)));
                }
            }
        }
        found
    }

    /// Presses a shape into the sand, which moves aside. Returns the force that the sand can bear before
    /// it gives way further, in newtons: like a liquid that is [`bearing`] times as heavy as sand.
    ///
    /// The shape stays there and holds the sand beside it, until the next call or [`SandMap::release`].
    pub fn press(&mut self, shape: &Shape, place: [f64; 3]) -> [f64; 3] {
        self.release();
        let mut inside = self.under(shape, place);
        let swims = self.closes && matches!(shape, Shape::Ball { .. });
        // A liquid follows a ball that goes up a little.
        let touch = if swims { 0.5 * self.spacing } else { TOUCH };
        inside.retain(|&(k, low, _)| self.heights[k] > low - touch);
        self.sunk = 0.0;
        if swims {
            let below: Vec<_> = inside
                .extract_if(.., |&mut (_, low, _)| 2.0 * place[1] - low <= self.level)
                .collect();
            let high: f64 = below
                .iter()
                .map(|&(_, low, _)| 2.0 * (place[1] - low))
                .sum();
            self.sunk = high * self.spacing * self.spacing;
            if inside.is_empty() && !below.is_empty() {
                let heights = below.iter().map(|&(k, ..)| self.heights[k]);
                self.level = heights.sum::<f64>() / below.len() as f64;
                return [0.0; 3];
            }
        }
        if inside.is_empty() {
            self.level = f64::NEG_INFINITY;
            return [0.0; 3];
        }
        for &(k, ..) in &inside {
            self.rings[k] = u8::MAX;
        }
        // Rings from the border of the shape to its middle, and the free columns around it.
        let mut rim: Vec<usize> = Vec::new();
        let mut order: Vec<Vec<usize>> = Vec::new();
        let mut left: Vec<usize> = (0..inside.len()).collect();
        loop {
            let ring = order.len() as u8;
            let next: Vec<_>;
            (next, left) = left
                .into_iter()
                .partition(|&n| self.near(inside[n].0, ring).next().is_some());
            if ring == 0 {
                rim.extend(next.iter().flat_map(|&n| self.near(inside[n].0, 0)));
            }
            if next.is_empty() {
                break;
            }
            for &n in &next {
                self.rings[inside[n].0] = ring + 1;
            }
            order.push(next);
        }
        rim.sort_unstable();
        rim.dedup();
        let force = self.support(&inside, &rim, place);

        for &n in order.iter().rev().flatten() {
            let (k, bottom, _) = inside[n];
            let extra = self.heights[k] - bottom.max(0.0);
            if extra <= 0.0 {
                continue;
            }
            let out: Vec<_> = self.near(k, self.rings[k] - 1).collect();
            for &other in &out {
                self.heights[other] += extra / out.len() as f64;
            }
            self.heights[k] -= extra;
            self.touch(k);
        }
        for &k in &rim {
            self.touch(k);
        }
        self.covered.extend(inside.iter().map(|&(k, ..)| k));
        force
    }

    /// The height around the thing that is pressed in, or minus infinity without one.
    pub(super) const fn level(&self) -> f64 {
        self.level
    }

    /// Takes the thing away that was pressed in.
    pub fn release(&mut self) {
        for k in std::mem::take(&mut self.covered) {
            self.rings[k] = 0;
            self.touch(k);
        }
    }

    /// The pressure below a thing grows with the depth below the sand around it.
    fn support(
        &mut self,
        inside: &[(usize, f64, [f64; 2])],
        rim: &[usize],
        at: [f64; 3],
    ) -> [f64; 3] {
        if rim.is_empty() {
            return [0.0; 3];
        }
        let from = |k: usize| [self.middle(k)[0] - at[0], self.middle(k)[1] - at[2]];
        let level = rim.iter().map(|&k| self.heights[k]).sum::<f64>() / rim.len() as f64;
        // The sand around may be a slope: height = level + tilt · way.
        let mut tilt = [0.0; 2];
        for (axis, tilt) in tilt.iter_mut().enumerate() {
            let squares: f64 = rim.iter().map(|&k| from(k)[axis].powi(2)).sum();
            let product: f64 = rim
                .iter()
                .map(|&k| from(k)[axis] * (self.heights[k] - level))
                .sum();
            *tilt = if squares > 0.0 {
                product / squares
            } else {
                0.0
            };
        }
        let heavy = self.carries * self.spacing * self.spacing;
        let mut force = [0.0; 3];
        for &(k, bottom, [slope_x, slope_z]) in inside {
            let [x, z] = from(k);
            let push = heavy * (level + tilt[0] * x + tilt[1] * z - bottom).max(0.0);
            force = add(force, [-slope_x * push, push, -slope_z * push]);
        }
        self.level = level;
        force
    }

    /// Draws a line with a row of round tips, `gap` apart, across the way.
    pub fn rake(&mut self, from: [f64; 2], to: [f64; 2], rake: &Rake) {
        self.draw(from, to, rake, |sand| {
            sand.slide();
        });
    }

    /// Draws a line, and calls `after` for each short piece of it.
    pub(super) fn draw(
        &mut self,
        from: [f64; 2],
        to: [f64; 2],
        rake: &Rake,
        after: impl Fn(&mut Self),
    ) {
        let Rake {
            tip,
            height,
            count,
            gap,
        } = *rake;
        let way = [to[0] - from[0], to[1] - from[1]];
        let long = way[0].hypot(way[1]);
        if long <= 0.0 {
            return;
        }
        let steps = (long / (0.5 * self.spacing)).ceil() as usize;
        for step in 1..=steps {
            let share = step as f64 / steps as f64;
            for tine in 0..count {
                let off = (tine as f64 - 0.5 * (count - 1) as f64) * gap / long;
                let x = from[0] + share * way[0] - off * way[1];
                let z = from[1] + share * way[1] + off * way[0];
                self.press(&Shape::Ball { radius: tip }, [x, height + tip, z]);
            }
            after(self);
        }
        self.release();
    }
}

/// A row of round tips. One tip is a finger. All lengths are in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rake {
    /// The radius of a tip.
    pub tip: f64,
    /// The height of the lower ends of the tips.
    pub height: f64,
    /// How many tips there are.
    pub count: usize,
    /// From one tip to the next.
    pub gap: f64,
}

/// How the ground holds what moves on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Grip {
    /// Friction for each newton that presses.
    pub friction: f64,
    /// Newtons of friction without any pressure.
    pub stick: f64,
    /// Newtons for each meter per second into the ground.
    pub drag: f64,
}

impl Grip {
    const fn dry(friction: f64) -> Self {
        Self {
            friction,
            stick: 0.0,
            drag: 0.0,
        }
    }
}

/// What is left of a speed after a push and a drag for a moment. It never turns around.
pub(super) fn slowed(speed: f64, push: f64, drag: f64, mass: f64) -> f64 {
    ((mass * speed - push) / (mass + drag)).max(0.0)
}

/// The ways to all 8 neighbors.
fn around() -> impl Iterator<Item = [isize; 2]> {
    WAYS.into_iter().flat_map(|([x, z], _)| [[x, z], [-x, -z]])
}

/// A ball that rolls freely, or a wheel that [`Roller::drive`] moves, with its weight on the sand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Roller {
    /// Its shape.
    pub shape: Shape,
    /// In kilograms.
    pub mass: f64,
    /// Its middle.
    pub place: [f64; 3],
    /// In m/s. A wheel keeps the part along the ground.
    pub velocity: [f64; 3],
    /// Axis times radians per second.
    pub spin: [f64; 3],
}

impl Roller {
    /// A ball at rest, for the density of its material in kg/m³.
    #[must_use]
    pub fn ball(place: [f64; 3], radius: f64, density: f64) -> Self {
        Self {
            shape: Shape::Ball { radius },
            mass: 4.0 / 3.0 * PI * radius.powi(3) * density,
            place,
            velocity: [0.0; 3],
            spin: [0.0; 3],
        }
    }

    /// An upright wheel at rest.
    #[must_use]
    pub fn wheel(place: [f64; 3], radius: f64, width: f64, mass: f64) -> Self {
        Self {
            shape: Shape::Wheel {
                radius,
                width,
                heading: 0.0,
                turn: 0.0,
            },
            mass,
            ..Self::ball(place, radius, 0.0)
        }
    }

    /// Steers a wheel toward a place on the ground and sets its speed in m/s. It turns at most as
    /// tightly as a circle with three times its radius.
    pub fn drive(&mut self, [x, z]: [f64; 2], speed: f64, time: f64) {
        let Shape::Wheel {
            radius, heading, ..
        } = &mut self.shape
        else {
            return;
        };
        let way = (z - self.place[2]).atan2(x - self.place[0]);
        let off = (way - *heading + PI).rem_euclid(TAU) - PI;
        let most = speed.abs() * time / (3.0 * *radius);
        *heading += off.clamp(-most, most);
        let (sine, cosine) = heading.sin_cos();
        self.velocity = [speed * cosine, self.velocity[1], speed * sine];
    }

    /// The energy of its motion in joules.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let radius = self.shape.radius();
        let turning = 0.4 * radius * radius * dot(self.spin, self.spin);
        0.5 * self.mass * (dot(self.velocity, self.velocity) + turning)
    }

    /// Moves on for a time in seconds, much shorter than a hundredth, and presses the sand aside. Sand
    /// only takes speed away: it never throws the roller back.
    pub fn step(&mut self, sand: &mut SandMap, time: f64) {
        self.velocity[1] -= GRAVITY * time;
        let force = sand.press(&self.shape, self.place);
        self.brake(force, Grip::dry(sand.slopes[0]), time);
        self.advance(sand, time);
    }

    /// Moves with its velocity, inside of the walls.
    pub(super) fn advance(&mut self, sand: &SandMap, time: f64) {
        self.place = add(self.place, scaled(self.velocity, time));
        if let Shape::Wheel {
            radius,
            turn,
            heading,
            ..
        } = &mut self.shape
        {
            let (sine, cosine) = heading.sin_cos();
            *turn += (self.velocity[0] * cosine + self.velocity[2] * sine) / *radius * time;
        }
        self.stay_inside(sand);
    }

    /// The sand stops the motion as far as its force can do that.
    pub(super) fn brake(&mut self, force: [f64; 3], grip: Grip, time: f64) {
        let Grip {
            friction,
            stick,
            drag,
        } = grip;
        let size = dot(force, force).sqrt();
        if size <= 0.0 {
            return;
        }
        // Grains rub against each other, so nothing bobs up and down as it would in water.
        let radius = self.shape.radius();
        self.velocity[1] *= (-2.0 * (4.0 * GRAVITY / radius).sqrt() * time).exp();
        if matches!(self.shape, Shape::Wheel { .. }) {
            let into = (-self.velocity[1]).max(0.0);
            self.velocity[1] += into - slowed(into, force[1] * time, drag * time, self.mass);
            return;
        }
        let normal = scaled(force, 1.0 / size);
        let into = (-dot(self.velocity, normal)).max(0.0);
        let push = self.mass * (into - slowed(into, size * time, drag * time, self.mass));
        self.velocity = add(self.velocity, scaled(normal, push / self.mass));
        // Friction with the sand turns the ball, until it rolls.
        let arm = scaled(normal, -radius);
        let slip = add(self.velocity, cross(self.spin, arm));
        let slip = add(slip, scaled(normal, -dot(slip, normal)));
        let fast = dot(slip, slip).sqrt();
        if fast > 1e-9 {
            let rub = (2.0 / 7.0 * self.mass * fast).min(friction * push + stick * time);
            let rub = scaled(slip, -rub / fast);
            self.velocity = add(self.velocity, scaled(rub, 1.0 / self.mass));
            let turning = 0.4 * self.mass * radius * radius;
            self.spin = add(self.spin, scaled(cross(arm, rub), 1.0 / turning));
        }
        // On a flat enough place, grains hold a ball that is almost at rest.
        let slow = self.velocity[0].hypot(self.velocity[2]) < 0.01;
        if slow && normal[1] > friction.atan().cos() {
            self.velocity = [0.0, self.velocity[1], 0.0];
            self.spin = [0.0; 3];
        }
        // They also hold the last tenth of its weight, or it would creep down for a long time.
        if self.velocity[1].abs() < 0.1 * GRAVITY * time {
            self.velocity[1] = 0.0;
        }
    }

    /// The box has walls.
    fn stay_inside(&mut self, sand: &SandMap) {
        let radius = self.shape.radius();
        for (axis, count) in [(0, sand.columns), (2, sand.rows)] {
            let end = count as f64 * sand.spacing - radius;
            let place = self.place[axis];
            if count > 1 && (place < radius || place > end) {
                self.place[axis] = place.clamp(radius.min(end), end.max(radius));
                self.velocity[axis] *= -0.3;
            }
        }
    }
}
