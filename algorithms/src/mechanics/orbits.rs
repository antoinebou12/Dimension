//! Orbits: how planets, comets and spacecraft move under gravity.
//!
//! Two bodies that attract each other move along an ellipse, a parabola or a hyperbola, and
//! [`Orbit`] knows the place at any time without small steps. The time follows from the place with a
//! short formula, but not the other way around. So [`Orbit::after`] searches for the place with
//! Newton's method. It uses Stumpff's functions, with which one equation fits all three kinds of
//! orbits.
//!
//! [`Transfer`] is the cheapest simple way from one circle to another, as Hohmann found it in 1925.
//!
//! For three bodies, there is no such formula. [`track`] moves them in small steps.
//!
//! Units are free, as long as they fit together. With astronomical units and years, the pull of the
//! sun `G M` is `4 π²`, see [`SUN`].
//!
//! Sources:
//! - R. H. Battin, "An Introduction to the Mathematics and Methods of Astrodynamics", 1999, chapter 4.
//! - D. A. Vallado, "Fundamentals of Astrodynamics and Applications", 2013, sections 2.3 and 6.3.
//! - A. Chenciner, R. Montgomery, "A remarkable periodic solution of the three-body problem in the
//!   case of equal masses", Annals of Mathematics, 2000, for the figure eight.
//! - V. Szebehely, C. F. Peters, "Complete solution of a general problem of three bodies", The
//!   Astronomical Journal, 1967, for the triangle with the sides 3, 4 and 5.

use std::f64::consts::PI;

use super::integrators::{DormandPrince, Stuck};

/// The pull `G M` of the sun in astronomical units and years: a planet at the distance 1 needs one
/// year.
pub const SUN: f64 = 4.0 * PI * PI;

/// A place or a velocity in the plane of the orbit.
pub type Vec2 = [f64; 2];

fn dot(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn mix(a: Vec2, s: f64, b: Vec2, t: f64) -> Vec2 {
    [s * a[0] + t * b[0], s * a[1] + t * b[1]]
}

/// The path of a light body around a heavy one in the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// The pull `G M` of the heavy body.
    pub pull: f64,
    /// Place at the time 0. It must not be the origin.
    pub place: Vec2,
    /// Velocity at the time 0.
    pub velocity: Vec2,
}

impl Orbit {
    /// The two ends of an ellipse that lies along the first axis: the body where it is closest to the
    /// heavy one and fast, and where it is farthest and slow.
    ///
    /// `half_length` is half of the length of the ellipse, and the eccentricity must be from 0 for a
    /// circle to less than 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::orbits::{Orbit, SUN};
    ///
    /// // Halley's comet.
    /// let [near, far] = Orbit::on_ellipse(SUN, 0.967, 17.8);
    /// assert!((near.place[0] - 0.59).abs() < 0.01 && (far.place[0] + 35.0).abs() < 0.1);
    /// assert!((near.period() - 75.0).abs() < 0.2 && (near.period() - far.period()).abs() < 1e-9);
    /// ```
    #[must_use]
    pub fn on_ellipse(pull: f64, eccentricity: f64, half_length: f64) -> [Self; 2] {
        let (less, more) = (1.0 - eccentricity, 1.0 + eccentricity);
        let speed = (pull * (more / less / half_length)).sqrt();
        let end = |x: f64, speed: f64| Self {
            pull,
            place: [x, 0.0],
            velocity: [0.0, speed],
        };
        [
            end(half_length * less, speed),
            end(-half_length * more, -speed * less / more),
        ]
    }

    /// Energy for a mass of 1. Below 0, the body comes back again and again. From 0 on, it leaves
    /// forever.
    #[must_use]
    pub fn energy(&self) -> f64 {
        0.5 * dot(self.velocity, self.velocity) - self.pull / dot(self.place, self.place).sqrt()
    }

    /// Angular momentum for a mass of 1. It is twice the area that the line to the body sweeps in
    /// each unit of time, which is Kepler's second law.
    #[must_use]
    pub fn spin(&self) -> f64 {
        self.place[0] * self.velocity[1] - self.place[1] * self.velocity[0]
    }

    /// The eccentricity as an arrow to the closest place. Its length is 0 for a circle, less than 1
    /// for an ellipse, 1 for a parabola and more for a hyperbola.
    #[must_use]
    pub fn stretch(&self) -> Vec2 {
        let far = dot(self.place, self.place).sqrt();
        let square = dot(self.velocity, self.velocity) - self.pull / far;
        let along = dot(self.place, self.velocity);
        mix(
            self.place,
            square / self.pull,
            self.velocity,
            -along / self.pull,
        )
    }

    /// Smallest and largest distance. The largest one is infinite if the body does not come back.
    #[must_use]
    pub fn ends(&self) -> [f64; 2] {
        let e = dot(self.stretch(), self.stretch()).sqrt();
        let width = self.spin().powi(2) / self.pull;
        let closest = width / (1.0 + e);
        // The sum of both is the length of the ellipse, which depends only on the energy.
        let farthest = if self.energy() < 0.0 {
            -self.pull / self.energy() - closest
        } else {
            f64::INFINITY
        };
        [closest, farthest]
    }

    /// Time of one round, or infinity if the body does not come back. This is Kepler's third law:
    /// only half of the length of the ellipse matters, not its width.
    #[must_use]
    pub fn period(&self) -> f64 {
        if self.energy() >= 0.0 {
            return f64::INFINITY;
        }
        let half = -0.5 * self.pull / self.energy();
        2.0 * PI * (half.powi(3) / self.pull).sqrt()
    }

    /// The same body after some time, or before if `time` is negative.
    ///
    /// The unknown `s` is a clock that runs slowly when the body is far away: `ds / dt = √pull / r`.
    /// The time is a sum of three terms in `s` that always grows. Newton's method finds the `s` for
    /// the time. Where it would leave the part that can still have the answer, it takes the middle
    /// of this part, so it always ends.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::orbits::{Orbit, SUN};
    ///
    /// // The earth after a quarter of a year.
    /// let earth = Orbit { pull: SUN, place: [1.0, 0.0], velocity: [0.0, SUN.sqrt()] };
    /// let [x, y] = earth.after(0.25).place;
    /// assert!(x.abs() < 1e-12 && (y - 1.0).abs() < 1e-12);
    /// ```
    #[must_use]
    pub fn after(&self, time: f64) -> Self {
        let period = self.period();
        let time = if period.is_finite() {
            time.rem_euclid(period)
        } else {
            time
        };
        if time == 0.0 {
            return *self;
        }
        let root = self.pull.sqrt();
        let start = dot(self.place, self.place).sqrt();
        let along = dot(self.place, self.velocity) / root;
        // One over half of the length of the ellipse. Negative for a hyperbola.
        let alpha = -2.0 * self.energy() / self.pull;
        // The time that belongs to s, times √pull, and the distance there.
        let clock = |s: f64| {
            let [c2, c3] = stumpff(alpha * s * s);
            let bend = 1.0 - alpha * s * s * c3;
            let time = s * s * (s * c3 + along * c2) + start * s * bend;
            let far = s * s * c2 + along * s * bend + start * (1.0 - alpha * s * s * c2);
            (time, far)
        };

        let goal = root * time;
        let ahead = goal.signum();
        let mut low = 0.0;
        let mut high = if period.is_finite() {
            2.0 * PI / alpha.sqrt()
        } else {
            let mut far = ahead * start.sqrt();
            while ahead * clock(far).0 < goal.abs() {
                low = far;
                far *= 2.0;
            }
            far
        };
        let mut s = 0.5 * (low + high);
        for _ in 0..100 {
            let (now, far) = clock(s);
            if ahead * now < goal.abs() {
                low = s;
            } else {
                high = s;
            }
            let newton = s - (now - goal) / far;
            let inside = newton > low.min(high) && newton < low.max(high);
            let next = if inside { newton } else { 0.5 * (low + high) };
            let done = (next - s).abs() <= 1e-15 * s.abs();
            s = next;
            if done {
                break;
            }
        }

        // The new place and velocity are mixtures of the old ones.
        let [c2, c3] = stumpff(alpha * s * s);
        let place = mix(
            self.place,
            1.0 - s * s * c2 / start,
            self.velocity,
            time - s * s * s * c3 / root,
        );
        let far = dot(place, place).sqrt();
        let velocity = mix(
            self.place,
            root / (far * start) * s * (alpha * s * s * c3 - 1.0),
            self.velocity,
            1.0 - s * s * c2 / far,
        );
        Self {
            place,
            velocity,
            ..*self
        }
    }
}

/// Stumpff's functions `c2` and `c3`, which are `(1 − cos √z) / z` and `(√z − sin √z) / √z³`. For a
/// negative `z`, cosine and sine become hyperbolic.
fn stumpff(z: f64) -> [f64; 2] {
    if z.abs() < 1.0 {
        // Near 0, the formulas would subtract almost equal numbers. 1/2! − z/4! + z²/6! … is exact.
        let series = |first: f64| {
            (0..9).rev().fold(0.0, |sum, k| {
                let n = first + 2.0 * f64::from(k);
                1.0 - z / ((n + 1.0) * (n + 2.0)) * sum
            })
        };
        [series(2.0) / 2.0, series(3.0) / 6.0]
    } else if z > 0.0 {
        let root = z.sqrt();
        [(1.0 - root.cos()) / z, (root - root.sin()) / (z * root)]
    } else {
        let root = (-z).sqrt();
        [(1.0 - root.cosh()) / z, (root - root.sinh()) / (z * root)]
    }
}

/// The way from one circle to another with two short pushes: Hohmann's transfer.
///
/// The first push makes an ellipse out of the circle, which just touches the other circle on the
/// other side of the sun. The second push makes a circle out of the ellipse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transfer {
    /// Change of the speed at the start. Negative if the goal is closer to the sun.
    pub first: f64,
    /// Change of the speed at the goal.
    pub second: f64,
    /// Time in between.
    pub time: f64,
    /// Angle in radians by which the goal has to be ahead at the start, so that it arrives together
    /// with the ship.
    pub lead: f64,
    /// Time until both planets stand in the same way again.
    pub wait: f64,
}

impl Transfer {
    /// The way between two circles with these radii.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::orbits::{SUN, Transfer};
    ///
    /// let mars = Transfer::new(SUN, 1.0, 1.524);
    /// assert_eq!((365.25 * mars.time).round(), 259.0);
    /// assert_eq!(mars.lead.to_degrees().round(), 44.0);
    /// ```
    #[must_use]
    pub fn new(pull: f64, from: f64, to: f64) -> Self {
        let circle = |radius: f64| (pull / radius).sqrt();
        let turning = |radius: f64| circle(radius) / radius;
        let sum = from + to;
        let time = PI * (sum.powi(3) / (8.0 * pull)).sqrt();
        Self {
            first: circle(from) * ((2.0 * to / sum).sqrt() - 1.0),
            second: circle(to) * (1.0 - (2.0 * from / sum).sqrt()),
            time,
            lead: PI - time * turning(to),
            wait: 2.0 * PI / (turning(from) - turning(to)).abs(),
        }
    }
}

/// A body that pulls all others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Its pull `G m`.
    pub pull: f64,
    /// Where it is.
    pub place: Vec2,
    /// How it moves.
    pub velocity: Vec2,
}

/// Three equal bodies that chase each other along an eight, forever.
#[must_use]
pub fn figure_eight() -> [Body; 3] {
    let (place, half) = ([0.970_004_36, -0.243_087_53], [0.466_203_685, 0.432_365_73]);
    let body = |place, velocity| Body {
        pull: 1.0,
        place,
        velocity,
    };
    [
        body(place, half),
        body([-place[0], -place[1]], half),
        body([0.0; 2], [-2.0 * half[0], -2.0 * half[1]]),
    ]
}

/// Bodies with the masses 3, 4 and 5 that start at rest in the corners of a triangle, each one
/// opposite to the side with its length. Burrau asked in 1913 what happens to them.
#[must_use]
pub fn triangle() -> [Body; 3] {
    [(3.0, [1.0, 3.0]), (4.0, [-2.0, -1.0]), (5.0, [1.0, -1.0])].map(|(pull, place)| Body {
        pull,
        place,
        velocity: [0.0; 2],
    })
}

/// Energy of all bodies: motion minus pull. It has the unit of `G` times an energy.
#[must_use]
pub fn energy(bodies: &[Body]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in bodies.iter().enumerate() {
        sum += 0.5 * a.pull * dot(a.velocity, a.velocity);
        for b in &bodies[..i] {
            let apart = mix(a.place, 1.0, b.place, -1.0);
            sum -= a.pull * b.pull / dot(apart, apart).sqrt();
        }
    }
    sum
}

/// Moves bodies that pull each other, and returns them at `frames` equal steps of `time`, together
/// with the start.
///
/// The solver chooses its own steps in between, so that a close pass gets many of them. `tolerance`
/// is the error that a step may have.
///
/// # Errors
/// [`Stuck`] if two bodies meet.
pub fn track(
    bodies: &[Body],
    time: f64,
    frames: usize,
    tolerance: f64,
) -> Result<Vec<Vec<Body>>, Stuck> {
    let n = bodies.len();
    let pulls: Vec<f64> = bodies.iter().map(|b| b.pull).collect();
    let state: Vec<f64> = bodies
        .iter()
        .flat_map(|b| b.place)
        .chain(bodies.iter().flat_map(|b| b.velocity))
        .collect();
    let slope = |_: f64, state: &[f64], out: &mut [f64]| {
        let (places, velocities) = state.split_at(2 * n);
        out[..2 * n].copy_from_slice(velocities);
        out[2 * n..].fill(0.0);
        for i in 0..n {
            for j in 0..i {
                let apart = [0, 1].map(|k| places[2 * j + k] - places[2 * i + k]);
                let cube = dot(apart, apart).powf(-1.5);
                for k in 0..2 {
                    out[2 * (n + i) + k] += pulls[j] * cube * apart[k];
                    out[2 * (n + j) + k] -= pulls[i] * cube * apart[k];
                }
            }
        }
    };
    let mut solver = DormandPrince::new(0.0, &state, 1e-3 * time, tolerance);
    let mut all = vec![bodies.to_vec()];
    for frame in 1..=frames {
        let end = time * frame as f64 / frames as f64;
        while solver.time() < end {
            solver.step(slope, end)?;
        }
        let at = |k: usize| [solver.state()[k], solver.state()[k + 1]];
        all.push(
            (0..n)
                .map(|i| Body {
                    pull: pulls[i],
                    place: at(2 * i),
                    velocity: at(2 * (n + i)),
                })
                .collect(),
        );
    }
    Ok(all)
}
