//! An elbow in space with two muscles that work against each other.
//!
//! The biceps bends the elbow and the triceps stretches it. Each of them is a [`Unit`]: fibers with
//! an elastic tendon. The tendons lie around the end of the upper arm bone, which is a round bar
//! here, and because their ends are not in one plane, they go around it like a thread on a screw.
//!
//! The arm knows two ways to get its signals, see [`Nerves`]. If both muscles pull at once, their
//! torques cancel, but the joint gets stiffer: a fiber that is pulled longer is stronger at once,
//! without waiting for a signal.
//!
//! [`Shape`] gives both muscles a body of soft matter that keeps its volume. It follows the strings
//! and does not pull back at the bones.
//!
//! All places are in meters in the frame of the upper arm: the shoulder is at the origin, the elbow
//! is straight below it, x points to the front and z to the side. So gravity turns when the upper
//! arm is lifted.
//!
//! Sizes and strengths are rounded numbers after K. R. S. Holzbaur, W. M. Murray and S. L. Delp,
//! *A model of the upper extremity for simulating musculoskeletal surgery and analyzing
//! neuromuscular control*, 2005.

use super::fatigue::Fatigue;
use super::flesh::{Bone, Flesh, Vec3};
use super::tendon::{Unit, activation_for};
use super::{Muscle, Path, Pulley, path};
use std::f64::consts::TAU;

/// Length of the upper arm in meters.
pub const UPPER: f64 = 0.30;
/// From the elbow to the middle of the hand.
pub const LOWER: f64 = 0.34;
/// Radius of the round end of the upper arm bone, with what lies on it.
pub const PULLEY: f64 = 0.018;
/// The straight and the fully bent elbow, in radians.
pub const LIMITS: [f64; 2] = [0.0, 2.5];
/// Mass of the forearm and the hand in kilograms.
const MASS: f64 = 1.6;
/// From the elbow to their center of mass.
const CENTER: f64 = 0.16;
/// Their moment of inertia around the center of mass.
const INERTIA: f64 = 0.02;
const GRAVITY: f64 = 9.81;
/// Friction in the joint, in newton meters for one radian per second.
const DAMPING: f64 = 0.1;
const STEP: f64 = 1e-3;

/// Which muscle bends the elbow, and which one stretches it, in all lists of this module.
pub const NAMES: [&str; 2] = ["Biceps", "Triceps"];

/// Strength and size of both muscles.
const MUSCLES: [Muscle; 2] = [
    Muscle {
        strength: 1050.0,
        fiber: 0.13,
        tendon: 0.148,
        fastest: 10.0,
    },
    Muscle {
        strength: 2000.0,
        fiber: 0.11,
        tendon: 0.133,
        fastest: 10.0,
    },
];
/// Where they are tied to the upper arm or the shoulder blade.
const ORIGINS: [Vec3; 2] = [[0.030, -0.030, -0.006], [-0.030, -0.060, 0.008]];
/// Where they are tied to the forearm: distance from the elbow, to its front, and to the side.
const INSERTIONS: [Vec3; 2] = [[0.045, 0.012, 0.008], [-0.022, -0.012, 0.0]];
/// Volume of both bellies in cubic meters, measured by K. R. S. Holzbaur, W. M. Murray, G. E. Gold
/// and S. L. Delp, *Upper limb muscle volumes in adult subjects*, 2007.
const VOLUMES: [f64; 2] = [144e-6, 372e-6];
/// Length of the tendon between the bone and the start of the belly.
const LEADS: [f64; 2] = [0.025, 0.02];
/// How much longer a belly is than its fibers. Those of the triceps lie at an angle, one next to the
/// other, so its belly is longer than each of them.
const SPARE: [f64; 2] = [0.0, 0.05];
/// Slices of each belly.
const SLICES: usize = 14;
/// The bone below the bellies, thicker than it is, because other muscles lie on it too.
const HUMERUS: Bone = Bone {
    ends: [[0.0; 3], [0.0, -UPPER, 0.0]],
    radius: 0.0125,
};

/// The way of a muscle around a round bar along the z axis, whose ends may be shifted along the bar.
///
/// If you unroll the bar, the shortest way gets a straight line. So the way in the plane and the
/// shift along the bar are the two sides of a right triangle.
///
/// # Panics
///
/// If one of the points is inside of the bar.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::{Pulley, elbow::over};
///
/// // Half around a bar with the radius 1, and as far along it: at 45 degrees, like a screw.
/// let bar = Pulley { center: [0.0; 2], radius: 1.0, clockwise: false };
/// let half = std::f64::consts::PI;
/// let way = over([1.0, 0.0, 0.0], [-1.0, 0.0, half], bar);
/// assert!((way.length - half * 2.0_f64.sqrt()).abs() < 1e-12);
/// ```
#[must_use]
pub fn over(from: Vec3, to: Vec3, bar: Pulley) -> Path {
    let flat = path([from[0], from[1]], [to[0], to[1]], bar);
    let length = flat.length.hypot(to[2] - from[2]);
    Path {
        length,
        moment_arm: flat.moment_arm * flat.length / length.max(1e-12),
        touch: flat.touch,
    }
}

/// A muscle with its tendons as a line in space.
#[derive(Debug, Clone, PartialEq)]
pub struct Cord {
    /// Points of the line, from the shoulder to the forearm.
    pub points: Vec<Vec3>,
    /// Its length.
    pub length: f64,
    /// How much shorter it gets if the elbow bends by one radian. Negative for the triceps.
    pub moment_arm: f64,
}

impl Cord {
    /// The way of a muscle, 0 for the biceps and 1 for the triceps, for an angle of the elbow.
    #[must_use]
    pub fn new(muscle: usize, angle: f64) -> Self {
        let (from, to) = (ORIGINS[muscle], insertion(muscle, angle));
        let clockwise = muscle == 0;
        let center = [0.0, -UPPER];
        let bar = Pulley {
            center,
            radius: PULLEY,
            clockwise,
        };
        let way = over(from, to, bar);
        let mut points = vec![from];
        if let Some([first, last]) = way.touch {
            let sign = if clockwise { -1.0 } else { 1.0 };
            let turn = (sign * (last - first)).rem_euclid(TAU);
            let pieces = (turn / 0.2).ceil().max(1.0) as usize;
            for i in 0..=pieces {
                let (sin, cos) = (first + sign * turn * i as f64 / pieces as f64).sin_cos();
                points.push([center[0] + PULLEY * cos, center[1] + PULLEY * sin, 0.0]);
            }
        }
        points.push(to);
        // The line goes to the side evenly with its way in the plane.
        let far = |a: Vec3, b: Vec3| (b[0] - a[0]).hypot(b[1] - a[1]);
        let whole: f64 = points.windows(2).map(|w| far(w[0], w[1])).sum();
        let mut gone = 0.0;
        for i in 1..points.len() {
            gone += far(points[i - 1], points[i]);
            points[i][2] = from[2] + (to[2] - from[2]) * gone / whole;
        }
        Self {
            points,
            length: way.length,
            moment_arm: way.moment_arm,
        }
    }

    /// The place at a distance from the start of the line.
    #[must_use]
    pub fn at(&self, mut far: f64) -> Vec3 {
        let last = self.points.len() - 2;
        for (i, ends) in self.points.windows(2).enumerate() {
            let way = [0, 1, 2].map(|k| ends[1][k] - ends[0][k]);
            let long = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
            if far <= long || i == last {
                return [0, 1, 2].map(|k| ends[0][k] + way[k] * far / long);
            }
            far -= long;
        }
        self.points[last + 1]
    }
}

/// Direction of the forearm and direction to its front.
fn axes(angle: f64) -> [[f64; 2]; 2] {
    let (sin, cos) = angle.sin_cos();
    [[sin, -cos], [cos, sin]]
}

fn insertion(muscle: usize, angle: f64) -> Vec3 {
    let [down, ahead] = axes(angle);
    let [along, front, side] = INSERTIONS[muscle];
    [
        along * down[0] + front * ahead[0],
        -UPPER + along * down[1] + front * ahead[1],
        side,
    ]
}

/// Where the hand is, for an angle of the elbow.
#[must_use]
pub fn hand(angle: f64) -> Vec3 {
    let [down, _] = axes(angle);
    [LOWER * down[0], -UPPER + LOWER * down[1], 0.0]
}

/// Who decides about the signals to both muscles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Nerves {
    /// These signals, from 0 to 1.
    Signals([f64; 2]),
    /// The signals that bring the elbow to an angle and hold it there, against the weight.
    Hold {
        /// The angle in radians.
        angle: f64,
        /// How active the muscle that is not needed stays, from 0 to 1.
        tension: f64,
    },
}

/// The upper arm stands still, and the forearm turns around the elbow.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::elbow::{Elbow, Nerves};
///
/// let mut arm = Elbow::new();
/// arm.load = 5.0;
/// arm.nerves = Nerves::Hold { angle: 1.5, tension: 0.0 };
/// arm.advance(2.0);
/// assert!((arm.angle - 1.5).abs() < 0.01);
/// // The biceps pulls much harder than the 49 newtons that the weight has.
/// assert!(arm.forces()[0] > 300.0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Elbow {
    /// Biceps and triceps.
    pub units: [Unit; 2],
    /// Angle of the elbow in radians, 0 for a straight arm.
    pub angle: f64,
    /// How fast it bends.
    pub speed: f64,
    /// Angle between the upper arm and straight down.
    pub shoulder: f64,
    /// Mass in the hand in kilograms.
    pub load: f64,
    /// A push against the hand in newtons, across the forearm. A positive one bends the elbow.
    pub push: f64,
    /// Where the signals come from.
    pub nerves: Nerves,
    /// How tired both muscles are.
    pub fatigue: [Fatigue; 2],
    /// How many times faster than real ones they get tired and recover. They never do for 0.
    pub tires: f64,
}

impl Default for Elbow {
    fn default() -> Self {
        Self::new()
    }
}

impl Elbow {
    /// An arm that hangs down with slack muscles and a slightly bent elbow.
    #[must_use]
    pub fn new() -> Self {
        let angle = 0.3;
        Self {
            units: [0, 1].map(|m| Unit::new(MUSCLES[m], Cord::new(m, angle).length)),
            angle,
            speed: 0.0,
            shoulder: 0.0,
            load: 0.0,
            push: 0.0,
            nerves: Nerves::Signals([0.0; 2]),
            fatigue: [Fatigue::default(); 2],
            tires: 0.0,
        }
    }

    /// Both muscles as lines.
    #[must_use]
    pub fn cords(&self) -> [Cord; 2] {
        [0, 1].map(|m| Cord::new(m, self.angle))
    }

    /// The force in both tendons in newtons.
    #[must_use]
    pub fn forces(&self) -> [f64; 2] {
        let cords = self.cords();
        [0, 1].map(|m| self.units[m].force(cords[m].length))
    }

    /// The torques of both muscles at the elbow in newton meters. Positive ones bend it.
    #[must_use]
    pub fn torques(&self) -> [f64; 2] {
        let cords = self.cords();
        [0, 1].map(|m| self.units[m].force(cords[m].length) * cords[m].moment_arm)
    }

    /// The torque that is needed to hold the forearm and the weight against gravity.
    #[must_use]
    pub fn needed(&self) -> f64 {
        let first = MASS * CENTER + self.load * LOWER;
        GRAVITY * first * (self.shoulder + self.angle).sin()
    }

    /// Moment of inertia around the elbow.
    #[must_use]
    pub fn inertia(&self) -> f64 {
        INERTIA + MASS * CENTER * CENTER + self.load * LOWER * LOWER
    }

    /// What the nerves say to both muscles at the moment.
    #[must_use]
    pub fn signals(&self) -> [f64; 2] {
        let (goal, tension) = match self.nerves {
            Nerves::Signals(signals) => return signals.map(|s| s.clamp(0.0, 1.0)),
            Nerves::Hold { angle, tension } => {
                (angle.clamp(LIMITS[0], LIMITS[1]), tension.clamp(0.0, 1.0))
            }
        };
        // Not too fast, and slower near the goal.
        let speed = (5.0 * (goal - self.angle)).clamp(-2.5, 2.5);
        let faster = (20.0 * (speed - self.speed)).clamp(-25.0, 25.0);
        let torque = self.needed() + self.inertia() * faster + DAMPING * self.speed;
        let cords = self.cords();
        // What both muscles give if they stand still and only keep their tension.
        let calm = [0, 1].map(|m| {
            let mut unit = self.units[m];
            unit.activation = tension;
            unit.settle(cords[m].length);
            unit.force(cords[m].length) * cords[m].moment_arm
        });
        let missing = torque - calm[0] - calm[1];
        // One of them has to do the rest, and it can only pull.
        let works = usize::from(missing < 0.0);
        let force = (calm[works] + missing) / cords[works].moment_arm;
        let mut signals = [tension; 2];
        signals[works] = activation_for(&self.units[works].muscle, cords[works].length, force)
            .clamp(tension, 1.0);
        signals
    }

    /// Moves the arm by `time` seconds, in steps of a millisecond.
    pub fn advance(&mut self, time: f64) {
        let steps = (time / STEP).round().max(1.0) as usize;
        let step = time / steps as f64;
        for _ in 0..steps {
            let signals = self.signals();
            let [bends, stretches] = self.torques();
            let torque = bends + stretches - self.needed() + LOWER * self.push;
            let inertia = self.inertia();
            self.speed = (self.speed + step * torque / inertia) / (1.0 + step * DAMPING / inertia);
            self.angle += step * self.speed;
            if self.angle < LIMITS[0] || self.angle > LIMITS[1] {
                self.angle = self.angle.clamp(LIMITS[0], LIMITS[1]);
                self.speed = 0.0;
            }
            let cords = self.cords();
            for (m, unit) in self.units.iter_mut().enumerate() {
                // Tired fibers do not answer to a signal.
                let fatigue = &mut self.fatigue[m];
                unit.advance(signals[m].min(fatigue.left()), cords[m].length, step);
                fatigue.advance(unit.activation, self.tires * step);
            }
        }
    }

    /// Holds the arm still where it is, with the signals that this needs.
    pub fn rest(&mut self) {
        self.speed = 0.0;
        let (signals, cords) = (self.signals(), self.cords());
        for ((unit, signal), cord) in self.units.iter_mut().zip(signals).zip(cords) {
            unit.activation = signal;
            unit.settle(cord.length);
        }
    }
}

/// The bodies of both muscles, out of soft matter that keeps its volume.
///
/// Each belly is as long as the fibers of its muscle say. It lies on the bone, so it can only bulge
/// to the outside.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::elbow::{Elbow, Shape};
///
/// let arm = Elbow::new();
/// let mut shape = Shape::new(&arm);
/// shape.follow(&arm, 0.1);
/// assert!((shape.bellies[0].volume() - 1.0).abs() < 0.02);
/// ```
#[derive(Debug, Clone)]
pub struct Shape {
    /// The body of the biceps and of the triceps.
    pub bellies: [Flesh; 2],
}

impl Shape {
    /// Bodies that fit to an arm.
    #[must_use]
    pub fn new(arm: &Elbow) -> Self {
        let mut shape = Self {
            bellies: [0, 1].map(|m| {
                let long = belly(m, MUSCLES[m].fiber);
                // The volume grows with the square of the radius.
                let trial = Flesh::new(long, 0.02, SLICES, 0.0).cubic_meters();
                let radius = 0.02 * (VOLUMES[m] / trial).sqrt();
                let mut flesh = Flesh::new(long, radius, SLICES, 0.0);
                flesh.bone = Some(HUMERUS);
                flesh.place(ends(arm, m));
                flesh
            }),
        };
        shape.follow(arm, 0.5);
        shape
    }

    /// Lets the bodies follow the arm for `time` seconds.
    pub fn follow(&mut self, arm: &Elbow, time: f64) {
        let (sin, cos) = arm.shoulder.sin_cos();
        for (m, flesh) in self.bellies.iter_mut().enumerate() {
            // Straight down, seen from the upper arm.
            flesh.gravity = [-GRAVITY * sin, -GRAVITY * cos, 0.0];
            flesh.activation = arm.units[m].activation;
            flesh.tied = Some(ends(arm, m));
            flesh.advance(time);
        }
    }
}

/// How long the body of a muscle is, together with the tendon at both of its ends, if its fibers have
/// this length.
fn belly(muscle: usize, fiber: f64) -> f64 {
    let part = Flesh::tendon_part(SLICES);
    SPARE[muscle] + (MUSCLES[muscle].fiber + SPARE[muscle]) * part / (1.0 - part) + fiber
}

/// Where the belly of a muscle starts and ends on its line.
fn ends(arm: &Elbow, muscle: usize) -> [Vec3; 2] {
    let cord = Cord::new(muscle, arm.angle);
    let start = LEADS[muscle];
    // Always a bit of tendon at the lower end.
    let end = (start + belly(muscle, arm.units[muscle].fiber)).min(cord.length - 0.01);
    [cord.at(start), cord.at(end)]
}
