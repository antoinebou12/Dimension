//! Constraints between two rigid bodies: ball joint, hinge, spring, motor and contact.
//!
//! These types only describe a constraint and remember its impulse from the previous step. The
//! solving happens in `rigid_solver` (soft-step) and `position_solver` (XPBD and AVBD).
//!
//! All multipliers (`lambda_accum`) are **impulses** (N·s) per substep. Dividing by the substep
//! length gives the force the constraint applies.

use crate::body::{CollisionShape, RigidBody};
use crate::math_util::{V3, cross, dot, mul_add, normalize_or, rotate_inv, scale};
use collision::Manifold;

fn unit_axis(axis: V3) -> V3 {
    normalize_or(axis, [0.0, 1.0, 0.0])
}

/// Ball joint: keeps one point of body A on one point of body B.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PositionalConstraint {
    /// Index of body A in `PhysicsState::rigid_bodies`.
    pub body_a: usize,
    /// Index of body B in `PhysicsState::rigid_bodies`.
    pub body_b: usize,
    /// Attachment point in body A's local frame.
    pub r_a: [f32; 3],
    /// Attachment point in body B's local frame.
    pub r_b: [f32; 3],
    /// Compliance in m/N, the inverse of a spring stiffness (0 = rigid).
    pub compliance: f32,
    /// Accumulated impulse on body A (world axes).
    #[cfg_attr(feature = "serde", serde(skip))]
    pub lambda_accum: [f32; 3],
    /// AVBD stiffness reached so far.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: [f32; 3],
}

impl PositionalConstraint {
    /// Creates a ball-joint constraint between two bodies.
    #[must_use]
    pub fn new(
        body_a: usize,
        body_b: usize,
        r_a: [f32; 3],
        r_b: [f32; 3],
        compliance: f32,
    ) -> Self {
        Self {
            body_a,
            body_b,
            r_a,
            r_b,
            compliance,
            lambda_accum: [0.0; 3],
            penalty: [0.0; 3],
        }
    }

    /// Forgets the accumulated impulse.
    pub fn reset_lambda(&mut self) {
        self.lambda_accum = [0.0; 3];
        self.penalty = [0.0; 3];
    }
}

/// Hinge: a ball joint that also keeps one axis of both bodies aligned.
///
/// The bodies turn freely about the axis. [`with_limits`](Self::with_limits) restricts the angle
/// and [`locked`](Self::locked) fixes it, which makes a weld. The angle is that of body A
/// relative to body B, measured from the pose in which the joint is first solved.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RevoluteConstraint {
    /// Index of body A.
    pub body_a: usize,
    /// Index of body B.
    pub body_b: usize,
    /// Attachment point in body A's local frame.
    pub r_a: [f32; 3],
    /// Attachment point in body B's local frame.
    pub r_b: [f32; 3],
    /// Hinge axis in body A's local frame (unit vector).
    pub axis: [f32; 3],
    /// Angle (radians) that a [`locked`](Self::locked) hinge holds.
    pub rest_angle: f32,
    /// Allowed angle range (radians), or `None` to turn freely.
    pub limits: Option<[f32; 2]>,
    /// Compliance of the attachment point in m/N (0 = rigid).
    pub compliance: f32,
    /// The joint breaks when its force (N) or torque (N·m) exceeds this.
    pub fracture: Option<f32>,
    /// Orientation of body A relative to body B at angle zero. Captured on first use.
    pub reference: Option<[f32; 4]>,
    /// Accumulated impulses: `[x, y, z, swing 1, swing 2, angle]`.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub lambda_accum: [f32; 6],
    /// AVBD stiffness reached so far.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: [f32; 6],
    /// Whether the joint is switched off, for example because it broke.
    pub disabled: bool,
}

impl RevoluteConstraint {
    /// Creates a free hinge.
    #[must_use]
    pub fn new(
        body_a: usize,
        body_b: usize,
        r_a: [f32; 3],
        r_b: [f32; 3],
        axis: [f32; 3],
        rest_angle: f32,
        compliance: f32,
    ) -> Self {
        Self {
            body_a,
            body_b,
            r_a,
            r_b,
            axis: unit_axis(axis),
            rest_angle,
            limits: None,
            compliance,
            fracture: None,
            reference: None,
            lambda_accum: [0.0; 6],
            penalty: [0.0; 6],
            disabled: false,
        }
    }

    /// Restricts the angle to `[lower, upper]` radians, within ±π.
    #[must_use]
    pub fn with_limits(mut self, lower: f32, upper: f32) -> Self {
        self.limits = Some([lower, upper]);
        self
    }

    /// Holds the angle at `rest_angle`, so the two bodies move as one.
    #[must_use]
    pub fn locked(self) -> Self {
        let angle = self.rest_angle;
        self.with_limits(angle, angle)
    }

    /// Makes the joint break above the given force (N) or torque (N·m).
    #[must_use]
    pub fn with_fracture(mut self, threshold: f32) -> Self {
        self.fracture = Some(threshold);
        self
    }

    /// Forgets the accumulated impulses.
    pub fn reset_lambda(&mut self) {
        self.lambda_accum = [0.0; 6];
    }
}

/// Spring that pulls two attachment points toward a rest distance.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RigidSpringConstraint {
    /// Index of body A.
    pub body_a: usize,
    /// Index of body B.
    pub body_b: usize,
    /// Attachment point in body A's local frame.
    pub r_a: [f32; 3],
    /// Attachment point in body B's local frame.
    pub r_b: [f32; 3],
    /// Rest length. A negative value is replaced by the distance on first use.
    pub rest_length: f32,
    /// Compliance in m/N, the inverse of the stiffness (0 = rigid rod).
    pub compliance: f32,
    /// Damping in N·s/m. Ignored by a rigid rod.
    pub damping: f32,
    /// Accumulated impulse along the spring; negative when it pulls.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub lambda_accum: f32,
    /// AVBD stiffness reached so far.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: f32,
}

impl RigidSpringConstraint {
    /// Creates a spring. If `rest_length < 0`, uses the distance at the first step.
    #[must_use]
    pub fn new(
        body_a: usize,
        body_b: usize,
        r_a: [f32; 3],
        r_b: [f32; 3],
        compliance: f32,
        rest_length: f32,
    ) -> Self {
        Self {
            body_a,
            body_b,
            r_a,
            r_b,
            rest_length,
            compliance,
            damping: 0.0,
            lambda_accum: 0.0,
            penalty: 0.0,
        }
    }

    /// Sets the damping in N·s/m.
    #[must_use]
    pub fn with_damping(mut self, damping: f32) -> Self {
        self.damping = damping;
        self
    }

    /// Forgets the accumulated impulse.
    pub fn reset_lambda(&mut self) {
        self.lambda_accum = 0.0;
    }
}

/// Motor: drives the relative spin of two bodies about an axis to a target speed.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RigidMotorConstraint {
    /// Index of body A.
    pub body_a: usize,
    /// Index of body B.
    pub body_b: usize,
    /// Motor axis in body A's local frame (unit vector).
    pub axis: [f32; 3],
    /// Target angular speed (rad/s) of body A relative to body B.
    pub target_speed: f32,
    /// Largest torque (N·m) the motor can apply.
    pub max_torque: f32,
    /// Accumulated angular impulse.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub lambda_accum: f32,
    /// AVBD stiffness reached so far.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: f32,
}

impl RigidMotorConstraint {
    /// Creates a motor. Pair it with a [`RevoluteConstraint`] to drive a hinge.
    #[must_use]
    pub fn new(
        body_a: usize,
        body_b: usize,
        axis: [f32; 3],
        target_speed: f32,
        max_torque: f32,
    ) -> Self {
        Self {
            body_a,
            body_b,
            axis: unit_axis(axis),
            target_speed,
            max_torque,
            lambda_accum: 0.0,
            penalty: 0.0,
        }
    }

    /// Forgets the accumulated impulse.
    pub fn reset_lambda(&mut self) {
        self.lambda_accum = 0.0;
    }
}

/// One contact point between two rigid bodies, with Coulomb friction.
///
/// The normal points **from B toward A**: a positive impulse pushes A along `normal` and B the
/// other way. The gap is `normal · (point on A − point on B)`, measured again in every substep.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RigidContactConstraint {
    /// Index of body A.
    pub body_a: usize,
    /// Index of body B.
    pub body_b: usize,
    /// Contact point on the surface of A, in A's local frame.
    pub r_a: [f32; 3],
    /// Contact point on the surface of B, in B's local frame.
    pub r_b: [f32; 3],
    /// Contact normal (from B toward A, world space).
    pub normal: [f32; 3],
    /// First tangent direction (world space, orthonormal with normal and tangent2).
    pub tangent1: [f32; 3],
    /// Second tangent direction (world space).
    pub tangent2: [f32; 3],
    /// Penetration depth when the contact was created (positive = overlapping).
    pub depth: f32,
    /// Rounding radius of A at the contact: the sphere or capsule radius, 0 for flat shapes.
    ///
    /// A ball that spins keeps touching with its lowest point, so this part of the arm must not
    /// turn with the body.
    pub round_a: f32,
    /// Rounding radius of B at the contact.
    pub round_b: f32,
    /// Accumulated impulses: `[normal, tangent1, tangent2]`.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub lambda_accum: [f32; 3],
    /// AVBD stiffness reached so far.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) penalty: [f32; 3],
    /// Slip along the tangents that static friction still has to undo.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) slip: [f32; 2],
    /// Normal impulse one substep before `lambda_accum`.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) steady: f32,
    /// Impulses of all substeps of the last step together, in the order of `lambda_accum`.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub(crate) total: [f32; 3],
}

/// Build two orthonormal tangent directions from a unit contact normal.
#[must_use]
pub fn tangents_from_normal(normal: &[f32; 3]) -> ([f32; 3], [f32; 3]) {
    let reference = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let t1 = normalize_or(cross(*normal, reference), [0.0, 0.0, 1.0]);
    (t1, cross(*normal, t1))
}

/// Radius of the shape at the local surface point `p` with the outward normal `n`.
fn rounding(shape: &CollisionShape, p: V3, n: V3) -> f32 {
    match *shape {
        CollisionShape::Sphere { radius } | CollisionShape::Capsule { radius, .. } => radius,
        // The caps are round too.
        CollisionShape::TaperedCapsule { bottom, top, .. } => {
            let side = n[0].hypot(n[2]);
            if side > 0.2 {
                (p[0].hypot(p[2]) / side).clamp(bottom.min(top), bottom.max(top))
            } else if n[1] > 0.0 {
                top
            } else {
                bottom
            }
        }
        // A cylinder rolls on its side and stands flat on its ends.
        CollisionShape::Cylinder { .. } => {
            let side = n[0].hypot(n[2]);
            if side > 0.5 { p[0].hypot(p[2]) } else { 0.0 }
        }
        CollisionShape::Box { .. }
        | CollisionShape::Polyhedron(_)
        | CollisionShape::Compound(_)
        | CollisionShape::Group(_)
        | CollisionShape::Mesh(_)
        | CollisionShape::HalfSpace
        | CollisionShape::HeightField(_) => 0.0,
    }
}

impl RigidContactConstraint {
    /// Creates a contact constraint with tangents derived from the normal (B toward A).
    #[must_use]
    pub fn new(
        body_a: usize,
        body_b: usize,
        r_a: [f32; 3],
        r_b: [f32; 3],
        normal: [f32; 3],
        depth: f32,
    ) -> Self {
        let (tangent1, tangent2) = tangents_from_normal(&normal);
        Self {
            body_a,
            body_b,
            r_a,
            r_b,
            normal,
            tangent1,
            tangent2,
            depth,
            round_a: 0.0,
            round_b: 0.0,
            lambda_accum: [0.0; 3],
            penalty: [0.0; 3],
            slip: [0.0; 2],
            steady: 0.0,
            total: [0.0; 3],
        }
    }

    /// Turns every point of a collision [`Manifold`] (normal A toward B) into a constraint.
    pub fn from_manifold<'a>(
        (index_a, a): (usize, &'a RigidBody),
        (index_b, b): (usize, &'a RigidBody),
        manifold: &'a Manifold,
    ) -> impl Iterator<Item = Self> + 'a {
        let normal = scale(manifold.normal, -1.0);
        let out_a = rotate_inv(&a.q, manifold.normal);
        let out_b = rotate_inv(&b.q, normal);
        manifold.points().iter().map(move |p| {
            let (r_a, r_b) = (a.to_local(p.on_a), b.to_local(p.on_b));
            Self {
                round_a: rounding(&a.shape, r_a, out_a),
                round_b: rounding(&b.shape, r_b, out_b),
                ..Self::new(index_a, index_b, r_a, r_b, normal, -p.separation)
            }
        })
    }

    /// Total accumulated impulse on body A as a world-space vector.
    #[must_use]
    pub fn impulse(&self) -> [f32; 3] {
        self.in_world(self.lambda_accum)
    }

    /// Impulse on body A over the whole last step as a world-space vector.
    ///
    /// A hit is over after a few substeps, so [`Self::impulse`] no longer shows it.
    #[must_use]
    pub fn step_impulse(&self) -> [f32; 3] {
        self.in_world(self.total)
    }

    fn in_world(&self, [n, t1, t2]: [f32; 3]) -> [f32; 3] {
        let p = mul_add(scale(self.normal, n), self.tangent1, t1);
        mul_add(p, self.tangent2, t2)
    }

    /// Takes over the impulse of `old`, the same contact one step earlier.
    ///
    /// Does nothing when the normal has turned by more than 18°: a box that tips onto another
    /// face would otherwise get a kick from a force that no longer fits.
    pub(crate) fn warm_start_from(&mut self, old: &Self) {
        if dot(self.normal, old.normal) < 0.95 {
            return;
        }
        let [_, t1, t2] = old.lambda_accum;
        let friction = mul_add(scale(old.tangent1, t1), old.tangent2, t2);
        self.lambda_accum = [
            old.lambda_accum[0],
            dot(friction, self.tangent1),
            dot(friction, self.tangent2),
        ];
        self.penalty = old.penalty;
        self.steady = old.steady;
        let slip = mul_add(scale(old.tangent1, old.slip[0]), old.tangent2, old.slip[1]);
        self.slip = [dot(slip, self.tangent1), dot(slip, self.tangent2)];
    }
}
