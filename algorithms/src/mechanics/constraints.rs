//! Constraints: how solid bodies stay together, stay apart and rub, from one push to a tower.
//!
//! A constraint is a number C that depends on where two bodies are. For a joint it has to be 0, and
//! for a contact it must not be negative. The slope of C, called the Jacobian J, tells how fast C
//! changes when the bodies move, so J·v is its speed. One push along J, of just the right size,
//! makes this speed right. The size of the push is the multiplier of Lagrange, λ.
//!
//! With many constraints, each push disturbs the others. All of them together are one system of
//! linear equations, (J·M⁻¹·Jᵀ)·λ = b, that a direct solver could answer. Contacts that only push
//! and friction with its limit do not fit into it, so games go over all constraints in rounds and
//! correct one after the other. This is the projected Gauss-Seidel method, also known as sequential
//! impulses. A round costs O(n) for n constraints, and the pushes of the last step are a good start
//! for the next one.
//!
//! Sources:
//! - D. Baraff, "Linear-time dynamics using Lagrange multipliers", 1996, for the equations.
//! - E. Catto, "Iterative dynamics with temporal coherence", 2005, for the rounds, the limits and
//!   the warm start.
//! - E. Catto, "Soft constraints", Game Developers Conference, 2011, for springs as constraints.
//!
//! Everything happens in a vertical plane. Bodies are boxes, in kilograms, meters and seconds.

use crate::linear::{Singular, solve_in_place};

/// A point or a direction in the plane.
pub type Vec2 = [f64; 2];

fn dot(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// How much a force `b` at the end of an arm `a` turns.
fn cross(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn along(a: Vec2, direction: Vec2, distance: f64) -> Vec2 {
    [
        a[0] + distance * direction[0],
        a[1] + distance * direction[1],
    ]
}

/// A solid box in the plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// The middle, x and y, and the angle, counterclockwise.
    pub place: [f64; 3],
    /// Speed of all three.
    pub speed: [f64; 3],
    /// How easily each of the three changes: 1 / mass, 1 / mass and 1 / moment of inertia. All are 0
    /// for a body that nothing can move.
    pub give: [f64; 3],
    /// Half of the width and of the height.
    pub half: Vec2,
}

impl Body {
    /// A box at rest.
    #[must_use]
    pub fn new(middle: Vec2, angle: f64, half: Vec2, mass: f64) -> Self {
        let inertia = mass / 3.0 * dot(half, half);
        Self {
            give: [1.0 / mass, 1.0 / mass, 1.0 / inertia],
            ..Self::fixed(middle, angle, half)
        }
    }

    /// A box that never moves.
    #[must_use]
    pub fn fixed(middle: Vec2, angle: f64, half: Vec2) -> Self {
        Self {
            place: [middle[0], middle[1], angle],
            speed: [0.0; 3],
            give: [0.0; 3],
            half,
        }
    }

    /// Turns a direction with the body.
    #[must_use]
    pub fn turned(&self, [x, y]: Vec2) -> Vec2 {
        let (sin, cos) = self.place[2].sin_cos();
        [cos * x - sin * y, sin * x + cos * y]
    }

    /// The place of a point of the body, which is given as seen from its middle.
    #[must_use]
    pub fn to_world(&self, point: Vec2) -> Vec2 {
        along([self.place[0], self.place[1]], self.turned(point), 1.0)
    }

    /// The way from the middle to a place, seen by somebody who turns with the body.
    #[must_use]
    pub fn to_local(&self, place: Vec2) -> Vec2 {
        let [x, y] = self.arm(place);
        let (sin, cos) = self.place[2].sin_cos();
        [cos * x + sin * y, cos * y - sin * x]
    }

    /// The way from the middle to a place.
    fn arm(&self, place: Vec2) -> Vec2 {
        [place[0] - self.place[0], place[1] - self.place[1]]
    }

    /// Weight per gravity. Infinite for a fixed body.
    #[must_use]
    pub fn mass(&self) -> f64 {
        1.0 / self.give[0]
    }
}

/// Which pushes a constraint allows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// In both directions, up to this size. A joint can pull and push without a limit.
    Both(f64),
    /// Only apart. Things that touch do not pull each other.
    Apart,
    /// Friction: in both directions, up to `friction` times the push of the row with this number.
    Grip {
        /// Row of the contact that presses.
        normal: usize,
        /// Coefficient of friction μ.
        friction: f64,
    },
}

/// One constraint between two bodies: one row of the matrix J, with its push.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    /// Numbers of the two bodies.
    pub bodies: [usize; 2],
    /// Slope of C: how fast it grows when each body moves along x, along y, or turns. These are the
    /// six numbers of J that are not zero.
    pub slope: [[f64; 3]; 2],
    /// Speed of C that is already right. Usually 0, and it is less than 0 if C has to shrink.
    pub target: f64,
    /// How much speed the constraint gives way for each unit of push. 0 is a hard constraint.
    pub softness: f64,
    /// The allowed pushes.
    pub limit: Limit,
    /// λ: the sum of all pushes in this step, in newton seconds. Divided by the time of the step, it
    /// is the force.
    pub push: f64,
}

impl Row {
    /// The constraint for the distance between two points along a direction, from the first body to
    /// the second. Both points lie at `place`.
    ///
    /// When a body turns, its point moves by the arm times the angle, at a right angle to the arm.
    /// This gives the third number of each slope.
    #[must_use]
    pub fn along(all: &[Body], bodies: [usize; 2], place: Vec2, [x, y]: Vec2) -> Self {
        let [r, s] = bodies.map(|b| all[b].arm(place));
        Self {
            bodies,
            slope: [[-x, -y, -cross(r, [x, y])], [x, y, cross(s, [x, y])]],
            target: 0.0,
            softness: 0.0,
            limit: Limit::Both(f64::INFINITY),
            push: 0.0,
        }
    }

    /// J·v: how fast C changes now.
    #[must_use]
    pub fn rate(&self, all: &[Body]) -> f64 {
        let one = |k: usize| {
            let (slope, speed) = (self.slope[k], all[self.bodies[k]].speed);
            slope[0] * speed[0] + slope[1] * speed[1] + slope[2] * speed[2]
        };
        one(0) + one(1)
    }

    /// J·M⁻¹·Jᵀ: how much the speed of C changes for each unit of push. One divided by this is the
    /// effective mass.
    #[must_use]
    pub fn give(&self, all: &[Body]) -> f64 {
        self.shared_give(self, all)
    }

    /// How much a push on this row changes the speed of another one. This is an entry of the matrix
    /// J·M⁻¹·Jᵀ, and it is 0 if the two have no body in common.
    fn shared_give(&self, other: &Self, all: &[Body]) -> f64 {
        let mut sum = 0.0;
        for (body, slope) in self.bodies.iter().zip(&self.slope) {
            for (also, theirs) in other.bodies.iter().zip(&other.slope) {
                if body == also {
                    let give = all[*body].give;
                    sum += (0..3).map(|i| slope[i] * give[i] * theirs[i]).sum::<f64>();
                }
            }
        }
        sum
    }

    /// Adds M⁻¹·Jᵀ·push to the speeds.
    pub fn apply(&self, all: &mut [Body], push: f64) {
        for (body, slope) in self.bodies.iter().zip(&self.slope) {
            let body = &mut all[*body];
            for ((speed, give), slope) in body.speed.iter_mut().zip(body.give).zip(slope) {
                *speed += give * slope * push;
            }
        }
    }
}

/// Finds the push that makes the speed of one row right, cuts it to what is allowed, and applies it.
/// Returns the change of the push.
///
/// The limit holds for the whole push of the step and not for this change. So a later round may take
/// back what an earlier one gave too much.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::constraints::{Body, Row, correct};
///
/// // A body of 2 kg on a rail along x. It wants to go up and to the right.
/// let wall = Body::fixed([0.0; 2], 0.0, [1.0; 2]);
/// let mut bead = Body::new([0.0; 2], 0.0, [0.1; 2], 2.0);
/// bead.speed = [3.0, 4.0, 0.0];
/// let mut bodies = [wall, bead];
/// let mut rows = [Row::along(&bodies, [0, 1], [0.0; 2], [0.0, 1.0])];
/// let push = correct(&mut rows, 0, &mut bodies);
/// assert_eq!(push, -8.0);
/// assert_eq!(bodies[1].speed, [3.0, 0.0, 0.0]);
/// ```
pub fn correct(rows: &mut [Row], number: usize, all: &mut [Body]) -> f64 {
    let row = rows[number];
    let give = row.give(all) + row.softness;
    if give <= 0.0 {
        return 0.0; // two fixed bodies
    }
    let wrong = row.rate(all) - row.target + row.softness * row.push;
    let wanted = row.push - wrong / give;
    let push = match row.limit {
        Limit::Both(most) => wanted.clamp(-most, most),
        Limit::Apart => wanted.max(0.0),
        Limit::Grip { normal, friction } => {
            let most = friction * rows[normal].push;
            wanted.clamp(-most, most)
        }
    };
    rows[number].push = push;
    row.apply(all, push - row.push);
    push - row.push
}

/// How gaps in joints and overlaps get smaller again. The solver only makes speeds right, so small
/// errors of the places add up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Repair {
    /// Not at all.
    Never,
    /// Asks for a speed that removes this part of the error in one step (Baumgarte, 1972). A large
    /// part closes gaps fast. But if the rounds are too few, the pushes swing up instead.
    Push(f64),
    /// A damped spring that is solved together with everything else. A mass on it swings `frequency`
    /// times per second. `damping` is 1 if it just does not overshoot.
    Spring {
        /// Swings per second.
        frequency: f64,
        /// Damping ratio ζ.
        damping: f64,
    },
}

impl Repair {
    /// Sets the target and the softness of a row for an error C and a step of `time` seconds.
    ///
    /// A spring with stiffness k and damping c that knows the speed at the end of the step gives
    /// λ = −h·(k·(C + h·Jv) + c·Jv). Solved for Jv, this has the form of a soft row. The mass
    /// that the row feels turns the frequency ω and ζ into k = m·ω² and c = 2·m·ζ·ω.
    pub fn aim(self, row: &mut Row, all: &[Body], error: f64, time: f64) {
        match self {
            Self::Never => {}
            Self::Push(part) => row.target = -part * error / time,
            Self::Spring { frequency, damping } => {
                let turn = std::f64::consts::TAU * frequency;
                let stiff = 2.0 * damping * turn + time * turn * turn; // (c + h·k) / m
                row.target = -error * turn * turn / stiff;
                row.softness = row.give(all) / (time * stiff);
            }
        }
    }
}

/// A place where two boxes touch, or nearly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// In the middle between both surfaces.
    pub place: Vec2,
    /// Straight out of the first box, towards the second one.
    pub normal: Vec2,
    /// Distance of the surfaces, less than 0 if they overlap.
    pub gap: f64,
    /// Which side and which corner touch. The same contact has the same number in the next step.
    pub name: u32,
}

/// Up to two places where two boxes are closer than `reach`.
///
/// If a straight line fits between two boxes, then also one that is parallel to a side. So it looks
/// for the side with the largest distance to the other box. Then it takes the side of the other box
/// that faces it, and cuts off what sticks out to the left and right.
#[must_use]
pub fn touch(a: &Body, b: &Body, reach: f64) -> [Option<Contact>; 2] {
    let best_side = |body: &Body, other: &Body| {
        (0..4_u32)
            .map(|side| {
                let (normal, far) = side_of(body, side);
                let nearest = corners(other).map(|c| dot(body.arm(c), normal));
                let gap = nearest.into_iter().fold(f64::INFINITY, f64::min) - far;
                (gap, side)
            })
            .fold((f64::NEG_INFINITY, 0), |best, one| {
                if one.0 > best.0 { one } else { best }
            })
    };
    let (first, second) = (best_side(a, b), best_side(b, a));
    if first.0.max(second.0) > reach {
        return [None; 2];
    }
    // If both are about equal, it stays with the first box, or the contacts would change their names
    // all the time.
    let swapped = second.0 > first.0 + 1e-3 * a.half[1].min(b.half[1]);
    let (body, other, side) = if swapped {
        (b, a, second.1)
    } else {
        (a, b, first.1)
    };
    let (normal, far) = side_of(body, side);
    let facing = (0..4)
        .min_by(|i, j| {
            let against = |s| dot(side_of(other, s).0, normal);
            against(*i).total_cmp(&against(*j))
        })
        .unwrap_or(0);
    let all = corners(other);
    let ends = [all[facing as usize], all[(facing as usize + 1) % all.len()]];
    let sideways = [-normal[1], normal[0]];
    let wide = body.half[1 - side as usize % 2];
    let at = ends.map(|e| dot(body.arm(e), sideways));
    [0, 1].map(|k| {
        // Where the side of the other box is cut, from this end to the other one.
        let (from, to) = (at[k], at[1 - k]);
        let part = if from.abs() <= wide {
            0.0
        } else {
            (from - wide.copysign(from)) / (from - to)
        };
        if !(0.0..=1.0).contains(&part) {
            return None;
        }
        let way = [ends[1 - k][0] - ends[k][0], ends[1 - k][1] - ends[k][1]];
        let place = along(ends[k], way, part);
        let gap = dot(body.arm(place), normal) - far;
        (gap <= reach).then(|| Contact {
            place: along(place, normal, -0.5 * gap),
            normal: if swapped {
                [-normal[0], -normal[1]]
            } else {
                normal
            },
            gap,
            name: u32::from(swapped) << 5 | side << 3 | facing << 1 | k as u32,
        })
    })
}

/// Direction out of a side of a box and its distance from the middle. Side 0 is on the right, and
/// they go around counterclockwise.
fn side_of(body: &Body, side: u32) -> (Vec2, f64) {
    let normal = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]][side as usize];
    (body.turned(normal), body.half[side as usize % 2])
}

/// Corners of a box. Side k goes from corner k to the next one.
#[must_use]
pub fn corners(body: &Body) -> [Vec2; 4] {
    let [x, y] = body.half;
    [[x, -y], [x, y], [-x, y], [-x, -y]].map(|c| body.to_world(c))
}

/// Holds a point of one body at a point of another one, so that both can still turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joint {
    /// Numbers of the bodies.
    pub bodies: [usize; 2],
    /// The point on each body, seen from its middle.
    pub points: [Vec2; 2],
    /// Pushes of the last step along x and y.
    pub push: Vec2,
}

/// A contact with its pushes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// Numbers of the bodies.
    pub bodies: [usize; 2],
    /// Where they touch.
    pub contact: Contact,
    /// Push along the normal and push of friction, in newton seconds.
    pub push: Vec2,
}

/// How the world finds its pushes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Goes over all constraints this many times and corrects one after the other.
    Rounds(usize),
    /// Solves the equations of all joints at once, see [`World::solve_joints`]. Contacts are not
    /// equations, so they still take turns with the joints, eight times.
    AtOnce,
}

/// Bodies with joints, contacts and friction.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::constraints::World;
///
/// // Five boxes of 1 kg on each other. The ground has to carry all of them.
/// let mut world = World::stack(5, 1.0);
/// for _ in 0..120 {
///     world.step(1.0 / 60.0);
/// }
/// let on_ground = world.contacts().iter().filter(|c| c.bodies[0] == 0);
/// let force: f64 = on_ground.map(|c| c.push[0] * 60.0).sum();
/// assert!((force - 5.0 * 9.81).abs() < 0.1);
/// ```
#[derive(Debug, Clone)]
pub struct World {
    /// Body 0 is the ground.
    pub bodies: Vec<Body>,
    /// What holds bodies together.
    pub joints: Vec<Joint>,
    /// Pairs of bodies that can touch.
    pub pairs: Vec<[usize; 2]>,
    /// Coefficient of friction of all contacts.
    pub friction: f64,
    /// How it finds the pushes.
    pub method: Method,
    /// Whether each step starts with the pushes of the last one.
    pub warm_start: bool,
    /// How it repairs errors of the places.
    pub repair: Repair,
    /// Body, point on it and target of a hand that pulls.
    pub hand: Option<(usize, Vec2, Vec2)>,
    /// First two for each joint, then two for the hand, then two for each contact.
    rows: Vec<Row>,
    contacts: Vec<Touch>,
    error: f64,
}

/// Overlap that is not repaired. Without it, contacts would open and close all the time, and a
/// tower would shake until it falls.
const SLACK: f64 = 3e-3;
/// Contacts that are this close are in the list, so that nothing hits without warning.
const REACH: f64 = 0.02;
/// Fastest repair of an overlap in meters per second.
const REPAIR_SPEED: f64 = 2.0;
/// Nothing moves faster than this, in meters per second.
const TOP_SPEED: f64 = 20.0;
/// Nothing turns faster than this, in radians per second.
const TOP_SPIN: f64 = 60.0;
const GRAVITY: f64 = 9.81;
/// The usual length of a step in seconds, one for each picture on a screen.
pub const STEP: f64 = 1.0 / 60.0;

impl World {
    /// Bodies without joints. The first one should be a fixed ground.
    #[must_use]
    pub fn new(bodies: Vec<Body>) -> Self {
        Self {
            bodies,
            joints: Vec::new(),
            pairs: Vec::new(),
            friction: 0.6,
            method: Method::Rounds(10),
            warm_start: true,
            repair: Repair::Push(0.1),
            hand: None,
            rows: Vec::new(),
            contacts: Vec::new(),
            error: 0.0,
        }
    }

    /// A ground whose surface has the height 0.
    fn ground() -> Body {
        Body::fixed([0.0, -0.5], 0.0, [60.0, 0.5])
    }

    /// Joins two bodies at a place.
    pub fn join(&mut self, bodies: [usize; 2], place: Vec2) {
        let points = bodies.map(|b| self.bodies[b].to_local(place));
        self.joints.push(Joint {
            bodies,
            points,
            push: [0.0; 2],
        });
    }

    /// A chain of rods of 1 kg that hangs straight down, 2 m long, with a weight of `ratio`
    /// kilograms at its end.
    #[must_use]
    pub fn chain(rods: usize, ratio: f64) -> Self {
        const TOP: f64 = 2.7;
        let long = 2.0 / rods as f64;
        let mut bodies = vec![Self::ground()];
        for i in 0..rods {
            let y = TOP - (i as f64 + 0.5) * long;
            bodies.push(Body::new([0.0, y], 0.0, [0.025, 0.5 * long], 1.0));
        }
        let half = 0.07 * ratio.cbrt().clamp(1.0, 3.5);
        bodies.push(Body::new([0.0, TOP - 2.0 - half], 0.0, [half; 2], ratio));
        let mut world = Self::new(bodies);
        for i in 0..=rods {
            world.join([i, i + 1], [0.0, TOP - i as f64 * long]);
        }
        world.pairs = (1..=rods + 1).map(|b| [0, b]).collect();
        world
    }

    /// A tower of boxes of 1 kg. The one on top has `ratio` kilograms.
    #[must_use]
    pub fn stack(boxes: usize, ratio: f64) -> Self {
        let mut bodies = vec![Self::ground()];
        let half = 0.15;
        for i in 0..boxes {
            let mass = if i + 1 == boxes { ratio } else { 1.0 };
            let y = (2.0 * i as f64 + 1.0) * half;
            bodies.push(Body::new([0.0, y], 0.0, [1.25 * half, half], mass));
        }
        let mut world = Self::new(bodies);
        world.pairs = every_pair(0..boxes + 1);
        world
    }

    /// A rope bridge of planks of 1 kg each, with three boxes of `ratio` kilograms above it.
    #[must_use]
    pub fn bridge(planks: usize, ratio: f64) -> Self {
        // The joints lie on a circle, so all planks have the same length and the bridge sags.
        const RADIUS: f64 = 2.4;
        const OPENING: f64 = 1.3;
        const END: f64 = 1.45;
        let joint = |i: usize| {
            let angle = OPENING * (i as f64 / planks as f64 - 0.5);
            let low = RADIUS * (1.0 - (0.5 * OPENING).cos());
            [
                RADIUS * angle.sin(),
                END + RADIUS * (1.0 - angle.cos()) - low,
            ]
        };
        let mut bodies = vec![Self::ground()];
        for i in 0..planks {
            let (from, to) = (joint(i), joint(i + 1));
            let way = [to[0] - from[0], to[1] - from[1]];
            let long = dot(way, way).sqrt();
            let half = [0.5 * long - 0.01, 0.03];
            let middle = along(from, way, 0.5);
            bodies.push(Body::new(middle, way[1].atan2(way[0]), half, 1.0));
        }
        for i in 0..3 {
            let place = [0.35 * (f64::from(i) - 1.0), 1.75 + 0.1 * f64::from(i)];
            bodies.push(Body::new(place, 0.0, [0.12; 2], ratio));
        }
        let mut world = Self::new(bodies);
        for i in 0..=planks {
            world.join([i, if i < planks { i + 1 } else { 0 }], joint(i));
        }
        let boxes = planks + 1..planks + 4;
        world.pairs = every_pair(boxes.clone());
        let more = boxes.flat_map(|b| (0..=planks).map(move |a| [a, b]));
        world.pairs.extend(more);
        world.pairs.extend((1..=planks).map(|b| [0, b]));
        world
    }

    /// Moves everything by `time` seconds.
    pub fn step(&mut self, time: f64) {
        self.begin(time);
        match self.method {
            Method::Rounds(rounds) => {
                for _ in 0..rounds {
                    self.round();
                }
            }
            Method::AtOnce => {
                for _ in 0..8 {
                    // Two joints may ask for the same thing. Then the rounds have to do it alone.
                    let _ = self.solve_joints();
                    self.round();
                }
            }
        }
        self.finish(time);
    }

    /// Starts a step: gravity changes the speeds, and all constraints are listed.
    pub fn begin(&mut self, time: f64) {
        for body in &mut self.bodies {
            if body.give[0] > 0.0 {
                body.speed[1] -= GRAVITY * time;
            }
        }
        self.rows.clear();
        self.error = 0.0;
        self.list_joints(time);
        self.list_contacts(time);
        if self.warm_start {
            for row in &self.rows {
                row.apply(&mut self.bodies, row.push);
            }
        } else {
            self.rows.iter_mut().for_each(|row| row.push = 0.0);
        }
    }

    /// Two rows for each joint, one along x and one along y.
    fn list_joints(&mut self, time: f64) {
        let all = &self.bodies;
        for joint in &self.joints {
            let [p, q] = [0, 1].map(|k| all[joint.bodies[k]].to_world(joint.points[k]));
            let error = [q[0] - p[0], q[1] - p[1]];
            let middle = along(p, error, 0.5);
            self.error = self.error.max(dot(error, error).sqrt());
            for (axis, direction) in [[1.0, 0.0], [0.0, 1.0]].into_iter().enumerate() {
                let mut row = Row::along(all, joint.bodies, middle, direction);
                self.repair.aim(&mut row, all, error[axis], time);
                row.push = joint.push[axis];
                self.rows.push(row);
            }
        }
        if let Some((body, point, target)) = self.hand {
            let place = all[body].to_world(point);
            for (axis, direction) in [[1.0, 0.0], [0.0, 1.0]].into_iter().enumerate() {
                let mut row = Row::along(all, [0, body], place, direction);
                let soft = Repair::Spring {
                    frequency: 4.0,
                    damping: 1.0,
                };
                soft.aim(&mut row, all, place[axis] - target[axis], time);
                // As strong as 30 times the weight.
                row.limit = Limit::Both(30.0 * GRAVITY * all[body].mass() * time);
                self.rows.push(row);
            }
        }
    }

    /// Two rows for each contact, one that presses and one for friction.
    fn list_contacts(&mut self, time: f64) {
        let old = std::mem::take(&mut self.contacts);
        let all = &self.bodies;
        for &bodies in &self.pairs {
            let [a, b] = bodies.map(|b| &all[b]);
            // A quick look first: do circles around both boxes come close?
            let way = a.arm([b.place[0], b.place[1]]);
            let near = dot(a.half, a.half).sqrt() + dot(b.half, b.half).sqrt() + REACH;
            if dot(way, way) > near * near {
                continue;
            }
            for contact in touch(a, b, REACH).into_iter().flatten() {
                let same = |t: &&Touch| t.bodies == bodies && t.contact.name == contact.name;
                let push = old.iter().find(same).map_or([0.0; 2], |t| t.push);
                let mut press = Row::along(all, bodies, contact.place, contact.normal);
                if contact.gap > 0.0 {
                    // The bodies may come closer, but only until they touch.
                    press.target = -contact.gap / time;
                } else {
                    let error = (contact.gap + SLACK).min(0.0);
                    self.repair.aim(&mut press, all, error, time);
                    press.target = press.target.min(REPAIR_SPEED);
                    self.error = self.error.max(-contact.gap);
                }
                press.limit = Limit::Apart;
                press.push = push[0];
                let sideways = [-contact.normal[1], contact.normal[0]];
                let mut rub = Row::along(all, bodies, contact.place, sideways);
                rub.limit = Limit::Grip {
                    normal: self.rows.len(),
                    friction: self.friction,
                };
                rub.push = push[1];
                self.rows.extend([press, rub]);
                self.contacts.push(Touch {
                    bodies,
                    contact,
                    push,
                });
            }
        }
    }

    /// Corrects each row once.
    pub fn round(&mut self) {
        for i in 0..self.rows.len() {
            correct(&mut self.rows, i, &mut self.bodies);
        }
    }

    /// Finds all pushes of the joints together, so that every joint is right at the same time.
    ///
    /// Row i and row j of the matrix J·M⁻¹·Jᵀ meet in one number: how much a push on j changes the
    /// speed of i. It is 0 if the two have no body in common, so in a chain only neighbors count.
    /// Elimination does not use this here and takes O(n³). Baraff's method does, and takes O(n).
    ///
    /// # Errors
    ///
    /// [`Singular`] if two joints ask for the same thing, so that nothing tells how they share it.
    pub fn solve_joints(&mut self) -> Result<(), Singular> {
        let rows = &self.rows[..2 * self.joints.len()];
        let mut matrix = self.matrix();
        for (i, row) in rows.iter().enumerate() {
            matrix[i * rows.len() + i] += row.softness;
        }
        let missing = |r: &Row| r.target - r.rate(&self.bodies) - r.softness * r.push;
        let mut more: Vec<f64> = rows.iter().map(missing).collect();
        solve_in_place(&mut matrix, &mut more)?;
        for (row, more) in self.rows.iter_mut().zip(more) {
            row.push += more;
            row.apply(&mut self.bodies, more);
        }
        Ok(())
    }

    /// Ends a step: the pushes are stored, and everything moves with its new speed.
    pub fn finish(&mut self, time: f64) {
        let (rows, _) = self.rows.as_chunks::<2>();
        let first = rows.len() - self.contacts.len();
        for (joint, rows) in self.joints.iter_mut().zip(rows) {
            joint.push = rows.map(|r| r.push);
        }
        for (touch, rows) in self.contacts.iter_mut().zip(&rows[first..]) {
            touch.push = rows.map(|r| r.push);
        }
        for body in &mut self.bodies {
            let [x, y, spin] = body.speed;
            let slower = (TOP_SPEED / x.hypot(y)).min(1.0);
            body.speed = [x * slower, y * slower, spin.clamp(-TOP_SPIN, TOP_SPIN)];
            for (place, speed) in body.place.iter_mut().zip(body.speed) {
                *place += time * speed;
            }
        }
    }

    /// Corrects one row, and returns the change of its push.
    ///
    /// # Panics
    ///
    /// If there is no such row.
    pub fn correct_row(&mut self, number: usize) -> f64 {
        correct(&mut self.rows, number, &mut self.bodies)
    }

    /// All constraints of this step.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// All contacts of this step.
    #[must_use]
    pub fn contacts(&self) -> &[Touch] {
        &self.contacts
    }

    /// The widest gap in a joint, or the deepest overlap, when the last step began.
    #[must_use]
    pub fn error(&self) -> f64 {
        self.error
    }

    /// The matrix J·M⁻¹·Jᵀ of all joints, row by row.
    #[must_use]
    pub fn matrix(&self) -> Vec<f64> {
        let rows = &self.rows[..2 * self.joints.len()];
        let entry = |(a, b): (&Row, &Row)| a.shared_give(b, &self.bodies);
        rows.iter()
            .flat_map(|a| rows.iter().map(move |b| (a, b)))
            .map(entry)
            .collect()
    }
}

/// All pairs of some bodies.
fn every_pair(bodies: std::ops::Range<usize>) -> Vec<[usize; 2]> {
    let end = bodies.end;
    bodies
        .flat_map(|a| (a + 1..end).map(move |b| [a, b]))
        .collect()
}
