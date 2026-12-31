//! Rigid bodies of any shape, and contacts that push and rub.
//!
//! A rigid body only has a place, a turn and two speeds. How hard it is to turn depends on the axis,
//! which the inertia tensor says: a symmetric 3 × 3 matrix. Contacts are solved one after the other,
//! several times: each one takes away the speed with which the two surfaces run into each other, and
//! friction takes away the sliding, up to a share of the push (*sequential impulses*). One round costs
//! O(n) for n contacts.
//!
//! Simplified: the push and the friction of a contact are found from its own two bodies only, so tall
//! piles need many rounds.
//!
//! Baraff, *An Introduction to Physically Based Modeling: Rigid Body Simulation*, 1997. Catto,
//! *Iterative Dynamics with Temporal Coherence*, 2005.

use crate::robots::pose::{Matrix, add, cross, dot, scaled, transposed};

/// Overlap that is allowed, so that a body at rest keeps its contacts, in meters.
const SLOP: f64 = 1e-4;
/// Slower hits than this do not bounce, in meters per second.
const NO_BOUNCE: f64 = 0.25;
/// Two bodies that overlap move apart at most this fast, in meters per second.
const PUSH_OUT: f64 = 0.3;
/// The largest turn that `advance` makes at once, and the largest that needs no care, in radians.
const TURN: [f64; 2] = [0.1, 1e-3];

/// The difference of two vectors.
#[inline]
#[must_use]
pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The length of a vector.
#[inline]
#[must_use]
pub fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// A matrix times a vector.
#[inline]
fn times(m: &Matrix, v: [f64; 3]) -> [f64; 3] {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// The inverse of a symmetric matrix. Zero if it has none.
fn inverse(m: &Matrix) -> Matrix {
    let rows = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    let size = dot(m[0], rows[0]);
    if size.abs() < f64::MIN_POSITIVE {
        return [[0.0; 3]; 3];
    }
    transposed(&rows.map(|row| scaled(row, 1.0 / size)))
}

/// Something that keeps its shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidBody {
    /// Where the center of mass is, in meters.
    pub position: [f64; 3],
    /// How fast the center of mass moves, in meters per second.
    pub velocity: [f64; 3],
    /// How fast it turns: an axis in the world with a length in radians per second.
    pub spin: [f64; 3],
    orientation: [f64; 4],
    mass: f64,
    inertia: Matrix,
    // The three below follow from the ones above.
    turn: Matrix,
    inverse_inertia: Matrix,
    world_inverse: Matrix,
}

impl RigidBody {
    /// A body at rest: its center of mass, its mass in kilograms and its inertia tensor around the
    /// center of mass in kg·m². A body without mass never moves.
    #[must_use]
    pub fn new(position: [f64; 3], mass: f64, inertia: Matrix) -> Self {
        let inverse_inertia = inverse(&inertia);
        Self {
            position,
            velocity: [0.0; 3],
            spin: [0.0; 3],
            orientation: [1.0, 0.0, 0.0, 0.0],
            mass,
            inertia,
            turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            inverse_inertia,
            world_inverse: inverse_inertia,
        }
    }

    /// A solid ball at rest.
    #[must_use]
    pub fn ball(position: [f64; 3], radius: f64, mass: f64) -> Self {
        let i = 0.4 * mass * radius * radius;
        Self::new(
            position,
            mass,
            [[i, 0.0, 0.0], [0.0, i, 0.0], [0.0, 0.0, i]],
        )
    }

    /// All bodies glued together. The new body has their mass, their momentum and their angular
    /// momentum, so only the motion against each other is lost.
    #[must_use]
    pub fn merge<'a>(parts: impl IntoIterator<Item = &'a Self> + Clone) -> Self {
        let parts = || parts.clone().into_iter();
        let mass: f64 = parts().map(|p| p.mass).sum();
        let sum = |of: &dyn Fn(&Self) -> [f64; 3]| parts().map(of).fold([0.0; 3], add);
        let middle = scaled(sum(&|p| scaled(p.position, p.mass)), 1.0 / mass);
        let momentum = sum(&|p| scaled(p.velocity, p.mass));
        let turning = sum(&|p| {
            let arm = sub(p.position, middle);
            add(p.angular_momentum(), scaled(cross(arm, p.velocity), p.mass))
        });
        let mut inertia = [[0.0; 3]; 3];
        for p in parts() {
            let arm = sub(p.position, middle);
            let own = p.world_inertia();
            for (i, row) in inertia.iter_mut().enumerate() {
                for (k, value) in row.iter_mut().enumerate() {
                    let same = if i == k { dot(arm, arm) } else { 0.0 };
                    *value += own[i][k] + p.mass * (same - arm[i] * arm[k]);
                }
            }
        }
        let mut body = Self::new(middle, mass, inertia);
        body.velocity = scaled(momentum, 1.0 / mass);
        body.spin = times(&body.world_inverse, turning);
        body
    }

    /// The rigid motion of a cloud of points: with their mass, momentum and angular momentum.
    #[must_use]
    pub fn of_points(points: &[[f64; 3]], velocities: &[[f64; 3]], masses: &[f64]) -> Self {
        let all = || points.iter().zip(velocities).zip(masses);
        let mass: f64 = masses.iter().sum();
        let middle = all().fold([0.0; 3], |sum, ((p, _), m)| add(sum, scaled(*p, m / mass)));
        let velocity = all().fold([0.0; 3], |sum, ((_, v), m)| add(sum, scaled(*v, m / mass)));
        let mut turning = [0.0; 3];
        // The sums of x², y², z², x·y, x·z and y·z.
        let mut squares = [0.0; 6];
        for ((p, v), m) in all() {
            let [x, y, z] = sub(*p, middle);
            turning = add(turning, scaled(cross([x, y, z], *v), *m));
            for (sum, part) in squares
                .iter_mut()
                .zip([x * x, y * y, z * z, x * y, x * z, y * z])
            {
                *sum += m * part;
            }
        }
        let [xx, yy, zz, xy, xz, yz] = squares;
        let inertia = [
            [yy + zz, -xy, -xz],
            [-xy, xx + zz, -yz],
            [-xz, -yz, xx + yy],
        ];
        let mut body = Self::new(middle, mass, inertia);
        body.velocity = velocity;
        body.spin = times(&body.world_inverse, turning);
        body
    }

    /// The mass in kilograms.
    #[must_use]
    pub fn mass(&self) -> f64 {
        self.mass
    }

    /// How it is turned, as a quaternion in the order w, x, y, z.
    #[must_use]
    pub fn orientation(&self) -> [f64; 4] {
        self.orientation
    }

    /// The place in the world of a point of the body.
    #[inline]
    #[must_use]
    pub fn to_world(&self, point: [f64; 3]) -> [f64; 3] {
        add(self.position, times(&self.turn, point))
    }

    /// The coordinates in the body of a place in the world.
    #[inline]
    #[must_use]
    pub fn to_local(&self, place: [f64; 3]) -> [f64; 3] {
        self.back(sub(place, self.position))
    }

    /// A direction of the body, seen from the world.
    #[inline]
    #[must_use]
    pub fn direction(&self, direction: [f64; 3]) -> [f64; 3] {
        times(&self.turn, direction)
    }

    /// A direction of the world, seen from the body.
    #[inline]
    #[must_use]
    pub fn back(&self, direction: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = direction;
        let t = &self.turn;
        [0, 1, 2].map(|k| t[0][k] * x + t[1][k] * y + t[2][k] * z)
    }

    /// How fast the material at a place of the world moves.
    #[inline]
    #[must_use]
    pub fn velocity_at(&self, place: [f64; 3]) -> [f64; 3] {
        add(self.velocity, cross(self.spin, sub(place, self.position)))
    }

    /// A short push at a place of the world, in newton seconds.
    #[inline]
    pub fn push(&mut self, place: [f64; 3], impulse: [f64; 3]) {
        if self.mass > 0.0 {
            self.velocity = add(self.velocity, scaled(impulse, 1.0 / self.mass));
            self.twist(cross(sub(place, self.position), impulse));
        }
    }

    /// A short pure turn, as an angular momentum in the world.
    #[inline]
    pub fn twist(&mut self, impulse: [f64; 3]) {
        self.spin = add(self.spin, times(&self.world_inverse, impulse));
    }

    /// Moves and turns on for a time. Without contacts, the angular momentum stays the same, and the
    /// spin changes with the turn as it does for a real body. A fast turn is made in small pieces, each
    /// with the spin in its middle. With the spin at its start, a splinter would turn faster and faster.
    pub fn advance(&mut self, time: f64) {
        self.position = add(self.position, scaled(self.velocity, time));
        let turning = self.angular_momentum();
        let angle = length(self.spin) * time;
        if angle < TURN[1] {
            self.turn_on(self.orientation, time, turning);
            return;
        }
        let pieces = (angle / TURN[0]).ceil().min(100.0);
        let time = time / pieces;
        for _ in 0..pieces as usize {
            let start = self.orientation;
            self.turn_on(start, 0.5 * time, turning);
            self.turn_on(start, time, turning);
        }
    }

    /// Turns from an orientation with the current spin, and finds the spin for the angular momentum there.
    fn turn_on(&mut self, from: [f64; 4], time: f64, turning: [f64; 3]) {
        let [x, y, z] = scaled(self.spin, 0.5 * time);
        let [w, a, b, c] = from;
        let turned = [
            w - x * a - y * b - z * c,
            a + x * w + y * c - z * b,
            b + y * w + z * a - x * c,
            c + z * w + x * b - y * a,
        ];
        let size = turned.iter().map(|q| q * q).sum::<f64>().sqrt();
        self.set_orientation(turned.map(|q| q / size));
        self.spin = times(&self.world_inverse, turning);
    }

    /// Turns it to an orientation: a quaternion of length 1 in the order w, x, y, z.
    pub fn set_orientation(&mut self, orientation: [f64; 4]) {
        self.orientation = orientation;
        let [w, x, y, z] = orientation;
        self.turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        self.world_inverse = self.seen_from_world(&self.inverse_inertia);
    }

    /// R · m · Rᵀ
    fn seen_from_world(&self, m: &Matrix) -> Matrix {
        let half = self.turn.map(|row| times(m, row)); // Rows of R · m, because m is symmetric.
        half.map(|row| self.turn.map(|axis| dot(row, axis)))
    }

    fn world_inertia(&self) -> Matrix {
        self.seen_from_world(&self.inertia)
    }

    /// The angular momentum around the center of mass.
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        self.direction(times(&self.inertia, self.back(self.spin)))
    }

    /// The energy of its motion and its turn, in joules.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let turning = dot(self.spin, self.angular_momentum());
        0.5 * (self.mass * dot(self.velocity, self.velocity) + turning)
    }

    /// The speed that a push of 1 N·s along `direction` gives to the point where it acts.
    #[inline]
    pub(super) fn give(&self, place: [f64; 3], direction: [f64; 3]) -> f64 {
        if self.mass <= 0.0 {
            return 0.0;
        }
        let lever = cross(sub(place, self.position), direction);
        1.0 / self.mass + dot(lever, times(&self.world_inverse, lever))
    }
}

/// A place where a body touches another one, or something that never moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// The body that is pushed along the normal.
    pub body: usize,
    /// The body that is pushed the other way.
    pub other: Option<usize>,
    /// Where, in the world.
    pub place: [f64; 3],
    /// Direction of the push, with length 1.
    pub normal: [f64; 3],
    /// How far the two are inside of each other, in meters.
    pub depth: f64,
}

/// What two surfaces do with each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// The sideways force is at most this share of the push.
    pub friction: f64,
    /// The share of the speed that comes back when something bounces.
    pub bounce: f64,
}

/// Changes the speeds of the bodies so that nothing moves further into each other, and returns the
/// push of each contact in newton seconds. `step` is the time until the next call.
///
/// # Panics
///
/// If a contact has the number of a body that does not exist.
pub fn resolve(
    bodies: &mut [RigidBody],
    touches: &[Touch],
    surface: Surface,
    step: f64,
    rounds: usize,
) -> Vec<f64> {
    let speed = |bodies: &[RigidBody], t: &Touch| {
        let own = bodies[t.body].velocity_at(t.place);
        t.other
            .map_or(own, |o| sub(own, bodies[o].velocity_at(t.place)))
    };
    let give = |bodies: &[RigidBody], t: &Touch, way: [f64; 3]| {
        bodies[t.body].give(t.place, way) + t.other.map_or(0.0, |o| bodies[o].give(t.place, way))
    };
    let apply = |bodies: &mut [RigidBody], t: &Touch, impulse: [f64; 3]| {
        bodies[t.body].push(t.place, impulse);
        if let Some(other) = t.other {
            bodies[other].push(t.place, scaled(impulse, -1.0));
        }
    };
    let goals: Vec<_> = touches
        .iter()
        .map(|t| {
            let hit = -dot(speed(bodies, t), t.normal);
            let bounce = if hit > NO_BOUNCE {
                surface.bounce * hit
            } else {
                0.0
            };
            bounce.max((0.2 * (t.depth - SLOP) / step).clamp(0.0, PUSH_OUT))
        })
        .collect();
    let mut pushes = vec![0.0; touches.len()];
    let mut rubs = vec![[0.0; 3]; touches.len()];
    for _ in 0..rounds {
        for (i, t) in touches.iter().enumerate() {
            let missing = goals[i] - dot(speed(bodies, t), t.normal);
            let more = f64::max(
                missing / give(bodies, t, t.normal).max(f64::MIN_POSITIVE),
                -pushes[i],
            );
            pushes[i] += more;
            apply(bodies, t, scaled(t.normal, more));

            let own = speed(bodies, t);
            let slide = sub(own, scaled(t.normal, dot(own, t.normal)));
            let fast = length(slide);
            if fast > 1e-9 {
                let way = scaled(slide, 1.0 / fast);
                let wanted = add(rubs[i], scaled(way, -fast / give(bodies, t, way)));
                let most = surface.friction * pushes[i];
                let size = length(wanted);
                let rub = if size > most {
                    scaled(wanted, most / size)
                } else {
                    wanted
                };
                apply(bodies, t, sub(rub, rubs[i]));
                rubs[i] = rub;
            }
        }
    }
    pushes
}
