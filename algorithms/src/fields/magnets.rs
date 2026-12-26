//! Magnets that turn, attract and repel each other, and stick together.
//!
//! From far away, every magnet looks like a dipole: an arrow from its south pole to its north pole.
//! A dipole **m** in a field **B** has the energy −**m** · **B**, and force and torque are the ways
//! in which this energy gets smaller. A bar magnet is a row of dipoles, and each of them pulls at
//! each dipole of the other magnets, so a scene costs one evaluation per pair of dipoles.
//!
//! The force grows with the fourth power when two dipoles get closer. What keeps the simulation
//! calm is that magnets have a size: they touch before the force has no limit, and
//! [`Magnets::largest_step`] looks at the force in this moment.
//!
//! The formula for the force is from Yung, Landecker and Villani, *An analytic solution for the
//! force between two magnetic dipoles*, 1998. The idea to build rigid magnets out of dipoles is
//! from Thomaszewski, Gumann, Pabst and Straßer, *Magnets in motion*, 2008.
//!
//! All lengths are in meters, moments in A·m², fields in teslas.

use super::magnetic::PERMEABILITY;
use super::vector::{add, cross, dot, length, scale, sub};
use std::f64::consts::PI;

/// Field of a dipole at `offset` from it, `μ₀/4π · (3 (m · r) r / r⁵ − m / r³)`.
///
/// The distance in the bottom of the fractions never counts as less than `closest`. This keeps the
/// field finite, and 0 gives the formula of the textbooks.
#[inline]
#[must_use]
pub fn dipole_field(moment: [f64; 3], offset: [f64; 3], closest: f64) -> [f64; 3] {
    let distance = length(offset).max(closest);
    if distance == 0.0 {
        return [0.0; 3];
    }
    let strength = PERMEABILITY / (4.0 * PI) / distance.powi(3);
    let along = 3.0 * dot(moment, offset) / (distance * distance);
    scale(sub(scale(offset, along), moment), strength)
}

/// Force of the dipole `other` on the dipole `moment`, which is at `offset` from it.
///
/// This is the derivative of the energy −**m** · **B**, also for distances below `closest`, where
/// the energy uses the field of [`dipole_field`].
///
/// # Examples
///
/// ```
/// use algorithms::fields::magnets::dipole_force;
///
/// // Two dipoles on one line attract. At half of the distance, the force is 16 times as strong.
/// let moment = [1.0, 0.0, 0.0];
/// let [far, ..] = dipole_force(moment, moment, [0.2, 0.0, 0.0], 0.0);
/// let [near, ..] = dipole_force(moment, moment, [0.1, 0.0, 0.0], 0.0);
/// assert!(far < 0.0 && (near / far - 16.0).abs() < 1e-9);
/// ```
#[inline]
#[must_use]
pub fn dipole_force(moment: [f64; 3], other: [f64; 3], offset: [f64; 3], closest: f64) -> [f64; 3] {
    let real = length(offset);
    let distance = real.max(closest);
    if distance == 0.0 {
        return [0.0; 3];
    }
    let strength = 3.0 * PERMEABILITY / (4.0 * PI) / distance.powi(5);
    let (a, b) = (dot(moment, offset), dot(other, offset));
    let mut force = add(scale(other, a), scale(moment, b));
    // The part that comes from the change of the distance. Below `closest`, there is no change.
    if real >= closest {
        let along = dot(moment, other) - 5.0 * a * b / (distance * distance);
        force = add(force, scale(offset, along));
    }
    scale(force, strength)
}

/// What all magnets of a scene have in common.
///
/// A magnet is a smooth rod with round ends, and a row of magnetized balls inside. The field
/// outside of a magnetized ball is exactly the one of a dipole in its middle. One ball alone gives
/// a round magnet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Radius of the rod and of its balls.
    pub radius: f64,
    /// How many balls are in the row, at least one.
    pub balls: usize,
    /// Mass per volume in kg/m³. Neodymium magnets have about 7500.
    pub density: f64,
    /// How strong the material is, as its remanence in teslas: about 0.4 for ferrite, which is on
    /// the door of a fridge, and 1.0 to 1.4 for neodymium.
    pub remanence: f64,
}

impl Shape {
    /// The dipole moment of one ball: the magnetization times the volume.
    #[must_use]
    pub fn ball_moment(&self) -> f64 {
        self.remanence / PERMEABILITY * self.ball_volume()
    }

    /// Mass of a whole magnet in kilograms.
    #[must_use]
    pub fn mass(&self) -> f64 {
        self.balls as f64 * self.ball_mass()
    }

    /// Distance from the middle of a magnet to the middle of its first and last ball.
    #[must_use]
    pub fn half_length(&self) -> f64 {
        (self.balls as f64 - 1.0) * self.radius
    }

    fn ball_volume(&self) -> f64 {
        4.0 / 3.0 * PI * self.radius.powi(3)
    }

    fn ball_mass(&self) -> f64 {
        self.density * self.ball_volume()
    }

    /// Mass and moments of inertia, as what a push does. Each ball counts as solid, and its
    /// distance from the middle adds mass · distance² for turns across the axis.
    fn weight(&self) -> Weight {
        let n = self.balls as f64;
        let unit = self.ball_mass() * self.radius * self.radius;
        let around = 0.4 * n * unit;
        Weight {
            mass: 1.0 / self.mass(),
            across: 1.0 / (around + n * (n * n - 1.0) / 3.0 * unit),
            around: 1.0 / around,
        }
    }

    /// Place of a ball on the axis, counted from the middle.
    fn along(&self, ball: usize) -> f64 {
        (2 * ball) as f64 * self.radius - self.half_length()
    }

    /// Two balls that are closer than this overlap, which real ones cannot. It is a bit less than
    /// the distance of two balls that touch, so the formulas hold for everything that happens.
    fn closest(&self) -> f64 {
        1.8 * self.radius
    }
}

/// How easily a magnet moves: one divided by its mass, and by its moments of inertia across and
/// around its axis.
#[derive(Debug, Clone, Copy)]
struct Weight {
    mass: f64,
    across: f64,
    around: f64,
}

impl Weight {
    /// Angular velocity from the angular momentum. A rod turns more easily around its axis.
    fn turning(&self, axis: [f64; 3], spin: [f64; 3]) -> [f64; 3] {
        let along = dot(axis, spin) * (self.around - self.across);
        add(scale(spin, self.across), scale(axis, along))
    }
}

/// One magnet and its motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Magnet {
    /// The middle of the magnet.
    pub place: [f64; 3],
    /// Direction from the south pole to the north pole, with the length 1.
    pub axis: [f64; 3],
    /// Meters per second.
    pub velocity: [f64; 3],
    /// Angular momentum around the middle, in kg·m²/s. Nothing changes it in free flight, which is
    /// not true for the angular velocity.
    pub spin: [f64; 3],
}

impl Magnet {
    /// A magnet that does not move.
    #[must_use]
    pub fn at_rest(place: [f64; 3], axis: [f64; 3]) -> Self {
        Self {
            place,
            axis: scale(axis, 1.0 / length(axis)),
            velocity: [0.0; 3],
            spin: [0.0; 3],
        }
    }

    fn on_axis(&self, along: f64) -> [f64; 3] {
        add(self.place, scale(self.axis, along))
    }
}

/// How two magnets act on each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interaction {
    /// Force on the first magnet. The second one feels the opposite.
    pub force: [f64; 3],
    /// Torque on the first and on the second magnet, each around its own middle.
    pub torques: [[f64; 3]; 2],
}

/// Force and torques between two magnets, added up over all pairs of their dipoles.
#[must_use]
pub fn interaction(shape: &Shape, a: &Magnet, b: &Magnet) -> Interaction {
    let strength = shape.ball_moment();
    let moments = [scale(a.axis, strength), scale(b.axis, strength)];
    let closest = shape.closest();
    let mut force = [0.0; 3];
    let mut torques = [[0.0; 3]; 2];
    for i in 0..shape.balls {
        let arm_a = scale(a.axis, shape.along(i));
        for j in 0..shape.balls {
            let arm_b = scale(b.axis, shape.along(j));
            let offset = sub(add(a.place, arm_a), add(b.place, arm_b));
            let pull = dipole_force(moments[0], moments[1], offset, closest);
            // The field is the same in front of a dipole and behind it, so `offset` fits for both.
            let field_at_a = dipole_field(moments[1], offset, closest);
            let field_at_b = dipole_field(moments[0], offset, closest);
            force = add(force, pull);
            // Each dipole wants to turn into the field, m × B, and pulls at the end of its arm.
            let turn_a = add(cross(moments[0], field_at_a), cross(arm_a, pull));
            let turn_b = sub(cross(moments[1], field_at_b), cross(arm_b, pull));
            torques = [add(torques[0], turn_a), add(torques[1], turn_b)];
        }
    }
    Interaction { force, torques }
}

/// Energy of two magnets, −**m** · **B** for all pairs of their dipoles. It is 0 far away.
#[must_use]
pub fn energy(shape: &Shape, a: &Magnet, b: &Magnet) -> f64 {
    let field = |i| field_of(shape, a, b.on_axis(shape.along(i)), shape.closest());
    let along = |i| dot(b.axis, field(i));
    -shape.ball_moment() * (0..shape.balls).map(along).sum::<f64>()
}

/// Field of one magnet at a place, with the smallest distance for [`dipole_field`].
fn field_of(shape: &Shape, magnet: &Magnet, at: [f64; 3], closest: f64) -> [f64; 3] {
    let moment = scale(magnet.axis, shape.ball_moment());
    let of_ball = |i| {
        let offset = sub(at, magnet.on_axis(shape.along(i)));
        dipole_field(moment, offset, closest)
    };
    (0..shape.balls).map(of_ball).fold([0.0; 3], add)
}

/// Free space between the surfaces of two magnets. A negative number says how deep they overlap.
#[must_use]
pub fn gap(shape: &Shape, a: &Magnet, b: &Magnet) -> f64 {
    let near = near_points(shape.half_length(), a, b);
    let gap = |points: Option<Touch>| points.map_or(f64::INFINITY, |t| length(sub(t[0], t[1])));
    near.into_iter().map(gap).fold(f64::INFINITY, f64::min) - 2.0 * shape.radius
}

/// Two points on the axes of two magnets.
type Touch = [[f64; 3]; 2];

/// Pairs of points where two rods can touch: both ends of the first, both ends of the second, and
/// the place where they cross. The closest of them is the closest place of all.
///
/// Several points matter, because a rod that lies on another one needs two of them to be calm.
fn near_points(half: f64, a: &Magnet, b: &Magnet) -> [Option<Touch>; 5] {
    let apart = sub(a.place, b.place);
    if half == 0.0 {
        return [Some([a.place, b.place]), None, None, None, None];
    }
    let end_of_a = |along: f64| {
        let end = a.on_axis(along);
        let on_b = dot(sub(end, b.place), b.axis).clamp(-half, half);
        Some([end, b.on_axis(on_b)])
    };
    let end_of_b = |along: f64| {
        let end = b.on_axis(along);
        let on_a = dot(sub(end, a.place), a.axis);
        // Two ends that meet are in the list already.
        (on_a.abs() < half).then(|| [a.on_axis(on_a), end])
    };
    let crossing = {
        let (cosine, from_a, from_b) =
            (dot(a.axis, b.axis), dot(apart, a.axis), dot(apart, b.axis));
        let bottom = 1.0 - cosine * cosine;
        let on_a = (cosine * from_b - from_a) / bottom;
        let on_b = (from_b - cosine * from_a) / bottom;
        let inside = bottom > 1e-9 && on_a.abs() < half && on_b.abs() < half;
        inside.then(|| [a.on_axis(on_a), b.on_axis(on_b)])
    };
    [
        end_of_a(-half),
        end_of_a(half),
        end_of_b(-half),
        end_of_b(half),
        crossing,
    ]
}

/// A flat wall. Everything has to stay on the side to which `normal` points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    /// Direction away from the wall, with the length 1.
    pub normal: [f64; 3],
    /// Distance of the wall from the origin, in the direction of `normal`.
    pub offset: f64,
}

/// A hand that holds one magnet and pulls it to a place, but not with more than a certain force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    /// Which magnet it holds.
    pub magnet: usize,
    /// Where on its axis, counted from the middle. A pull at one end also turns the magnet.
    pub along: f64,
    /// Where this point should go.
    pub target: [f64; 3],
    /// The largest force in newtons.
    pub strength: f64,
}

/// How fast a hand moves at most, in m/s, and how much time it takes for the last bit of the way.
const HAND_SPEED: f64 = 1.5;
const HAND_TIME: f64 = 0.03;

/// A place where two magnets, or a magnet and a wall, touch or will touch during this step.
#[derive(Debug, Clone, Copy)]
struct Contact {
    /// The magnet, the other magnet or wall, and which of their points. In rising order.
    key: [usize; 3],
    other: Option<usize>,
    /// From the other one to the magnet.
    normal: [f64; 3],
    point: [f64; 3],
    gap: f64,
    /// Impulses that kept the two apart, and that stopped them from sliding.
    push: f64,
    rub: [f64; 3],
}

/// Rounds over all contacts in each step.
const ROUNDS: usize = 8;

/// Magnets in a room, with gravity, contact and friction.
///
/// # Examples
///
/// ```
/// use algorithms::fields::magnets::{Magnet, Magnets, Shape, gap};
///
/// // Two magnets with a gap of 2 cm, north pole to south pole. They snap together.
/// let shape = Shape { radius: 0.005, balls: 4, density: 7500.0, remanence: 1.0 };
/// let mut scene = Magnets::new(shape);
/// scene.magnets.push(Magnet::at_rest([-0.03, 0.0, 0.0], [1.0, 0.0, 0.0]));
/// scene.magnets.push(Magnet::at_rest([0.03, 0.0, 0.0], [1.0, 0.0, 0.0]));
/// scene.advance(0.5);
/// assert!(gap(&shape, &scene.magnets[0], &scene.magnets[1]).abs() < 1e-5);
/// ```
#[derive(Debug, Clone)]
pub struct Magnets {
    /// The magnets, in any order.
    pub magnets: Vec<Magnet>,
    /// Size and strength of all magnets. It can change at any time.
    pub shape: Shape,
    /// What the magnets cannot leave.
    pub walls: Vec<Wall>,
    /// Acceleration in m/s² that acts on everything.
    pub gravity: [f64; 3],
    /// Friction coefficient between all things that touch.
    pub friction: f64,
    /// Part of the motion that the air takes away, per second.
    pub drag: f64,
    /// For magnets that lie on a table and are seen from above: how fast dry friction slows them
    /// down, `μ g` in m/s². The table itself is not in the scene, and gravity is 0.
    pub table: f64,
    /// Holds one of the magnets.
    pub hand: Option<Hand>,
    weight: Weight,
    contacts: Vec<Contact>,
    before: Vec<Contact>,
}

impl Magnets {
    /// An empty room without walls, gravity or friction.
    #[must_use]
    pub fn new(shape: Shape) -> Self {
        Self {
            magnets: Vec::new(),
            weight: shape.weight(),
            shape,
            walls: Vec::new(),
            gravity: [0.0; 3],
            friction: 0.0,
            drag: 0.0,
            table: 0.0,
            hand: None,
            contacts: Vec::new(),
            before: Vec::new(),
        }
    }

    /// A step that is short enough for the strongest force of these magnets.
    ///
    /// Two balls that touch have the energy `U = μ₀ m² / 4π d³` at the distance `d`. Close to that
    /// place, their attraction changes like a spring with the stiffness `24 U / d²`. Three such
    /// neighbors and the mass of a ball give a frequency `ω`. The method of [`Self::step`] is stable
    /// up to `2 / ω`, and this function returns half of that.
    #[must_use]
    pub fn largest_step(&self) -> f64 {
        let shape = &self.shape;
        let touching = 2.0 * shape.radius;
        let energy = PERMEABILITY * shape.ball_moment().powi(2) / (4.0 * PI * touching.powi(3));
        let stiffness = 3.0 * 24.0 * energy / (touching * touching);
        // Both balls move, so each has to move only half of the way.
        let frequency = (2.0 * stiffness / shape.ball_mass()).sqrt();
        // Also without magnetism, a longer step would let things fall through each other.
        frequency.recip().min(1.0 / 600.0)
    }

    /// Lets time pass, in steps that are short enough. Returns their number.
    pub fn advance(&mut self, seconds: f64) -> usize {
        let count = (seconds / self.largest_step()).ceil().max(1.0) as usize;
        for _ in 0..count {
            self.step(seconds / count as f64);
        }
        count
    }

    /// One step of leapfrog: half of the way, then all forces and contacts, then the other half.
    pub fn step(&mut self, step: f64) {
        self.weight = self.shape.weight();
        self.glide(0.5 * step);
        self.pull(step);
        self.find_contacts();
        self.hold(step);
        self.glide(0.5 * step);
    }

    /// Moves everything without forces. A rod turns around its angular momentum, evenly.
    fn glide(&mut self, step: f64) {
        for magnet in &mut self.magnets {
            magnet.place = add(magnet.place, scale(magnet.velocity, step));
            let speed = length(magnet.spin);
            if speed > 0.0 {
                let around = scale(magnet.spin, 1.0 / speed);
                let turned = turn(magnet.axis, around, speed * self.weight.across * step);
                magnet.axis = scale(turned, 1.0 / length(turned));
            }
        }
    }

    /// Magnetic forces, gravity and air.
    fn pull(&mut self, step: f64) {
        let change = step * self.weight.mass;
        for i in 1..self.magnets.len() {
            let (first, rest) = self.magnets.split_at_mut(i);
            let a = &mut rest[0];
            for b in first {
                let Interaction { force, torques } = interaction(&self.shape, a, b);
                a.velocity = add(a.velocity, scale(force, change));
                b.velocity = sub(b.velocity, scale(force, change));
                a.spin = add(a.spin, scale(torques[0], step));
                b.spin = add(b.spin, scale(torques[1], step));
            }
        }
        let left = 1.0 / (1.0 + step * self.drag);
        for magnet in &mut self.magnets {
            let faster = add(magnet.velocity, scale(self.gravity, step));
            magnet.velocity = scale(faster, left);
            magnet.spin = scale(magnet.spin, left);
        }
        if self.table > 0.0 {
            self.rub_on_table(step);
        }
    }

    /// Dry friction with the table. It takes away as much motion as it can in one step, and if that
    /// is all, the magnet lies still. So a weak pull does not move it at all.
    ///
    /// Each ball carries the same weight. Sliding and turning are slowed down on their own, which is
    /// a bit too much friction for a magnet that does both.
    fn rub_on_table(&mut self, step: f64) {
        let shape = self.shape;
        let arms: f64 = (0..shape.balls).map(|i| shape.along(i).abs()).sum();
        let slower = step * self.table;
        let less = |v: [f64; 3], by: f64| {
            let size = length(v);
            scale(v, if size > by { 1.0 - by / size } else { 0.0 })
        };
        for magnet in &mut self.magnets {
            magnet.velocity = less(magnet.velocity, slower);
            magnet.spin = less(magnet.spin, slower * shape.ball_mass() * arms);
        }
    }

    fn find_contacts(&mut self) {
        std::mem::swap(&mut self.contacts, &mut self.before);
        self.contacts.clear();
        let mut old = self.before.iter().peekable();
        let (radius, half) = (self.shape.radius, self.shape.half_length());
        // Nothing gets closer than this in one step.
        let margin = radius;
        let mut keep = |key: [usize; 3], other, normal, point, gap| {
            if gap > margin {
                return;
            }
            // Contacts come in the same order each time. The impulses of the last step are the
            // best guess for this one.
            while old.next_if(|o| o.key < key).is_some() {}
            let same = old.next_if(|o| o.key == key);
            let (push, rub) = same.map_or((0.0, [0.0; 3]), |o| (o.push, o.rub));
            self.contacts.push(Contact {
                key,
                other,
                normal,
                point,
                gap,
                push,
                rub,
            });
        };
        for (i, a) in self.magnets.iter().enumerate() {
            for (j, b) in self.magnets[..i].iter().enumerate() {
                if length(sub(a.place, b.place)) > 2.0 * (half + radius) + margin {
                    continue;
                }
                let points = near_points(half, a, b).into_iter().enumerate();
                for (which, [on_a, on_b]) in points.filter_map(|(k, t)| Some((k, t?))) {
                    let apart = sub(on_a, on_b);
                    let distance = length(apart);
                    let normal = if distance > 0.0 {
                        scale(apart, 1.0 / distance)
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    let point = scale(add(on_a, on_b), 0.5);
                    let gap = distance - 2.0 * radius;
                    keep([i, j, which], Some(j), normal, point, gap);
                }
            }
            for (j, wall) in self.walls.iter().enumerate() {
                let ends = if half > 0.0 { 2 } else { 1 };
                for which in 0..ends {
                    let end = a.on_axis(if which == 0 { half } else { -half });
                    let gap = dot(end, wall.normal) - wall.offset - radius;
                    let point = sub(end, scale(wall.normal, radius + 0.5 * gap));
                    let key = [i, self.magnets.len() + j, which];
                    keep(key, None, wall.normal, point, gap);
                }
            }
        }
    }

    /// Changes the velocities so that nothing overlaps at the end of the step, one contact after
    /// the other, and again. Friction and the hand work in the same rounds.
    fn hold(&mut self, step: f64) {
        let mut contacts = std::mem::take(&mut self.contacts);
        for contact in &contacts {
            let impulse = add(scale(contact.normal, contact.push), contact.rub);
            self.push_both(contact, impulse);
        }
        let mut held = [0.0; 3];
        for _ in 0..ROUNDS {
            self.pull_by_hand(step, &mut held);
            for contact in &mut contacts {
                let sliding = self.speed_at(contact);
                let along = dot(sliding, contact.normal);
                let sideways = sub(sliding, scale(contact.normal, along));
                let speed = length(sideways);
                if speed > 0.0 {
                    let direction = scale(sideways, 1.0 / speed);
                    let stop = scale(direction, -speed / self.mobility(contact, direction));
                    let wanted = add(contact.rub, stop);
                    // Coulomb: friction is never more than a certain part of the push.
                    let most = self.friction * contact.push;
                    let much = length(wanted).max(f64::MIN_POSITIVE);
                    let rub = scale(wanted, (most / much).min(1.0));
                    self.push_both(contact, sub(rub, contact.rub));
                    contact.rub = rub;
                }
                let along = dot(self.speed_at(contact), contact.normal);
                // A gap may close during the step. An overlap opens slowly, so nothing jumps.
                let allowed = if contact.gap > 0.0 {
                    -contact.gap / step
                } else {
                    (-0.2 * contact.gap / step).min(0.2)
                };
                let more = (allowed - along) / self.mobility(contact, contact.normal);
                let push = (contact.push + more).max(0.0);
                self.push_both(contact, scale(contact.normal, push - contact.push));
                contact.push = push;
            }
        }
        self.contacts = contacts;
    }

    fn pull_by_hand(&mut self, step: f64, held: &mut [f64; 3]) {
        let Some(hand) = self.hand else { return };
        let Some(magnet) = self.magnets.get(hand.magnet) else {
            return;
        };
        let arm = scale(magnet.axis, hand.along);
        let way = sub(hand.target, add(magnet.place, arm));
        let speed = (length(way) / HAND_TIME).min(HAND_SPEED);
        let wanted = scale(way, speed / length(way).max(f64::MIN_POSITIVE));
        for direction in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let now = self.point_speed(hand.magnet, arm);
            let missing = dot(sub(wanted, now), direction);
            let impulse = missing / self.point_mobility(hand.magnet, arm, direction);
            let sum = add(*held, scale(direction, impulse));
            let most = hand.strength * step;
            let sum = scale(sum, (most / length(sum).max(f64::MIN_POSITIVE)).min(1.0));
            self.push(hand.magnet, arm, sub(sum, *held));
            *held = sum;
        }
    }

    /// Velocity of the magnet at the contact, seen from the other one.
    fn speed_at(&self, contact: &Contact) -> [f64; 3] {
        let of = |i: usize| self.point_speed(i, sub(contact.point, self.magnets[i].place));
        let own = of(contact.key[0]);
        contact.other.map_or(own, |other| sub(own, of(other)))
    }

    /// How much a push of one newton second at the contact changes the speed in its direction.
    fn mobility(&self, contact: &Contact, direction: [f64; 3]) -> f64 {
        let of = |i: usize| {
            let arm = sub(contact.point, self.magnets[i].place);
            self.point_mobility(i, arm, direction)
        };
        of(contact.key[0]) + contact.other.map_or(0.0, of)
    }

    fn push_both(&mut self, contact: &Contact, impulse: [f64; 3]) {
        for (i, impulse) in [
            (Some(contact.key[0]), impulse),
            (contact.other, scale(impulse, -1.0)),
        ] {
            if let Some(i) = i {
                let arm = sub(contact.point, self.magnets[i].place);
                self.push(i, arm, impulse);
            }
        }
    }

    fn point_speed(&self, magnet: usize, arm: [f64; 3]) -> [f64; 3] {
        let magnet = &self.magnets[magnet];
        let turning = self.weight.turning(magnet.axis, magnet.spin);
        add(magnet.velocity, cross(turning, arm))
    }

    fn point_mobility(&self, magnet: usize, arm: [f64; 3], direction: [f64; 3]) -> f64 {
        let torque = cross(arm, direction);
        let turning = self.weight.turning(self.magnets[magnet].axis, torque);
        self.weight.mass + dot(torque, turning)
    }

    fn push(&mut self, magnet: usize, arm: [f64; 3], impulse: [f64; 3]) {
        let magnet = &mut self.magnets[magnet];
        magnet.velocity = add(magnet.velocity, scale(impulse, self.weight.mass));
        magnet.spin = add(magnet.spin, cross(arm, impulse));
    }

    /// Field of all magnets at a place outside of them.
    #[must_use]
    pub fn field(&self, at: [f64; 3]) -> [f64; 3] {
        let of = |magnet| field_of(&self.shape, magnet, at, self.shape.radius);
        self.magnets.iter().map(of).fold([0.0; 3], add)
    }

    /// Magnetic energy of the whole scene, plus the energy of motion.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let weight = self.shape.weight();
        let mut sum = 0.0;
        for (i, a) in self.magnets.iter().enumerate() {
            let others = self.magnets[..i].iter();
            sum += others.map(|b| energy(&self.shape, a, b)).sum::<f64>();
            sum += 0.5 * self.shape.mass() * dot(a.velocity, a.velocity);
            sum += 0.5 * dot(a.spin, weight.turning(a.axis, a.spin));
        }
        sum
    }

    /// The magnet that a ray hits first, and the place on its axis where it does.
    #[must_use]
    pub fn pick(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<(usize, f64)> {
        let reach = 1e3;
        // The ray is one more rod, a very long one.
        let ray = Magnet::at_rest(origin, direction);
        let mut best = (f64::INFINITY, None);
        for (i, magnet) in self.magnets.iter().enumerate() {
            let half = self.shape.half_length();
            let along = closest_to_line(magnet, half, &ray);
            let point = magnet.on_axis(along);
            let depth = dot(sub(point, ray.place), ray.axis);
            let miss = length(sub(point, ray.on_axis(depth)));
            if miss <= self.shape.radius && depth < best.0 && (0.0..reach).contains(&depth) {
                best = (depth, Some((i, along)));
            }
        }
        best.1
    }
}

/// Place on the axis of a rod that is closest to an endless line.
fn closest_to_line(rod: &Magnet, half: f64, line: &Magnet) -> f64 {
    let apart = sub(rod.place, line.place);
    let cosine = dot(rod.axis, line.axis);
    let bottom = 1.0 - cosine * cosine;
    if bottom < 1e-12 {
        return 0.0;
    }
    let along = (cosine * dot(apart, line.axis) - dot(apart, rod.axis)) / bottom;
    along.clamp(-half, half)
}

/// Turns a vector around a direction of the length 1 (the formula of Rodrigues).
fn turn(v: [f64; 3], around: [f64; 3], angle: f64) -> [f64; 3] {
    let (sin, cos) = angle.sin_cos();
    let kept = scale(around, dot(around, v) * (1.0 - cos));
    add(add(scale(v, cos), scale(cross(around, v), sin)), kept)
}
