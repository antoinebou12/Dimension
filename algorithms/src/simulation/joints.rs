//! Rigid bodies that are held together by joints, with extended position based dynamics (XPBD).
//!
//! A joint says which motions of two bodies are allowed: a ball joint keeps two points together, a
//! hinge also keeps two axes parallel, a slider lets one body move along an axis. Each small step
//! moves the bodies as if they were free, and then moves and turns them back until every joint fits
//! again. A light body gives way more than a heavy one, and a push far from the middle turns a body
//! more than it moves it. A step takes a time that grows with the number of joints.
//!
//! Müller, Macklin, Chentanez, Jeschke, Kim, *Detailed Rigid Body Simulation with Extended Position
//! Based Dynamics*, 2020.

use std::f64::consts::PI;

/// No turn at all. Quaternions are in the order w, x, y, z.
pub const UPRIGHT: [f64; 4] = [1.0, 0.0, 0.0, 0.0];

const AXES: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Something solid that keeps its shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Where the center of mass is.
    pub position: [f64; 3],
    /// How the body is turned, as a quaternion of length 1.
    pub orientation: [f64; 4],
    /// How fast the center of mass moves.
    pub velocity: [f64; 3],
    /// How fast the body turns, as an axis in the world with a length in radians per second.
    pub spin: [f64; 3],
    /// One divided by the mass, and 0 for a body that never moves.
    pub inverse_mass: f64,
    /// One divided by the moment of inertia around the x, y and z axis of the body.
    pub inverse_inertia: [f64; 3],
    // The place at the start of a small step.
    old_position: [f64; 3],
    old_orientation: [f64; 4],
}

/// Drives a hinge (with angles in radians) or a slider (with distances in meters).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Motor {
    /// The joint moves freely.
    #[default]
    Off,
    /// Turns or moves at a fixed speed, as long as it is strong enough.
    Speed {
        /// Radians or meters per second.
        speed: f64,
        /// The largest torque or force.
        strength: f64,
    },
    /// Pulls towards a place like a spring with a damper.
    Spring {
        /// Angle or distance where the spring is at rest.
        target: f64,
        /// Torque for each radian, or force for each meter.
        stiffness: f64,
        /// Torque or force against the speed.
        damping: f64,
    },
}

/// Which motions a joint allows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// No motion: both bodies move like one.
    Fixed,
    /// Turns in every direction, but the axes of the two bodies stay within a cone.
    Ball {
        /// The largest angle between the axes. With π, every angle is allowed.
        cone: f64,
    },
    /// Turns around one axis, like a door.
    Hinge {
        /// The smallest and the largest angle, between −π and π.
        limits: [f64; 2],
        /// What drives it.
        motor: Motor,
    },
    /// Moves along one axis without turning, like a drawer.
    Slider {
        /// The smallest and the largest distance.
        limits: [f64; 2],
        /// What drives it.
        motor: Motor,
    },
}

/// Where a joint holds a body: a point and three axes, in the coordinates of the body. The x axis is
/// the axis of the joint.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    point: [f64; 3],
    turn: [f64; 4],
}

/// A connection between two bodies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joint {
    /// The numbers of the two bodies.
    pub bodies: [usize; 2],
    /// Which motions it allows.
    pub kind: Kind,
    frames: [Frame; 2],
}

/// A hand that pulls on a point of a body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    /// The number of the body.
    pub body: usize,
    /// The point in the coordinates of the body.
    pub point: [f64; 3],
    /// Where the point should go, in the world.
    pub target: [f64; 3],
    /// Force for each meter of distance.
    pub stiffness: f64,
}

/// Bodies and joints that move together.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::joints::{Body, Kind, Machine};
///
/// // A pendulum: a box that turns around a fixed point 1 m away. It starts at the side.
/// let mut machine = Machine::default();
/// let hook = machine.add(Body::fixed([0.0; 3]));
/// let weight = machine.add(Body::cuboid([1.0, 0.0, 0.0], [0.1; 3], 2.0));
/// machine.connect([hook, weight], Kind::Ball { cone: 4.0 }, [0.0; 3], [1.0, 0.0, 0.0]);
/// for _ in 0..36 {
///     machine.step(1.0 / 60.0);
/// }
/// // After 0.6 seconds, it is at the lowest point.
/// assert!(machine.bodies[weight].position[1] < -0.95);
/// assert!(machine.largest_error() < 1e-4);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    /// The bodies, in the order in which they were added.
    pub bodies: Vec<Body>,
    /// The joints, in the order in which each step corrects them.
    pub joints: Vec<Joint>,
    /// Acceleration of all bodies.
    pub gravity: [f64; 3],
    /// How many small steps one step has.
    pub substeps: usize,
    /// The part of the speed that the air takes away in a second.
    pub drag: f64,
    /// A hand that pulls on a body.
    pub hand: Option<Hand>,
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|x| x * s)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// The part of a vector that is perpendicular to an axis of length 1.
fn across(v: [f64; 3], axis: [f64; 3]) -> [f64; 3] {
    sub(v, scale(axis, dot(v, axis)))
}

/// Finds the push that closes a gap, where column `k` of the matrix is the answer to a push along
/// axis `k`.
///
/// With a `free` axis, the push has no part along this axis, and the gap there stays open.
fn solve(mut matrix: [[f64; 3]; 3], mut gap: [f64; 3], free: Option<[f64; 3]>) -> [f64; 3] {
    if let Some(axis) = free {
        // Take the axis out of the matrix, and then give a push along the axis the answer 1. So a gap
        // without a part along the axis leads to a push without one.
        gap = across(gap, axis);
        matrix = matrix.map(|column| across(column, axis));
        let along = [0, 1, 2].map(|row| (0..3).map(|k| matrix[k][row] * axis[k]).sum());
        for (column, part) in matrix.iter_mut().zip(axis) {
            *column = add(sub(*column, scale(along, part)), scale(axis, part));
        }
    }
    let [a, b, c] = matrix;
    let normals = [cross(b, c), cross(c, a), cross(a, b)];
    let volume = dot(a, normals[0]);
    if volume <= 0.0 {
        return [0.0; 3];
    }
    normals.map(|normal| dot(gap, normal) / volume)
}

/// First turns by `b` and then by `a`.
fn multiply(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let ([p, u @ ..], [q, v @ ..]) = (a, b);
    let [x, y, z] = add(add(scale(v, p), scale(u, q)), cross(u, v));
    [p * q - dot(u, v), x, y, z]
}

/// The turn back.
fn inverse([w, x, y, z]: [f64; 4]) -> [f64; 4] {
    [w, -x, -y, -z]
}

/// Turns a vector.
fn rotate([w, u @ ..]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, w)), cross(u, t))
}

/// Turns a little further around an axis whose length is the angle.
fn turn_by(q: [f64; 4], angle: [f64; 3]) -> [f64; 4] {
    let [x, y, z] = scale(angle, 0.5);
    let turned = multiply([1.0, x, y, z], q);
    let size = turned.iter().map(|x| x * x).sum::<f64>().sqrt();
    turned.map(|x| x / size)
}

/// The shortest turn that brings the x axis into a direction.
fn turn_to(axis: [f64; 3]) -> [f64; 4] {
    let [x, y, z] = scale(axis, 1.0 / length(axis));
    if x < -1.0 + 1e-9 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let w = ((1.0 + x) / 2.0).sqrt();
    [w, 0.0, -z / (2.0 * w), y / (2.0 * w)]
}

impl Body {
    /// A body at a place, with a mass and with the moments of inertia around its own axes.
    #[must_use]
    pub fn new(position: [f64; 3], mass: f64, inertia: [f64; 3]) -> Self {
        Self {
            position,
            orientation: UPRIGHT,
            velocity: [0.0; 3],
            spin: [0.0; 3],
            inverse_mass: 1.0 / mass,
            inverse_inertia: inertia.map(|i| 1.0 / i),
            old_position: position,
            old_orientation: UPRIGHT,
        }
    }

    /// A box, given by half of its sides.
    #[must_use]
    pub fn cuboid(position: [f64; 3], half: [f64; 3], mass: f64) -> Self {
        let [x, y, z] = half.map(|h| h * h * mass / 3.0);
        Self::new(position, mass, [y + z, x + z, x + y])
    }

    /// A solid ball.
    #[must_use]
    pub fn ball(position: [f64; 3], radius: f64, mass: f64) -> Self {
        Self::new(position, mass, [0.4 * mass * radius * radius; 3])
    }

    /// Something that nothing can move, like a wall.
    #[must_use]
    pub fn fixed(position: [f64; 3]) -> Self {
        Self::new(position, f64::INFINITY, [f64::INFINITY; 3])
    }

    /// The place in the world of a point of the body.
    #[must_use]
    pub fn to_world(&self, point: [f64; 3]) -> [f64; 3] {
        add(self.position, rotate(self.orientation, point))
    }

    /// The coordinates in the body of a place in the world.
    #[must_use]
    pub fn to_local(&self, place: [f64; 3]) -> [f64; 3] {
        rotate(inverse(self.orientation), sub(place, self.position))
    }

    /// How much a torque turns the body: the torque divided by the inertia around each own axis.
    fn yield_to(&self, torque: [f64; 3]) -> [f64; 3] {
        let own = rotate(inverse(self.orientation), torque);
        let turned = [0, 1, 2].map(|k| own[k] * self.inverse_inertia[k]);
        rotate(self.orientation, turned)
    }

    /// The angular momentum around the center of mass.
    #[must_use]
    pub fn angular_momentum(&self) -> [f64; 3] {
        let own = rotate(inverse(self.orientation), self.spin);
        let weighed = [0, 1, 2].map(|k| match self.inverse_inertia[k] {
            0.0 => 0.0,
            w => own[k] / w,
        });
        rotate(self.orientation, weighed)
    }

    /// How far a push of size 1 moves a point of the body: by moving and by turning the body.
    fn give(&self, place: [f64; 3], direction: [f64; 3]) -> f64 {
        let torque = cross(sub(place, self.position), direction);
        self.inverse_mass + dot(torque, self.yield_to(torque))
    }

    /// How a point of the body moves after a push of size 1 along each axis.
    fn answers(&self, place: [f64; 3]) -> [[f64; 3]; 3] {
        let arm = sub(place, self.position);
        AXES.map(|axis| {
            let turn = self.yield_to(cross(arm, axis));
            add(scale(axis, self.inverse_mass), cross(turn, arm))
        })
    }

    /// Pushes against a point of the body, which changes its place at once.
    fn push(&mut self, place: [f64; 3], push: [f64; 3]) {
        let turn = self.yield_to(cross(sub(place, self.position), push));
        self.position = add(self.position, scale(push, self.inverse_mass));
        self.orientation = turn_by(self.orientation, turn);
    }

    /// Pushes the body around without moving it.
    fn turn(&mut self, push: [f64; 3]) {
        self.orientation = turn_by(self.orientation, self.yield_to(push));
    }

    fn move_freely(&mut self, gravity: [f64; 3], step: f64) {
        self.old_position = self.position;
        self.old_orientation = self.orientation;
        if self.inverse_mass > 0.0 {
            self.velocity = add(self.velocity, scale(gravity, step));
        }
        self.position = add(self.position, scale(self.velocity, step));
        // A body that is not round tumbles even without a torque.
        let tumble = self.yield_to(cross(self.angular_momentum(), self.spin));
        self.spin = add(self.spin, scale(tumble, step));
        self.orientation = turn_by(self.orientation, scale(self.spin, step));
    }

    /// The speed is what the joints left of the motion.
    fn update_velocity(&mut self, step: f64, keep: f64) {
        self.velocity = scale(sub(self.position, self.old_position), keep / step);
        let [w, axis @ ..] = multiply(self.orientation, inverse(self.old_orientation));
        self.spin = scale(axis, 2.0 * keep / (w * step));
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            bodies: Vec::new(),
            joints: Vec::new(),
            gravity: [0.0, -9.81, 0.0],
            substeps: 20,
            drag: 0.0,
            hand: None,
        }
    }
}

impl Machine {
    /// Adds a body and returns its number.
    pub fn add(&mut self, body: Body) -> usize {
        self.bodies.push(body);
        self.bodies.len() - 1
    }

    /// Connects two bodies at a point in the world, and returns the number of the joint.
    ///
    /// The current place of the bodies is the one where the angle and the distance are 0.
    ///
    /// # Panics
    ///
    /// If one of the bodies does not exist.
    pub fn connect(
        &mut self,
        bodies: [usize; 2],
        kind: Kind,
        point: [f64; 3],
        axis: [f64; 3],
    ) -> usize {
        let frames = bodies.map(|i| {
            let body = &self.bodies[i];
            Frame {
                point: body.to_local(point),
                turn: multiply(inverse(body.orientation), turn_to(axis)),
            }
        });
        self.joints.push(Joint {
            bodies,
            kind,
            frames,
        });
        self.joints.len() - 1
    }

    /// Moves everything by one step, which has many small steps inside.
    pub fn step(&mut self, time: f64) {
        let step = time / self.substeps.max(1) as f64;
        let keep = (1.0 - self.drag * step).max(0.0);
        for _ in 0..self.substeps.max(1) {
            for body in &mut self.bodies {
                body.move_freely(self.gravity, step);
            }
            for i in 0..self.joints.len() {
                self.correct(self.joints[i], step);
            }
            if let Some(hand) = self.hand {
                let body = &mut self.bodies[hand.body];
                let place = body.to_world(hand.point);
                let gap = sub(hand.target, place);
                let normal = scale(gap, 1.0 / length(gap).max(1e-300));
                let softness = 1.0 / (hand.stiffness * step * step);
                let give = body.give(place, normal);
                body.push(place, scale(gap, 1.0 / (give + softness)));
            }
            for body in &mut self.bodies {
                body.update_velocity(step, keep);
            }
        }
    }

    /// Moves and turns the two bodies of a joint until it fits.
    fn correct(&mut self, joint: Joint, step: f64) {
        // First the turns that are not allowed, because they also move the points of the joint.
        let axes = self.axes(&joint, false);
        let mut free = None;
        let gap = match joint.kind {
            Kind::Fixed | Kind::Slider { .. } => self.twist(&joint),
            Kind::Hinge { .. } => {
                free = Some(axes[0]);
                cross(axes[0], axes[1])
            }
            Kind::Ball { cone } => {
                let normal = cross(axes[0], axes[1]);
                let sine = length(normal);
                let angle = sine.atan2(dot(axes[0], axes[1]));
                scale(normal, (angle - cone).max(0.0) / sine.max(1e-12))
            }
        };
        if let Kind::Ball { .. } = joint.kind {
            self.turn_along(joint.bodies, gap, 0.0, f64::INFINITY);
        } else {
            self.turn_together(joint.bodies, gap, free);
        }
        if let Kind::Hinge { limits, motor } = joint.kind {
            let now = self.angle(&joint, false);
            let axis = self.axes(&joint, false)[0];
            if let Some(drive) = Drive::new(motor, now, self.angle(&joint, true), step, wrap) {
                let gap = scale(axis, drive.gap);
                self.turn_along(joint.bodies, gap, drive.softness, drive.largest);
            }
            let now = self.angle(&joint, false);
            let gap = scale(axis, now - now.clamp(limits[0], limits[1]));
            self.turn_along(joint.bodies, gap, 0.0, f64::INFINITY);
        }

        // Then the distance between the two points.
        let points = self.points(&joint, false);
        let mut gap = sub(points[1], points[0]);
        free = None;
        if let Kind::Slider { limits, motor } = joint.kind {
            let axis = self.axes(&joint, false)[0];
            if let Some(drive) = Drive::new(
                motor,
                dot(gap, axis),
                self.travel(&joint, true),
                step,
                |x| x,
            ) {
                let push = scale(axis, drive.gap);
                self.pull_along(joint.bodies, points[1], push, drive.softness, drive.largest);
                let points = self.points(&joint, false);
                gap = sub(points[1], points[0]);
            }
            // Along the axis, only the part outside of the limits has to go.
            let along = dot(gap, axis);
            let allowed = along.clamp(limits[0], limits[1]);
            gap = sub(gap, scale(axis, allowed));
            free = (along == allowed).then_some(axis);
        }
        let place = self.points(&joint, false)[1];
        self.pull_together(joint.bodies, place, gap, free);
    }

    /// Moves two bodies until a point of the second one, now at `place`, is back at `place` − `gap` on
    /// the first one.
    ///
    /// The push is not simply along the gap. A long body gives way more easily at its end when it
    /// turns than when it is pulled, so the push has to be weaker in that direction.
    fn pull_together(
        &mut self,
        [a, b]: [usize; 2],
        place: [f64; 3],
        gap: [f64; 3],
        free: Option<[f64; 3]>,
    ) {
        let answers = [a, b].map(|i| self.bodies[i].answers(place));
        let both = [0, 1, 2].map(|k| add(answers[0][k], answers[1][k]));
        let push = solve(both, gap, free);
        self.bodies[a].push(place, push);
        self.bodies[b].push(place, scale(push, -1.0));
    }

    /// Like `pull_together`, but only along the gap, and softer.
    ///
    /// `softness` is one divided by stiffness × time step². `largest` limits force × time step².
    fn pull_along(
        &mut self,
        [a, b]: [usize; 2],
        place: [f64; 3],
        gap: [f64; 3],
        softness: f64,
        largest: f64,
    ) {
        let size = length(gap);
        let normal = scale(gap, 1.0 / size.max(1e-300));
        let give = self.bodies[a].give(place, normal) + self.bodies[b].give(place, normal);
        if size > 0.0 && give > 0.0 {
            let push = scale(normal, (size / (give + softness)).min(largest));
            self.bodies[a].push(place, push);
            self.bodies[b].push(place, scale(push, -1.0));
        }
    }

    /// Turns two bodies towards each other by `gap`, an axis whose length is the angle.
    fn turn_together(&mut self, [a, b]: [usize; 2], gap: [f64; 3], free: Option<[f64; 3]>) {
        let answers = [a, b].map(|i| AXES.map(|axis| self.bodies[i].yield_to(axis)));
        let both = [0, 1, 2].map(|k| add(answers[0][k], answers[1][k]));
        let push = solve(both, gap, free);
        self.bodies[a].turn(push);
        self.bodies[b].turn(scale(push, -1.0));
    }

    /// Like `turn_together`, but only around the axis of the gap, and softer.
    fn turn_along(&mut self, [a, b]: [usize; 2], gap: [f64; 3], softness: f64, largest: f64) {
        let size = length(gap);
        let axis = scale(gap, 1.0 / size.max(1e-300));
        let give: f64 = [a, b]
            .map(|i| dot(axis, self.bodies[i].yield_to(axis)))
            .iter()
            .sum();
        if size > 0.0 && give > 0.0 {
            let push = scale(axis, (size / (give + softness)).min(largest));
            self.bodies[a].turn(push);
            self.bodies[b].turn(scale(push, -1.0));
        }
    }

    /// The axes of a joint on both bodies as quaternions, now or at the start of the small step.
    fn turns(&self, joint: &Joint, old: bool) -> [[f64; 4]; 2] {
        [0, 1].map(|k| {
            let body = &self.bodies[joint.bodies[k]];
            let q = if old {
                body.old_orientation
            } else {
                body.orientation
            };
            multiply(q, joint.frames[k].turn)
        })
    }

    fn axes(&self, joint: &Joint, old: bool) -> [[f64; 3]; 2] {
        self.turns(joint, old).map(|q| rotate(q, [1.0, 0.0, 0.0]))
    }

    /// The turn from the first body to the second one, which a joint without turning takes back.
    fn twist(&self, joint: &Joint) -> [f64; 3] {
        let [a, b] = self.turns(joint, false);
        let [w, axis @ ..] = multiply(b, inverse(a));
        scale(axis, 2.0_f64.copysign(w))
    }

    fn points(&self, joint: &Joint, old: bool) -> [[f64; 3]; 2] {
        [0, 1].map(|k| {
            let body = &self.bodies[joint.bodies[k]];
            let point = joint.frames[k].point;
            if old {
                add(body.old_position, rotate(body.old_orientation, point))
            } else {
                body.to_world(point)
            }
        })
    }

    fn angle(&self, joint: &Joint, old: bool) -> f64 {
        let turns = self.turns(joint, old);
        let [a, b] = turns.map(|q| rotate(q, [0.0, 1.0, 0.0]));
        let axis = rotate(turns[0], [1.0, 0.0, 0.0]);
        dot(cross(a, b), axis).atan2(dot(a, b))
    }

    fn travel(&self, joint: &Joint, old: bool) -> f64 {
        let [a, b] = self.points(joint, old);
        dot(sub(b, a), self.axes(joint, old)[0])
    }

    /// The angle of a hinge, the distance of a slider, or the angle between the axes of the others.
    #[must_use]
    pub fn reading(&self, joint: usize) -> f64 {
        let joint = &self.joints[joint];
        match joint.kind {
            Kind::Hinge { .. } => self.angle(joint, false),
            Kind::Slider { .. } => self.travel(joint, false),
            Kind::Fixed | Kind::Ball { .. } => {
                let [a, b] = self.axes(joint, false);
                length(cross(a, b)).atan2(dot(a, b))
            }
        }
    }

    /// The place of a joint in the world, and its axis on both bodies.
    #[must_use]
    pub fn joint_place(&self, joint: usize) -> ([f64; 3], [[f64; 3]; 2]) {
        let joint = &self.joints[joint];
        (self.points(joint, false)[0], self.axes(joint, false))
    }

    /// The largest distance between two points that a joint should hold together.
    #[must_use]
    pub fn largest_error(&self) -> f64 {
        let error = |joint: &Joint| {
            let [a, b] = self.points(joint, false);
            let gap = sub(b, a);
            length(match joint.kind {
                Kind::Slider { limits, .. } => {
                    let axis = self.axes(joint, false)[0];
                    sub(gap, scale(axis, dot(gap, axis).clamp(limits[0], limits[1])))
                }
                _ => gap,
            })
        };
        self.joints.iter().map(error).fold(0.0, f64::max)
    }

    /// The energy of the motion plus the energy of the height.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let moving = self.bodies.iter().filter(|b| b.inverse_mass > 0.0);
        moving
            .map(|b| {
                let height = -dot(self.gravity, b.position);
                (0.5 * dot(b.velocity, b.velocity) + height) / b.inverse_mass
                    + 0.5 * dot(b.spin, b.angular_momentum())
            })
            .sum()
    }
}

/// What a motor wants in one small step.
struct Drive {
    /// How far the joint is from where the motor wants it.
    gap: f64,
    softness: f64,
    largest: f64,
}

impl Drive {
    /// `now` and `old` are the angle or distance now and at the start of the small step.
    /// `shorten` finds the short way between two angles.
    fn new(motor: Motor, now: f64, old: f64, step: f64, shorten: fn(f64) -> f64) -> Option<Self> {
        match motor {
            Motor::Off => None,
            Motor::Speed { speed, strength } => Some(Self {
                gap: shorten(now - old - speed * step),
                softness: 0.0,
                largest: strength * step * step,
            }),
            Motor::Spring {
                target,
                stiffness,
                damping,
            } => {
                // The same formula as for a spring between two points, see `springs`.
                let (k, c) = (stiffness * step * step, damping * step);
                let pull = k * shorten(now - target) + c * shorten(now - old);
                (k + c > 0.0).then_some(Self {
                    gap: pull / (k + c),
                    softness: 1.0 / (k + c),
                    largest: f64::INFINITY,
                })
            }
        }
    }
}

/// Brings an angle between −π and π.
fn wrap(angle: f64) -> f64 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}
