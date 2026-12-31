//! A flat world to practice in: walls, a laser, and wheels that slip.
//!
//! A real robot does not know where it is, so nobody can tell how wrong its map is. Here the truth
//! is known.

use super::{Beam, Pose2, wrapped};
use crate::statistic::Pcg32;
use crate::statistic::distributions::normal;
use std::f64::consts::TAU;

/// Straight walls.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct World {
    /// The two ends of each wall.
    pub walls: Vec<[[f64; 2]; 2]>,
}

impl World {
    /// Adds the four walls of a room, or of a crate. It is the same, seen from the other side.
    pub fn add_box(&mut self, low: [f64; 2], high: [f64; 2]) {
        let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
        self.walls
            .extend((0..4).map(|k| [corners[k], corners[(k + 1) % 4]]));
    }

    /// Distance to the first wall in this direction.
    #[must_use]
    pub fn ray(&self, from: [f64; 2], angle: f64) -> Option<f64> {
        let (sin, cos) = angle.sin_cos();
        let hits = self.walls.iter().filter_map(|[a, b]| {
            let [wx, wy] = [b[0] - a[0], b[1] - a[1]];
            let [ax, ay] = [a[0] - from[0], a[1] - from[1]];
            let turned = cos * wy - sin * wx;
            let distance = (ax * wy - ay * wx) / turned;
            let along = (ax * sin - ay * cos) / turned;
            (distance > 0.0 && (0.0..=1.0).contains(&along)).then_some(distance)
        });
        hits.min_by(f64::total_cmp)
    }
}

/// A laser scanner. It sends its beams one after the other around a circle, or a part of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laser {
    /// Number of beams.
    pub beams: usize,
    /// The angle that they cover, in radians. The middle is straight ahead.
    pub view: f64,
    /// How far it sees, in meters.
    pub range: f64,
    /// Standard deviation of the error, in meters.
    pub noise: f64,
}

impl Default for Laser {
    fn default() -> Self {
        Self {
            beams: 240,
            view: TAU,
            range: 8.0,
            noise: 0.015,
        }
    }
}

impl Laser {
    /// The direction of a beam.
    #[must_use]
    pub fn angle(&self, beam: usize) -> f64 {
        let part = (beam as f64 + 0.5) / self.beams.max(1) as f64;
        self.view * (part - 0.5)
    }

    /// The beam with a number, if there is a wall at `distance`.
    pub fn beam(&self, beam: usize, distance: Option<f64>, random: &mut Pcg32) -> Beam {
        let seen = distance.filter(|d| *d < self.range);
        Beam {
            angle: self.angle(beam),
            range: seen.map_or(self.range, |d| normal(random, d, self.noise).max(0.0)),
            hit: seen.is_some(),
        }
    }

    /// All beams of one turn.
    pub fn scan(&self, world: &World, pose: &Pose2, random: &mut Pcg32) -> Vec<Beam> {
        (0..self.beams)
            .map(|i| {
                let wall = world.ray([pose.x, pose.y], pose.angle + self.angle(i));
                self.beam(i, wall, random)
            })
            .collect()
    }
}

/// What the wheels count for a motion. One wheel is a bit larger than the other, so the robot
/// thinks that it turns when it drives straight ahead. On top of that, they slip at random.
///
/// `error` is 0 for perfect wheels, and 0.1 for bad ones.
pub fn feel(motion: &Pose2, error: f64, random: &mut Pcg32) -> Pose2 {
    let way = motion.length();
    let stretch = 1.0 + normal(random, 0.3 * error, error);
    let turn = error * (0.3 * way + normal(random, 0.0, motion.angle.abs() + 0.3 * way));
    Pose2::new(
        stretch * motion.x,
        stretch * motion.y,
        wrapped(motion.angle + turn),
    )
}

/// How to drive to a place: which part of the full speed, and of the full turn to the left.
#[must_use]
pub fn steer(pose: &Pose2, goal: [f64; 2]) -> [f64; 2] {
    let ahead = pose.to(&Pose2::new(goal[0], goal[1], 0.0));
    let off = ahead.y.atan2(ahead.x);
    [
        (1.0 - 1.6 * off.abs()).max(0.0),
        (2.5 * off).clamp(-1.0, 1.0),
    ]
}
