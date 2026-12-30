//! A muscle whose tendon gives way a little.
//!
//! [`Muscle`] alone pulls at the bone directly. In a real arm, a tendon lies between them, which is
//! an elastic string. At the full force of the muscle it is about 4 percent longer than at rest. So
//! the fibers can get shorter while the bone still stands, and the tendon stores energy like a
//! spring.
//!
//! The fibers and the tendon hang on each other like the links of a chain, so both have the same
//! force at each moment. This decides how fast the fibers get shorter: [`Unit::advance`] looks for
//! the length at the end of the step at which both forces are equal. Because it asks for the forces
//! at the end and not at the start, the stiff tendon can not make the step explode.
//!
//! The curve of the tendon is from D. G. Thelen, *Adjustment of muscle mechanics model parameters to
//! simulate dynamic contractions in older adults*, 2003. The small friction in the fibers, without
//! which an inactive muscle would have no answer, is from M. Millard, T. Uchida, A. Seth and
//! S. L. Delp, *Flexing computational muscle*, 2013.

use super::{Muscle, by_length, by_speed, excite, passive};

/// How much longer a tendon is at the full force of its muscle, as a part of its length.
pub const FULL_STRAIN: f64 = 0.04;
/// Up to this strain, the wavy threads of a tendon get straight, and it is still soft.
const TOE: f64 = 0.609 * FULL_STRAIN;
/// The force at the end of the soft part.
const TOE_FORCE: f64 = 0.33;
/// How quickly the soft part gets stiff.
const BEND: f64 = 3.0;
/// The slope after it.
const SLOPE: f64 = 1.712 / FULL_STRAIN;
/// Friction in the fibers at their largest speed, compared to their strength.
const FRICTION: f64 = 0.1;

/// The force of a tendon that is longer than at rest by this part, compared to the strength of its
/// muscle. A tendon can not push.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::tendon::{FULL_STRAIN, pull, strain};
///
/// assert_eq!(pull(-0.1), 0.0);
/// assert!((pull(FULL_STRAIN) - 1.0).abs() < 1e-3);
/// assert!((strain(pull(0.03)) - 0.03).abs() < 1e-12);
/// ```
#[must_use]
pub fn pull(strain: f64) -> f64 {
    if strain <= 0.0 {
        0.0
    } else if strain <= TOE {
        TOE_FORCE * (BEND * strain / TOE).exp_m1() / BEND.exp_m1()
    } else {
        TOE_FORCE + SLOPE * (strain - TOE)
    }
}

/// How much longer a tendon is that holds this force. The opposite of [`pull`].
#[must_use]
pub fn strain(force: f64) -> f64 {
    if force <= 0.0 {
        0.0
    } else if force <= TOE_FORCE {
        TOE / BEND * (force / TOE_FORCE * BEND.exp_m1()).ln_1p()
    } else {
        TOE + (force - TOE_FORCE) / SLOPE
    }
}

/// A muscle and its elastic tendon, with the state that they have at the moment.
///
/// The `tendon` of the muscle is its length at rest here.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::{Muscle, tendon::Unit};
///
/// let biceps = Muscle { strength: 1000.0, fiber: 0.13, tendon: 0.15, fastest: 10.0 };
/// let mut unit = Unit::new(biceps, 0.28);
/// // A full signal, while both ends are held where they are.
/// for _ in 0..500 {
///     unit.advance(1.0, 0.28, 1e-3);
/// }
/// // The fibers got shorter because the tendon got longer, and both pull with the same force.
/// assert!(unit.fiber < 0.13 && unit.force(0.28) > 950.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    /// Strength and sizes.
    pub muscle: Muscle,
    /// How active the fibers are, from 0 to 1.
    pub activation: f64,
    /// Length of the fibers in meters.
    pub fiber: f64,
    /// How fast the fibers get shorter, where 1 is the fastest they can.
    pub speed: f64,
}

impl Unit {
    /// A muscle that rests, if it is `whole` meters long with its tendon.
    #[must_use]
    pub fn new(muscle: Muscle, whole: f64) -> Self {
        let mut unit = Self {
            muscle,
            activation: 0.0,
            fiber: muscle.fiber,
            speed: 0.0,
        };
        unit.settle(whole);
        unit
    }

    /// Length of the fibers, compared to the one at which they are strongest.
    #[must_use]
    pub fn stretch(&self) -> f64 {
        self.fiber / self.muscle.fiber
    }

    /// How much longer the tendon is than at rest, as a part of its length.
    #[must_use]
    pub fn strain(&self, whole: f64) -> f64 {
        (whole - self.fiber) / self.muscle.tendon - 1.0
    }

    /// The force in the tendon in newtons, which is also the force at the bones.
    #[must_use]
    pub fn force(&self, whole: f64) -> f64 {
        self.muscle.strength * pull(self.strain(whole))
    }

    /// Force of the fibers and force of the tendon, compared to the strength, if the fibers have this
    /// length and get shorter at this speed.
    fn both(&self, fiber: f64, speed: f64, whole: f64) -> [f64; 2] {
        let length = fiber / self.muscle.fiber;
        let active = self.activation * by_length(length) * by_speed(speed);
        let strain = (whole - fiber) / self.muscle.tendon - 1.0;
        [active + passive(length) - FRICTION * speed, pull(strain)]
    }

    /// Ranges for the length of the fibers at which both forces are equal, each half as long as the
    /// one before. The fibers win above this length, and the tendon below.
    fn ranges(&self, whole: f64, speed: impl Fn(f64) -> f64) -> impl Iterator<Item = [f64; 2]> {
        std::iter::successors(Some([0.0, whole.max(self.fiber)]), move |[low, high]| {
            let middle = 0.5 * (low + high);
            let [fibers, tendon] = self.both(middle, speed(middle), whole);
            Some(if fibers < tendon {
                [middle, *high]
            } else {
                [*low, middle]
            })
        })
    }

    /// The length of the fibers at which both forces are equal.
    fn search(&self, whole: f64, speed: impl Fn(f64) -> f64) -> f64 {
        let last = self.ranges(whole, speed).nth(48);
        last.map_or(self.fiber, |[low, high]| 0.5 * (low + high))
    }

    /// The speed of the fibers if they have this length after a step, where 1 is the fastest.
    fn speed_to(&self, fiber: f64, step: f64) -> f64 {
        (self.fiber - fiber) / (step * self.muscle.fiber * self.muscle.fastest)
    }

    /// Force of the fibers and force of the tendon in newtons, if the fibers had this length after a
    /// step of `step` seconds. [`advance`](Self::advance) looks for the length that makes them equal.
    #[must_use]
    pub fn compare(&self, fiber: f64, whole: f64, step: f64) -> [f64; 2] {
        let both = self.both(fiber, self.speed_to(fiber, step), whole);
        both.map(|part| self.muscle.strength * part)
    }

    /// The first ranges in which [`advance`](Self::advance) looks for the new length of the fibers,
    /// without a change of the activation. Each one is half as long as the one before.
    #[must_use]
    pub fn halvings(&self, whole: f64, step: f64, count: usize) -> Vec<[f64; 2]> {
        let speed = |fiber| self.speed_to(fiber, step);
        self.ranges(whole, speed).take(count).collect()
    }

    /// Waits until the fibers stand still, without a change of the activation.
    pub fn settle(&mut self, whole: f64) {
        self.fiber = self.search(whole, |_| 0.0);
        self.speed = 0.0;
    }

    /// Moves on by `step` seconds. `signal` is what the nerves say, and `whole` the length of the
    /// muscle with its tendon at the end of the step.
    pub fn advance(&mut self, signal: f64, whole: f64, step: f64) {
        self.activation = excite(self.activation, signal, step);
        let fiber = self.search(whole, |fiber| self.speed_to(fiber, step));
        self.speed = self.speed_to(fiber, step);
        self.fiber = fiber;
    }
}

/// How active a muscle has to be to hold a force in newtons, if it is `whole` meters long and does
/// not move. The answer is more than 1 if the muscle is too weak for it, and 0 if the force is there
/// without any signal.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::{Muscle, tendon::{activation_for, strain}};
///
/// let biceps = Muscle { strength: 1000.0, fiber: 0.13, tendon: 0.15, fastest: 10.0 };
/// // The fibers have their best length when the tendon holds half of the strength.
/// let whole = 0.13 + 0.15 * (1.0 + strain(0.5));
/// assert!((activation_for(&biceps, whole, 500.0) - 0.5).abs() < 1e-9);
/// ```
#[must_use]
pub fn activation_for(muscle: &Muscle, whole: f64, force: f64) -> f64 {
    let part = force / muscle.strength;
    let fiber = whole - muscle.tendon * (1.0 + strain(part));
    let length = (fiber / muscle.fiber).max(0.0);
    ((part - passive(length)) / by_length(length)).max(0.0)
}
