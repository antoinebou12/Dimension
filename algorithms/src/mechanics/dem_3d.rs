//! Grains in space: heaps, hourglasses and shaken boxes, with the discrete element method in 3D.
//!
//! The forces in a contact are the same as in the plane, see [`dem`](super::dem). Three things are
//! new. The sideways force can point in all directions along the contact, so its spring is a vector
//! that turns with the contact, and friction limits its length: a circle instead of two ends. A
//! grain can spin around any axis. And grains that are not perfect balls resist rolling, which a
//! third spring stands for.
//!
//! The rolling spring is from Luding, *Cohesive, frictional powders: contact models for tension*,
//! 2008. A step costs O(n) for n grains, because each one has only a few neighbors.

use super::dem::{ContactLaw, Impossible, Material};
use std::f64::consts::PI;

mod scenes;

pub use scenes::{Hourglass, Pile, Shaker};

type Vector = [f64; 3];

#[inline]
fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Length of the vector (a, b). Much faster than `f64::hypot`, which also works for huge numbers.
#[inline]
fn length(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

/// s·a. Used in place of `map`, which is not inlined for WebAssembly and takes much longer there.
#[inline]
fn scale(s: f64, a: Vector) -> Vector {
    [s * a[0], s * a[1], s * a[2]]
}

/// a + s·b
#[inline]
fn along(a: Vector, s: f64, b: Vector) -> Vector {
    [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]]
}

/// A ball that can move and turn in space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Center in meters. The second number is the height.
    pub place: Vector,
    /// Speed of the center.
    pub speed: Vector,
    /// How far it has turned, as a quaternion with the real part first.
    pub turn: [f64; 4],
    /// Radians per second around each axis.
    pub spin: Vector,
    /// Radius.
    pub radius: f64,
}

impl Ball {
    /// A ball at rest.
    #[must_use]
    pub fn new(place: Vector, radius: f64) -> Self {
        Self {
            place,
            speed: [0.0; 3],
            turn: [1.0, 0.0, 0.0, 0.0],
            spin: [0.0; 3],
            radius,
        }
    }
}

/// The shape of a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A plane that keeps everything on the side of its normal, which has length 1.
    Flat {
        /// Points to the side of the grains.
        normal: Vector,
        /// Distance of the plane from the origin, along the normal.
        offset: f64,
    },
    /// A thin surface that is round around the vertical axis: a tube, a funnel or a disk.
    ///
    /// Both ends are a distance from the axis and a height. The line between them goes once around
    /// the axis.
    Round {
        /// One end.
        from: [f64; 2],
        /// The other end.
        to: [f64; 2],
        /// Whether another wall ends where this one starts. Then a grain at this edge only touches
        /// the other one.
        joined: bool,
    },
}

impl Shape {
    /// The distance from `p` to the wall and the direction to its closest point.
    ///
    /// Behind a flat wall the distance is negative, so that a ball is always pushed to the front.
    fn toward(&self, p: Vector) -> Option<(f64, Vector)> {
        match *self {
            Self::Flat { normal, offset } => Some((dot(p, normal) - offset, scale(-1.0, normal))),
            Self::Round { from, to, joined } => {
                let far = length(p[0], p[2]);
                let way = [to[0] - from[0], to[1] - from[1]];
                let square = way[0] * way[0] + way[1] * way[1];
                let t = ((far - from[0]) * way[0] + (p[1] - from[1]) * way[1]) / square;
                if joined && t <= 0.0 {
                    return None;
                }
                let t = t.clamp(0.0, 1.0);
                // Away from the axis and up.
                let out = from[0] + t * way[0] - far;
                let up = from[1] + t * way[1] - p[1];
                let distance = length(out, up);
                if distance == 0.0 {
                    return None;
                }
                let [x, z] = if far > 0.0 {
                    [p[0] / far, p[2] / far]
                } else {
                    [1.0, 0.0]
                };
                Some((
                    distance,
                    [out / distance * x, up / distance, out / distance * z],
                ))
            }
        }
    }

    fn rise(&mut self, by: f64) {
        match self {
            Self::Flat { normal, offset } => *offset += by * normal[1],
            Self::Round { from, to, .. } => {
                from[1] += by;
                to[1] += by;
            }
        }
    }
}

/// A wall that stands still or moves up and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    /// Where it is.
    pub shape: Shape,
    /// Speed upward. It pushes the grains and drags them along.
    pub rise: f64,
}

impl From<Shape> for Wall {
    fn from(shape: Shape) -> Self {
        Self { shape, rise: 0.0 }
    }
}

/// The springs along a contact, which remember how far the surfaces have moved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Memory {
    /// How far one surface has slid over the other.
    pub slide: Vector,
    /// How far they have rolled over each other.
    pub roll: Vector,
}

/// The forces in a contact, in newtons.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Touch {
    /// Pushes the two apart, and is never negative.
    pub normal: f64,
    /// Acts on the second grain along the contact, against the shift between the surfaces.
    pub sideways: Vector,
    /// Acts against rolling. Its torque is this times the effective radius.
    pub rolling: Vector,
    /// Whether friction is at its limit.
    pub slips: bool,
}

/// A spring with a damper that lets go at a limit. `memory` is how far it is stretched.
#[inline]
fn spring(
    memory: &mut Vector,
    normal: Vector,
    way: Vector,
    [stiffness, damping]: [f64; 2],
    limit: f64,
    time: f64,
) -> (Vector, bool) {
    // The contact has turned since the last step, and the spring turns with it. Without the part
    // along the normal it gets shorter, but only by about the square of the tiny angle.
    let flat = along(*memory, -dot(*memory, normal), normal);
    *memory = along(flat, time, way);
    let pull = along(scale(-stiffness, *memory), -damping, way);
    let size = dot(pull, pull);
    if size <= limit * limit {
        return (pull, false);
    }
    // It slides along, and stays as long as friction can hold it.
    let pull = scale(limit / size.sqrt(), pull);
    *memory = scale(-1.0 / stiffness, pull);
    (pull, true)
}

/// How two surfaces move against each other.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// Speed with which the overlap grows.
    pub closing: f64,
    /// Speed of the second surface over the first one, along the contact.
    pub slip: Vector,
    /// Speed with which they roll over each other.
    pub roll: Vector,
}

/// The forces of a contact in space at an `overlap` above zero.
///
/// `normal` has length 1 and points from the first grain to the second one. `rolling` is the largest
/// rolling force as a part of the normal force: 0 for perfect balls, more for grains with corners.
/// `memory` starts at zero when the two touch, and this function moves it on by `time`.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::dem::{ContactLaw, Material};
/// use algorithms::mechanics::dem_3d::{touch, Memory, Motion};
///
/// let rubber = Material { young: 2e6, poisson: 0.3, density: 1000.0, bounce: 0.5, friction: 0.5 };
/// let law = ContactLaw::between(&rubber, [0.01, 0.004], [0.01, 0.004]);
/// let mut memory = Memory::default();
/// let slip = [0.3, 0.0, 0.4]; // a fast shift in the plane of the contact
/// let motion = Motion { slip, ..Motion::default() };
/// let force = touch(&law, 1e-4, [0.0, 1.0, 0.0], motion, 0.0, &mut memory, 1.0);
/// // The force has the length that friction allows, and points against the shift.
/// assert!(force.slips);
/// assert!((force.sideways[0] + 0.6 * 0.5 * force.normal).abs() < 1e-12);
/// assert!((force.sideways[2] + 0.8 * 0.5 * force.normal).abs() < 1e-12);
/// ```
#[inline]
#[must_use]
pub fn touch(
    law: &ContactLaw,
    overlap: f64,
    normal: Vector,
    motion: Motion,
    rolling: f64,
    memory: &mut Memory,
    time: f64,
) -> Touch {
    let root = overlap.sqrt();
    let quarter = root.sqrt();
    let push = law.normal * overlap * root + law.normal_damping * quarter * motion.closing;
    let push = push.max(0.0);
    let springs = [law.sideways * root, law.sideways_damping * quarter];
    let limit = law.friction * push;
    let (sideways, slips) = spring(&mut memory.slide, normal, motion.slip, springs, limit, time);
    let rolling = if rolling > 0.0 {
        let limit = rolling * push;
        spring(&mut memory.roll, normal, motion.roll, springs, limit, time).0
    } else {
        [0.0; 3]
    };
    Touch {
        normal: push,
        sideways,
        rolling,
        slips,
    }
}

/// Two balls that touch or soon could, or a ball and a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Index of the first ball.
    pub a: usize,
    /// Index of the second ball. From the number of balls on, it is a wall.
    pub b: usize,
    /// Average normal force during the last call of [`Grains::advance`].
    pub force: f64,
    law: ContactLaw,
    memory: Memory,
}

/// Balls and walls in space.
#[derive(Debug, Clone)]
pub struct Grains {
    /// The balls. You may move them, but not add or remove any.
    pub balls: Vec<Ball>,
    /// The walls. You may move them slowly.
    pub walls: Vec<Wall>,
    /// Acceleration of all balls.
    pub gravity: Vector,
    /// The law for a ball with radius 1 and mass 1 at a wall. All others follow from it.
    unit: ContactLaw,
    rolling: f64,
    masses: Vec<f64>,
    /// All pairs that are close, sorted by their indices.
    contacts: Vec<Contact>,
    /// Where the balls were when the list of contacts was made, and how far walls have moved since.
    listed: (Vec<Vector>, f64),
    forces: Vec<[Vector; 2]>,
    /// Pairs count as close up to this gap.
    gap: f64,
    time_step: f64,
    deepest: f64,
}

/// The time step is made for balls that all neighbors press this part of the radius deep.
const SQUEEZED: f64 = 0.1;

impl Grains {
    /// Puts balls between walls, with gravity downward and no resistance against rolling.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if a number of the material or a radius is out of range.
    pub fn new(material: Material, balls: Vec<Ball>, walls: Vec<Wall>) -> Result<Self, Impossible> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !(positive(material.young) && positive(material.density)) {
            return Err(Impossible("this stiffness or density"));
        }
        if !(0.0..=0.5).contains(&material.poisson) || !(0.15..=1.0).contains(&material.bounce) {
            return Err(Impossible("this Poisson's ratio or bounce"));
        }
        if !(0.0..=10.0).contains(&material.friction) {
            return Err(Impossible("this friction"));
        }
        if !balls.iter().all(|b| positive(b.radius)) {
            return Err(Impossible("a grain without a size"));
        }
        let unit = ContactLaw::with_wall(&material, [1.0, 1.0]);
        let mass = |b: &Ball| material.density * 4.0 / 3.0 * PI * b.radius.powi(3);
        let masses: Vec<f64> = balls.iter().map(mass).collect();
        // As in the plane, but for the densest packing in space, where 12 neighbors touch. Let S be
        // the stiffness of a contact with a wall. The fastest swing has ω = 5.32·√(S / m) at most,
        // and the contacts damp it by the ratio z = 4.08·damping. Both are from the matrix of a
        // face-centered cubic packing with 6 numbers per ball, for Poisson's ratio 0, where they
        // are largest. Symplectic Euler is stable up to 2 / ω·(√(1 + z²) − z).
        let damping = unit.normal_damping / (5.0 * unit.normal).sqrt();
        let z = 4.08 * damping;
        let longest = balls.iter().zip(&masses).map(|(b, mass)| {
            let law = scaled(&unit, b.radius, *mass);
            let stiffness = 1.5 * law.normal * (SQUEEZED * b.radius).sqrt();
            2.0 / 5.32 * (z.hypot(1.0) - z) * (mass / stiffness).sqrt()
        });
        let time_step = longest.fold(f64::MAX, f64::min);
        let smallest = balls.iter().map(|b| b.radius).fold(f64::MAX, f64::min);
        Ok(Self {
            gravity: [0.0, -9.81, 0.0],
            unit,
            rolling: 0.0,
            masses,
            contacts: Vec::new(),
            listed: Default::default(),
            forces: vec![[[0.0; 3]; 2]; balls.len()],
            gap: 0.5 * smallest,
            time_step,
            deepest: 0.0,
            balls,
            walls,
        })
    }

    /// Mass of each ball.
    #[must_use]
    pub fn masses(&self) -> &[f64] {
        &self.masses
    }

    /// The longest step that is taken, in seconds. It follows from stiffness and mass.
    #[must_use]
    pub fn time_step(&self) -> f64 {
        self.time_step
    }

    /// Changes the friction of all contacts.
    pub fn set_friction(&mut self, friction: f64) {
        self.unit.friction = friction;
        for contact in &mut self.contacts {
            contact.law.friction = friction;
        }
    }

    /// Changes how much all contacts resist rolling: 0 for perfect balls. Sand with corners is like
    /// balls with about 0.1 to 0.2.
    pub fn set_rolling(&mut self, rolling: f64) {
        self.rolling = rolling;
        if rolling == 0.0 {
            for contact in &mut self.contacts {
                contact.memory.roll = [0.0; 3];
            }
        }
    }

    /// Moves everything by `time` seconds in equal steps. Returns the number of steps.
    pub fn advance(&mut self, time: f64) -> usize {
        let steps = (time / self.time_step).ceil().max(1.0) as usize;
        for contact in &mut self.contacts {
            contact.force = 0.0;
        }
        self.deepest = 0.0;
        for _ in 0..steps {
            self.step(time / steps as f64, 1.0 / steps as f64);
        }
        steps
    }

    /// The contacts that carry a force.
    pub fn contacts(&self) -> impl Iterator<Item = &Contact> {
        self.contacts.iter().filter(|c| c.force > 0.0)
    }

    /// The place where the other side of a contact is: a center, or the nearest point of a wall.
    #[must_use]
    pub fn other_side(&self, contact: &Contact) -> Vector {
        let place = self.balls[contact.a].place;
        match self.balls.get(contact.b) {
            Some(ball) => ball.place,
            None => {
                let wall = &self.walls[contact.b - self.balls.len()];
                let toward = wall.shape.toward(place);
                toward.map_or(place, |(far, way)| along(place, far, way))
            }
        }
    }

    /// Forgets how far all contacts have slid and rolled, after the balls were moved by hand.
    pub fn forget(&mut self) {
        self.contacts.clear();
        self.listed.0.clear();
    }

    /// Average force that presses on each ball from all sides, in newtons.
    #[must_use]
    pub fn loads(&self) -> Vec<f64> {
        let mut loads = vec![0.0; self.balls.len()];
        for contact in &self.contacts {
            loads[contact.a] += contact.force;
            if let Some(load) = loads.get_mut(contact.b) {
                *load += contact.force;
            }
        }
        loads
    }

    /// The deepest overlap during the last call of [`advance`](Self::advance), as a part of the
    /// radius of the smaller ball.
    #[must_use]
    pub fn deepest(&self) -> f64 {
        self.deepest
    }

    /// Energy of moving, turning and height. The energy in the springs is not part of it.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let one = |(b, m): (&Ball, &f64)| {
            let moving = dot(b.speed, b.speed);
            let turning = 0.4 * b.radius * b.radius * dot(b.spin, b.spin);
            m * (0.5 * (moving + turning) - dot(self.gravity, b.place))
        };
        self.balls.iter().zip(&self.masses).map(one).sum()
    }

    /// One step of `time` seconds. `share` is its part of the whole call of `advance`.
    fn step(&mut self, time: f64, share: f64) {
        if self.is_stale() {
            self.list();
        }
        let balls = &mut self.balls;
        for ([force, torque], mass) in self.forces.iter_mut().zip(&self.masses) {
            *force = scale(*mass, self.gravity);
            *torque = [0.0; 3];
        }
        for contact in &mut self.contacts {
            let a = &balls[contact.a];
            let other = balls.get(contact.b);
            let found = match other {
                Some(b) => {
                    let way = along(b.place, -1.0, a.place);
                    let square = dot(way, way);
                    // Most pairs are only close, and this saves their square root.
                    let reach = a.radius + b.radius;
                    let near = square < reach * reach && square > 0.0;
                    near.then(|| {
                        let distance = square.sqrt();
                        (distance, scale(1.0 / distance, way))
                    })
                }
                None => self.walls[contact.b - balls.len()].shape.toward(a.place),
            };
            let reach = a.radius + other.map_or(0.0, |b| b.radius);
            let Some((distance, normal)) = found.filter(|f| f.0 < reach) else {
                contact.memory = Memory::default(); // they let go, and the contact forgets
                continue;
            };
            let small = other.map_or(a.radius, |b| a.radius.min(b.radius));
            self.deepest = self.deepest.max((reach - distance) / small);
            // How far the contact is away from both centers.
            let arm = distance * a.radius / reach;
            let rest = distance - arm;
            let (speed, spin) = match other {
                Some(b) => (b.speed, b.spin),
                None => {
                    let wall = &self.walls[contact.b - balls.len()];
                    ([0.0, wall.rise, 0.0], [0.0; 3])
                }
            };
            let away = along(speed, -1.0, a.speed);
            let closing = -dot(away, normal);
            let turning = along(scale(arm, a.spin), rest, spin);
            let slip = along(along(away, closing, normal), -1.0, cross(turning, normal));
            let bent = other.map_or(a.radius, |b| a.radius * b.radius / reach);
            let roll = cross(scale(bent, along(a.spin, -1.0, spin)), normal);
            let motion = Motion {
                closing,
                slip,
                roll,
            };
            let found = touch(
                &contact.law,
                reach - distance,
                normal,
                motion,
                self.rolling,
                &mut contact.memory,
                time,
            );
            contact.force += share * found.normal;

            let push = along(found.sideways, found.normal, normal);
            let twist = cross(normal, found.sideways);
            let hold = scale(bent, cross(normal, found.rolling));
            let [force, torque] = &mut self.forces[contact.a];
            *force = along(*force, -1.0, push);
            *torque = along(along(*torque, -arm, twist), 1.0, hold);
            if other.is_some() {
                let [force, torque] = &mut self.forces[contact.b];
                *force = along(*force, 1.0, push);
                *torque = along(along(*torque, -rest, twist), -1.0, hold);
            }
        }
        // Symplectic Euler: first the speeds, then the places with the new speeds.
        for ((ball, [force, torque]), mass) in balls.iter_mut().zip(&self.forces).zip(&self.masses)
        {
            ball.speed = along(ball.speed, time / mass, *force);
            // The moment of inertia of a ball is 2/5·m·r² around every axis.
            let inertia = 0.4 * mass * ball.radius * ball.radius;
            ball.spin = along(ball.spin, time / inertia, *torque);
            ball.place = along(ball.place, time, ball.speed);
            ball.turn = turned(ball.turn, scale(time, ball.spin));
        }
        for wall in &mut self.walls {
            wall.shape.rise(time * wall.rise);
            self.listed.1 += time * wall.rise.abs();
        }
    }

    /// Whether something moved so far that a pair which is not in the list could touch.
    fn is_stale(&self) -> bool {
        let (places, walls) = &self.listed;
        // Two balls that come closer to each other share the gap, and a wall uses it alone.
        let left = self.gap - walls;
        let far = |(ball, place): (&Ball, &Vector)| {
            let way = along(ball.place, -1.0, *place);
            4.0 * dot(way, way) > left * left
        };
        places.len() != self.balls.len() || left <= 0.0 || self.balls.iter().zip(places).any(far)
    }

    /// Lists all pairs that are close. Contacts that were in the list before keep their memory.
    fn list(&mut self) {
        let balls = &self.balls;
        let mut pairs = close_pairs(balls, self.gap);
        for (i, ball) in balls.iter().enumerate() {
            for (w, wall) in self.walls.iter().enumerate() {
                // An edge that belongs to another wall counts too, because the ball can roll over it.
                let whole = match wall.shape {
                    Shape::Round { from, to, .. } => Shape::Round {
                        from,
                        to,
                        joined: false,
                    },
                    flat => flat,
                };
                let toward = whole.toward(ball.place);
                let near = toward.is_none_or(|(far, _)| far < ball.radius + self.gap);
                if near {
                    pairs.push((i as u32, (balls.len() + w) as u32));
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        let mut old = std::mem::take(&mut self.contacts).into_iter().peekable();
        let contacts = pairs.into_iter().map(|(a, b)| {
            let (a, b) = (a as usize, b as usize);
            while old.next_if(|o| (o.a, o.b) < (a, b)).is_some() {}
            let same = old.next_if(|o| (o.a, o.b) == (a, b));
            same.unwrap_or_else(|| Contact {
                a,
                b,
                force: 0.0,
                law: self.law(a, b),
                memory: Memory::default(),
            })
        });
        self.contacts = contacts.collect();
        self.listed.0.clear();
        self.listed.0.extend(self.balls.iter().map(|b| b.place));
        self.listed.1 = 0.0;
    }

    fn law(&self, a: usize, b: usize) -> ContactLaw {
        let (r, m) = (self.balls[a].radius, self.masses[a]);
        match self.balls.get(b) {
            Some(other) => {
                let (s, n) = (other.radius, self.masses[b]);
                scaled(&self.unit, r * s / (r + s), m * n / (m + n))
            }
            None => scaled(&self.unit, r, m),
        }
    }
}

/// The law for a pair with this radius and mass, from the one where both are 1.
fn scaled(unit: &ContactLaw, radius: f64, mass: f64) -> ContactLaw {
    let root = radius.sqrt();
    let damping = (root * mass).sqrt();
    ContactLaw {
        normal: root * unit.normal,
        sideways: root * unit.sideways,
        normal_damping: damping * unit.normal_damping,
        sideways_damping: damping * unit.sideways_damping,
        friction: unit.friction,
    }
}

/// Turns a quaternion by a small rotation vector.
fn turned([w, x, y, z]: [f64; 4], [a, b, c]: Vector) -> [f64; 4] {
    let q = [
        w - 0.5 * (a * x + b * y + c * z),
        x + 0.5 * (a * w + b * z - c * y),
        y + 0.5 * (b * w + c * x - a * z),
        z + 0.5 * (c * w + a * y - b * x),
    ];
    let [a, b, c, d] = q;
    let s = 1.0 / (a * a + b * b + c * c + d * d).sqrt();
    [s * a, s * b, s * c, s * d]
}

/// All pairs of balls with less than `gap` between them, some of them twice.
///
/// Each ball is put into a cube, and only balls in the same cube or in cubes next to each other are
/// compared. The cubes are numbered with a hash, so space has no end. Balls that are much larger than
/// the smallest one would need larger cubes, so they are compared with all others. This is fast as
/// long as there are only a few of them.
fn close_pairs(balls: &[Ball], gap: f64) -> Vec<(u32, u32)> {
    let smallest = balls.iter().map(|b| b.radius).fold(f64::MAX, f64::min);
    let is_large = |b: &Ball| b.radius > 1.5 * smallest;
    let size = 3.0 * smallest + gap;
    let slots = (2 * balls.len()).next_power_of_two();
    let slot = |[x, y, z]: [i64; 3]| {
        let mixed =
            x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791);
        mixed as usize & (slots - 1)
    };
    let cube = |b: &Ball| b.place.map(|x| (x / size).floor() as i64);
    // Counting sort: `ends[s]..ends[s + 1]` are the places of slot s in `inside`.
    let mut ends = vec![0_u32; slots + 1];
    let own: Vec<usize> = balls.iter().map(|b| slot(cube(b))).collect();
    own.iter().for_each(|s| ends[*s] += 1);
    let mut sum = 0;
    for end in &mut ends {
        sum += *end;
        *end = sum;
    }
    let mut inside = vec![0_u32; balls.len()];
    for (i, s) in own.iter().enumerate() {
        ends[*s] -= 1;
        inside[ends[*s] as usize] = i as u32;
    }

    let mut pairs = Vec::with_capacity(6 * balls.len());
    for (i, ball) in balls.iter().enumerate() {
        let mut compare = |j: usize| {
            let other = &balls[j];
            let way = along(other.place, -1.0, ball.place);
            let reach = ball.radius + other.radius + gap;
            if dot(way, way) < reach * reach {
                pairs.push((i.min(j) as u32, i.max(j) as u32));
            }
        };
        if is_large(ball) {
            (0..balls.len()).filter(|j| *j != i).for_each(&mut compare);
            continue;
        }
        let [x, y, z] = cube(ball);
        for step in 0..27 {
            let s = slot([x + step % 3 - 1, y + step / 3 % 3 - 1, z + step / 9 - 1]);
            let inside = &inside[ends[s] as usize..ends[s + 1] as usize];
            let later = inside.iter().map(|j| *j as usize).filter(|j| *j > i);
            later.for_each(&mut compare);
        }
    }
    pairs
}
