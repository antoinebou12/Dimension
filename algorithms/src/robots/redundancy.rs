//! An arm with more joints than its hand needs: the elbow moves, and the hand stays.
//!
//! The pose of a hand has six numbers. An arm with seven joints therefore has one motion left that
//! does not move the hand at all, its *self-motion*. It can be used for a second task that never
//! disturbs the first one: stay away from the limits of the joints, or from an obstacle.
//!
//! The speeds of the joints are `wish + J⁺ (v − J wish)`. Here `v` is what the hand needs, `wish` is
//! what the second task wants, and `J⁺` turns a speed of the hand into the smallest speeds of the
//! joints. The term with `J wish` takes away the part of the wish that would move the hand.
//!
//! Sources: A. Liégeois, "Automatic Supervisory Control of the Configuration and Behavior of
//! Multibody Mechanisms", 1977; A. Maciejewski and C. Klein, "Obstacle Avoidance for Kinematically
//! Redundant Manipulators in Dynamically Varying Environments", 1985.

use super::chain::Chain;
use super::pose::{Pose, add, cross, dot, scaled, turn_from};
use crate::linear::solve_in_place;

/// Keeps the solution calm where the arm is almost singular.
const DAMPING: f64 = 1e-3;

/// Speeds of the joints that give the hand the speed and the turning speed `hand`, and that are
/// otherwise as close as possible to `wish`.
///
/// `columns` is the Jacobian, one column per joint. This solves six equations, for any number of
/// joints.
#[must_use]
pub fn joint_speeds(columns: &[[f64; 6]], hand: &[f64; 6], wish: &[f64]) -> Vec<f64> {
    let mut matrix = [0.0; 36];
    let mut rest = *hand;
    for (column, wish) in columns.iter().zip(wish) {
        for i in 0..6 {
            rest[i] -= column[i] * wish;
            for j in 0..6 {
                matrix[6 * i + j] += column[i] * column[j];
            }
        }
    }
    for i in 0..6 {
        matrix[7 * i] += DAMPING * DAMPING;
    }
    if solve_in_place(&mut matrix, &mut rest).is_err() {
        return vec![0.0; columns.len()];
    }
    let push = |c: &[f64; 6]| c.iter().zip(&rest).map(|(a, b)| a * b).sum::<f64>();
    let joints = columns.iter().zip(wish);
    joints.map(|(c, wish)| wish + push(c)).collect()
}

/// The motion of the joints that leaves the hand where it is, with length 1. For an arm with exactly
/// one joint more than it needs, there is only this one and its opposite.
#[must_use]
pub fn self_motion(columns: &[[f64; 6]]) -> Vec<f64> {
    let size = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut best: Vec<f64> = Vec::new();
    for joint in 0..columns.len() {
        let mut wish = vec![0.0; columns.len()];
        wish[joint] = 1.0;
        let motion = joint_speeds(columns, &[0.0; 6], &wish);
        if size(&motion) > size(&best) {
            best = motion;
        }
    }
    let length = size(&best);
    best.iter().map(|x| x / length).collect()
}

/// The circle on which the elbow can move while the shoulder and the wrist stay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElbowCircle {
    /// Its middle, on the line from the shoulder to the wrist.
    pub middle: [f64; 3],
    /// Direction from the shoulder to the wrist, with length 1.
    pub axis: [f64; 3],
    /// From the middle to the highest point of the circle, with length 1.
    pub up: [f64; 3],
    /// Its radius in meters.
    pub radius: f64,
}

impl ElbowCircle {
    /// `upper` and `fore` are the lengths of the upper arm and of the forearm. Returns `None` if they
    /// cannot meet.
    #[must_use]
    pub fn new(shoulder: [f64; 3], wrist: [f64; 3], upper: f64, fore: f64) -> Option<Self> {
        let way = add(wrist, scaled(shoulder, -1.0));
        let length = dot(way, way).sqrt();
        let axis = scaled(way, 1.0 / length);
        // Two spheres around the shoulder and the wrist cut each other in this circle.
        let along = (length * length + upper * upper - fore * fore) / (2.0 * length);
        let radius = (upper * upper - along * along).sqrt();
        let mut up = add([0.0, 0.0, 1.0], scaled(axis, -axis[2]));
        if dot(up, up) < 1e-12 {
            up = add([1.0, 0.0, 0.0], scaled(axis, -axis[0]));
        }
        (length > 0.0 && radius.is_finite()).then(|| Self {
            middle: add(shoulder, scaled(axis, along)),
            axis,
            up: scaled(up, 1.0 / dot(up, up).sqrt()),
            radius,
        })
    }

    /// The point at an angle from the highest point.
    #[must_use]
    pub fn point(&self, angle: f64) -> [f64; 3] {
        let side = cross(self.axis, self.up);
        let (sin, cos) = angle.sin_cos();
        let across = add(scaled(self.up, cos), scaled(side, sin));
        add(self.middle, scaled(across, self.radius))
    }

    /// The angle of a point on the circle.
    #[must_use]
    pub fn angle(&self, point: [f64; 3]) -> f64 {
        let from = add(point, scaled(self.middle, -1.0));
        dot(from, cross(self.axis, self.up)).atan2(dot(from, self.up))
    }
}

/// What an arm does with its free motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wish {
    /// The smallest speeds of the joints.
    Nothing,
    /// Bring the elbow to this angle on its circle.
    Elbow(f64),
    /// Bring every joint to the middle of its range.
    Middle,
    /// Keep the arm away from a ball with this middle and radius.
    Away([f64; 3], f64),
}

/// An arm with seven joints that holds its hand at a goal and has a second wish.
#[derive(Debug, Clone, PartialEq)]
pub struct Holder {
    /// The arm. The first three axes meet in the shoulder, and the last three in the wrist.
    pub chain: Chain,
    /// Positions of the joints.
    pub positions: Vec<f64>,
    /// Where the hand should be.
    pub goal: Pose,
    /// What the free motion is for.
    pub wish: Wish,
}

/// Which frames are the shoulder, the elbow and the wrist.
const SHOULDER: usize = 2;
const ELBOW: usize = 3;
const WRIST: usize = 5;

impl Holder {
    /// An arm that holds its hand where it is now.
    #[must_use]
    pub fn new(chain: Chain, positions: Vec<f64>) -> Self {
        let goal = chain.hand(&positions);
        Self {
            chain,
            positions,
            goal,
            wish: Wish::Nothing,
        }
    }

    /// The circle of the elbow in the pose of now.
    #[must_use]
    pub fn elbow_circle(&self) -> Option<ElbowCircle> {
        let frames = self.chain.frames(&self.positions);
        let [shoulder, elbow, wrist] = [SHOULDER, ELBOW, WRIST].map(|i| frames[i].place);
        let length = |a, b| {
            let way = add(a, scaled(b, -1.0));
            dot(way, way).sqrt()
        };
        ElbowCircle::new(
            shoulder,
            wrist,
            length(elbow, shoulder),
            length(wrist, elbow),
        )
    }

    /// Moves for `dt` seconds. Joints stop at their limits, and the others make up for them. Returns
    /// how far the hand is from its goal, in meters and in radians.
    pub fn step(&mut self, dt: f64) -> [f64; 2] {
        /// Share of the error of the hand that goes away in a second.
        const PULL: f64 = 20.0;
        let frames = self.chain.frames(&self.positions);
        let hand = frames[self.chain.links.len()];
        let mut columns = self.chain.speeds_at(&frames, frames.len(), hand.place);
        let mut wish = self.wanted(&frames, &columns);
        let shift = add(self.goal.place, scaled(hand.place, -1.0));
        let turn = turn_from(&hand.turn, &self.goal.turn);
        let speed: [f64; 6] =
            std::array::from_fn(|i| PULL * if i < 3 { shift[i] } else { turn[i - 3] });
        let mut speeds = joint_speeds(&columns, &speed, &wish);
        for _ in 0..columns.len() {
            let mut stopped = false;
            for (i, link) in self.chain.links.iter().enumerate() {
                let next = self.positions[i] + dt * speeds[i];
                let outside = next < link.range[0] || next > link.range[1];
                if outside && columns[i] != [0.0; 6] {
                    (columns[i], wish[i]) = ([0.0; 6], 0.0);
                    stopped = true;
                }
            }
            if !stopped {
                break;
            }
            speeds = joint_speeds(&columns, &speed, &wish);
        }
        for ((position, speed), link) in self
            .positions
            .iter_mut()
            .zip(&speeds)
            .zip(&self.chain.links)
        {
            *position = (*position + dt * speed).clamp(link.range[0], link.range[1]);
        }
        let now = self.chain.hand(&self.positions);
        let shift = add(self.goal.place, scaled(now.place, -1.0));
        let turn = turn_from(&now.turn, &self.goal.turn);
        [shift, turn].map(|v| dot(v, v).sqrt())
    }

    /// The speeds that the second task asks for, without looking at the hand.
    fn wanted(&self, frames: &[Pose], columns: &[[f64; 6]]) -> Vec<f64> {
        match self.wish {
            Wish::Nothing => vec![0.0; columns.len()],
            Wish::Elbow(angle) => self.toward_angle(frames, columns, angle),
            Wish::Middle => {
                let joints = self.chain.links.iter().zip(&self.positions);
                joints
                    .map(|(link, at)| 1.5 * (0.5 * (link.range[0] + link.range[1]) - at))
                    .collect()
            }
            Wish::Away(middle, radius) => self.away_from(frames, middle, radius),
        }
    }

    fn toward_angle(&self, frames: &[Pose], columns: &[[f64; 6]], angle: f64) -> Vec<f64> {
        let motion = self_motion(columns);
        let Some(circle) = self.elbow_circle() else {
            return vec![0.0; columns.len()];
        };
        let elbow = frames[ELBOW].place;
        let now = circle.angle(elbow);
        // How fast the elbow goes around its circle with this motion.
        let speeds = self.chain.speeds_at(frames, ELBOW, elbow);
        let along: [f64; 3] = std::array::from_fn(|k| {
            let joints = speeds.iter().zip(&motion);
            joints.map(|(column, speed)| column[k] * speed).sum()
        });
        let from = add(elbow, scaled(circle.middle, -1.0));
        let rate = dot(along, cross(circle.axis, from)) / (circle.radius * circle.radius);
        let left = (angle - now + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        let speed = (4.0 * left).clamp(-1.5, 1.5) / rate;
        if !speed.is_finite() {
            return vec![0.0; columns.len()];
        }
        motion.iter().map(|m| m * speed).collect()
    }

    /// Pushes the closest point of the arm away from a ball, more strongly the closer it is.
    fn away_from(&self, frames: &[Pose], middle: [f64; 3], radius: f64) -> Vec<f64> {
        /// Where the push begins, in meters from the ball.
        const NEAR: f64 = 0.22;
        let mut wish = vec![0.0; self.chain.links.len()];
        // The hand itself has to stay, so only the upper arm and the forearm can give way.
        for (from, to) in [(SHOULDER, ELBOW), (ELBOW, WRIST)] {
            let point = closest(frames[from].place, frames[to].place, middle);
            let way = add(point, scaled(middle, -1.0));
            let distance = dot(way, way).sqrt();
            let push = ((radius + NEAR - distance) / NEAR).clamp(0.0, 1.5);
            if push == 0.0 || distance < 1e-9 {
                continue;
            }
            let speeds = self.chain.speeds_at(frames, to, point);
            for (wish, column) in wish.iter_mut().zip(&speeds) {
                let along = dot([column[0], column[1], column[2]], way) / distance;
                *wish += 25.0 * push * along;
            }
        }
        wish
    }

    /// Meters between the ball and the upper arm or the forearm, measured from their middle lines.
    #[must_use]
    pub fn room(&self, middle: [f64; 3], radius: f64) -> f64 {
        let frames = self.chain.frames(&self.positions);
        let links = [(SHOULDER, ELBOW), (ELBOW, WRIST)];
        let distances = links.map(|(from, to)| {
            let point = closest(frames[from].place, frames[to].place, middle);
            let way = add(point, scaled(middle, -1.0));
            dot(way, way).sqrt() - radius
        });
        distances[0].min(distances[1])
    }
}

/// The point between `a` and `b` that is closest to `to`.
fn closest(a: [f64; 3], b: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let way = add(b, scaled(a, -1.0));
    let part = dot(add(to, scaled(a, -1.0)), way) / dot(way, way).max(1e-300);
    add(a, scaled(way, part.clamp(0.0, 1.0)))
}
