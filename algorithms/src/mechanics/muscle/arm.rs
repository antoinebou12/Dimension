//! An arm that moves because its muscles pull.
//!
//! The arm hangs from a shoulder that does not move, and bends in one plane. All angles are 0 when
//! it hangs straight down, and grow when it bends forward, which is along x. The y axis points up.
//!
//! In each step, the arm asks three questions:
//!
//! 1. Which torque does each joint need, so that the hand gets to its goal? This is inverse
//!    dynamics.
//! 2. Which muscles should pull, and how much? There are six muscles for two joints, so there are
//!    many answers. [`share_work`] takes the one with the least effort (R. D. Crowninshield and
//!    R. A. Brand, *A physiologically based criterion of muscle force prediction in locomotion*,
//!    1981).
//! 3. What do these muscles really do? They are slow, and their force depends on their length and
//!    speed, so the arm does not move exactly as planned.

use super::{Muscle, Pulley, Vec2, excite, path};

/// Length of the upper arm, and from the elbow to the middle of the hand, in meters.
pub const LENGTHS: [f64; 2] = [0.30, 0.34];
/// Mass of both parts in kilograms.
const MASSES: [f64; 2] = [2.0, 1.6];
/// Distance from the joint to the center of mass.
const CENTERS: [f64; 2] = [0.13, 0.16];
/// Moment of inertia around the center of mass.
const INERTIAS: [f64; 2] = [0.015, 0.020];
/// Radius of the round ends of the bones at the shoulder and the elbow, with what lies on them.
pub const PULLEYS: [f64; 2] = [0.038, 0.018];
/// The smallest and the largest angle of the shoulder and the elbow. A real arm gets higher, because
/// the shoulder blade turns with it.
pub const LIMITS: [[f64; 2]; 2] = [[-0.6, 2.3], [0.0, 2.5]];
const GRAVITY: f64 = 9.81;
/// Friction in the joints, in newton meters for one radian per second.
const DAMPING: f64 = 0.3;

/// The bones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bone {
    /// Does not move.
    Trunk,
    /// From the shoulder to the elbow.
    Upper,
    /// From the elbow to the hand.
    Lower,
}

/// A muscle and the places where it is tied to the bones.
#[derive(Debug, Clone, PartialEq)]
pub struct Tied {
    /// Its name.
    pub name: &'static str,
    /// Its strength and size.
    pub muscle: Muscle,
    /// Points on the bones, from the trunk to the hand. On the trunk, they are x and y from the
    /// shoulder. On an arm bone, they are the distance along the bone from its joint, and the
    /// distance to its front.
    pub points: Vec<(Bone, Vec2)>,
    /// Whether it passes in front of the joints. Such a muscle bends the arm, and one at the back
    /// stretches it.
    pub front: bool,
}

/// How a muscle lies at the moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lie {
    /// Length from end to end.
    pub length: f64,
    /// Its moment arms at the shoulder and at the elbow, in meters.
    pub arms: [f64; 2],
}

/// The muscles that are needed, with rounded numbers for a strong adult. Some of them stand for
/// several real muscles that do the same.
#[must_use]
pub fn muscles() -> Vec<Tied> {
    use Bone::{Lower, Trunk, Upper};
    let all = [
        (
            "Front shoulder",
            2100.0,
            0.15,
            true,
            vec![(Trunk, [-0.010, 0.048]), (Upper, [0.14, 0.014])],
        ),
        (
            "Back shoulder",
            1800.0,
            0.15,
            false,
            vec![(Trunk, [-0.045, 0.02]), (Upper, [0.14, -0.014])],
        ),
        (
            "Biceps",
            1050.0,
            0.13,
            true,
            vec![
                (Trunk, [-0.020, 0.050]),
                (Upper, [0.09, 0.028]),
                (Lower, [0.045, 0.012]),
            ],
        ),
        (
            "Brachialis",
            1250.0,
            0.09,
            true,
            vec![(Upper, [0.15, 0.016]), (Lower, [0.032, 0.012])],
        ),
        (
            "Long triceps",
            800.0,
            0.13,
            false,
            vec![
                (Trunk, [-0.045, -0.012]),
                (Upper, [0.12, -0.028]),
                (Lower, [-0.022, -0.012]),
            ],
        ),
        (
            "Short triceps",
            1250.0,
            0.11,
            false,
            vec![(Upper, [0.11, -0.016]), (Lower, [-0.022, -0.012])],
        ),
    ];
    all.into_iter()
        .map(|(name, strength, fiber, front, points)| {
            let mut tied = Tied {
                name,
                muscle: Muscle {
                    strength,
                    fiber,
                    tendon: 0.0,
                    fastest: 10.0,
                },
                points,
                front,
            };
            tied.fit();
            tied
        })
        .collect()
}

/// Direction of a bone and direction to its front, for its angle from straight down.
fn axes(angle: f64) -> [Vec2; 2] {
    let (sin, cos) = angle.sin_cos();
    [[sin, -cos], [cos, sin]]
}

/// Where the elbow and the hand are.
#[must_use]
pub fn joints([shoulder, elbow]: Vec2) -> [Vec2; 2] {
    let [upper, _] = axes(shoulder);
    let [lower, _] = axes(shoulder + elbow);
    let [a, b] = LENGTHS;
    let at = [a * upper[0], a * upper[1]];
    [at, [at[0] + b * lower[0], at[1] + b * lower[1]]]
}

/// The angles that put the hand at a place, or as close to it as the arm gets.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::arm::{joints, reach};
///
/// let [_, hand] = joints(reach([0.4, -0.1]));
/// assert!((hand[0] - 0.4).abs() < 1e-9 && (hand[1] + 0.1).abs() < 1e-9);
/// ```
#[must_use]
pub fn reach(hand: Vec2) -> Vec2 {
    let [a, b] = LENGTHS;
    let far = hand[0].hypot(hand[1]).max(1e-9);
    // The law of cosines in the triangle of both bones.
    let bend = ((far * far - a * a - b * b) / (2.0 * a * b)).clamp(-1.0, 1.0);
    let elbow = bend.acos().clamp(LIMITS[1][0], LIMITS[1][1]);
    let away = (b * elbow.sin()).atan2(a + b * elbow.cos());
    let mut shoulder = hand[0].atan2(-hand[1]) - away;
    // Behind the head is reached from the front.
    if shoulder < LIMITS[0][0] - 0.5 {
        shoulder += std::f64::consts::TAU;
    }
    [shoulder.clamp(LIMITS[0][0], LIMITS[0][1]), elbow]
}

impl Tied {
    /// Makes the tendon as long as needed, so that the muscle is strongest when the arm is a little
    /// bent.
    pub fn fit(&mut self) {
        self.muscle.tendon = self.lie([0.3, 0.9]).length - self.muscle.fiber;
    }

    /// A point of the muscle in space.
    #[must_use]
    pub fn place(&self, point: usize, [shoulder, elbow]: Vec2) -> Vec2 {
        let (bone, [along, front]) = self.points[point];
        let (joint, angle) = match bone {
            Bone::Trunk => return [along, front],
            Bone::Upper => ([0.0; 2], shoulder),
            Bone::Lower => (joints([shoulder, elbow])[0], shoulder + elbow),
        };
        let [down, ahead] = axes(angle);
        [
            joint[0] + along * down[0] + front * ahead[0],
            joint[1] + along * down[1] + front * ahead[1],
        ]
    }

    /// Goes along the muscle. For each piece between two points, `see` gets both ends, the joint
    /// between them and the way around it.
    fn walk(&self, angles: Vec2, mut see: impl FnMut([Vec2; 2], usize, Vec2, super::Path)) {
        let elbow = joints(angles)[0];
        for i in 1..self.points.len() {
            let ends = [self.place(i - 1, angles), self.place(i, angles)];
            let joint = usize::from(self.points[i].0 == Bone::Lower);
            let center = [[0.0; 2], elbow][joint];
            let pulley = Pulley {
                center,
                radius: PULLEYS[joint],
                clockwise: self.front,
            };
            see(ends, joint, center, path(ends[0], ends[1], pulley));
        }
    }

    /// Length and moment arms for some angles of the joints.
    #[must_use]
    pub fn lie(&self, angles: Vec2) -> Lie {
        let mut lie = Lie {
            length: 0.0,
            arms: [0.0; 2],
        };
        self.walk(angles, |_, joint, _, path| {
            lie.length += path.length;
            lie.arms[joint] += path.moment_arm;
        });
        lie
    }

    /// The way of the muscle as a line for pictures.
    #[must_use]
    pub fn line(&self, angles: Vec2) -> Vec<Vec2> {
        let mut line = vec![self.place(0, angles)];
        self.walk(angles, |ends, joint, center, path| {
            if let Some([from, to]) = path.touch {
                let turn = if self.front {
                    -(from - to).rem_euclid(std::f64::consts::TAU)
                } else {
                    (to - from).rem_euclid(std::f64::consts::TAU)
                };
                let pieces = (turn.abs() / 0.25).ceil().max(1.0) as usize;
                for i in 0..=pieces {
                    let angle = from + turn * i as f64 / pieces as f64;
                    line.push([
                        center[0] + PULLEYS[joint] * angle.cos(),
                        center[1] + PULLEYS[joint] * angle.sin(),
                    ]);
                }
            }
            line.push(ends[1]);
        });
        line
    }
}

/// Finds out how active each muscle should be, so that together they give a torque at each joint.
///
/// `torques` are the torques that each muscle gives when it is fully active. `least` is the
/// activation that every muscle has at least. Of all answers, this is the one with the smallest sum
/// of squares, so many muscles work a little and none works much. If the muscles are too weak, they
/// do what they can.
///
/// In the best answer, the activation of a muscle is a weighted sum of its torques, cut off at
/// `least` and 1. All muscles have the same weights, one for each joint. So only two numbers are
/// unknown, and Newton's method finds them.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::arm::share_work;
///
/// // Two muscles bend the elbow. The one that is twice as good does twice as much.
/// let active = share_work(&[[0.0, 40.0], [0.0, 20.0], [0.0, -30.0]], [0.0, 25.0], 0.0);
/// assert!((active[0] - 0.5).abs() < 1e-4 && (active[1] - 0.25).abs() < 1e-4);
/// assert_eq!(active[2], 0.0);
/// ```
#[must_use]
pub fn share_work(torques: &[Vec2], needed: Vec2, least: f64) -> Vec<f64> {
    // How much a missing torque costs, compared to the effort.
    const WEAK: f64 = 1e-6;
    let help = |c: &Vec2, w: Vec2| c[0] * w[0] + c[1] * w[1];
    let active = |c: &Vec2, w: Vec2| help(c, w).clamp(least, 1.0);
    // The torque that is still missing.
    let missing = |w: Vec2| {
        let mut out = [needed[0] - WEAK * w[0], needed[1] - WEAK * w[1]];
        for c in torques {
            let a = active(c, w);
            out[0] -= a * c[0];
            out[1] -= a * c[1];
        }
        out
    };
    // This is smallest where nothing is missing.
    let cost = |w: Vec2| {
        let mut sum = 0.5 * WEAK * (w[0] * w[0] + w[1] * w[1]) - help(&needed, w);
        for c in torques {
            let (s, a) = (help(c, w), active(c, w));
            sum += a * s - 0.5 * a * a;
        }
        sum
    };
    let mut weights = [0.0; 2];
    for _ in 0..60 {
        let [x, y] = missing(weights);
        if x.hypot(y) < 1e-9 {
            break;
        }
        let mut m = [WEAK, 0.0, WEAK];
        for c in torques {
            let s = help(c, weights);
            // At the start, all of them stand at the edge.
            if s >= least && s < 1.0 {
                m[0] += c[0] * c[0];
                m[1] += c[0] * c[1];
                m[2] += c[1] * c[1];
            }
        }
        // Never zero, because WEAK is on the diagonal.
        let det = m[0] * m[2] - m[1] * m[1];
        let step = [(m[2] * x - m[1] * y) / det, (m[0] * y - m[1] * x) / det];
        let (before, slope) = (cost(weights), step[0] * x + step[1] * y);
        let mut part = 1.0;
        for _ in 0..40 {
            let next = [weights[0] + part * step[0], weights[1] + part * step[1]];
            if cost(next) <= before - 1e-4 * part * slope {
                weights = next;
                break;
            }
            part *= 0.5;
        }
        if part < 1e-11 {
            break;
        }
    }
    torques.iter().map(|c| active(c, weights)).collect()
}

/// The arm with its muscles, and a weight in its hand.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::arm::Arm;
///
/// let mut arm = Arm::new();
/// arm.load = 5.0;
/// arm.goal = [0.45, -0.05];
/// arm.advance(3.0);
/// let [x, y] = arm.hand();
/// assert!((x - 0.45).abs() < 0.02 && (y + 0.05).abs() < 0.02);
/// ```
#[derive(Debug, Clone)]
pub struct Arm {
    /// The muscles.
    pub muscles: Vec<Tied>,
    /// How active each muscle is, from 0 to 1.
    pub activations: Vec<f64>,
    /// Angles of the shoulder and the elbow in radians.
    pub angles: Vec2,
    /// How fast the angles grow.
    pub speeds: Vec2,
    /// Mass in the hand in kilograms.
    pub load: f64,
    /// Where the hand should go.
    pub goal: Vec2,
    /// The activation that all muscles have at least. Tense muscles hold the joints tight.
    pub tension: f64,
    /// A push against the hand from outside, in newtons.
    pub push: Vec2,
    /// Whether the brain does its work. If not, all muscles get slack.
    pub awake: bool,
}

impl Default for Arm {
    fn default() -> Self {
        Self::new()
    }
}

impl Arm {
    /// An arm that hangs down, a little bent.
    #[must_use]
    pub fn new() -> Self {
        let muscles = muscles();
        let angles = [0.1, 0.3];
        Self {
            activations: vec![0.0; muscles.len()],
            muscles,
            angles,
            speeds: [0.0; 2],
            load: 0.0,
            goal: joints(angles)[1],
            tension: 0.0,
            push: [0.0; 2],
            awake: true,
        }
    }

    /// Where the hand is.
    #[must_use]
    pub fn hand(&self) -> Vec2 {
        joints(self.angles)[1]
    }

    /// Inertia of the arm as a symmetric matrix `[a, b, c]`, and the torques that are needed only to
    /// hold it against gravity and against its own swing.
    fn body(&self) -> ([f64; 3], Vec2) {
        let [a, _] = LENGTHS;
        let [[m, n], [c, d], [i, j]] = [MASSES, CENTERS, INERTIAS];
        let (load, far) = (self.load, LENGTHS[1]);
        let (sin, cos) = self.angles[1].sin_cos();
        // First and second moment of the lower arm and the load around the elbow.
        let first = n * d + load * far;
        let second = j + n * d * d + load * far * far;
        let inertia = [
            i + m * c * c + (n + load) * a * a + second + 2.0 * a * first * cos,
            second + a * first * cos,
            second,
        ];
        let [v, w] = self.speeds;
        let swing = a * first * sin;
        let lower = GRAVITY * first * (self.angles[0] + self.angles[1]).sin();
        let upper = GRAVITY * (m * c + (n + load) * a) * self.angles[0].sin();
        let hold = [
            upper + lower - swing * (2.0 * v * w + w * w),
            lower + swing * v * v,
        ];
        (inertia, hold)
    }

    /// The torques that are needed to hold the arm still where it is, in newton meters.
    #[must_use]
    pub fn needed(&self) -> Vec2 {
        let still = Self {
            speeds: [0.0; 2],
            muscles: Vec::new(),
            activations: Vec::new(),
            ..self.clone()
        };
        still.body().1
    }

    /// Kinetic energy and energy of the height, in joules.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let ([a, b, c], _) = self.body();
        let [v, w] = self.speeds;
        let [elbow, hand] = joints(self.angles);
        let part = |at: f64, whole: f64| at / whole;
        let upper = part(CENTERS[0], LENGTHS[0]) * elbow[1];
        let lower = elbow[1] + part(CENTERS[1], LENGTHS[1]) * (hand[1] - elbow[1]);
        0.5 * (a * v * v + 2.0 * b * v * w + c * w * w)
            + GRAVITY * (MASSES[0] * upper + MASSES[1] * lower + self.load * hand[1])
    }

    /// How the muscles lie, and how fast each one gets shorter.
    fn lies(&self) -> Vec<(Lie, f64)> {
        let shorter = |lie: Lie| lie.arms[0] * self.speeds[0] + lie.arms[1] * self.speeds[1];
        let lies = self.muscles.iter().map(|m| m.lie(self.angles));
        lies.map(|lie| (lie, shorter(lie))).collect()
    }

    /// The force of each muscle in newtons.
    #[must_use]
    pub fn forces(&self) -> Vec<f64> {
        let all = self.muscles.iter().zip(self.lies()).zip(&self.activations);
        all.map(|((tied, (lie, speed)), a)| tied.muscle.force(*a, lie.length, speed))
            .collect()
    }

    /// What the nerves tell each muscle.
    #[must_use]
    pub fn signals(&self) -> Vec<f64> {
        if !self.awake {
            return vec![0.0; self.muscles.len()];
        }
        // Each joint turns to the angle of the goal, not too fast, and slows down in time.
        let goal = reach(self.goal);
        let faster = [0, 1].map(|k| {
            let speed = (5.0 * (goal[k] - self.angles[k])).clamp(-2.0, 2.0);
            (18.0 * (speed - self.speeds[k])).clamp(-15.0, 15.0)
        });
        let ([a, b, c], hold) = self.body();
        let mut needed = [
            a * faster[0] + b * faster[1] + hold[0] + DAMPING * self.speeds[0],
            b * faster[0] + c * faster[1] + hold[1] + DAMPING * self.speeds[1],
        ];
        let mut torques = Vec::with_capacity(self.muscles.len());
        for (tied, (lie, speed)) in self.muscles.iter().zip(self.lies()) {
            let [active, rest] = tied.muscle.forces(lie.length, speed);
            torques.push(lie.arms.map(|arm| active * arm));
            for k in 0..2 {
                needed[k] -= rest * lie.arms[k];
            }
        }
        share_work(&torques, needed, self.tension)
    }

    /// Moves the arm by `time` seconds, in steps of a millisecond.
    pub fn advance(&mut self, time: f64) {
        let steps = (time / 1e-3).round().max(1.0) as usize;
        let step = time / steps as f64;
        for _ in 0..steps {
            let signals = self.signals();
            for (activation, signal) in self.activations.iter_mut().zip(signals) {
                *activation = excite(*activation, signal, step);
            }
            self.swing(step);
        }
    }

    /// Lets the muscles, gravity and the push act for one step.
    pub fn swing(&mut self, step: f64) {
        let ([a, b, c], hold) = self.body();
        let mut torque = [0, 1].map(|k| -hold[k] - DAMPING * self.speeds[k]);
        for ((lie, _), force) in self.lies().into_iter().zip(self.forces()) {
            for (k, sum) in torque.iter_mut().enumerate() {
                *sum += force * lie.arms[k];
            }
        }
        let [elbow, hand] = joints(self.angles);
        for (sum, joint) in torque.iter_mut().zip([[0.0; 2], elbow]) {
            let lever = [hand[0] - joint[0], hand[1] - joint[1]];
            *sum += lever[0] * self.push[1] - lever[1] * self.push[0];
        }
        let det = a * c - b * b;
        self.speeds[0] += step * (c * torque[0] - b * torque[1]) / det;
        self.speeds[1] += step * (a * torque[1] - b * torque[0]) / det;
        for (k, [low, high]) in LIMITS.into_iter().enumerate() {
            self.angles[k] += step * self.speeds[k];
            if self.angles[k] < low || self.angles[k] > high {
                self.angles[k] = self.angles[k].clamp(low, high);
                self.speeds[k] = 0.0;
            }
        }
    }
}
