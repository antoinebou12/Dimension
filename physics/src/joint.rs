//! One joint for everything: six axes that are locked, limited, free or driven.
//!
//! Each body carries a frame. The joint looks at the frame of A from the frame of B: three
//! distances and three angles. The x axis is the main one. A hinge turns about it, a slider moves
//! along it, and the angle about it is called *twist*. The other two angles are the *swing*.
//!
//! A few joints do not fit into this picture and have a rule of their own: ropes, pulleys, gears,
//! and a rack with its pinion.

use crate::body::RigidBody;
use crate::math_util::{
    Quat, V3, add, any_perpendicular, conjugate, cross, dot, len, mat_vec, mul_add, normalize_or,
    rotate, rotation_vector, scale, sub,
};
use crate::path::Path;
use crate::position_solver::solve_spd6;
use crate::rigid_solver::{Softness, SolverBody, wrap_angle};
use mathlib::math3d::{QUAT_IDENTITY, quat_mul, quat_normalize};
use std::sync::Arc;

const ANY: [f32; 2] = [f32::NEG_INFINITY, f32::INFINITY];

/// A place and an orientation in the coordinates of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Frame {
    /// Origin of the frame.
    pub at: [f32; 3],
    /// Orientation `[w, x, y, z]`. The x axis is the main axis of the joint.
    pub q: [f32; 4],
}

/// Whether and how far a joint lets its bodies move along or about one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Freedom {
    /// Not at all.
    #[default]
    Locked,
    /// Without an end.
    Free,
    /// Between a lower and an upper value, in meters or radians.
    Limited([f32; 2]),
}

/// How stiff a spring is and how fast it comes to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Spring {
    /// Stiffness in N/m or N·m/rad, and damping in N·s/m or N·m·s/rad.
    Force { stiffness: f32, damping: f32 },
    /// Swings per second and damping ratio (1 = no overshoot), for whatever hangs on the joint.
    Tuned { hertz: f32, ratio: f32 },
}

/// What pushes along or about one axis of a joint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Drive {
    /// Nothing.
    #[default]
    Off,
    /// Resists motion with up to `max` N or N·m.
    Friction { max: f32 },
    /// Holds a speed in m/s or rad/s, with up to `max` N or N·m.
    Speed { target: f32, max: f32 },
    /// Pulls to a place in m or rad like a spring, with up to `max` N or N·m.
    Position {
        target: f32,
        spring: Spring,
        max: f32,
    },
}

/// Settings of one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Axis {
    /// How far it may move.
    pub freedom: Freedom,
    /// Makes the ends of a limited axis soft.
    pub bumper: Option<Spring>,
    /// What pushes it.
    pub drive: Drive,
}

/// Turns A to an orientation relative to B, about all three axes at once.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PoseDrive {
    /// Orientation of the frame of A as seen from the frame of B, `[w, x, y, z]`.
    pub target: [f32; 4],
    /// How hard it pulls.
    pub spring: Spring,
    /// Largest torque in N·m.
    pub max: f32,
}

/// A curve on body B that body A follows.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rail {
    /// The curve in the coordinates of B.
    pub path: Arc<Path>,
    /// Length of the path up to where A is.
    pub at: f32,
}

/// What a [`Joint`] does.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
// Most joints are of the largest kind, so a box would only add a jump.
#[allow(clippy::large_enum_variant)]
pub enum JointKind {
    /// Three distances and three angles of A as seen from B: x, y, z, twist, swing about y,
    /// swing about z.
    Axes {
        axes: [Axis; 6],
        /// Limits the swing to a cone with these angles about y and z, in radians.
        cone: Option<[f32; 2]>,
        pose: Option<PoseDrive>,
        rail: Option<Rail>,
    },
    /// Keeps two points between a shortest and a longest distance. A spring makes the ends soft.
    Distance {
        range: [f32; 2],
        spring: Option<Spring>,
    },
    /// A rope over two wheels: `|A − over_a| + ratio · |B − over_b| ≤ length`.
    Pulley {
        over_a: [f32; 3],
        over_b: [f32; 3],
        ratio: f32,
        length: f32,
    },
    /// Turning A by 1 about its x axis turns B by `−ratio` about its own.
    Gear { ratio: f32 },
    /// Turning A by 1 about its x axis moves B by `radius` along its own.
    Rack { radius: f32 },
}

/// Connects two bodies. [`PhysicsWorld::joint`](crate::PhysicsWorld::joint) builds one in place.
///
/// # Examples
///
/// ```
/// use physics::PhysicsWorld;
/// let mut world = PhysicsWorld::new();
/// let post = world.add_box([0.0, 2.0, 0.0], [0.1; 3], 0.0);
/// let arm = world.add_box([0.5, 2.0, 0.0], [0.4, 0.05, 0.05], 1.0);
/// // An axis with a motor that turns at 2 rad/s and can apply 50 N·m.
/// let joint = world.joint(arm, post, [0.0, 2.0, 0.0], [0.0, 0.0, 1.0]).hinge();
/// let motor = world.add_joint(joint.with_motor(2.0, 50.0));
/// for _ in 0..60 {
///     world.step(1.0 / 60.0);
/// }
/// assert!((world.state.rigid_bodies[arm].omega[2] - 2.0).abs() < 0.01);
/// assert!(world.joints()[motor].torque()[2].abs() < 50.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Joint {
    /// Index of body A.
    pub body_a: usize,
    /// Index of body B.
    pub body_b: usize,
    /// Frame on body A.
    pub frame_a: Frame,
    /// Frame on body B.
    pub frame_b: Frame,
    /// What it does.
    pub kind: JointKind,
    /// The joint breaks above this force (N) or this torque (N·m).
    pub strength: [f32; 2],
    /// Whether it is switched off, for example because it broke.
    pub disabled: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) lambda: [f32; 12],
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: [f32; 12],
    #[cfg_attr(feature = "serde", serde(skip))]
    load: [V3; 2],
    /// How far a gear has slipped, and the places it was measured from.
    drift: f32,
    #[cfg_attr(feature = "serde", serde(skip))]
    measured: Option<[(V3, Quat); 2]>,
}

/// How one row of a joint answers an error.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Law {
    #[default]
    Hard,
    Spring {
        stiffness: f32,
        damping: f32,
    },
    Speed(f32),
}

/// One scalar rule: `C' = linear_a·vA + arm_a·ωA − linear_b·vB − arm_b·ωB`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct JointRow {
    pub error: f32,
    pub linear_a: V3,
    pub linear_b: V3,
    pub arm_a: V3,
    pub arm_b: V3,
    pub law: Law,
    /// Force or torque that the row may apply.
    pub range: [f32; 2],
}

impl JointRow {
    fn turning(error: f32, axis: V3) -> Self {
        Self {
            error,
            linear_a: [0.0; 3],
            linear_b: [0.0; 3],
            arm_a: axis,
            arm_b: axis,
            law: Law::Hard,
            range: ANY,
        }
    }

    fn mobility(&self, a: &SolverBody, b: &SolverBody) -> f32 {
        let turn = |s: &SolverBody, arm: V3| dot(arm, mat_vec(&s.inv_inertia, arm));
        dot(self.linear_a, self.linear_a) * a.inv_mass
            + dot(self.linear_b, self.linear_b) * b.inv_mass
            + turn(a, self.arm_a)
            + turn(b, self.arm_b)
    }

    fn speed(&self, a: &SolverBody, b: &SolverBody) -> f32 {
        dot(self.linear_a, a.v) + dot(self.arm_a, a.w)
            - dot(self.linear_b, b.v)
            - dot(self.arm_b, b.w)
    }

    fn apply(&self, a: &mut SolverBody, b: &mut SolverBody, impulse: f32) {
        a.v = mul_add(a.v, self.linear_a, impulse * a.inv_mass);
        b.v = mul_add(b.v, self.linear_b, -impulse * b.inv_mass);
        a.twist(self.arm_a, impulse);
        b.twist(self.arm_b, -impulse);
    }

    fn sprung(mut self, spring: Spring, a: &SolverBody, b: &SolverBody) -> Self {
        let (stiffness, damping) = match spring {
            Spring::Force { stiffness, damping } => (stiffness, damping),
            Spring::Tuned { hertz, ratio } => {
                let mobility = self.mobility(a, b);
                let mass = if mobility > 0.0 { 1.0 / mobility } else { 0.0 };
                let omega = std::f32::consts::TAU * hertz;
                (mass * omega * omega, 2.0 * ratio * mass * omega)
            }
        };
        self.law = Law::Spring { stiffness, damping };
        self
    }

    /// Keeps `error`, which is a value here, inside `limits`.
    fn limited(
        mut self,
        [lower, upper]: [f32; 2],
        bumper: Option<Spring>,
        low_side: Option<bool>,
        a: &SolverBody,
        b: &SolverBody,
    ) -> Self {
        let low = low_side.unwrap_or(self.error - lower < upper - self.error);
        if lower < upper {
            self.range = if low {
                [0.0, f32::INFINITY]
            } else {
                [f32::NEG_INFINITY, 0.0]
            };
        }
        self.error -= if low { lower } else { upper };
        match bumper {
            Some(spring) => self.sprung(spring, a, b),
            None => self,
        }
    }

    fn driven(mut self, drive: Drive, a: &SolverBody, b: &SolverBody) -> Option<Self> {
        let (max, law) = match drive {
            Drive::Off => return None,
            Drive::Friction { max } => (max, Law::Speed(0.0)),
            Drive::Speed { target, max } => (max, Law::Speed(target)),
            Drive::Position {
                target,
                spring,
                max,
            } => {
                self.error -= target;
                self = self.sprung(spring, a, b);
                (max, self.law)
            }
        };
        self.law = law;
        self.range = [-max.abs(), max.abs()];
        Some(self)
    }
}

/// How far both bodies went since the start of the substep: way and rotation vector of each.
pub(crate) type Moves = [V3; 4];

/// The frames of both bodies in the world.
struct View {
    pa: V3,
    pb: V3,
    /// Axes of B's frame.
    axes: [V3; 3],
    qa: Quat,
    qb: Quat,
    /// The path length at B's frame, if there is a path.
    along: f32,
}

impl Joint {
    /// Joins two bodies whose frames are `at` with the main axis `axis`, both in world space.
    ///
    /// All six axes are locked, so the bodies move as one until a method below frees some.
    #[must_use]
    pub fn new(
        bodies: &[RigidBody],
        body_a: usize,
        body_b: usize,
        at: [f32; 3],
        axis: [f32; 3],
    ) -> Self {
        let x = normalize_or(axis, [1.0, 0.0, 0.0]);
        // Keep the up direction in the frame, so the swing about y and z means something.
        let up = [0.0, 1.0, 0.0];
        let side = cross(x, up);
        let z = if len(side) > 1e-3 {
            normalize_or(side, up)
        } else {
            any_perpendicular(x)
        };
        Self::in_frame(
            bodies,
            body_a,
            body_b,
            at,
            axes_to_quat([x, cross(z, x), z]),
        )
    }

    /// Like [`new`](Self::new), with the orientation of all three axes in the world.
    #[must_use]
    pub fn in_frame(
        bodies: &[RigidBody],
        body_a: usize,
        body_b: usize,
        at: [f32; 3],
        q: [f32; 4],
    ) -> Self {
        let frame = |i: usize| Frame {
            at: bodies[i].to_local(at),
            q: quat_normalize(&quat_mul(&conjugate(&bodies[i].q), &q)),
        };
        Self {
            body_a,
            body_b,
            frame_a: frame(body_a),
            frame_b: frame(body_b),
            kind: JointKind::Axes {
                axes: [Axis::default(); 6],
                cone: None,
                pose: None,
                rail: None,
            },
            strength: [f32::INFINITY; 2],
            disabled: false,
            lambda: [0.0; 12],
            penalty: [0.0; 12],
            load: [[0.0; 3]; 2],
            drift: 0.0,
            measured: None,
        }
    }

    /// Settings of axis `k`: x, y, z, twist, swing about y, swing about z.
    ///
    /// Returns `None` for joints without axes, such as gears.
    pub fn axis_mut(&mut self, k: usize) -> Option<&mut Axis> {
        match &mut self.kind {
            JointKind::Axes { axes, .. } => axes.get_mut(k),
            _ => None,
        }
    }

    fn free(mut self, which: &[usize]) -> Self {
        for k in which {
            if let Some(axis) = self.axis_mut(*k) {
                axis.freedom = Freedom::Free;
            }
        }
        self
    }

    /// The axis that the short methods below set: the slide of a slider, else the twist.
    fn main(&self) -> usize {
        match &self.kind {
            JointKind::Axes { axes, rail, .. }
                if rail.is_some() || axes[0].freedom != Freedom::Locked =>
            {
                0
            }
            _ => 3,
        }
    }

    /// Lets A turn about the main axis, like a door.
    #[must_use]
    pub fn hinge(self) -> Self {
        self.free(&[3])
    }

    /// Lets A move along the main axis, like a drawer.
    #[must_use]
    pub fn slider(self) -> Self {
        self.free(&[0])
    }

    /// Lets A turn every way about the anchor, like a ball in a socket.
    #[must_use]
    pub fn ball(self) -> Self {
        self.free(&[3, 4, 5])
    }

    /// Lets A turn every way, with its main axis at most `angle` radians away from that of B.
    #[must_use]
    pub fn cone(self, angle: f32) -> Self {
        let mut joint = self.ball();
        if let JointKind::Axes { cone, .. } = &mut joint.kind {
            *cone = Some([angle; 2]);
        }
        joint
    }

    /// A shoulder: the arm swings inside a cone that may be wider about y than about z, and twists
    /// between two angles.
    #[must_use]
    pub fn swing_twist(self, swing: [f32; 2], twist: [f32; 2]) -> Self {
        let mut joint = self.ball();
        if let JointKind::Axes { cone, axes, .. } = &mut joint.kind {
            *cone = Some(swing);
            axes[3].freedom = Freedom::Limited(twist);
        }
        joint
    }

    /// A wheel A on a car B. The main axis is the axle, and it moves up and down along the frame's
    /// y axis by at most `travel` meters on a spring. The wheel turns freely.
    #[must_use]
    pub fn wheel(self, travel: f32, spring: Spring) -> Self {
        let mut joint = self.hinge();
        if let Some(axis) = joint.axis_mut(1) {
            axis.freedom = Freedom::Limited([-travel, travel]);
            axis.drive = Drive::Position {
                target: 0.0,
                spring,
                max: f32::INFINITY,
            };
        }
        joint
    }

    /// Frees all axes and pulls A back to its place on B like a spring with a limited force.
    #[must_use]
    pub fn motor(self, spring: Spring, max_force: f32, max_torque: f32) -> Self {
        let mut joint = self.free(&[0, 1, 2, 3, 4, 5]);
        if let JointKind::Axes { axes, pose, .. } = &mut joint.kind {
            for axis in &mut axes[..3] {
                axis.drive = Drive::Position {
                    target: 0.0,
                    spring,
                    max: max_force,
                };
            }
            *pose = Some(PoseDrive {
                target: QUAT_IDENTITY,
                spring,
                max: max_torque,
            });
        }
        joint
    }

    /// Lets A follow a curve that is fixed to B. Its points are in world space.
    ///
    /// A keeps its orientation relative to the curve; [`ball`](Self::ball) frees it.
    #[must_use]
    pub fn along(mut self, path: Path, bodies: &[RigidBody]) -> Self {
        let b = &bodies[self.body_b];
        let path = path.placed(|p| b.to_local(p), &conjugate(&b.q));
        let anchor = b.to_local(bodies[self.body_a].to_world(self.frame_a.at));
        let at = path.closest(anchor);
        // The frame of A starts out aligned with the path.
        let q = quat_mul(&b.q, &path.frame(at).q);
        self.frame_a.q = quat_normalize(&quat_mul(&conjugate(&bodies[self.body_a].q), &q));
        if let JointKind::Axes { axes, rail, .. } = &mut self.kind {
            axes[0].freedom = if path.is_closed() {
                Freedom::Free
            } else {
                Freedom::Limited([0.0, path.length()])
            };
            *rail = Some(Rail {
                path: Arc::new(path),
                at,
            });
        }
        self
    }

    /// Limits the main axis: radians for a hinge, meters for a slider.
    #[must_use]
    pub fn with_limits(mut self, lower: f32, upper: f32) -> Self {
        let k = self.main();
        if let Some(axis) = self.axis_mut(k) {
            axis.freedom = Freedom::Limited([lower, upper]);
        }
        self
    }

    /// Makes the ends of the main axis soft.
    #[must_use]
    pub fn with_bumper(mut self, spring: Spring) -> Self {
        let k = self.main();
        if let Some(axis) = self.axis_mut(k) {
            axis.bumper = Some(spring);
        }
        self
    }

    /// Drives the main axis at a speed, with at most `max` N or N·m.
    #[must_use]
    pub fn with_motor(self, speed: f32, max: f32) -> Self {
        self.with_drive(Drive::Speed { target: speed, max })
    }

    /// Pulls the main axis to a place like a spring, with at most `max` N or N·m.
    #[must_use]
    pub fn with_servo(self, target: f32, spring: Spring, max: f32) -> Self {
        self.with_drive(Drive::Position {
            target,
            spring,
            max,
        })
    }

    /// Makes the main axis hard to move: it resists with up to `max` N or N·m.
    #[must_use]
    pub fn with_friction(self, max: f32) -> Self {
        self.with_drive(Drive::Friction { max })
    }

    /// Sets what pushes the main axis.
    #[must_use]
    pub fn with_drive(mut self, drive: Drive) -> Self {
        self.drive(drive);
        self
    }

    /// Changes what pushes the main axis while the simulation runs.
    pub fn drive(&mut self, drive: Drive) {
        let k = self.main();
        if let Some(axis) = self.axis_mut(k) {
            axis.drive = drive;
        }
    }

    /// Sets a drive about all three angles at once, or takes it away.
    pub fn drive_pose(&mut self, drive: Option<PoseDrive>) {
        if let JointKind::Axes { pose, .. } = &mut self.kind {
            *pose = drive;
        }
    }

    /// Makes the joint break above a force (N) or a torque (N·m).
    #[must_use]
    pub fn with_strength(mut self, force: f32, torque: f32) -> Self {
        self.strength = [force, torque];
        self
    }

    /// Force on body A in the last substep, in world space (N).
    #[must_use]
    pub fn force(&self) -> [f32; 3] {
        self.load[0]
    }

    /// Torque on body A in the last substep, in world space (N·m), without that of the force on
    /// its lever arm.
    #[must_use]
    pub fn torque(&self) -> [f32; 3] {
        self.load[1]
    }

    /// Where A is as seen from B: x, y, z in meters, then twist and swing about y and z in radians.
    ///
    /// On a path, x is the length along it.
    #[must_use]
    pub fn position(&self, bodies: &[RigidBody]) -> [f32; 6] {
        let (a, b) = (&bodies[self.body_a], &bodies[self.body_b]);
        let view = self.view((a.x, &a.q), (b.x, &b.q));
        let d = sub(view.pa, view.pb);
        let [x, y, z] = view.axes.map(|u| dot(u, d));
        let (twist, [about_y, about_z]) = view.angles();
        [x + view.along, y, z, twist, about_y, about_z]
    }

    /// How fast the main axis turns (rad/s) or moves (m/s).
    #[must_use]
    pub fn speed(&self, bodies: &[RigidBody]) -> f32 {
        let (a, b) = (&bodies[self.body_a], &bodies[self.body_b]);
        let view = self.view((a.x, &a.q), (b.x, &b.q));
        if self.main() == 0 {
            dot(
                view.axes[0],
                sub(a.velocity_at(view.pa), b.velocity_at(view.pa)),
            )
        } else {
            dot(view.axes[0], sub(a.omega, b.omega))
        }
    }

    /// Whether a motor keeps the bodies moving, so they must not fall asleep.
    pub(crate) fn runs(&self) -> bool {
        let moves = |d: &Drive| matches!(d, Drive::Speed { target, .. } if *target != 0.0);
        !self.disabled
            && matches!(&self.kind, JointKind::Axes { axes, .. } if axes.iter().any(|a| moves(&a.drive)))
    }

    fn view(&self, a: (V3, &Quat), b: (V3, &Quat)) -> View {
        let (frame_b, along) = match &self.kind {
            JointKind::Axes { rail: Some(r), .. } => {
                let anchor = add(a.0, rotate(a.1, self.frame_a.at));
                let at = r
                    .path
                    .follow(rotate(&conjugate(b.1), sub(anchor, b.0)), r.at);
                (r.path.frame(at), at)
            }
            _ => (self.frame_b, 0.0),
        };
        let qa = quat_mul(a.1, &self.frame_a.q);
        let qb = quat_mul(b.1, &frame_b.q);
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        View {
            pa: add(a.0, rotate(a.1, self.frame_a.at)),
            pb: add(b.0, rotate(b.1, frame_b.at)),
            axes: axes.map(|e| rotate(&qb, e)),
            qa,
            qb,
            along,
        }
    }

    /// Follows the path and the slip of gears. Call it at the start of each substep.
    pub(crate) fn begin_substep(&mut self, a: &SolverBody, b: &SolverBody) {
        if matches!(self.kind, JointKind::Gear { .. } | JointKind::Rack { .. }) {
            let now = [(a.x, a.q), (b.x, b.q)];
            if let Some(last) = self.measured {
                let moved = |k: usize| {
                    let turn = quat_mul(&now[k].1, &conjugate(&last[k].1));
                    (sub(now[k].0, last[k].0), rotation_vector(&turn))
                };
                let ((xa, ta), (xb, tb)) = (moved(0), moved(1));
                self.drift += self.gear_row(a, b).map_or(0.0, |r| r.way([xa, ta, xb, tb]));
            }
            self.measured = Some(now);
        }
        let anchor = add(a.x, rotate(&a.q, self.frame_a.at));
        if let JointKind::Axes { rail: Some(r), .. } = &mut self.kind {
            let local = rotate(&conjugate(&b.q), sub(anchor, b.x));
            r.at = r.path.follow(local, r.at);
        }
    }

    fn gear_row(&self, a: &SolverBody, b: &SolverBody) -> Option<JointRow> {
        let x = [1.0, 0.0, 0.0];
        let turns = rotate(&a.q, rotate(&self.frame_a.q, x));
        let other = rotate(&b.q, rotate(&self.frame_b.q, x));
        let mut row = JointRow::turning(self.drift, turns);
        match self.kind {
            JointKind::Gear { ratio } => {
                row.arm_a = scale(turns, ratio);
                row.arm_b = scale(other, -1.0);
            }
            JointKind::Rack { radius } => {
                row.arm_a = scale(turns, radius);
                row.arm_b = [0.0; 3];
                row.linear_b = other;
            }
            _ => return None,
        }
        Some(row)
    }

    /// The rules of the joint at the present pose: 0 to 5 hold the axes, 6 to 11 drive them.
    ///
    /// `sides` fixes which end of a limited axis counts (bit set = the lower one), so that it
    /// stays the same while a solver iterates.
    pub(crate) fn rows(
        &self,
        a: &SolverBody,
        b: &SolverBody,
        sides: Option<u16>,
        moved: &Moves,
    ) -> [Option<JointRow>; 12] {
        let mut rows = [None; 12];
        if self.disabled {
            return rows;
        }
        let side = |k: usize| sides.map(|s| s >> k & 1 == 1);
        let v = self.view((a.x, &a.q), (b.x, &b.q));
        let (arm_a, arm_b) = (sub(v.pa, a.x), sub(v.pb, b.x));
        // A pull on both points along `n`, where B's point is `reach` away from its center.
        let pull = |error: f32, n: V3, reach: V3| JointRow {
            error,
            linear_a: n,
            linear_b: n,
            arm_a: cross(arm_a, n),
            arm_b: cross(reach, n),
            law: Law::Hard,
            range: ANY,
        };
        match &self.kind {
            JointKind::Axes {
                axes,
                cone,
                pose,
                rail,
            } => {
                let d = sub(v.pa, v.pb);
                // The axes turn with B, so B is held at the point of A.
                let reach = sub(v.pa, b.x);
                for k in 0..3 {
                    let row = pull(dot(v.axes[k], d), v.axes[k], reach);
                    let value = |r: JointRow| JointRow {
                        error: r.error + if k == 0 { v.along } else { 0.0 },
                        ..r
                    };
                    rows[k] = match axes[k].freedom {
                        Freedom::Free => None,
                        Freedom::Locked => Some(row),
                        Freedom::Limited(l) => {
                            Some(value(row).limited(l, axes[k].bumper, side(k), a, b))
                        }
                    };
                    rows[6 + k] = value(row).driven(axes[k].drive, a, b);
                }
                v.turning_rows(&mut rows, axes, *cone, *pose, &side, a, b);
                if let Some(rail) = rail {
                    // The frame turns as A moves along the path.
                    let bend = rotate(&b.q, rail.path.bend(v.along));
                    let turning = rows.iter_mut().enumerate().filter(|(k, _)| k % 6 > 2);
                    for row in turning.filter_map(|(_, row)| row.as_mut()) {
                        let along = scale(v.axes[0], -dot(row.arm_a, bend));
                        (row.linear_a, row.linear_b) = (along, along);
                        row.arm_a = add(row.arm_a, cross(arm_a, along));
                        row.arm_b = add(row.arm_b, cross(reach, along));
                    }
                }
            }
            JointKind::Distance { range, spring } => {
                let d = sub(v.pa, v.pb);
                let n = normalize_or(d, [0.0, 1.0, 0.0]);
                let row = pull(len(d), n, arm_b);
                rows[0] = Some(row.limited(*range, *spring, side(0), a, b));
            }
            JointKind::Pulley {
                over_a,
                over_b,
                ratio,
                length,
            } => {
                let (da, db) = (sub(v.pa, *over_a), sub(v.pb, *over_b));
                let up = [0.0, -1.0, 0.0];
                let (na, nb) = (normalize_or(da, up), normalize_or(db, up));
                rows[0] = Some(JointRow {
                    error: len(da) + ratio * len(db) - length,
                    linear_a: na,
                    linear_b: scale(nb, -ratio),
                    arm_a: cross(arm_a, na),
                    arm_b: scale(cross(arm_b, nb), -ratio),
                    law: Law::Hard,
                    range: [f32::NEG_INFINITY, 0.0],
                });
            }
            JointKind::Gear { .. } | JointKind::Rack { .. } => {
                rows[0] = self.gear_row(a, b).map(|r| JointRow {
                    error: r.error + r.way(*moved),
                    ..r
                });
            }
        }
        rows
    }

    pub(crate) fn warm_start(&self, a: &mut SolverBody, b: &mut SolverBody) {
        let rows = self.rows(a, b, None, &[[0.0; 3]; 4]);
        for (row, l) in rows.iter().zip(self.lambda) {
            if let (Some(row), true) = (row, l != 0.0) {
                row.apply(a, b, l);
            }
        }
    }

    /// One pass of the soft step solver.
    pub(crate) fn solve(
        &mut self,
        a: &mut SolverBody,
        b: &mut SolverBody,
        h: f32,
        soft: Option<Softness>,
    ) {
        if self.disabled || a.inv_mass == 0.0 && b.inv_mass == 0.0 {
            return;
        }
        let rows = self.rows(a, b, None, &[[0.0; 3]; 4]);
        let s = soft.unwrap_or(Softness::RIGID);
        for slot in (0..12).rev() {
            let Some(row) = &rows[slot] else {
                self.lambda[slot] = 0.0;
                continue;
            };
            let old = self.lambda[slot];
            let k = row.mobility(a, b);
            if row.law == Law::Hard && row.range == ANY || k <= 0.0 {
                continue;
            }
            // Room that is left before a limit acts.
            let room = if row.range[0] == 0.0 {
                row.error
            } else if row.range[1] == 0.0 {
                -row.error
            } else {
                0.0
            };
            let speed = row.speed(a, b);
            let change = match row.law {
                Law::Spring { .. } if room > 0.0 => -old,
                Law::Spring { .. } if soft.is_none() => continue,
                Law::Spring { stiffness, damping } => {
                    // Implicit Euler, which is stable for any stiffness.
                    let push = h * (damping + h * stiffness);
                    if push > 0.0 {
                        let gamma = 1.0 / push;
                        let bias = row.error * h * stiffness * gamma;
                        -(speed + bias + gamma * old) / (k + gamma)
                    } else {
                        -old
                    }
                }
                Law::Speed(target) => -(speed - target) / k,
                Law::Hard if room > 0.0 => -(speed + row.error / h) / k,
                Law::Hard => {
                    -(speed + s.bias_rate * row.error) * s.mass_scale / k - s.impulse_scale * old
                }
            };
            let new = (old + change).clamp(row.range[0] * h, row.range[1] * h);
            self.lambda[slot] = new;
            row.apply(a, b, new - old);
        }
        self.solve_locked(&rows, a, b, s);
    }

    /// Solves all locked axes together, as they depend strongly on each other.
    fn solve_locked(
        &mut self,
        rows: &[Option<JointRow>; 12],
        a: &mut SolverBody,
        b: &mut SolverBody,
        s: Softness,
    ) {
        let locked = |r: &&JointRow| r.law == Law::Hard && r.range == ANY;
        let mut m = [[0.0_f64; 6]; 6];
        let mut rhs = [0.0_f64; 6];
        for i in 0..6 {
            let Some(row) = rows[i].as_ref().filter(locked) else {
                m[i][i] = 1.0;
                continue;
            };
            let turned = [
                mat_vec(&a.inv_inertia, row.arm_a),
                mat_vec(&b.inv_inertia, row.arm_b),
            ];
            for j in 0..=i {
                if let Some(other) = rows[j].as_ref().filter(locked) {
                    let k = dot(row.linear_a, other.linear_a) * a.inv_mass
                        + dot(row.linear_b, other.linear_b) * b.inv_mass
                        + dot(turned[0], other.arm_a)
                        + dot(turned[1], other.arm_b);
                    m[i][j] = f64::from(k);
                }
            }
            rhs[i] = -f64::from(row.speed(a, b) + s.bias_rate * row.error);
        }
        let change = solve_spd6(&mut m, rhs);
        for i in 0..6 {
            if let Some(row) = rows[i].as_ref().filter(locked) {
                let old = self.lambda[i];
                let step = change[i] as f32 * s.mass_scale - s.impulse_scale * old;
                self.lambda[i] = old + step;
                row.apply(a, b, step);
            }
        }
    }

    /// Notes the load of the substep and breaks the joint if that is too much.
    pub(crate) fn finish_substep(&mut self, a: &SolverBody, b: &SolverBody, h: f32) {
        if self.disabled {
            return;
        }
        let rows = self.rows(a, b, None, &[[0.0; 3]; 4]);
        self.load = [[0.0; 3]; 2];
        let lever = rotate(&a.q, self.frame_a.at);
        for (row, l) in rows.iter().zip(self.lambda) {
            let Some(row) = row else { continue };
            self.load[0] = mul_add(self.load[0], row.linear_a, l / h);
            let turn = sub(row.arm_a, cross(lever, row.linear_a));
            self.load[1] = mul_add(self.load[1], turn, l / h);
        }
        let [force, torque] = self.load.map(len);
        if force > self.strength[0] || torque > self.strength[1] {
            self.disabled = true;
            self.lambda = [0.0; 12];
        }
    }
}

impl JointRow {
    fn way(&self, [xa, ta, xb, tb]: Moves) -> f32 {
        dot(self.linear_a, xa) + dot(self.arm_a, ta) - dot(self.linear_b, xb) - dot(self.arm_b, tb)
    }
}

impl View {
    /// Direction of A's main axis in B's frame.
    fn pointing(&self) -> V3 {
        let x = rotate(&self.qa, [1.0, 0.0, 0.0]);
        self.axes.map(|u| dot(u, x))
    }

    /// The twist, and the swing about y and z.
    fn angles(&self) -> (f32, [f32; 2]) {
        let relative = quat_mul(&conjugate(&self.qb), &self.qa);
        let twist = wrap_angle(2.0 * relative[1].atan2(relative[0]));
        let [x, y, z] = self.pointing();
        (twist, [(-z).atan2(x), y.atan2(x)])
    }

    fn world(&self, [x, y, z]: V3) -> V3 {
        let p = mul_add(scale(self.axes[0], x), self.axes[1], y);
        mul_add(p, self.axes[2], z)
    }

    #[allow(clippy::too_many_arguments)]
    fn turning_rows(
        &self,
        rows: &mut [Option<JointRow>; 12],
        axes: &[Axis; 6],
        cone: Option<[f32; 2]>,
        pose: Option<PoseDrive>,
        side: &impl Fn(usize) -> Option<bool>,
        a: &SolverBody,
        b: &SolverBody,
    ) {
        let is_locked = |k: usize| axes[k].freedom == Freedom::Locked;
        let d = self.pointing();
        let (twist, [about_y, about_z]) = self.angles();
        let xa = self.world(d);
        // Turning about these axes changes the angles at a rate of exactly one.
        let half = add(xa, self.axes[0]);
        let twist_axis = scale(half, 1.0 / (1.0 + d[0]).max(0.05));
        let (sy, sz) = (
            (d[0] * d[0] + d[2] * d[2]).max(1e-3),
            (d[0] * d[0] + d[1] * d[1]).max(1e-3),
        );
        let y_axis = self.world([-d[1] * d[0] / sy, 1.0, -d[1] * d[2] / sy]);
        let z_axis = self.world([-d[2] * d[0] / sz, -d[2] * d[1] / sz, 1.0]);
        let measured = [
            JointRow::turning(twist, twist_axis),
            JointRow::turning(about_y, y_axis),
            JointRow::turning(about_z, z_axis),
        ];

        let all_locked = cone.is_none() && (3..6).all(is_locked);
        let error = if all_locked {
            rotation_vector(&quat_mul(&self.qa, &conjugate(&self.qb)))
        } else {
            cross(self.axes[0], xa)
        };
        for k in 0..3 {
            let straight = JointRow::turning(dot(error, self.axes[k]), self.axes[k]);
            rows[3 + k] = match axes[3 + k].freedom {
                _ if all_locked => Some(straight),
                Freedom::Locked if k > 0 && is_locked(4) && is_locked(5) => Some(straight),
                Freedom::Locked => Some(measured[k]),
                Freedom::Free => None,
                Freedom::Limited(l) => {
                    Some(measured[k].limited(l, axes[3 + k].bumper, side(3 + k), a, b))
                }
            };
            rows[9 + k] = measured[k].driven(axes[3 + k].drive, a, b);
        }
        if let Some([about_y, about_z]) = cone {
            let out = d[1].hypot(d[2]);
            rows[4] = None;
            rows[5] = None;
            if out > 1e-6 {
                // Swinging about z moves the axis along y.
                let wide = 1.0 / (d[1] / (out * about_z)).hypot(d[2] / (out * about_y));
                let axis = normalize_or(cross(self.axes[0], xa), self.axes[1]);
                let row = JointRow::turning(out.atan2(d[0]), axis);
                rows[4] = Some(row.limited([f32::NEG_INFINITY, wide], None, Some(false), a, b));
            }
        }
        if let Some(p) = pose {
            let goal = quat_mul(&self.qb, &p.target);
            let error = rotation_vector(&quat_mul(&self.qa, &conjugate(&goal)));
            for k in 0..3 {
                let row = JointRow::turning(dot(error, self.axes[k]), self.axes[k]);
                let mut row = row.sprung(p.spring, a, b);
                row.range = [-p.max, p.max];
                rows[9 + k] = Some(row);
            }
        }
    }
}

/// Quaternion of a frame with these unit axes.
pub(crate) fn axes_to_quat([x, y, z]: [V3; 3]) -> Quat {
    let trace = x[0] + y[1] + z[2];
    let q = if trace > 0.0 {
        [1.0 + trace, y[2] - z[1], z[0] - x[2], x[1] - y[0]]
    } else if x[0] > y[1] && x[0] > z[2] {
        [
            y[2] - z[1],
            1.0 + x[0] - y[1] - z[2],
            y[0] + x[1],
            z[0] + x[2],
        ]
    } else if y[1] > z[2] {
        [
            z[0] - x[2],
            y[0] + x[1],
            1.0 + y[1] - x[0] - z[2],
            z[1] + y[2],
        ]
    } else {
        [
            x[1] - y[0],
            z[0] + x[2],
            z[1] + y[2],
            1.0 + z[2] - x[0] - y[1],
        ]
    };
    quat_normalize(&q)
}
