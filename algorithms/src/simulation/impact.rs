//! Balls that hit thin metal: a shooting range with aluminium cans.
//!
//! While a ball touches it, a can is a [thin shell](super::shell) with the thickness of a real one, in
//! steps of less than a microsecond. Afterwards it is a [rigid body](crate::mechanics::rigid_body) with
//! the same momentum, in steps that are thousands of times longer.
//!
//! Simplified: the ball is hard and smooth. The can is empty but closed, so the air inside pushes back.
//! After the hit, the wall stops to vibrate much sooner than a real one, and metal never tears. The net
//! of triangles is coarse and too stiff: with one twice as fine, a dent is about a third deeper.

use super::joints::{add, cross, dot, length, scale, sub};
use super::shell::{Material, Ring, Shell};
use crate::mechanics::rigid_body::{RigidBody, Surface, Touch, resolve};
use std::f64::consts::{PI, TAU};

/// Largest radius of the can in meters: that of a drink can with 330 ml.
pub const RADIUS: f64 = 0.033;
/// Height of the can in meters.
pub const HEIGHT: f64 = 0.113;
/// Thickness of the wall in meters. The lid and the bottom are more than twice as thick.
pub const WALL: f64 = 0.0001;
/// Radius of the lid, and of the ring on which the can stands.
const LID: f64 = 0.0265;
const STAND: f64 = 0.0248;

const AIR: f64 = 101_325.0;
const GRAVITY: f64 = 9.81;
/// A ball that is nearer than this starts the small steps.
const NEAR: f64 = 2e-4;
/// A slower ball only pushes the can, which stays rigid. It could not bend the wall for good.
const GENTLE: f64 = 0.5;
/// No point of a can is farther from its middle than this.
const REACH: f64 = 0.07;
/// The longest step while everything only flies.
const FLIGHT: f64 = 1.0 / 1000.0;
/// After a hit, at least this many seconds without the ball are computed in small steps.
const QUIET: f64 = 0.0015;
/// The time between two looks whether the wall still springs back.
const MORE: f64 = 0.0005;
/// How fast the vibrations go away once the ball is gone, per second.
const DAMPING: f64 = 1500.0;
/// Small steps between two moments of damping.
const CALM: usize = 16;
/// A can that is slower than this for a while stops, in meters per second and radians per second.
const SLOW: [f64; 2] = [0.02, 0.4];
/// The share of the spin that one point on the ground takes away in a second.
const ROLLING: f64 = 1.0;
/// Cans on wood.
const TIN: Surface = Surface {
    friction: 0.3,
    bounce: 0.35,
};

impl Material {
    /// The hard aluminium of drink cans (alloy 3004, temper H19), which is rolled so thin that it can
    /// hardly get any harder.
    #[must_use]
    pub fn can(thickness: f64) -> Self {
        Self {
            young: 70e9,
            poisson: 0.33,
            density: 2720.0,
            thickness,
            yield_stress: 280e6,
            hardening: 400e6,
        }
    }

    /// Hard polyurethane rubber, which always springs back. With five times the thickness, a can out of
    /// it bends about as easily as one out of aluminium.
    #[must_use]
    pub fn hard_rubber(thickness: f64) -> Self {
        Self {
            young: 500e6,
            poisson: 0.4,
            density: 1200.0,
            thickness,
            yield_stress: f64::INFINITY,
            hardening: 0.0,
        }
    }
}

/// An empty drink can that stands on the ground, with `around` points around it. The first point is
/// the middle of the bottom, and the last one is the middle of the lid.
///
/// # Panics
///
/// If `around` is not a multiple of 6 from 12 on.
#[must_use]
pub fn can(around: usize, material: Material) -> Shell {
    assert!(
        around >= 12 && around.is_multiple_of(6),
        "a multiple of 6 from 12 on"
    );
    let inner = around / 6 - 1;
    let ring = |radius: f64, height: f64, count: usize, thicker: f64| Ring {
        radius,
        height,
        count,
        thickness: thicker * material.thickness,
    };
    let share = |j: usize| j as f64 / inner as f64;
    let mut rings: Vec<_> = (0..=inner)
        // The bottom is a dome that points inward, so that it can hold the pressure of the drink.
        .map(|j| {
            ring(
                STAND * share(j),
                0.008 * (1.0 - share(j).powi(2)),
                6 * j,
                2.5,
            )
        })
        .collect();
    rings.push(ring(0.0297, 0.0035, around, 2.0));
    let (low, high) = (0.009, HEIGHT - 0.0105);
    let edge = TAU * RADIUS / around as f64;
    let rows = ((high - low) / (0.87 * edge)).round();
    for row in 0..=rows as usize {
        let height = low + (high - low) * row as f64 / rows;
        rings.push(ring(RADIUS, height, around, 1.0));
    }
    rings.push(ring(0.0303, HEIGHT - 0.005, around, 1.5));
    for j in (0..=inner).rev() {
        rings.push(ring(LID * share(j), HEIGHT, 6 * j, 2.2));
    }
    let mut shell = Shell::lathe(&rings, material);
    shell.gap = 0.6 * edge;
    shell.air = AIR;
    shell.lengthen_steps(1.75);
    shell.skip = (0.15 * edge / material.thickness).clamp(1.0, 8.0) as usize;
    shell
}

/// A slice of 6 mm out of the wall of a can.
///
/// # Panics
///
/// If `around` is less than 3.
#[must_use]
pub fn slice(around: usize, material: Material) -> Shell {
    let mut shell = Shell::tube(RADIUS, 0.006, [around, 1], material);
    shell.gap = 0.6 * TAU * RADIUS / around as f64;
    shell
}

/// Half of a [`slice`], held at both ends. Its middle is at z = [`RADIUS`].
///
/// # Panics
///
/// If `pieces` is less than 4.
#[must_use]
pub fn arch(pieces: usize, material: Material) -> Shell {
    assert!(pieces >= 4, "at least 4 pieces");
    let flat = Shell::strip([PI * RADIUS, 0.006], [pieces, 1], material);
    let bend = |[x, _, z]: &[f64; 3]| {
        let angle = x / RADIUS;
        [-RADIUS * angle.cos(), *z, RADIUS * angle.sin()]
    };
    let points = flat.points.iter().map(bend).collect();
    let mut shell = Shell::new(points, flat.triangles, material);
    let low = 1.5 * PI / pieces as f64;
    for (held, p) in shell.held.iter_mut().zip(&flat.points) {
        let angle = p[0] / RADIUS;
        *held = (angle < low || angle > PI - low).then_some([0.0; 3]);
    }
    shell.lengthen_steps(1.75);
    shell
}

/// A round finger that presses slowly into a wall.
#[derive(Debug, Clone)]
pub struct Finger {
    /// The wall.
    pub shell: Shell,
    /// The middle of the finger. It is a rod along the vertical axis.
    pub place: [f64; 3],
    /// Radius in meters.
    pub radius: f64,
    /// The force on the wall in newtons, as a mean over the last call.
    pub force: [f64; 3],
    start: Vec<[f64; 3]>,
}

impl Finger {
    /// A finger that does not touch the wall yet.
    #[must_use]
    pub fn new(shell: Shell, place: [f64; 3], radius: f64) -> Self {
        Self {
            start: shell.points.clone(),
            shell,
            place,
            radius,
            force: [0.0; 3],
        }
    }

    /// For each pair of points along an [`arch`], how much more it is bent than at the start: the change
    /// of 1 / radius. The first and the last pair have none.
    #[must_use]
    pub fn bends(&self) -> Vec<f64> {
        let turn = |points: &[[f64; 3]], i: usize| {
            let [a, b, c] = [i - 1, i, i + 1].map(|k| points[2 * k + 1]);
            let (u, v) = (sub(b, a), sub(c, b));
            let angle = (u[0] * v[2] - u[2] * v[0]).atan2(u[0] * v[0] + u[2] * v[2]);
            2.0 * angle / (length(u) + length(v))
        };
        let pairs = self.start.len() / 2;
        let one = |i: usize| {
            if i == 0 || i + 1 >= pairs {
                0.0
            } else {
                turn(&self.shell.points, i) - turn(&self.start, i)
            }
        };
        (0..pairs).map(one).collect()
    }

    /// Goes towards a place with at most this speed, while the wall makes `steps` small steps.
    pub fn follow(&mut self, to: [f64; 3], speed: f64, steps: usize) {
        let step = self.shell.longest_step();
        let mass = self.shell.masses().iter().sum::<f64>() / self.shell.points.len() as f64;
        let stiffness = 0.05 * mass / (step * step);
        let mut sum = [0.0; 3];
        for _ in 0..steps {
            let way = sub(to, self.place);
            let far = length(way);
            let share = (speed * step / far.max(1e-12)).min(1.0);
            self.place = add(self.place, scale(way, share));
            let (place, radius) = (self.place, self.radius);
            self.shell.small_step(step, |points, forces| {
                sum = add(sum, press(place, radius, points, forces, stiffness, true));
            });
        }
        self.force = scale(sum, 1.0 / steps.max(1) as f64);
    }
}

/// A hard ball without friction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Where its center is.
    pub position: [f64; 3],
    /// How fast it flies.
    pub velocity: [f64; 3],
    /// In meters.
    pub radius: f64,
    /// In kilograms.
    pub mass: f64,
}

impl Ball {
    /// A ball that starts with a speed so that it falls onto a place, on the flat one of both ways.
    /// Without gravity it flies straight there.
    #[must_use]
    pub fn thrown(from: [f64; 3], to: [f64; 3], speed: f64, gravity: f64) -> Self {
        let way = sub(to, from);
        // The time t for which the start speed |way / t + g t / 2| is right.
        let far = dot(way, way);
        let half = 0.5 * (speed * speed - gravity * way[1]);
        let root = half * half - 0.25 * gravity * gravity * far;
        let time = if root > 0.0 {
            (far / (half + root.sqrt())).sqrt()
        } else {
            far.sqrt() / speed
        };
        let mut velocity = scale(way, 1.0 / time);
        velocity[1] += 0.5 * gravity * time;
        Self {
            position: from,
            velocity,
            radius: 0.015,
            mass: 0.03,
        }
    }

    /// The energy of its motion.
    #[must_use]
    pub fn energy(&self) -> f64 {
        0.5 * self.mass * dot(self.velocity, self.velocity)
    }

    fn body(&self) -> RigidBody {
        let mut body = RigidBody::ball(self.position, self.mass, self.radius);
        body.velocity = self.velocity;
        body
    }

    /// Bounces off a place with a normal, and keeps this share of the speed.
    fn bounce(&mut self, normal: [f64; 3], depth: f64, keep: f64) {
        self.position = add(self.position, scale(normal, depth));
        let into = dot(self.velocity, normal);
        if into < 0.0 {
            let back = if into < -0.1 { 1.0 + keep } else { 1.0 };
            self.velocity = sub(self.velocity, scale(normal, back * into));
        }
    }
}

/// What a can does at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It stands or lies still.
    Still,
    /// It is hit, and its shell moves in small steps.
    Struck,
    /// It flies or rolls as a rigid body.
    Loose,
}

/// One can with everything that has happened to it.
#[derive(Debug, Clone)]
pub struct Target {
    /// Its wall. The points are always at the right place, also when it is rigid.
    pub shell: Shell,
    /// What it does.
    pub phase: Phase,
    body: RigidBody,
    local: Vec<[f64; 3]>,
    /// Points of the wall that are opposite of each other, and how far they were apart.
    pairs: Vec<([usize; 2], f64)>,
    /// Seconds since the ball has left, or since it began to be slow.
    quiet: f64,
    /// When to look next whether the wall still springs back, and the energy in it the last time.
    look: f64,
    waiting: f64,
    /// Work of the metal before the last shot.
    work_before: f64,
    stored_before: f64,
}

impl Target {
    /// A target at rest. Its shell keeps its place.
    #[must_use]
    pub fn new(shell: Shell) -> Self {
        let (body, local) = freeze(&shell);
        let middle = body.position;
        let out = |p: [f64; 3]| [p[0] - middle[0], p[2] - middle[2]];
        let widest = shell
            .points
            .iter()
            .map(|&p| out(p)[0].hypot(out(p)[1]))
            .fold(0.0, f64::max);
        let mut pairs = Vec::new();
        for (i, &p) in shell.points.iter().enumerate() {
            for (j, &q) in shell.points.iter().enumerate().skip(i + 1) {
                let far = length(sub(p, q));
                if (p[1] - q[1]).abs() < 1e-9 && far > 1.999 * widest {
                    pairs.push(([i, j], far));
                }
            }
        }
        Self {
            shell,
            phase: Phase::Still,
            body,
            local,
            pairs,
            quiet: 0.0,
            look: QUIET,
            waiting: f64::INFINITY,
            work_before: 0.0,
            stored_before: 0.0,
        }
    }

    /// Moves it, for example to its place on the shelf.
    pub fn shift(&mut self, way: [f64; 3]) {
        for p in &mut self.shell.points {
            *p = add(*p, way);
        }
        self.body.position = add(self.body.position, way);
    }

    /// Where its center of mass is.
    #[must_use]
    pub fn middle(&self) -> [f64; 3] {
        self.body.position
    }

    /// How many meters nearer two opposite points of the wall are than at first, at the worst place.
    #[must_use]
    pub fn dent(&self) -> f64 {
        let far = |[i, j]: [usize; 2]| length(sub(self.shell.points[i], self.shell.points[j]));
        let each = self.pairs.iter().map(|&(pair, before)| before - far(pair));
        each.fold(0.0, f64::max)
    }

    fn velocities_from_body(&mut self) {
        for (v, p) in self.shell.velocities.iter_mut().zip(&self.shell.points) {
            *v = self.body.velocity_at(*p);
        }
    }

    /// Goes from the small steps to a rigid body, with the same momentum and angular momentum.
    fn let_go(&mut self) {
        (self.body, self.local) = freeze(&self.shell);
        self.velocities_from_body();
        self.phase = Phase::Loose;
        self.quiet = 0.0;
    }

    /// Whether the ball is gone and the wall does not spring back anymore.
    fn is_done(&mut self) -> bool {
        if self.quiet == 0.0 {
            (self.look, self.waiting) = (QUIET, f64::INFINITY);
        }
        if self.quiet < self.look {
            return false;
        }
        let waiting = self.shell.elastic_energy();
        let done = waiting > 0.9 * self.waiting || self.quiet > 10.0 * QUIET;
        self.look += MORE;
        self.waiting = waiting;
        done
    }

    /// Takes a share of the motion that is not rigid out of the wall.
    fn calm(&mut self, share: f64) {
        let shell = &mut self.shell;
        let rigid = RigidBody::of_points(&shell.points, &shell.velocities, shell.masses());
        for (v, p) in shell.velocities.iter_mut().zip(&shell.points) {
            *v = add(*v, scale(sub(rigid.velocity_at(*p), *v), share));
        }
    }

    /// The can as a full cylinder, without its dents. `None` for a target without a lid.
    fn cylinder(&self) -> Option<Cylinder> {
        let (low, high) = (*self.shell.points.first()?, *self.shell.points.last()?);
        let way = sub(high, low);
        let long = length(way);
        let axis = scale(way, 1.0 / long);
        Some(Cylinder { low, axis, long })
    }
}

struct Cylinder {
    low: [f64; 3],
    axis: [f64; 3],
    long: f64,
}

impl Cylinder {
    /// The shortest way out for a point inside: a direction and a distance.
    fn way_out(&self, p: [f64; 3]) -> Option<([f64; 3], f64)> {
        let from = sub(p, self.low);
        let along = dot(from, self.axis);
        let square = dot(from, from) - along * along;
        if along < 0.0 || along > self.long || square >= RADIUS * RADIUS {
            return None;
        }
        let far = square.max(0.0).sqrt();
        let (side, end) = (RADIUS - far, along.min(self.long - along));
        if end < side || far < 1e-9 {
            let sign = if along < 0.5 * self.long { -1.0 } else { 1.0 };
            return Some((scale(self.axis, sign), end));
        }
        let out = sub(from, scale(self.axis, along));
        Some((scale(out, 1.0 / far), side))
    }
}

fn freeze(shell: &Shell) -> (RigidBody, Vec<[f64; 3]>) {
    let body = RigidBody::of_points(&shell.points, &shell.velocities, shell.masses());
    let local = shell.points.iter().map(|p| body.to_local(*p)).collect();
    (body, local)
}

/// A box with sides along the axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// Lowest corner.
    pub low: [f64; 3],
    /// Highest corner.
    pub high: [f64; 3],
}

impl Block {
    fn carries(&self, p: [f64; 3]) -> bool {
        [0, 2]
            .iter()
            .all(|&k| (self.low[k]..=self.high[k]).contains(&p[k]))
    }

    /// The shortest way out for a point inside: a direction and a distance.
    fn way_out(&self, p: [f64; 3]) -> Option<([f64; 3], f64)> {
        let mut best = ([0.0, 1.0, 0.0], f64::INFINITY);
        for k in 0..3 {
            for (sign, depth) in [(-1.0, p[k] - self.low[k]), (1.0, self.high[k] - p[k])] {
                if depth < 0.0 {
                    return None;
                }
                if depth < best.1 {
                    let mut way = [0.0; 3];
                    way[k] = sign;
                    best = (way, depth);
                }
            }
        }
        Some(best)
    }

    /// The way back for a point that is outside: a direction and a distance for each side.
    fn ways_back(&self, p: [f64; 3]) -> impl Iterator<Item = ([f64; 3], f64)> {
        let sides = [0, 1, 2]
            .map(|k| [(k, 1.0, self.low[k] - p[k]), (k, -1.0, p[k] - self.high[k])])
            .into_iter()
            .flatten();
        sides.filter(|side| side.2 > 0.0).map(|(k, sign, depth)| {
            let mut way = [0.0; 3];
            way[k] = sign;
            (way, depth)
        })
    }
}

/// Where the energy of a shot is, in joules.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Energies {
    /// Of the ball before the hit.
    pub before: f64,
    /// Of the ball now.
    pub ball: f64,
    /// Of the motion of the target.
    pub motion: f64,
    /// Stored in the bent and stretched wall.
    pub elastic: f64,
    /// Used up by metal that has flowed.
    pub plastic: f64,
}

impl Energies {
    /// What is left: sound, heat of the vibrations, and friction on the shelf.
    #[must_use]
    pub fn lost(&self) -> f64 {
        self.before - self.ball - self.motion - self.elastic - self.plastic
    }
}

/// A place to shoot at cans.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::impact::{Ball, Range, Target, WALL, can};
/// use algorithms::simulation::shell::Material;
///
/// let mut range = Range::new(vec![Target::new(can(12, Material::can(WALL)))]);
/// range.shoot(Ball {
///     position: [0.0, 0.06, 0.1],
///     velocity: [0.0, 0.0, -15.0],
///     radius: 0.015,
///     mass: 0.03,
/// });
/// while range.time < 0.02 {
///     range.advance(0.001, 200);
/// }
/// // The can keeps a dent of some millimeters.
/// assert!(range.targets[0].dent() > 0.002);
/// ```
#[derive(Debug, Clone)]
pub struct Range {
    /// The cans.
    pub targets: Vec<Target>,
    /// The last ball.
    pub ball: Option<Ball>,
    /// What the cans stand on. The ground is at height 0.
    pub shelf: Option<Block>,
    /// The room around everything. Its walls stop balls and cans, but do not dent them.
    pub room: Option<Block>,
    /// Acceleration downwards.
    pub gravity: f64,
    /// Looks at one slice only: the ball is a rod along the vertical axis.
    pub flat: bool,
    /// Seconds since the start.
    pub time: f64,
    /// The force of the ball on the wall in the last small step.
    pub force: [f64; 3],
    energies: Energies,
    hit: Option<usize>,
    /// Whether the first hit still goes on, so that its energies change.
    counts: bool,
    steps: usize,
}

impl Range {
    /// A range without a shelf and with gravity.
    #[must_use]
    pub fn new(targets: Vec<Target>) -> Self {
        Self {
            targets,
            ball: None,
            shelf: None,
            room: None,
            gravity: GRAVITY,
            flat: false,
            time: 0.0,
            force: [0.0; 3],
            energies: Energies::default(),
            hit: None,
            counts: false,
            steps: 0,
        }
    }

    /// Replaces the ball by a new one that flies. Cans in the middle of a hit become rigid at once.
    pub fn shoot(&mut self, ball: Ball) {
        for number in 0..self.targets.len() {
            if self.targets[number].phase == Phase::Struck {
                self.end_of_hit(number);
            }
        }
        self.energies = Energies {
            before: ball.energy(),
            ball: ball.energy(),
            ..Energies::default()
        };
        self.ball = Some(ball);
        self.hit = None;
        self.counts = false;
        self.force = [0.0; 3];
    }

    /// Whether a shell moves in small steps.
    #[must_use]
    pub fn is_hit(&self) -> bool {
        self.targets.iter().any(|t| t.phase == Phase::Struck)
    }

    /// The can that this ball has hit first.
    #[must_use]
    pub fn first_hit(&self) -> Option<usize> {
        self.hit
    }

    /// Moves everything on by at most `most` seconds, and returns the time that has passed: up to `steps`
    /// small steps during a hit, and one longer step while everything flies.
    pub fn advance(&mut self, most: f64, steps: usize) -> f64 {
        let time = if self.is_hit() {
            self.strike(most, steps)
        } else {
            self.fly(most)
        };
        self.time += time;
        time
    }

    /// Where the energy of the last shot is, for the can that it has hit first.
    #[must_use]
    pub fn energies(&self) -> Energies {
        let mut now = self.energies;
        if let Some(target) = self.hit.map(|i| &self.targets[i])
            && self.counts
        {
            now.ball = self.ball.map_or(0.0, |b| b.energy());
            now.motion = target.shell.motion();
            now.elastic = target.shell.elastic_energy() - target.stored_before;
            now.plastic = target.shell.plastic_work() - target.work_before;
        }
        now
    }

    /// The first can on a ray and the place where the ray meets it.
    #[must_use]
    pub fn aim(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<(usize, [f64; 3])> {
        let mut best: Option<(usize, f64)> = None;
        for (number, target) in self.targets.iter().enumerate() {
            let points = &target.shell.points;
            for t in &target.shell.triangles {
                let [a, b, c] = t.map(|i| points[i]);
                if let Some(far) = hit_triangle(origin, direction, [a, b, c])
                    && best.is_none_or(|(_, least)| far < least)
                {
                    best = Some((number, far));
                }
            }
        }
        best.map(|(number, far)| (number, add(origin, scale(direction, far))))
    }

    /// Small steps of all shells that are hit, together with the ball.
    fn strike(&mut self, most: f64, steps: usize) -> f64 {
        let step = self
            .targets
            .iter()
            .filter(|t| t.phase == Phase::Struck)
            .map(|t| t.shell.longest_step())
            .fold(FLIGHT, f64::min);
        let (flat, gravity) = (self.flat, self.gravity);
        let mut time = 0.0;
        let mut over = Vec::new();
        for _ in 0..steps {
            let mut push = [0.0; 3];
            self.steps += 1;
            let calm = self.steps.is_multiple_of(CALM);
            let mut done = false;
            let targets = self.targets.iter_mut().enumerate();
            for (number, target) in targets.filter(|t| t.1.phase == Phase::Struck) {
                let ball = self.ball;
                let mut own = [0.0; 3];
                let mass = target.body.mass() / target.shell.points.len() as f64;
                let stiffness = 0.05 * mass / (step * step);
                target.shell.small_step(step, |points, forces| {
                    if let Some(ball) = ball {
                        own = press(ball.position, ball.radius, points, forces, stiffness, flat);
                    }
                });
                target.quiet = if own == [0.0; 3] {
                    target.quiet + step
                } else {
                    0.0
                };
                if calm && target.quiet > 0.0 {
                    target.calm(1.0 - (-DAMPING * step * CALM as f64).exp());
                }
                push = add(push, own);
                if target.is_done() {
                    done = true;
                    over.push(number);
                }
            }
            if let Some(ball) = &mut self.ball {
                ball.velocity = sub(ball.velocity, scale(push, step / ball.mass));
                ball.velocity[1] -= gravity * step;
                ball.position = add(ball.position, scale(ball.velocity, step));
            }
            self.force = push;
            time += step;
            if done || time >= most {
                break;
            }
        }
        for number in over {
            self.end_of_hit(number);
        }
        self.move_loose(time);
        time
    }

    /// The can becomes rigid. What still vibrates is lost as sound.
    fn end_of_hit(&mut self, number: usize) {
        let first = self.counts && self.hit == Some(number);
        if first {
            self.energies = self.energies();
            self.counts = false;
        }
        self.targets[number].let_go();
        if first {
            self.energies.motion = self.targets[number].body.energy();
        }
    }

    /// One step in which no shell changes its shape.
    fn fly(&mut self, most: f64) -> f64 {
        let mut step = most.clamp(0.0, FLIGHT);
        for i in 0..self.targets.len() {
            let Some((gap, fast)) = self.approach(i) else {
                continue;
            };
            if gap < NEAR {
                self.start_hit(i);
                return 0.0;
            }
            step = step.min((0.5 * gap / fast).max(5e-6));
        }
        self.move_ball(step);
        self.move_loose(step);
        step
    }

    /// The gap between the ball and a can, and how fast they come closer at most. `None` if they are
    /// far away from each other, move apart, or are so slow that no shell is needed.
    fn approach(&self, number: usize) -> Option<(f64, f64)> {
        let (ball, target) = (self.ball?, &self.targets[number]);
        let along = sub(target.body.velocity, ball.velocity);
        let fast = length(along) + REACH * length(target.body.spin);
        let way = sub(ball.position, target.middle());
        let far = length(way) - ball.radius - REACH;
        if fast < GENTLE || dot(along, way) <= 0.0 || far > 2.0 * fast * FLIGHT {
            return None;
        }
        let distance = |p: &[f64; 3]| {
            let way = sub(*p, ball.position);
            if self.flat {
                way[0].hypot(way[2])
            } else {
                length(way)
            }
        };
        let points = target.shell.points.iter();
        let nearest = points.map(distance).fold(f64::INFINITY, f64::min);
        Some((nearest - ball.radius, fast))
    }

    /// From now on, this can moves in small steps.
    fn start_hit(&mut self, number: usize) {
        let shelf = self.shelf;
        let target = &mut self.targets[number];
        let lowest = target
            .shell
            .points
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        let top = shelf.filter(|s| s.carries(target.middle()) && lowest > s.high[1] - 0.005);
        target.shell.floor = (!self.flat).then_some(top.map_or(0.0, |s| s.high[1]));
        target.shell.floor = target.shell.floor.map(|floor| floor.min(lowest));
        target.shell.friction = TIN.friction;
        target.shell.gravity = [0.0, -self.gravity, 0.0];
        target.velocities_from_body();
        target.phase = Phase::Struck;
        target.quiet = 0.0;
        self.wake_above(number);
        let target = &mut self.targets[number];
        if self.hit.is_none() {
            self.hit = Some(number);
            self.counts = true;
            target.work_before = target.shell.plastic_work();
            target.stored_before = target.shell.elastic_energy() + target.shell.motion();
            self.energies.before = self.ball.map_or(0.0, |b| b.energy());
        }
    }

    /// Cans on top of this one lose their support.
    fn wake_above(&mut self, number: usize) {
        let below = self.targets[number].middle();
        for target in &mut self.targets {
            let way = sub(target.middle(), below);
            if target.phase == Phase::Still && way[1] > 0.5 * HEIGHT && length(way) < 1.3 * HEIGHT {
                target.phase = Phase::Loose;
                target.quiet = 0.0;
            }
        }
    }

    fn move_ball(&mut self, step: f64) {
        let (shelf, room, gravity) = (self.shelf, self.room, self.gravity);
        let Some(ball) = &mut self.ball else { return };
        ball.velocity[1] -= gravity * step;
        ball.position = add(ball.position, scale(ball.velocity, step));
        if gravity == 0.0 {
            return;
        }
        if let Some(room) = room {
            let inner = Block {
                low: room.low.map(|c| c + ball.radius),
                high: room.high.map(|c| c - ball.radius),
            };
            for (normal, depth) in inner.ways_back(ball.position) {
                ball.bounce(normal, depth, 0.4);
            }
        }
        if ball.position[1] < 1.01 * ball.radius {
            ball.bounce(
                [0.0, 1.0, 0.0],
                (ball.radius - ball.position[1]).max(0.0),
                0.4,
            );
            ball.velocity = scale(ball.velocity, (-1.5 * step).exp());
        }
        if let Some(shelf) = shelf {
            let next = [0, 1, 2].map(|k| ball.position[k].clamp(shelf.low[k], shelf.high[k]));
            let way = sub(ball.position, next);
            let far = length(way);
            if far > 0.0 && far < ball.radius {
                ball.bounce(scale(way, 1.0 / far), ball.radius - far, 0.4);
            }
        }
    }

    /// Lets the rigid cans fly, fall, slide and roll.
    fn move_loose(&mut self, time: f64) {
        if self.gravity == 0.0 {
            for target in self.targets.iter_mut().filter(|t| t.phase == Phase::Loose) {
                target.body.advance(time);
                carry(target);
            }
            return;
        }
        if time == 0.0 {
            return;
        }
        for target in self.targets.iter_mut().filter(|t| t.phase == Phase::Loose) {
            target.body.velocity[1] -= self.gravity * time;
        }
        let touches = self.touches();
        if touches.is_empty() && self.targets.iter().all(|t| t.phase != Phase::Loose) {
            return;
        }
        let mut bodies: Vec<_> = self.targets.iter().map(|t| t.body).collect();
        bodies.extend(self.ball.map(|b| b.body()));
        resolve(&mut bodies, &touches, TIN, time, 8);
        for touch in &touches {
            let rolls = &mut bodies[touch.body].spin;
            *rolls = scale(*rolls, 1.0 - ROLLING * time);
        }
        if let Some(ball) = &mut self.ball {
            ball.velocity = bodies[self.targets.len()].velocity;
        }
        let mut woken = Vec::new();
        for (number, (target, body)) in self.targets.iter_mut().zip(bodies).enumerate() {
            match target.phase {
                Phase::Struck => {}
                Phase::Still => {
                    if length(body.velocity) > 5.0 * SLOW[0] {
                        target.body = body;
                        target.phase = Phase::Loose;
                        woken.push(number);
                    }
                }
                Phase::Loose => {
                    target.body = body;
                    target.body.advance(time);
                    carry(target);
                    let slow = length(body.velocity) < SLOW[0] && length(body.spin) < SLOW[1];
                    target.quiet = if slow { target.quiet + time } else { 0.0 };
                    if target.quiet > 0.2 {
                        target.phase = Phase::Still;
                        target.body.velocity = [0.0; 3];
                        target.body.spin = [0.0; 3];
                    }
                }
            }
        }
        for number in woken {
            self.wake_above(number);
        }
    }

    /// Points of the rigid cans that are in the ground, in the shelf or in another can.
    fn touches(&self) -> Vec<Touch> {
        let mut touches = Vec::new();
        for (body, target) in self.targets.iter().enumerate() {
            if target.phase == Phase::Struck {
                continue;
            }
            let loose = target.phase == Phase::Loose;
            for &place in &target.shell.points {
                let mut touch = |normal, depth, other| {
                    touches.push(Touch {
                        body,
                        other,
                        place,
                        normal,
                        depth,
                    });
                };
                if loose && place[1] < 0.0 {
                    touch([0.0, 1.0, 0.0], -place[1], None);
                }
                if let Some((normal, depth)) = self.shelf.and_then(|s| s.way_out(place))
                    && loose
                {
                    touch(normal, depth, None);
                }
                if loose && let Some(room) = self.room {
                    for (normal, depth) in room.ways_back(place) {
                        touch(normal, depth, None);
                    }
                }
            }
            if let Some(ball) = self.ball
                && length(sub(target.middle(), ball.position)) < REACH + ball.radius
            {
                let points = target.shell.points.iter();
                let near = points.map(|&p| (p, length(sub(p, ball.position))));
                let (place, far) =
                    near.fold(
                        ([0.0; 3], f64::INFINITY),
                        |a, b| if b.1 < a.1 { b } else { a },
                    );
                if far < ball.radius && far > 0.0 {
                    touches.push(Touch {
                        body,
                        other: Some(self.targets.len()),
                        place,
                        normal: scale(sub(place, ball.position), 1.0 / far),
                        depth: ball.radius - far,
                    });
                }
            }
            for (other, second) in self.targets.iter().enumerate() {
                let any_loose = loose || second.phase == Phase::Loose;
                let far = length(sub(target.middle(), second.middle()));
                if other == body
                    || !any_loose
                    || second.phase == Phase::Struck
                    || far > 1.2 * HEIGHT
                {
                    continue;
                }
                let Some(cylinder) = second.cylinder() else {
                    continue;
                };
                for &place in &target.shell.points {
                    if let Some((normal, depth)) = cylinder.way_out(place) {
                        touches.push(Touch {
                            body,
                            other: Some(other),
                            place,
                            normal,
                            depth,
                        });
                    }
                }
            }
        }
        touches
    }
}

/// Brings the points of a rigid can to their places.
fn carry(target: &mut Target) {
    for (p, local) in target.shell.points.iter_mut().zip(&target.local) {
        *p = target.body.to_world(*local);
    }
}

/// Pushes all points out of the ball, with a stiffness in N/m, and returns the sum of these forces.
fn press(
    place: [f64; 3],
    radius: f64,
    points: &[[f64; 3]],
    forces: &mut [[f64; 3]],
    stiffness: f64,
    flat: bool,
) -> [f64; 3] {
    let mut sum = [0.0; 3];
    let square = radius * radius;
    for (p, force) in points.iter().zip(forces) {
        let mut way = sub(*p, place);
        if flat {
            way[1] = 0.0;
        }
        let far = dot(way, way);
        if far >= square || far == 0.0 {
            continue;
        }
        let far = far.sqrt();
        let push = scale(way, stiffness * (radius - far) / far);
        *force = add(*force, push);
        sum = add(sum, push);
    }
    sum
}

/// The distance along a ray to a triangle (Möller and Trumbore, 1997).
fn hit_triangle(origin: [f64; 3], direction: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> Option<f64> {
    let (u, v) = (sub(b, a), sub(c, a));
    let p = cross(direction, v);
    let size = dot(u, p);
    if size.abs() < 1e-18 {
        return None;
    }
    let from = sub(origin, a);
    let first = dot(from, p) / size;
    let q = cross(from, u);
    let second = dot(direction, q) / size;
    let far = dot(v, q) / size;
    (first >= 0.0 && second >= 0.0 && first + second <= 1.0 && far > 0.0).then_some(far)
}
