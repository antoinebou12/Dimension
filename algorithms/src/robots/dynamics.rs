//! Forces and motion of a robot whose joints hang on each other like the branches of a tree.
//!
//! Forward dynamics answers what a simulator asks: these motors push, so how does each joint speed
//! up? The articulated body algorithm of Featherstone walks over the bodies three times. Outwards
//! it finds how fast each body moves. Inwards it asks how heavy each body feels together with
//! everything that hangs on it. Outwards again it finds the accelerations. The time grows with the
//! number of joints, where a system of equations for all joints would cost its cube. Inverse
//! dynamics asks the other way around: which torques lead to a wanted motion? Two walks are enough.
//!
//! Spatial vectors hold a turn and a shift together in six numbers. The books store them in the
//! frame of each body. Here, all of them belong to the origin of the world, so nothing has to be
//! carried from one frame to the next, and the forces of two bodies just add up.
//!
//! Sources:
//! - R. Featherstone, "Rigid Body Dynamics Algorithms", 2008, tables 5.1, 6.2 and 7.1.
//! - R. Featherstone and D. Orin, "Robot Dynamics: Equations and Algorithms", 2000.

use super::pose::{Matrix, Pose, add, cross, dot, product, scaled, transposed};
use super::urdf::{Kind, Robot};
use std::fmt;

/// Turn and shift of a motion, or torque and force.
///
/// For a motion, the first three numbers are the turning speed, and the last three the speed of
/// the point of the body that is just passing the origin of the world. For a force, they are its
/// torque around the origin, and the force itself.
pub type Spatial = [f64; 6];

type SpatialMatrix = [Spatial; 6];

/// Gravity on Earth in m/s². The axis z points up.
pub const EARTH: [f64; 3] = [0.0, 0.0, -9.81];

/// A joint that moves a link without any mass or inertia.
///
/// The smallest force would give it an endless acceleration, so there is nothing to compute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoMass {
    /// Name of the joint.
    pub joint: String,
    /// Name of the link.
    pub link: String,
}

impl fmt::Display for NoMass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { joint, link } = self;
        write!(f, "the joint {joint} moves {link}, which has no mass")
    }
}

impl std::error::Error for NoMass {}

/// All links between two joints that move, as one solid body.
#[derive(Debug, Clone)]
struct Body {
    /// The body that carries this one, or `None` for the ground.
    carrier: Option<usize>,
    /// The frame of the joint, seen from the carrier.
    mount: Pose,
    axis: [f64; 3],
    slides: bool,
    mass: f64,
    /// Center of mass in the frame of the body.
    center: [f64; 3],
    /// Inertia around the center of mass, along the axes of the body.
    moments: Matrix,
}

/// What the walks know about a body at one moment.
#[derive(Debug, Clone, Copy, Default)]
struct Known {
    pose: Pose,
    /// The motion of this body if its joint moves with speed 1 and all others rest.
    axis: Spatial,
    inertia: SpatialMatrix,
    motion: Spatial,
    /// Acceleration that comes from the turning of the joint axis itself.
    drift: Spatial,
    /// Inertia and force of the body together with all that it carries.
    felt_inertia: SpatialMatrix,
    felt_force: Spatial,
    /// How `felt_inertia` answers to the joint: as a force, and as one number along the axis.
    heft: Spatial,
    along: f64,
    /// Torque that is left for the acceleration of the joint.
    rest: f64,
}

/// A robot as a simulator sees it: bodies and joints, without shapes and colors.
///
/// The root is fixed to the ground. Positions, speeds and torques are lists with one number for
/// each joint that moves, in the order of [`Robot::moving`].
#[derive(Debug, Clone)]
pub struct Mechanism {
    bodies: Vec<Body>,
    known: Vec<Known>,
    /// The body of each link.
    owner: Vec<Option<usize>>,
    /// Acceleration of free fall in m/s².
    pub gravity: [f64; 3],
    /// Inertia that each joint has in addition, in kg·m² or kg.
    ///
    /// It is 0 at first. The [simulator](super::simulator) uses it for motors and damping.
    pub extra: Vec<f64>,
}

impl Mechanism {
    /// Takes the masses and joints of a robot. Links without a mass count as part of their parent.
    ///
    /// # Errors
    ///
    /// [`NoMass`] if a joint moves nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::{dynamics::Mechanism, models, urdf::Robot};
    ///
    /// let robot = Robot::read(models::ARM).expect("the file is right");
    /// let mut arm = Mechanism::new(&robot)?;
    /// // The arm lies flat. Which torques hold it against gravity?
    /// let lying = [0.0, std::f64::consts::FRAC_PI_2, 0.0];
    /// let mut hold = [0.0; 3];
    /// arm.torques(&lying, &[0.0; 3], &[0.0; 3], &mut hold);
    /// // The shoulder carries 8.3 N·m, and the waist nothing.
    /// assert!(hold[0].abs() < 1e-9 && (hold[1] + 8.3).abs() < 0.05);
    ///
    /// // With exactly these torques, nothing speeds up.
    /// let mut speeding = [1.0; 3];
    /// arm.accelerations(&lying, &[0.0; 3], &hold, &mut speeding);
    /// assert!(speeding.iter().all(|a| a.abs() < 1e-9));
    /// # Ok::<(), algorithms::robots::dynamics::NoMass>(())
    /// ```
    pub fn new(robot: &Robot) -> Result<Self, NoMass> {
        let mut bodies: Vec<Body> = Vec::new();
        // For each link: the body that it belongs to, and where it is on that body.
        let mut place = vec![(None, Pose::IDENTITY); robot.links.len()];
        for joint in &robot.joints {
            let (carrier, on_carrier) = place[joint.parent];
            let mount = on_carrier.then(&joint.origin);
            if joint.kind.moves() {
                bodies.push(Body {
                    carrier,
                    mount,
                    axis: joint.axis,
                    slides: joint.kind == Kind::Prismatic,
                    mass: 0.0,
                    center: [0.0; 3],
                    moments: [[0.0; 3]; 3],
                });
                place[joint.child] = (Some(bodies.len() - 1), Pose::IDENTITY);
            } else {
                place[joint.child] = (carrier, mount);
            }
        }
        for (link, &(body, pose)) in robot.links.iter().zip(&place) {
            if let (Some(body), Some(inertial)) = (body, link.inertial) {
                let frame = pose.then(&inertial.origin);
                bodies[body].glue(inertial.mass, frame, &inertial.moments);
            }
        }
        for (body, joint) in bodies.iter().zip(robot.moving()) {
            let smallest = super::urdf::main_moments(&body.moments)[0];
            if body.mass <= 0.0 || smallest <= 0.0 {
                let link = robot.links[joint.child].name.clone();
                let joint = joint.name.clone();
                return Err(NoMass { joint, link });
            }
        }
        Ok(Self {
            known: vec![Known::default(); bodies.len()],
            owner: place.iter().map(|&(body, _)| body).collect(),
            extra: vec![0.0; bodies.len()],
            bodies,
            gravity: EARTH,
        })
    }

    /// Number of joints that move.
    #[must_use]
    pub fn joints(&self) -> usize {
        self.bodies.len()
    }

    /// First walk: where each body is, how fast it moves, and its inertia, seen from the world.
    fn walk_out(&mut self, positions: &[f64], speeds: &[f64]) {
        assert!(
            positions.len() == self.bodies.len() && speeds.len() == self.bodies.len(),
            "one position and one speed for each joint"
        );
        for (i, body) in self.bodies.iter().enumerate() {
            let (carrier_pose, carrier_motion) = match body.carrier {
                Some(carrier) => (self.known[carrier].pose, self.known[carrier].motion),
                None => (Pose::IDENTITY, [0.0; 6]),
            };
            let joint = carrier_pose.then(&body.mount);
            let axis = joint.direction(body.axis);
            let now = &mut self.known[i];
            if body.slides {
                now.pose = Pose {
                    place: add(joint.place, scaled(axis, positions[i])),
                    ..joint
                };
                now.axis = spatial([0.0; 3], axis);
            } else {
                let turn = super::pose::turn_around(body.axis, positions[i]);
                now.pose = Pose {
                    turn: product(&joint.turn, &turn),
                    ..joint
                };
                // A body that turns around an axis beside the origin also moves at the origin.
                now.axis = spatial(axis, cross(joint.place, axis));
            }
            now.inertia = body.inertia_in_world(&now.pose);
            let own = times(now.axis, speeds[i]);
            now.motion = sum(carrier_motion, own);
            now.drift = cross_motion(now.motion, own);
        }
    }

    /// Forward dynamics: how each joint speeds up when the motors push with `torques`.
    ///
    /// This is the articulated body algorithm.
    ///
    /// # Panics
    ///
    /// If a list does not have one number for each joint.
    pub fn accelerations(
        &mut self,
        positions: &[f64],
        speeds: &[f64],
        torques: &[f64],
        accelerations: &mut [f64],
    ) {
        self.walk_out(positions, speeds);
        for now in &mut self.known {
            now.felt_inertia = now.inertia;
            // Force that keeps the body on its curve, as when you turn quickly on a merry-go-round.
            now.felt_force = cross_force(now.motion, apply(&now.inertia, now.motion));
        }

        // Second walk, inwards. A joint gives way along its axis, so its carrier does not feel the
        // whole inertia of the body, only what is left of it across the axis.
        for i in (0..self.bodies.len()).rev() {
            let now = &mut self.known[i];
            now.heft = apply(&now.felt_inertia, now.axis);
            now.along = pair(now.axis, now.heft) + self.extra[i];
            now.rest = torques[i] - pair(now.axis, now.felt_force);
            let Some(carrier) = self.bodies[i].carrier else {
                continue;
            };
            let now = *now;
            let mut passed_on = now.felt_inertia;
            for (row, line) in passed_on.iter_mut().enumerate() {
                for (column, value) in line.iter_mut().enumerate() {
                    *value -= now.heft[row] * now.heft[column] / now.along;
                }
            }
            let force = sum(
                sum(now.felt_force, apply(&passed_on, now.drift)),
                times(now.heft, now.rest / now.along),
            );
            let outer = &mut self.known[carrier];
            for (line, more) in outer.felt_inertia.iter_mut().zip(passed_on) {
                *line = sum(*line, more);
            }
            outer.felt_force = sum(outer.felt_force, force);
        }

        // Third walk, outwards. Instead of pulling every body down, the ground speeds up.
        let ground = spatial([0.0; 3], scaled(self.gravity, -1.0));
        self.walk_accelerations(ground, accelerations);
    }

    /// The last walk of the algorithm. Uses `drift` and `rest` of each body.
    fn walk_accelerations(&mut self, ground: Spatial, accelerations: &mut [f64]) {
        for i in 0..self.bodies.len() {
            // From here on, `motion` holds the acceleration of the body.
            let carried = match self.bodies[i].carrier {
                Some(carrier) => self.known[carrier].motion,
                None => ground,
            };
            let now = &mut self.known[i];
            let before = sum(carried, now.drift);
            accelerations[i] = (now.rest - pair(now.heft, before)) / now.along;
            now.motion = sum(before, times(now.axis, accelerations[i]));
        }
    }

    /// How all joints would speed up from a push of size 1 at one joint, and nothing else.
    ///
    /// Works at the positions of the last call of [`accelerations`](Self::accelerations), whose
    /// inertias it reuses. Joints with stops and friction need this answer.
    pub fn answer_to_push(&mut self, joint: usize, accelerations: &mut [f64]) {
        for now in &mut self.known {
            now.felt_force = [0.0; 6];
            now.drift = [0.0; 6];
        }
        for i in (0..self.bodies.len()).rev() {
            let now = &mut self.known[i];
            let push = if i == joint { 1.0 } else { 0.0 };
            now.rest = push - pair(now.axis, now.felt_force);
            let force = sum(now.felt_force, times(now.heft, now.rest / now.along));
            if let Some(carrier) = self.bodies[i].carrier {
                let outer = &mut self.known[carrier];
                outer.felt_force = sum(outer.felt_force, force);
            }
        }
        self.walk_accelerations([0.0; 6], accelerations);
    }

    /// Inverse dynamics: the torques that lead to the wanted accelerations.
    ///
    /// This is the recursive algorithm of Newton and Euler. With speeds and accelerations of 0, the
    /// torques are those that hold the robot against gravity.
    ///
    /// # Panics
    ///
    /// If a list does not have one number for each joint.
    pub fn torques(
        &mut self,
        positions: &[f64],
        speeds: &[f64],
        accelerations: &[f64],
        torques: &mut [f64],
    ) {
        self.walk_out(positions, speeds);
        let ground = spatial([0.0; 3], scaled(self.gravity, -1.0));
        for i in 0..self.bodies.len() {
            let carried = match self.bodies[i].carrier {
                Some(carrier) => self.known[carrier].drift,
                None => ground,
            };
            let now = &mut self.known[i];
            let speeding = sum(now.drift, times(now.axis, accelerations[i]));
            now.drift = sum(carried, speeding);
            // Force = mass times acceleration, for six numbers at once.
            now.felt_force = sum(
                apply(&now.inertia, now.drift),
                cross_force(now.motion, apply(&now.inertia, now.motion)),
            );
        }
        // Each joint has to carry the force on its body and on everything behind it.
        for i in (0..self.bodies.len()).rev() {
            let now = self.known[i];
            torques[i] = pair(now.axis, now.felt_force) + self.extra[i] * accelerations[i];
            if let Some(carrier) = self.bodies[i].carrier {
                let outer = &mut self.known[carrier];
                outer.felt_force = sum(outer.felt_force, now.felt_force);
            }
        }
    }

    /// The mass matrix, row by row: entry (i, j) is the torque at joint i for each unit of
    /// acceleration at joint j.
    ///
    /// The forward dynamics above never needs it. This is the composite body algorithm.
    #[must_use]
    pub fn mass_matrix(&mut self, positions: &[f64]) -> Vec<f64> {
        let n = self.bodies.len();
        self.walk_out(positions, &vec![0.0; n]);
        for now in &mut self.known {
            now.felt_inertia = now.inertia;
        }
        let mut matrix = vec![0.0; n * n];
        for i in (0..n).rev() {
            let now = self.known[i];
            // If only joint i moves, everything behind it is one solid body.
            let force = apply(&now.felt_inertia, now.axis);
            matrix[i * n + i] = pair(now.axis, force) + self.extra[i];
            let mut next = self.bodies[i].carrier;
            while let Some(j) = next {
                let torque = pair(self.known[j].axis, force);
                matrix[i * n + j] = torque;
                matrix[j * n + i] = torque;
                next = self.bodies[j].carrier;
            }
            if let Some(carrier) = self.bodies[i].carrier {
                let outer = &mut self.known[carrier];
                for (line, more) in outer.felt_inertia.iter_mut().zip(now.felt_inertia) {
                    *line = sum(*line, more);
                }
            }
        }
        matrix
    }

    /// Energy of the motion, and energy of the height above the ground, in joules.
    #[must_use]
    pub fn energy(&mut self, positions: &[f64], speeds: &[f64]) -> (f64, f64) {
        self.walk_out(positions, speeds);
        let (mut motion, mut height) = (0.0, 0.0);
        for (i, body) in self.bodies.iter().enumerate() {
            let now = &self.known[i];
            motion += 0.5 * pair(now.motion, apply(&now.inertia, now.motion));
            motion += 0.5 * self.extra[i] * speeds[i] * speeds[i];
            height -= body.mass * dot(self.gravity, now.pose.point(body.center));
        }
        (motion, height)
    }

    /// The mass that a link moves with, in kilograms, or 0 if the link belongs to the ground.
    #[must_use]
    pub fn mass_with(&self, link: usize) -> f64 {
        self.owner[link].map_or(0.0, |body| self.bodies[body].mass)
    }
}

impl Body {
    /// Adds a solid part. `frame` is its center of mass and the axes of its moments.
    fn glue(&mut self, mass: f64, frame: Pose, moments: &Matrix) {
        let turned = product(&product(&frame.turn, moments), &transposed(&frame.turn));
        let whole = self.mass + mass;
        if whole <= 0.0 {
            return;
        }
        let share = mass / whole;
        let apart = add(frame.place, scaled(self.center, -1.0));
        // Steiner: two masses that are apart are harder to turn than both at one place.
        let shift = beside(apart, self.mass * share);
        self.center = add(self.center, scaled(apart, share));
        self.mass = whole;
        for (row, line) in self.moments.iter_mut().enumerate() {
            for (column, value) in line.iter_mut().enumerate() {
                *value += turned[row][column] + shift[row][column];
            }
        }
    }

    /// The inertia for motions that are described at the origin of the world.
    fn inertia_in_world(&self, pose: &Pose) -> SpatialMatrix {
        let center = pose.point(self.center);
        let turned = product(&product(&pose.turn, &self.moments), &transposed(&pose.turn));
        let shift = beside(center, self.mass);
        let [x, y, z] = scaled(center, self.mass);
        let m = self.mass;
        let top = |row: usize, coupling: [f64; 3]| {
            let own = add(turned[row], shift[row]);
            [
                own[0],
                own[1],
                own[2],
                coupling[0],
                coupling[1],
                coupling[2],
            ]
        };
        [
            top(0, [0.0, -z, y]),
            top(1, [z, 0.0, -x]),
            top(2, [-y, x, 0.0]),
            [0.0, z, -y, m, 0.0, 0.0],
            [-z, 0.0, x, 0.0, m, 0.0],
            [y, -x, 0.0, 0.0, 0.0, m],
        ]
    }
}

/// Inertia of a mass on the point `at` around the origin.
fn beside(at: [f64; 3], mass: f64) -> Matrix {
    let square = dot(at, at);
    std::array::from_fn(|i| {
        std::array::from_fn(|j| mass * (if i == j { square } else { 0.0 } - at[i] * at[j]))
    })
}

fn spatial([a, b, c]: [f64; 3], [d, e, f]: [f64; 3]) -> Spatial {
    [a, b, c, d, e, f]
}

fn halves([a, b, c, d, e, f]: Spatial) -> ([f64; 3], [f64; 3]) {
    ([a, b, c], [d, e, f])
}

fn sum(a: Spatial, b: Spatial) -> Spatial {
    std::array::from_fn(|i| a[i] + b[i])
}

fn times(a: Spatial, by: f64) -> Spatial {
    a.map(|x| x * by)
}

/// A motion with a force gives a power, and an axis with a force gives the torque at its joint.
fn pair(a: Spatial, b: Spatial) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn apply(matrix: &SpatialMatrix, motion: Spatial) -> Spatial {
    matrix.map(|row| pair(row, motion))
}

/// How a motion changes because it is carried along by the motion `by`.
fn cross_motion(by: Spatial, motion: Spatial) -> Spatial {
    let ((turn, shift), (own_turn, own_shift)) = (halves(by), halves(motion));
    let moved = add(cross(turn, own_shift), cross(shift, own_turn));
    spatial(cross(turn, own_turn), moved)
}

/// How a force, or a momentum, changes because it is carried along by the motion `by`.
fn cross_force(by: Spatial, force: Spatial) -> Spatial {
    let ((turn, shift), (torque, push)) = (halves(by), halves(force));
    let torque = add(cross(turn, torque), cross(shift, push));
    spatial(torque, cross(turn, push))
}
