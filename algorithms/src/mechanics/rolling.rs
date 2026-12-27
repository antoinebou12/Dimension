//! Things that roll: a wheel that rolls, slips or stands still, and what slows it down.
//!
//! The lowest point of a rolling wheel stands still on the ground, so friction there takes no energy.
//! But the ground gives way under the wheel, and it does not push back as hard behind the wheel as in
//! front of it. The push of the ground therefore acts a small length `b` in front of the middle. This
//! gives the moment `b N` against the rolling, with the normal force `N`. For the way of the wheel, it
//! counts like a coefficient of friction `b / R`, which is often a hundred times smaller than the one
//! of a sliding block.
//!
//! [`Wheel::step`] moves a wheel under two limits: friction can change the speed only by a certain
//! amount, and the moment can change the spin only by a certain amount. A step costs a few dozen
//! operations and has no loop. [`Bed`] calculates `b` for soft ground.
//!
//! Sources:
//! - K. L. Johnson, "Contact Mechanics", 1985, section 9.1 for the loss in the material and section 9.5
//!   for rolling friction.
//! - T. Idema, "Mechanics and Relativity", 2018, section 5.8, for a body that slides first and then
//!   rolls.
//! - S. J. Ling, J. Sanny, W. Moebs, "University Physics", 2016, section 11.1, for the slope.

use std::f64::consts::PI;

/// A round body and the ground under it.
///
/// Friction and shift cannot be negative. Such a number, or NaN, counts as 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    /// Radius `R` in meters.
    pub radius: f64,
    /// Moment of inertia for a mass and a radius of 1. It must be larger than 0. See [`Wheel::BALL`],
    /// [`Wheel::CYLINDER`] and [`Wheel::RING`].
    pub inertia: f64,
    /// Coefficient of friction between the body and the ground.
    pub grip: f64,
    /// Distance `b` in meters between the middle and the place in front of it where the ground pushes.
    pub shift: f64,
}

/// What a wheel does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rolling {
    /// It stands still.
    Rests,
    /// Its lowest point stands still on the ground.
    Rolls,
    /// Its lowest point moves over the ground.
    Slips,
}

/// Where a wheel is and how it moves. All energies are for a mass of 1 kg.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// Way along the ground in meters.
    pub place: f64,
    /// Speed in m/s.
    pub speed: f64,
    /// Angle that the wheel has turned, in radians.
    pub angle: f64,
    /// Turning speed in radians per second. It is positive when the wheel rolls forward.
    pub spin: f64,
    /// Heat from slipping in joules.
    pub slip_heat: f64,
    /// Heat from the rolling resistance in joules.
    pub roll_heat: f64,
}

/// Moves a number towards 0 by at most `by`.
fn shrink(value: f64, by: f64) -> f64 {
    (value.abs() - by).max(0.0).copysign(value)
}

impl Wheel {
    /// Inertia of a solid ball.
    pub const BALL: f64 = 2.0 / 5.0;
    /// Inertia of a solid cylinder.
    pub const CYLINDER: f64 = 1.0 / 2.0;
    /// Inertia of a thin ring, with all of its mass at the outside.
    pub const RING: f64 = 1.0;

    /// The rolling resistance as a coefficient, `b / R`.
    #[must_use]
    pub fn resistance(&self) -> f64 {
        self.shift.max(0.0) / self.radius
    }

    /// Lets a step of time pass. Returns what the wheel does at its end, and the acceleration by
    /// friction.
    ///
    /// `pull` is the acceleration by all other forces along the ground, and `press` the normal force
    /// per mass. On a slope, they are `g sin` and `g cos` of its angle.
    ///
    /// First suppose that the wheel does not slip. Then its speed and the speed of its rim are equal
    /// at the end of the step. Friction slows one down as much as it speeds up the other, so it
    /// cancels out of their sum, and only the rolling resistance is left. This gives the speed, and
    /// the friction that is needed for it. If the ground cannot give so much, the wheel slips, and
    /// friction has its full size.
    ///
    /// Both limits belong to the motion at the end of the step, so a wheel stops without a tremble,
    /// and no step is too long. The heat is exact for the step: energy never gets lost.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::rolling::{Motion, Rolling, Wheel};
    ///
    /// let ball = Wheel { radius: 0.1, inertia: Wheel::BALL, grip: 0.3, shift: 0.0 };
    /// // It starts without spin, like a bowling ball. When it has begun to roll, 5/7 of its speed
    /// // is left, whatever the grip is.
    /// let mut motion = Motion { speed: 7.0, ..Motion::default() };
    /// while ball.step(&mut motion, 0.0, 9.81, 0.01).0 == Rolling::Slips {}
    /// assert!((motion.speed - 5.0).abs() < 1e-12);
    /// ```
    pub fn step(&self, motion: &mut Motion, pull: f64, press: f64, step: f64) -> (Rolling, f64) {
        let press = press.max(0.0) * step;
        let most = self.grip.max(0.0) * press;
        let drag = self.resistance() * press;
        // The speed of the rim is easier to compare with the speed of the wheel than the spin.
        let (speed, rim) = (motion.speed, motion.spin * self.radius);
        let free = speed + pull * step;

        let together = shrink(free + self.inertia * rim, drag) / (1.0 + self.inertia);
        let needed = together - free;
        let (new_speed, new_rim, friction, state) = if needed.abs() <= most {
            let state = if together == 0.0 {
                Rolling::Rests
            } else {
                Rolling::Rolls
            };
            (together, together, needed, state)
        } else {
            let friction = most.copysign(needed);
            let rim = shrink(self.inertia * rim - friction, drag) / self.inertia;
            (free + friction, rim, friction, Rolling::Slips)
        };

        // All forces are constant during the step, so the mean of the old and the new speed is exact.
        let mean = [0.5 * (speed + new_speed), 0.5 * (rim + new_rim)];
        let moment = self.inertia * (rim - new_rim) - friction;
        motion.slip_heat -= friction * (mean[0] - mean[1]);
        motion.roll_heat += moment * mean[1];
        motion.place += step * mean[0];
        motion.angle += step * mean[1] / self.radius;
        motion.speed = new_speed;
        motion.spin = new_rim / self.radius;
        (state, if step > 0.0 { friction / step } else { 0.0 })
    }

    /// Energy of the motion for a mass of 1 kg, in joules.
    #[must_use]
    pub fn energy(&self, motion: &Motion) -> f64 {
        let rim = motion.spin * self.radius;
        0.5 * (motion.speed * motion.speed + self.inertia * rim * rim)
    }

    /// Speed at which a wheel begins to roll on flat ground, without rolling resistance.
    ///
    /// It is `speed / (1 + inertia)` for a start without spin: 5/7 for a ball, 2/3 for a cylinder and
    /// 1/2 for a ring. The grip only decides how long it takes.
    #[must_use]
    pub fn rolling_speed(&self, speed: f64, spin: f64) -> f64 {
        (speed + self.inertia * spin * self.radius) / (1.0 + self.inertia)
    }

    /// Steepest slope in radians on which the wheel rolls down without slipping.
    ///
    /// Without rolling resistance, its tangent is `grip · (1 + 1 / inertia)`: 3.5 times the grip for a
    /// ball, 3 times for a cylinder and 2 times for a ring.
    #[must_use]
    pub fn slip_angle(&self) -> f64 {
        let grip = self.grip.max(0.0);
        ((grip * (1.0 + self.inertia) - self.resistance()) / self.inertia)
            .max(grip)
            .atan()
    }

    /// Steepest slope in radians on which the wheel stands still. Its tangent is `b / R`, or the grip
    /// where that is smaller.
    #[must_use]
    pub fn resting_angle(&self) -> f64 {
        self.resistance().min(self.grip.max(0.0)).atan()
    }

    /// Way until a rolling wheel stops on flat ground: its energy divided by the force `b N / R`.
    #[must_use]
    pub fn stopping_distance(&self, speed: f64, gravity: f64) -> f64 {
        0.5 * speed * speed * (1.0 + self.inertia) / (self.resistance() * gravity)
    }
}

/// Soft ground: a bed of springs that do not know of each other, and that give back only a part of
/// the work.
///
/// A spring pushes back with `stiffness · depth` while the wheel presses it down. On the way up, it
/// pushes less than that, by the factor `(depth / deepest)ⁿ`. So the pressure has no jump, and the
/// share `loss = n / (n + 2)` of the work becomes heat. Real materials have other curves, but the same
/// kind of loop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    /// Pressure per depth in N/m³.
    pub stiffness: f64,
    /// Width of the wheel in meters.
    pub width: f64,
    /// Share of the work that does not come back, from 0 to less than 1.
    pub loss: f64,
}

/// Where a wheel touches soft ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    /// Half of the length of the contact in meters.
    pub half: f64,
    /// How deep the wheel sinks in, in meters.
    pub depth: f64,
    /// Distance `b` in meters between the middle and the place in front of it where the ground pushes.
    pub shift: f64,
}

impl Bed {
    /// The power of the depth that the pressure follows on the way up.
    fn power(&self) -> f64 {
        1.0 + 2.0 * self.loss / (1.0 - self.loss)
    }

    /// How a wheel with this radius rolls under a load in newtons.
    ///
    /// The depth under a round wheel is `(half² − x²) / 2R`. The sum of all springs has to carry the
    /// load, which gives the length of the contact. The place of the push is their mean place.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::rolling::Bed;
    ///
    /// let mat = Bed { stiffness: 1.4e7, width: 0.04, loss: 0.4 };
    /// let [small, large] = [0.1, 0.4].map(|radius| mat.footprint(400.0, radius).shift / radius);
    /// // A wheel with four times the radius has less than half of the resistance.
    /// assert!(large < 0.4 * small);
    /// ```
    #[must_use]
    pub fn footprint(&self, load: f64, radius: f64) -> Footprint {
        let power = self.power();
        // Sums of (1 − t²)ᵖ and t (1 − t²)ᵖ for t from 0 to 1, in front of the middle and behind it.
        let carries = 2.0 / 3.0 + even_sum(power);
        let turns = 0.25 - 0.5 / (power + 1.0);
        let half = (2.0 * radius * load / (self.stiffness * self.width * carries)).cbrt();
        Footprint {
            half,
            depth: half * half / (2.0 * radius),
            shift: half * turns / carries,
        }
    }

    /// Pressure in N/m² at a place in the contact. `ahead` is measured from the middle in the
    /// direction of rolling, in meters.
    #[must_use]
    pub fn pressure(&self, footprint: &Footprint, ahead: f64) -> f64 {
        let t = ahead / footprint.half;
        let depth = (1.0 - t * t).max(0.0);
        let power = if ahead < 0.0 { self.power() } else { 1.0 };
        self.stiffness * footprint.depth * depth.powf(power)
    }

    /// Work that becomes heat on each meter, in joules: the loss of all springs that the wheel presses
    /// down on this meter. It is the same as the force `b N / R`, which pulls the wheel back.
    #[must_use]
    pub fn lost_per_meter(&self, footprint: &Footprint) -> f64 {
        0.5 * self.loss * self.stiffness * self.width * footprint.depth * footprint.depth
    }
}

/// The integral of `(1 − t²)ᵖ` from 0 to 1.
///
/// With `t = sin a` it is the integral of `cos^(2p + 1)`, which is smooth, so that Simpson's rule needs
/// only a few points.
fn even_sum(power: f64) -> f64 {
    const STEPS: usize = 64;
    let step = 0.5 * PI / STEPS as f64;
    let at = |i: usize| (i as f64 * step).cos().max(0.0).powf(2.0 * power + 1.0);
    let inner: f64 = (1..STEPS).map(|i| [2.0, 4.0][i % 2] * at(i)).sum();
    (at(0) + inner + at(STEPS)) * step / 3.0
}
