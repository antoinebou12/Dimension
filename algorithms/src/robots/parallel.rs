//! A plate on six legs that get longer and shorter: the platform of Gough and Stewart.
//!
//! In an arm, the joints form a row. Here, six legs work side by side, as in flight simulators. That
//! turns the two questions around. From the pose of the plate to the lengths of the legs, there is
//! one short formula for each leg. The way back has no such formula: six lengths fit up to 40
//! different poses, and [`Platform::step`] walks to one of them with Newton's method.
//!
//! Sources: V. Gough and S. Whitehall, "Universal Tyre Test Machine", 1962; D. Stewart, "A Platform
//! with Six Degrees of Freedom", 1965; M. Raghavan, "The Stewart Platform of General Geometry Has 40
//! Configurations", 1993; J.-P. Merlet, "Parallel Robots", 2006.

use super::pose::{Pose, add, cross, dot, product, scaled, turn_around, turn_from};
use crate::linear::solve_in_place;
use crate::statistic::Pcg32;

/// Where six legs are fixed on the ground and on the plate.
#[derive(Debug, Clone, PartialEq)]
pub struct Platform {
    /// The lower ends on the ground.
    pub base: [[f64; 3]; 6],
    /// The upper ends, seen from the plate.
    pub plate: [[f64; 3]; 6],
}

/// One round of Newton's method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    /// The pose after the round.
    pub pose: Pose,
    /// The largest error of the length of a leg, in meters.
    pub error: f64,
}

impl Platform {
    /// Pairs of legs that start next to each other on the ground and end apart on the plate. The ends
    /// are on circles, and each end of a pair is `spread` radians from its middle.
    #[must_use]
    pub fn new(base_radius: f64, plate_radius: f64, spread: f64) -> Self {
        let third = std::f64::consts::TAU / 3.0;
        let on = |radius: f64, angle: f64| [radius * angle.cos(), radius * angle.sin(), 0.0];
        let side = |leg: usize| if leg.is_multiple_of(2) { -1.0 } else { 1.0 };
        Self {
            base: std::array::from_fn(|leg| {
                on(base_radius, third * (leg / 2) as f64 + side(leg) * spread)
            }),
            // Between two pairs of the ground, so that the legs lean and hold the plate.
            plate: std::array::from_fn(|leg| {
                let middle = third * ((leg / 2) as f64 + 0.5 * side(leg));
                on(plate_radius, middle - side(leg) * spread)
            }),
        }
    }

    /// The legs as arrows from the ground to the plate, if the plate has this pose.
    #[must_use]
    pub fn legs(&self, pose: &Pose) -> [[f64; 3]; 6] {
        std::array::from_fn(|i| add(pose.point(self.plate[i]), scaled(self.base[i], -1.0)))
    }

    /// The lengths of the legs for a pose of the plate: the easy way.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::{parallel::Platform, pose::Pose};
    ///
    /// // With ends right above each other, all legs are as long as the plate is high.
    /// let mut platform = Platform::new(1.0, 1.0, 0.2);
    /// platform.plate = platform.base;
    /// let lengths = platform.lengths(&Pose::new([0.0, 0.0, 1.5], [0.0; 3]));
    /// assert!(lengths.iter().all(|length| (length - 1.5).abs() < 1e-12));
    /// ```
    #[must_use]
    pub fn lengths(&self, pose: &Pose) -> [f64; 6] {
        self.legs(pose).map(|leg| dot(leg, leg).sqrt())
    }

    /// How fast each leg gets longer if the plate moves and turns with speed 1 along x, y and z, and
    /// around x, y and z. One row per leg.
    #[must_use]
    pub fn jacobian(&self, pose: &Pose) -> [[f64; 6]; 6] {
        let legs = self.legs(pose);
        std::array::from_fn(|i| {
            let along = scaled(legs[i], 1.0 / dot(legs[i], legs[i]).sqrt());
            let turn = cross(pose.direction(self.plate[i]), along);
            [along[0], along[1], along[2], turn[0], turn[1], turn[2]]
        })
    }

    /// The largest error of a leg.
    #[must_use]
    pub fn error(&self, pose: &Pose, wanted: &[f64; 6]) -> f64 {
        let lengths = self.lengths(pose);
        let errors = lengths.iter().zip(wanted).map(|(a, b)| (a - b).abs());
        errors.fold(0.0, f64::max)
    }

    /// One round of Newton's method for the pose with these lengths: replace the lengths by straight
    /// lines, solve six equations, and move there. If that makes the error larger, it goes only half
    /// of the way, or a quarter, and so on.
    ///
    /// Returns `None` where the legs cannot hold the plate, so that the equations have no solution,
    /// and where no shorter step helps either.
    #[must_use]
    pub fn step(&self, pose: &Pose, wanted: &[f64; 6]) -> Option<Round> {
        let mut matrix = self.jacobian(pose).concat();
        let lengths = self.lengths(pose);
        let mut way: [f64; 6] = std::array::from_fn(|i| wanted[i] - lengths[i]);
        solve_in_place(&mut matrix, &mut way).ok()?;
        let before = self.error(pose, wanted);
        let mut part = 1.0;
        for _ in 0..12 {
            let next = moved(pose, &way.map(|w| w * part));
            let error = self.error(&next, wanted);
            if error < before {
                return Some(Round { pose: next, error });
            }
            part *= 0.5;
        }
        None
    }

    /// Repeats [`step`](Self::step) from a first guess until all legs fit within `tolerance` meters.
    /// Returns every round, also if it did not arrive.
    #[must_use]
    pub fn walk(&self, start: &Pose, wanted: &[f64; 6], tolerance: f64) -> Vec<Round> {
        let mut rounds = vec![Round {
            pose: *start,
            error: self.error(start, wanted),
        }];
        while rounds.len() < 60 {
            let last = rounds[rounds.len() - 1];
            if last.error <= tolerance {
                break;
            }
            let Some(next) = self.step(&last.pose, wanted) else {
                break;
            };
            rounds.push(next);
        }
        rounds
    }
}

/// Collects different poses of a plate that all have the same six lengths.
#[derive(Debug, Clone)]
pub struct Search {
    platform: Platform,
    wanted: [f64; 6],
    random: Pcg32,
    /// The poses found so far.
    pub found: Vec<Pose>,
    /// First guesses that were tried.
    pub tries: usize,
}

impl Search {
    /// Looks for poses with these lengths.
    #[must_use]
    pub fn new(platform: Platform, wanted: [f64; 6], seed: u64) -> Self {
        Self {
            platform,
            wanted,
            random: Pcg32::new(seed),
            found: Vec::new(),
            tries: 0,
        }
    }

    /// Starts Newton's method at one random pose. Returns the pose that it finds if that is a new one.
    pub fn try_one(&mut self) -> Option<Pose> {
        let size = self.wanted.iter().sum::<f64>() / 6.0;
        self.tries += 1;
        let mut any = || 2.0 * self.random.unit() - 1.0;
        let start = Pose {
            place: [any(), any(), 1.5 * any()].map(|x| x * size),
            turn: turn_around(
                loop {
                    // A direction where all are equally likely.
                    let axis = [any(), any(), any()];
                    let length = dot(axis, axis).sqrt();
                    if (0.01..1.0).contains(&length) {
                        break scaled(axis, 1.0 / length);
                    }
                },
                std::f64::consts::PI * any(),
            ),
        };
        let end = *self.platform.walk(&start, &self.wanted, 1e-11).last()?;
        let known = |pose: &Pose| {
            let shift = add(pose.place, scaled(end.pose.place, -1.0));
            let turn = turn_from(&pose.turn, &end.pose.turn);
            dot(shift, shift) + dot(turn, turn) < 1e-8
        };
        if end.error > 1e-11 || self.found.iter().any(known) {
            return None;
        }
        self.found.push(end.pose);
        Some(end.pose)
    }
}

/// The pose after a shift, and a turn given as its axis times its angle.
fn moved(pose: &Pose, way: &[f64; 6]) -> Pose {
    let turn = [way[3], way[4], way[5]];
    let angle = dot(turn, turn).sqrt();
    let matrix = if angle < 1e-15 {
        pose.turn
    } else {
        product(&turn_around(scaled(turn, 1.0 / angle), angle), &pose.turn)
    };
    Pose {
        place: add(pose.place, [way[0], way[1], way[2]]),
        turn: matrix,
    }
}
