//! Muscles that move a skeleton.
//!
//! A muscle can only pull. How hard it pulls depends on three things: how strongly the nerves
//! excite it, how long it is right now, and how fast it is getting shorter. A. V. Hill measured this
//! in 1938, and simulations of people and animals still use his model.
//!
//! - [`Muscle`] is this model for a single muscle with its tendon.
//! - [`path`] lays a muscle around a joint like a string around a pulley.
//! - [`arm`] puts six muscles on a skeleton and finds out which of them have to pull.
//! - [`flesh`] is a muscle as soft matter, which gets thick when it gets short.
//! - [`tendon`] is the elastic string between a muscle and its bone.
//! - [`elbow`] is a joint in space with two muscles that work against each other.
//! - [`fatigue`] is how a muscle gets tired and recovers.
//! - [`pennate`] is a muscle whose fibers run at an angle, which makes it stronger and slower.
//!
//! The curves are from D. G. Thelen, *Adjustment of muscle mechanics model parameters to simulate
//! dynamic contractions in older adults*, 2003.

pub mod arm;
pub mod elbow;
pub mod fatigue;
pub mod flesh;
pub mod pennate;
pub mod tendon;

/// A place or an arrow in the plane.
pub type Vec2 = [f64; 2];

/// The part of its strength that a muscle has at this length. Both are 1 at its best length.
///
/// The force comes from two kinds of threads that overlap and pull on each other. If the muscle is
/// too long, they hardly overlap, and if it is too short, they are in each other's way.
#[inline]
#[must_use]
pub fn by_length(length: f64) -> f64 {
    let off = length - 1.0;
    (-off * off / 0.45).exp()
}

/// The part of its strength that a muscle has while it gets shorter at this speed, where 1 is the
/// fastest it can. A negative speed means that something pulls it longer.
///
/// This is Hill's curve. A fast muscle is weak, and a muscle that is pulled longer is stronger than
/// one at rest: putting a weight down is easier than lifting it.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::by_speed;
///
/// assert_eq!(by_speed(0.0), 1.0);
/// assert_eq!(by_speed(1.0), 0.0);
/// assert!(by_speed(0.25) < 0.4);
/// assert!(by_speed(-0.25) > 1.3);
/// ```
#[inline]
#[must_use]
pub fn by_speed(speed: f64) -> f64 {
    if speed >= 1.0 {
        0.0
    } else if speed >= 0.0 {
        (1.0 - speed) / (1.0 + 4.0 * speed)
    } else {
        // Up to half more than its strength, with the same slope at rest.
        let longer = (-speed).min(1.0);
        1.5 - 0.5 * (1.0 - longer) / (1.0 + 9.0 * longer)
    }
}

/// The force of a muscle that is only stretched and not excited, compared to its strength.
#[inline]
#[must_use]
pub fn passive(length: f64) -> f64 {
    if length <= 1.0 {
        0.0
    } else {
        ((4.0 * (length - 1.0) / 0.6).exp() - 1.0) / (4.0_f64.exp() - 1.0)
    }
}

/// How active a muscle is after some time. `signal` is what the nerves say, from 0 to 1.
///
/// Calcium has to flow into the muscle before it pulls, and it has to be pumped out again before the
/// muscle relaxes. That takes about 10 and 40 milliseconds.
#[must_use]
pub fn excite(activation: f64, signal: f64, time: f64) -> f64 {
    let slow = 0.5 + 1.5 * activation;
    let delay = if signal > activation {
        0.01 * slow
    } else {
        0.04 / slow
    };
    activation + (signal - activation) * (1.0 - (-time / delay).exp())
}

/// One muscle with its tendon, which does not stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Muscle {
    /// The largest force at rest, in newtons.
    pub strength: f64,
    /// Length of the fibers at which they are strongest, in meters.
    pub fiber: f64,
    /// Length of the tendons at both ends together, in meters.
    pub tendon: f64,
    /// The fastest that it can get shorter, in lengths of its fibers per second.
    pub fastest: f64,
}

impl Muscle {
    /// Length of the fibers, compared to the best one, if the whole muscle is `whole` meters long.
    #[must_use]
    pub fn stretch(&self, whole: f64) -> f64 {
        ((whole - self.tendon) / self.fiber).max(0.0)
    }

    /// The force of the fibers at full activation, and the force that is there anyway, both in
    /// newtons. `speed` is how fast the whole muscle gets shorter, in meters per second.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::muscle::Muscle;
    ///
    /// let biceps = Muscle { strength: 1000.0, fiber: 0.12, tendon: 0.25, fastest: 10.0 };
    /// assert_eq!(biceps.forces(0.37, 0.0), [1000.0, 0.0]);
    /// ```
    #[must_use]
    pub fn forces(&self, whole: f64, speed: f64) -> [f64; 2] {
        let length = self.stretch(whole);
        let speed = speed / (self.fiber * self.fastest);
        [
            self.strength * by_length(length) * by_speed(speed),
            self.strength * passive(length),
        ]
    }

    /// The whole force in newtons.
    #[must_use]
    pub fn force(&self, activation: f64, whole: f64, speed: f64) -> f64 {
        let [active, rest] = self.forces(whole, speed);
        activation * active + rest
    }
}

/// A round part of a bone that a muscle can not go through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulley {
    /// The middle, which is also the joint.
    pub center: Vec2,
    /// Distance from the middle to the muscle.
    pub radius: f64,
    /// Whether the muscle passes clockwise around the middle, on its way from the first to the
    /// second end.
    pub clockwise: bool,
}

/// The way of a muscle from one bone to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Path {
    /// Its length.
    pub length: f64,
    /// How much shorter it gets if the second bone turns counterclockwise by one radian. This is
    /// also the torque in newton meters that a force of one newton gives. Negative if the muscle
    /// turns the bone clockwise.
    pub moment_arm: f64,
    /// Where it touches the pulley first and last, if it does, as angles around the middle.
    pub touch: Option<[f64; 2]>,
}

/// The shortest way from a point on one bone to a point on the next one, around the joint between
/// them.
///
/// # Panics
///
/// If one of the points is inside of the pulley.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::{Pulley, path};
///
/// // From above the joint to below it. The straight way would go through the pulley.
/// let pulley = Pulley { center: [0.0, 0.0], radius: 0.02, clockwise: true };
/// let way = path([0.0, 0.1], [0.0, -0.1], pulley);
/// assert!(way.touch.is_some() && way.length > 0.2);
/// assert_eq!(way.moment_arm, 0.02);
/// ```
#[must_use]
pub fn path(from: Vec2, to: Vec2, pulley: Pulley) -> Path {
    let Pulley {
        center,
        radius,
        clockwise,
    } = pulley;
    let [a, b] = [from, to].map(|p| [p[0] - center[0], p[1] - center[1]]);
    let [far_a, far_b] = [a, b].map(|p| p[0].hypot(p[1]));
    assert!(
        far_a >= radius && far_b >= radius,
        "both ends must be outside of the pulley"
    );
    let [angle_a, angle_b] = [a, b].map(|p| p[1].atan2(p[0]));
    let sign = if clockwise { -1.0 } else { 1.0 };
    let turn = (sign * (angle_b - angle_a)).rem_euclid(std::f64::consts::TAU);
    // From each end, a straight piece goes to the place where it touches the circle.
    let [open_a, open_b] = [far_a, far_b].map(|far| (radius / far).acos());
    let around = turn - open_a - open_b;
    if around > 0.0 {
        let straight = |far: f64| (far * far - radius * radius).sqrt();
        return Path {
            length: straight(far_a) + straight(far_b) + radius * around,
            moment_arm: -sign * radius,
            touch: Some([angle_a + sign * open_a, angle_b - sign * open_b]),
        };
    }
    let way = [b[0] - a[0], b[1] - a[1]];
    let length = way[0].hypot(way[1]);
    Path {
        length,
        moment_arm: (way[0] * b[1] - way[1] * b[0]) / length.max(1e-12),
        touch: None,
    }
}
