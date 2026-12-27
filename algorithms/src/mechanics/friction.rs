//! Dry friction: things that stick, slide, squeak, and curve on a surface with a grain.
//!
//! Friction can take any value up to a limit, and only the limit is known: `μ N` by Coulomb, with
//! the normal force `N`. In a plane, all possible friction forces together form a flat shape around
//! zero, the limit curve. While a thing slides, friction is the one force of this shape that takes
//! away the most energy. This is the principle of maximum dissipation.
//!
//! In a computer, this gives a simple rule: compute the velocity without friction, and then subtract
//! the closest velocity that friction can reach, see [`Limit::nearest`]. If friction can reach all of
//! it, the thing stops, exactly and without a tremble. A step costs a few dozen operations.
//!
//! The law with a limit curve and maximum dissipation is from Goyal, Ruina and Papadopoulos,
//! *Planar sliding with dry friction*, 1991. Walker and Leine write it as a normal cone inclusion in
//! *Set-valued anisotropic dry friction laws*, 2019.
//!
//! A thing that turns in place slides too. How soon friction stops it depends on where it touches
//! the ground, see [`Puck`].
//!
//! For friction that is the same in all directions, the whole rule fits into a few lines:
//!
//! ```
//! /// `pull` is the acceleration by all other forces, and `press` the normal force per mass.
//! fn slide(v: [f64; 2], pull: [f64; 2], press: f64, friction: f64, step: f64) -> [f64; 2] {
//!     let free = [v[0] + step * pull[0], v[1] + step * pull[1]];
//!     let speed = free[0].hypot(free[1]);
//!     let most = friction * press * step; // friction can take away this much speed
//!     if speed <= most {
//!         return [0.0, 0.0];
//!     }
//!     let left = 1.0 - most / speed;
//!     [left * free[0], left * free[1]]
//! }
//! # use algorithms::mechanics::friction::Surface;
//! # let same = Surface::even(0.4).step([1.0, 2.0], [0.5, 0.0], 9.81, 0.1).velocity;
//! # let ours = slide([1.0, 2.0], [0.5, 0.0], 9.81, 0.4, 0.1);
//! # assert!((ours[0] - same[0]).hypot(ours[1] - same[1]) < 1e-12);
//! # assert_eq!(slide([0.1, 0.0], [0.0, 0.0], 9.81, 0.4, 0.1), [0.0, 0.0]);
//! ```

/// The limit curve of a surface: the friction coefficient for each direction of sliding.
///
/// `x` is the direction of the grain. The curve consists of four quarters of ellipses that meet
/// without a corner, so forward and backward may differ. This is a simple choice that covers three
/// cases: a circle (the same in all directions), an ellipse (anisotropic, like wood), and different
/// halves (asymmetric, like skins under skis).
///
/// Friction never pushes a thing forward, so a coefficient below 0 (or NaN) counts as 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    /// Coefficient for sliding towards +x and towards −x.
    pub along: [f64; 2],
    /// Coefficient for sliding towards +y and towards −y.
    pub across: [f64; 2],
}

impl Limit {
    /// The same friction in all directions.
    #[must_use]
    pub const fn circle(coefficient: f64) -> Self {
        Self::ellipse(coefficient, coefficient)
    }

    /// Friction along the grain and across it.
    #[must_use]
    pub const fn ellipse(along: f64, across: f64) -> Self {
        Self {
            along: [along; 2],
            across: [across; 2],
        }
    }

    /// Friction that depends on forward, backward and sideways.
    #[must_use]
    pub const fn one_way(forward: f64, backward: f64, sideways: f64) -> Self {
        Self {
            along: [forward, backward],
            across: [sideways; 2],
        }
    }

    /// The same shape with other sizes.
    #[must_use]
    pub fn scaled(&self, factor: f64) -> Self {
        Self {
            along: self.along.map(|v| factor * v),
            across: self.across.map(|v| factor * v),
        }
    }

    /// Half axes of the quarter that belongs to sliding in this direction.
    fn quarter(&self, direction: [f64; 2]) -> [f64; 2] {
        let side = |v: f64| usize::from(v < 0.0);
        // `max` also turns NaN into 0.
        [
            self.along[side(direction[0])].max(0.0),
            self.across[side(direction[1])].max(0.0),
        ]
    }

    /// Friction force on something that slides with this velocity, for a normal force of 1.
    ///
    /// Of all forces inside of the limit curve, this one takes away the most energy. For an ellipse
    /// with the half axes `a` and `b`, it is `−(a² vx, b² vy) / √(a² vx² + b² vy²)`. It points
    /// straight back only if friction is the same in all directions, or along an axis.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::friction::Limit;
    ///
    /// // Three times as much friction across the grain. A block that slides at 45° feels a force
    /// // that points mostly across, so it turns towards the grain.
    /// let [along, across] = Limit::ellipse(0.2, 0.6).sliding([1.0, 1.0]);
    /// assert!((across / along - 9.0).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn sliding(&self, velocity: [f64; 2]) -> [f64; 2] {
        let [a, b] = self.quarter(velocity);
        let size = (a * velocity[0]).hypot(b * velocity[1]);
        if size == 0.0 {
            return [0.0; 2];
        }
        [-a * a * velocity[0] / size, -b * b * velocity[1] / size]
    }

    /// Whether friction can hold against a pull, both for a normal force of 1.
    #[must_use]
    pub fn holds(&self, pull: [f64; 2]) -> bool {
        // Friction points against the pull, so it belongs to sliding in the direction of the pull.
        let [a, b] = self.quarter(pull);
        // Without a division, an axis of length 0 needs no special case.
        (pull[0] * b).hypot(pull[1] * a) <= a * b && pull[0].abs() <= a && pull[1].abs() <= b
    }

    /// The limit curve as a closed line: friction forces for a normal force of 1.
    ///
    /// The force for sliding forward is on the backward side.
    pub fn curve(&self, count: usize) -> impl Iterator<Item = [f64; 2]> + use<> {
        let limit = *self;
        (0..=count).map(move |i| {
            let angle = std::f64::consts::TAU * i as f64 / count as f64;
            let direction = [angle.cos(), angle.sin()];
            let [a, b] = limit.quarter(direction);
            [-a * direction[0], -b * direction[1]]
        })
    }

    /// The point inside of the turned limit curve that is closest to `point`.
    ///
    /// Turned means that the curve shows what friction can stop, so it lies on the side of the
    /// motion. A point inside comes back unchanged. For a point outside, the line to the result
    /// meets the curve at a right angle, which is what maximum dissipation asks for.
    ///
    /// The point on the ellipse is `(a² x / (t + a²), b² y / (t + b²))` with an unknown `t` > 0. One
    /// equation gives `t`, and it falls so evenly that Newton's method never misses it from the
    /// left side (Eberly, *Distance from a point to an ellipse*).
    #[must_use]
    pub fn nearest(&self, point: [f64; 2]) -> [f64; 2] {
        if self.holds(point) {
            return point;
        }
        let [a, b] = self.quarter(point);
        let (x, y) = (point[0].abs(), point[1].abs());
        // A flat shape is only a line.
        if a == 0.0 || b == 0.0 {
            return [x.min(a).copysign(point[0]), y.min(b).copysign(point[1])];
        }
        let (aa, bb) = (a * a, b * b);
        // Start where the larger of the two parts alone reaches 1. That is left of the solution, and
        // never below 0, so nothing is divided by zero.
        let mut t = (a * x - aa).max(b * y - bb).max(0.0);
        for _ in 0..60 {
            let (u, v) = (a * x / (t + aa), b * y / (t + bb));
            let error = u * u + v * v - 1.0;
            let slope = 2.0 * (u * u / (t + aa) + v * v / (t + bb));
            let step = error / slope;
            t += step;
            if step <= 1e-15 * (t + aa.max(bb)) {
                break;
            }
        }
        [
            (aa * x / (t + aa)).copysign(point[0]),
            (bb * y / (t + bb)).copysign(point[1]),
        ]
    }
}

/// What friction did during a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// The new velocity.
    pub velocity: [f64; 2],
    /// Acceleration by friction, as a mean over the step.
    pub friction: [f64; 2],
}

impl Step {
    /// Whether friction holds the thing at its place.
    #[must_use]
    pub fn sticks(&self) -> bool {
        self.velocity == [0.0; 2]
    }
}

/// A surface with friction. It may hold a thing at rest better than a thing that slides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// The limit for a thing at rest (static friction). Where it is smaller than `sliding`, the
    /// larger one holds the thing: sliding friction that can stop it can also keep it at rest.
    pub resting: Limit,
    /// The limit while the thing slides (kinetic friction).
    pub sliding: Limit,
}

impl Surface {
    /// The same static and kinetic friction, in all directions.
    #[must_use]
    pub const fn even(coefficient: f64) -> Self {
        Self {
            resting: Limit::circle(coefficient),
            sliding: Limit::circle(coefficient),
        }
    }

    /// New velocity after a step, with all other forces as one acceleration `pull`.
    ///
    /// `press` is the normal force divided by the mass, so `9.81` on a flat floor. Friction is
    /// implicit: it fits to the velocity at the end of the step, not to the one at the start. So the
    /// step is stable for any length, and friction alone never adds energy.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::friction::Surface;
    ///
    /// // A block with 1 m/s on a floor with μ = 0.5 stops after 0.2 seconds, and then stays.
    /// let (floor, mut velocity) = (Surface::even(0.5), [1.0, 0.0]);
    /// for _ in 0..21 {
    ///     velocity = floor.step(velocity, [0.0, 0.0], 9.81, 0.01).velocity;
    /// }
    /// assert_eq!(velocity, [0.0, 0.0]);
    /// ```
    #[must_use]
    pub fn step(&self, velocity: [f64; 2], pull: [f64; 2], press: f64, step: f64) -> Step {
        let free = [0, 1].map(|k| velocity[k] + step * pull[k]);
        let reach = step * press.max(0.0);
        let rests = velocity == [0.0; 2] && self.resting.scaled(reach).holds(free);
        let stopped = if rests {
            free
        } else {
            self.sliding.scaled(reach).nearest(free)
        };
        Step {
            velocity: [0, 1].map(|k| free[k] - stopped[k]),
            friction: stopped.map(|v| if step > 0.0 { -v / step } else { 0.0 }),
        }
    }

    /// The step that most people write first: friction with its full size, against the velocity at
    /// the start of the step.
    ///
    /// It cannot stop. When the velocity is small, friction pushes the thing past zero, and in the
    /// next step it pushes back. This function is here to show the problem.
    #[must_use]
    pub fn naive_step(&self, velocity: [f64; 2], pull: [f64; 2], press: f64, step: f64) -> Step {
        let friction = self.sliding.sliding(velocity).map(|v| v * press.max(0.0));
        Step {
            velocity: [0, 1].map(|k| velocity[k] + step * (pull[k] + friction[k])),
            friction,
        }
    }
}

/// Angle at which a block on a slope starts to slide, `atan μ`, in radians. The mass of the block
/// does not matter.
#[must_use]
pub fn slip_angle(coefficient: f64) -> f64 {
    coefficient.atan()
}

/// Distance until a block stops on a flat floor, `v² / 2μg`.
#[must_use]
pub fn stopping_distance(speed: f64, coefficient: f64, gravity: f64) -> f64 {
    speed * speed / (2.0 * coefficient * gravity)
}

/// A block on a floor, and a spring whose other end moves on at a constant speed.
///
/// The spring gets longer until static friction gives way. Sliding friction is smaller, so the block
/// shoots forward, relaxes the spring, and sticks again. This is how a door squeaks, and how a bow
/// makes the string of a violin sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickSlip {
    /// Mass of the block in kilograms.
    pub mass: f64,
    /// Stiffness of the spring in N/m.
    pub stiffness: f64,
    /// Speed of the pulled end in m/s.
    pub speed: f64,
    /// Largest friction force at rest, in newtons.
    pub still: f64,
    /// Friction force while the block slides, in newtons.
    pub sliding: f64,
}

/// Place and velocity of the block of [`StickSlip`], and the place of the pulled end.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pulled {
    /// Where the block is.
    pub place: f64,
    /// Its velocity.
    pub velocity: f64,
    /// Where the pulled end is. The spring is relaxed when both are at the same place.
    pub end: f64,
}

impl StickSlip {
    /// Force of the spring on the block.
    #[must_use]
    pub fn spring(&self, state: &Pulled) -> f64 {
        self.stiffness * (state.end - state.place)
    }

    /// Lets one step pass, with implicit friction as in [`Surface::step`].
    ///
    /// The spring is not implicit. It pulls with its length at the start of the step, so this is
    /// symplectic Euler, and the step must be shorter than `2 √(mass / stiffness)`. With a longer
    /// one, the block jumps farther each time. See [`super::stability`].
    pub fn step(&self, state: &mut Pulled, step: f64) {
        state.end += self.speed * step;
        let surface = Surface {
            resting: Limit::circle(self.still),
            sliding: Limit::circle(self.sliding),
        };
        let pull = [self.spring(state) / self.mass, 0.0];
        let done = surface.step([state.velocity, 0.0], pull, 1.0 / self.mass, step);
        state.velocity = done.velocity[0];
        state.place += step * state.velocity;
    }

    /// Lets the block stick and slip in a simulation, and measures how long both take: the first
    /// stick and slip after the block stuck to the floor again. `None` if this does not happen
    /// within `seconds`, or if the step is not larger than 0.
    #[must_use]
    pub fn measure(&self, step: f64, seconds: f64) -> Option<[f64; 2]> {
        if step.is_nan() || step <= 0.0 {
            return None;
        }
        let mut state = Pulled::default();
        // Times at which the block starts to move or stops, one after the other.
        let mut changes = [0.0; 4];
        let mut found = 0;
        for i in 1..=(seconds / step) as usize {
            let before = state.velocity == 0.0;
            self.step(&mut state, step);
            if before != (state.velocity == 0.0) {
                changes[found] = i as f64 * step;
                found += 1;
            }
            if found == changes.len() {
                let [_, stuck, loose, stopped] = changes;
                return Some([loose - stuck, stopped - loose]);
            }
        }
        None
    }

    /// By how much friction drops when the block lets go.
    fn drop(&self) -> f64 {
        (self.still - self.sliding).max(0.0)
    }

    /// Seconds in which the block sticks, once the motion repeats itself:
    /// `2 (still − sliding) / (stiffness · speed)`.
    ///
    /// This is 0 if friction does not drop, and infinity if nothing makes the spring longer.
    ///
    /// From Elmer, *Nonlinear dynamics of dry friction*, 1997, like [`Self::slip_time`].
    #[must_use]
    pub fn stick_time(&self) -> f64 {
        let drop = self.drop();
        if drop == 0.0 {
            return 0.0;
        }
        2.0 * drop / (self.stiffness * self.speed)
    }

    /// Seconds in which the block slides:
    /// `2 (π − atan((still − sliding) / (speed · √(stiffness · mass)))) · √(mass / stiffness)`.
    #[must_use]
    pub fn slip_time(&self) -> f64 {
        // With two arguments, `atan2` is also right for a speed of 0.
        let angle = self
            .drop()
            .atan2(self.speed * (self.stiffness * self.mass).sqrt());
        2.0 * (std::f64::consts::PI - angle) * (self.mass / self.stiffness).sqrt()
    }
}

/// Where the round bottom of a [`Puck`] touches the floor. It presses equally hard on all of this area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Support {
    /// Only a point in the middle.
    Center,
    /// A ring that goes out to the edge. The number is its inner radius divided by the outer one, so 0
    /// is the whole face, and 1 is a thin rim.
    Ring(f64),
}

impl Support {
    /// How far away from the middle friction acts, as a mean over the area, for a radius of 1.
    ///
    /// For a ring with the inner radius `q`, this is `∫ r² dr / ∫ r dr`, or
    /// `2/3 (1 − q³) / (1 − q²)`. Both parts become 0 for a thin rim. Without their common factor
    /// `1 − q`, it is `2/3 (1 + q + q²) / (1 + q)`, which works for all rings.
    ///
    /// `None` if the number of the ring is not from 0 to 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::friction::Support;
    ///
    /// assert_eq!(Support::Center.lever(), Some(0.0));
    /// assert_eq!(Support::Ring(0.0).lever(), Some(2.0 / 3.0));
    /// assert_eq!(Support::Ring(1.0).lever(), Some(1.0));
    /// ```
    #[must_use]
    pub fn lever(&self) -> Option<f64> {
        match *self {
            Self::Center => Some(0.0),
            Self::Ring(q) if (0.0..=1.0).contains(&q) => {
                Some(2.0 / 3.0 * ((1.0 + q + q * q) / (1.0 + q)))
            }
            Self::Ring(_) => None,
        }
    }
}

/// A round puck that turns in place on a floor with dry friction.
///
/// It is a solid disk for each [`Support`]: only the area that touches the floor changes, not the
/// mass or how it is spread. It does not slide away, and nothing but friction slows it down.
///
/// Each piece of the area slides around the middle, and friction on it points straight back. The
/// size of this force does not depend on the speed, so the spin falls along a straight line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puck {
    /// Mass in kilograms.
    pub mass: f64,
    /// Radius in meters.
    pub radius: f64,
    /// Force that presses the puck and the floor together, in newtons.
    pub press: f64,
    /// Coefficient of kinetic friction.
    pub friction: f64,
    /// Where the puck touches the floor.
    pub support: Support,
}

/// What a [`Puck`] does at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spin {
    /// How far it has turned since the start, in radians.
    pub angle: f64,
    /// How fast it turns, in radians per second. Exactly 0 once it has stopped.
    pub speed: f64,
    /// Energy that friction has turned into heat, in joules.
    pub lost: f64,
    /// Seconds from the start until it stops, or `None` if it never does.
    pub stop: Option<f64>,
}

impl Puck {
    /// Moment of inertia of a solid disk, `m R² / 2`.
    #[must_use]
    pub fn inertia(&self) -> f64 {
        0.5 * self.mass * self.radius * self.radius
    }

    /// Moment of friction while the puck turns, in newton meters: `μ N` times the lever of the
    /// support. `None` if the support is not possible.
    #[must_use]
    pub fn torque(&self) -> Option<f64> {
        Some(self.friction * self.press * self.radius * self.support.lever()?)
    }

    /// The puck `time` seconds after it started with the spin `start` in radians per second.
    ///
    /// This is exact and has no steps, so it does not matter which moments you ask for, or in which
    /// order.
    ///
    /// `None` if a number is infinite or NaN, if mass or radius are not larger than 0, if press,
    /// friction or time are negative, or if the support is not possible.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::friction::{Puck, Support};
    ///
    /// let support = Support::Ring(0.0);
    /// let face = Puck { mass: 1.0, radius: 0.1, press: 9.81, friction: 0.1, support };
    /// let rim = Puck { support: Support::Ring(1.0), ..face };
    /// let [face, rim] = [face, rim].map(|puck| puck.spin(30.0, 3.0).unwrap());
    ///
    /// // The rim stops first, after 2/3 of the time. Both lose the same energy, I ω² / 2 = 2.25 J.
    /// assert!((rim.stop.unwrap() / face.stop.unwrap() - 2.0 / 3.0).abs() < 1e-12);
    /// assert!((face.lost - 2.25).abs() < 1e-12 && (rim.lost - 2.25).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn spin(&self, start: f64, time: f64) -> Option<Spin> {
        let (inertia, torque) = (self.inertia(), self.torque()?);
        // Written this way around, NaN fails as well.
        let possible = [self.mass, self.radius, inertia].iter().all(|&v| v > 0.0)
            && [self.press, self.friction, time].iter().all(|&v| v >= 0.0);
        let finite = [
            self.mass,
            self.radius,
            self.press,
            self.friction,
            start,
            time,
        ];
        let slowing = torque / inertia;
        if !possible || !finite.iter().all(|v| v.is_finite()) || !slowing.is_finite() {
            return None;
        }
        let stop = if start == 0.0 {
            Some(0.0)
        } else {
            // Without friction, this is infinite.
            Some(start.abs() / slowing).filter(|end| end.is_finite())
        };
        let (turning, speed) = match stop {
            Some(end) if time >= end => (end, 0.0),
            // Rounding may miss 0 by a little just before the stop.
            _ => {
                let left = (start.abs() - slowing * time).max(0.0);
                (time, left.copysign(start))
            }
        };
        let angle = 0.5 * (start + speed) * turning;
        let lost = 0.5 * inertia * (start - speed) * (start + speed);
        (angle.is_finite() && lost.is_finite()).then_some(Spin {
            angle,
            speed,
            lost,
            stop,
        })
    }
}
