//! Soft-step impulse solver for rigid bodies ("TGS Soft").
//!
//! The step is cut into small substeps. Each substep
//!
//! 1. applies gravity to the velocities,
//! 2. **warm starts**: applies the impulses found in the previous substep again,
//! 3. **solves** joints and contacts one after the other (projected Gauss–Seidel). A contact that
//!    overlaps asks for a little separating velocity, through a damped spring that is as stiff as
//!    the substep allows,
//! 4. moves the bodies,
//! 5. **relaxes**: solves again without that push-out velocity, so it does not turn into energy.
//!
//! Bounces are applied once at the end of the step. The scheme follows Erin Catto's *Solver2D*
//! study and Box2D v3; the idea of many small substeps instead of many iterations is from Macklin
//! et al., *Small Steps in Physics Simulation* (2019).

use crate::body::RigidBody;
use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
use crate::joint::Joint;
use crate::joint_system::JointSystem;
use crate::math_util::{
    Mat3, Quat, V3, add, add_point_mobility, any_perpendicular, clamp_length2, conjugate, cross,
    dot, len, len_sq, mat_vec, mul_add, neg, rotate, rotate_inv, rotate_tensor, scale, solve3, sub,
    turn,
};
use crate::position_solver::PositionSolver;
use crate::state::{PhysicsConfig, RigidBilateralSolver, SolverKind};
use mathlib::math3d::quat_mul;

/// Contacts that approach slower than this (m/s) do not bounce. Otherwise resting bodies would
/// hop on the velocity that gravity adds in every step.
const BOUNCE_THRESHOLD: f32 = 0.5;
/// Overlapping bodies separate no faster than this (m/s).
pub(crate) const MAX_PUSH_SPEED: f32 = 3.0;
/// Stiffness of contacts as a frequency (Hz); limited to a quarter of the substep rate.
pub(crate) const CONTACT_HERTZ: f32 = 60.0;
pub(crate) const CONTACT_DAMPING_RATIO: f32 = 10.0;
/// Stiffness of rigid joints as a frequency (Hz); limited like contacts.
const JOINT_HERTZ: f32 = 60.0;
const JOINT_DAMPING_RATIO: f32 = 2.0;

/// All constraints between rigid bodies.
pub(crate) struct RigidConstraints<'a> {
    pub balls: &'a mut [PositionalConstraint],
    pub hinges: &'a mut [RevoluteConstraint],
    pub springs: &'a mut [RigidSpringConstraint],
    pub motors: &'a mut [RigidMotorConstraint],
    pub joints: &'a mut [Joint],
    pub contacts: &'a mut [RigidContactConstraint],
}

/// The part of a rigid body that the solver touches, packed for the inner loop.
///
/// Fixed and sleeping bodies get zero inverse mass and inertia, so impulses leave them alone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SolverBody {
    pub x: V3,
    pub q: Quat,
    pub v: V3,
    pub w: V3,
    pub inv_mass: f32,
    /// World-space inverse inertia, refreshed in every substep.
    pub inv_inertia: Mat3,
    pub gravity_scale: f32,
    pub damping: [f32; 2],
    /// Acceleration by the force on the body, and its torque.
    pub load: [V3; 2],
}

impl SolverBody {
    fn new(b: &RigidBody) -> Self {
        let moves = !b.is_kinematic() && !b.sleeping;
        Self {
            x: b.x,
            q: b.q,
            v: if b.sleeping { [0.0; 3] } else { b.v },
            w: if b.sleeping { [0.0; 3] } else { b.omega },
            inv_mass: if moves { b.inv_mass } else { 0.0 },
            inv_inertia: if moves {
                b.inv_inertia_world()
            } else {
                [0.0; 9]
            },
            gravity_scale: b.gravity_scale,
            damping: b.damping,
            load: [scale(b.force, b.inv_mass), b.torque],
        }
    }

    #[inline]
    pub fn velocity_at(&self, r: V3) -> V3 {
        add(self.v, cross(self.w, r))
    }

    /// Applies the impulse `p * sign` at the offset `r` from the center of mass.
    #[inline]
    pub fn push(&mut self, p: V3, r: V3, sign: f32) {
        self.v = mul_add(self.v, p, sign * self.inv_mass);
        self.w = mul_add(self.w, mat_vec(&self.inv_inertia, cross(r, p)), sign);
    }

    #[inline]
    pub fn twist(&mut self, p: V3, sign: f32) {
        self.w = mul_add(self.w, mat_vec(&self.inv_inertia, p), sign);
    }

    /// Inverse mass felt by a push along the unit vector `n` at the offset `r`.
    #[inline]
    pub fn mobility(&self, r: V3, n: V3) -> f32 {
        let arm = cross(r, n);
        self.inv_mass + dot(arm, mat_vec(&self.inv_inertia, arm))
    }
}

/// Velocity bias and scaling that make a rigid constraint behave like a stiff damped spring.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Softness {
    /// Share of the position error removed per second.
    pub bias_rate: f32,
    pub mass_scale: f32,
    pub impulse_scale: f32,
}

impl Softness {
    /// Constraint with no position correction at all.
    pub const RIGID: Self = Self {
        bias_rate: 0.0,
        mass_scale: 1.0,
        impulse_scale: 0.0,
    };

    pub fn new(hertz: f32, damping_ratio: f32, h: f32) -> Self {
        // Faster than a quarter of the substep rate, the substeps could not follow the spring.
        let omega = std::f32::consts::TAU * hertz.min(0.25 / h);
        let a1 = 2.0 * damping_ratio + h * omega;
        let a2 = h * omega * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self {
            bias_rate: omega / a1,
            mass_scale: a2 * a3,
            impulse_scale: a3,
        }
    }
}

/// Bodies `a` and `b` of a constraint, mutably. `None` when both are the same body.
#[inline]
pub(crate) fn pair(bodies: &mut [SolverBody], a: usize, b: usize) -> Option<[&mut SolverBody; 2]> {
    bodies.get_disjoint_mut([a, b]).ok()
}

/// A contact, prepared once per step.
#[derive(Clone, Debug)]
pub(crate) struct ContactRow {
    pub a: usize,
    pub b: usize,
    pub normal: V3,
    pub tangents: [V3; 2],
    /// Offsets of the contact point from the centers of mass, fixed during the step.
    pub arm_a: V3,
    pub arm_b: V3,
    /// Local points that carry the rounding radius (the center of a ball, for example).
    core_a: V3,
    core_b: V3,
    round: f32,
    normal_mass: f32,
    tangent_mass: [f32; 2],
    pub friction: f32,
    pub restitution: f32,
    /// Largest rolling-resistance impulse per unit of normal impulse, in meters.
    rolling: f32,
    rolling_mass: f32,
    /// One side cannot move, so the contact may be stiffer.
    against_fixed: bool,
    pub lambda: V3,
    /// Sum of `lambda` over the substeps.
    total: V3,
    pub rolling_lambda: V3,
    /// Normal velocity at the start of the step (negative = approaching).
    approach: f32,
    pub peak_lambda: f32,
    /// AVBD stiffness of each row.
    pub penalty: V3,
    /// Slip that static friction has not undone yet (position-based solvers).
    pub slip: [f32; 2],
    /// Normal impulse one substep before `lambda` (AVBD).
    pub steady: f32,
}

fn invert(x: f32) -> f32 {
    if x > 0.0 { 1.0 / x } else { 0.0 }
}

impl ContactRow {
    fn new(
        c: &RigidContactConstraint,
        solver_bodies: &[SolverBody],
        bodies: &[RigidBody],
        config: &PhysicsConfig,
        warm: f32,
    ) -> Self {
        let (a, b) = (&solver_bodies[c.body_a], &solver_bodies[c.body_b]);
        let (arm_a, arm_b) = (rotate(&a.q, c.r_a), rotate(&b.q, c.r_b));
        let mass = |n: V3| invert(a.mobility(arm_a, n) + b.mobility(arm_b, n));
        let (ma, mb) = (&bodies[c.body_a], &bodies[c.body_b]);
        let spin = |s: &SolverBody| (s.inv_inertia[0] + s.inv_inertia[4] + s.inv_inertia[8]) / 3.0;
        Self {
            a: c.body_a,
            b: c.body_b,
            normal: c.normal,
            tangents: [c.tangent1, c.tangent2],
            arm_a,
            arm_b,
            core_a: rotate_inv(&a.q, mul_add(arm_a, c.normal, c.round_a)),
            core_b: rotate_inv(&b.q, mul_add(arm_b, c.normal, -c.round_b)),
            round: c.round_a + c.round_b,
            normal_mass: mass(c.normal),
            tangent_mass: [mass(c.tangent1), mass(c.tangent2)],
            friction: config.contact_friction * (ma.friction * mb.friction).max(0.0).sqrt(),
            restitution: config
                .contact_restitution
                .max(ma.restitution)
                .max(mb.restitution),
            rolling: config.contact_rolling_friction
                * (ma.rolling_friction * mb.rolling_friction).max(0.0).sqrt()
                * c.round_a.max(c.round_b),
            rolling_mass: invert(spin(a) + spin(b)),
            against_fixed: a.inv_mass == 0.0 || b.inv_mass == 0.0,
            lambda: scale(c.lambda_accum, warm),
            total: [0.0; 3],
            rolling_lambda: [0.0; 3],
            approach: dot(c.normal, sub(a.velocity_at(arm_a), b.velocity_at(arm_b))),
            peak_lambda: 0.0,
            penalty: c.penalty,
            slip: c.slip,
            steady: c.steady * warm,
        }
    }

    /// Computes anew how hard the bodies are to move at this contact.
    ///
    /// That changes as uneven bodies turn. A splinter turns so far within one step that a push
    /// with the old value can throw it away.
    fn refresh_mass(&mut self, bodies: &[SolverBody]) {
        let (a, b) = (&bodies[self.a], &bodies[self.b]);
        let [t, u] = self.tangents;
        let [normal, tangents @ ..] = [self.normal, t, u]
            .map(|n| invert(a.mobility(self.arm_a, n) + b.mobility(self.arm_b, n)));
        self.normal_mass = normal;
        self.tangent_mass = tangents;
    }

    /// Both bodies are fixed or asleep, so there is nothing to solve.
    pub fn is_idle(&self) -> bool {
        self.normal_mass == 0.0
    }

    fn warm_start(&self, bodies: &mut [SolverBody]) {
        let Some([a, b]) = pair(bodies, self.a, self.b) else {
            return;
        };
        let p = scale(self.normal, self.lambda[0]);
        let p = mul_add(p, self.tangents[0], self.lambda[1]);
        let p = mul_add(p, self.tangents[1], self.lambda[2]);
        a.push(p, self.arm_a, 1.0);
        b.push(p, self.arm_b, -1.0);
        a.twist(self.rolling_lambda, 1.0);
        b.twist(self.rolling_lambda, -1.0);
    }

    /// Current gap along the normal (negative = overlapping).
    pub fn separation(&self, a: &SolverBody, b: &SolverBody) -> f32 {
        let pa = add(a.x, rotate(&a.q, self.core_a));
        let pb = add(b.x, rotate(&b.q, self.core_b));
        dot(self.normal, sub(pa, pb)) - self.round
    }

    fn solve(&mut self, bodies: &mut [SolverBody], h: f32, soft: Option<Softness>, max_push: f32) {
        let Some([a, b]) = pair(bodies, self.a, self.b) else {
            return;
        };

        // Friction first, non-penetration last: the last one solved is satisfied best.
        self.solve_rolling(a, b);
        let slip = sub(a.velocity_at(self.arm_a), b.velocity_at(self.arm_b));
        let old = [self.lambda[1], self.lambda[2]];
        let wanted = [0, 1].map(|i| old[i] - self.tangent_mass[i] * dot(slip, self.tangents[i]));
        let new = clamp_length2(wanted, self.friction * self.lambda[0]);
        [self.lambda[1], self.lambda[2]] = new;
        let p = scale(self.tangents[0], new[0] - old[0]);
        let p = mul_add(p, self.tangents[1], new[1] - old[1]);
        a.push(p, self.arm_a, 1.0);
        b.push(p, self.arm_b, -1.0);

        let gap = self.separation(a, b);
        let (bias, soft) = if gap > 0.0 {
            // Speculative: allow exactly the speed that closes the gap in this substep.
            (gap / h, Softness::RIGID)
        } else if let Some(soft) = soft {
            ((soft.bias_rate * gap).max(-max_push), soft)
        } else {
            (0.0, Softness::RIGID)
        };
        let speed = dot(
            self.normal,
            sub(a.velocity_at(self.arm_a), b.velocity_at(self.arm_b)),
        );
        let old = self.lambda[0];
        let change =
            -self.normal_mass * soft.mass_scale * (speed + bias) - soft.impulse_scale * old;
        self.lambda[0] = (old + change).max(0.0);
        self.peak_lambda = self.peak_lambda.max(self.lambda[0]);
        let p = scale(self.normal, self.lambda[0] - old);
        a.push(p, self.arm_a, 1.0);
        b.push(p, self.arm_b, -1.0);
    }

    fn solve_rolling(&mut self, a: &mut SolverBody, b: &mut SolverBody) {
        if self.rolling > 0.0 {
            let old = self.rolling_lambda;
            let wanted = mul_add(old, sub(a.w, b.w), -self.rolling_mass);
            self.rolling_lambda = clamp_length(wanted, self.rolling * self.lambda[0]);
            let change = sub(self.rolling_lambda, old);
            a.twist(change, 1.0);
            b.twist(change, -1.0);
        }
    }

    /// Makes the speeds fit to the contact after the positions have been solved.
    ///
    /// The force of the contact is where this starts, and it can only shrink to zero. So bodies
    /// that press on each other stop moving apart, and nothing gets pulled. The force itself
    /// belongs to the positions and stays as it was.
    pub fn settle(&mut self, bodies: &mut [SolverBody], h: f32) {
        let force = self.lambda;
        self.solve(bodies, h, None, MAX_PUSH_SPEED);
        self.lambda = force;
    }

    /// Rolling resistance as a separate velocity pass, for the position-based solvers.
    pub fn resist_rolling(&mut self, bodies: &mut [SolverBody]) {
        if let Some([a, b]) = pair(bodies, self.a, self.b) {
            self.solve_rolling(a, b);
        }
    }

    /// Takes away the separating speed of a contact that still pushes.
    ///
    /// Two bodies that press on each other are not flying apart. In the position-based solvers
    /// such a speed only comes from removing an overlap or from stopping the iterations early.
    pub fn remove_push_velocity(&self, bodies: &mut [SolverBody]) {
        let Some([a, b]) = pair(bodies, self.a, self.b) else {
            return;
        };
        let relative = sub(a.velocity_at(self.arm_a), b.velocity_at(self.arm_b));
        let speed = dot(self.normal, relative);
        if self.lambda[0] > 0.0 && speed > 0.0 {
            let p = scale(self.normal, -self.normal_mass * speed);
            a.push(p, self.arm_a, 1.0);
            b.push(p, self.arm_b, -1.0);
        }
    }

    fn bounce(&mut self, bodies: &mut [SolverBody]) {
        if self.restitution == 0.0 || self.approach > -BOUNCE_THRESHOLD || self.peak_lambda == 0.0 {
            return;
        }
        let Some([a, b]) = pair(bodies, self.a, self.b) else {
            return;
        };
        let speed = dot(
            self.normal,
            sub(a.velocity_at(self.arm_a), b.velocity_at(self.arm_b)),
        );
        let old = self.lambda[0];
        let change = -self.normal_mass * (speed + self.restitution * self.approach);
        self.lambda[0] = (old + change).max(0.0);
        let p = scale(self.normal, self.lambda[0] - old);
        a.push(p, self.arm_a, 1.0);
        b.push(p, self.arm_b, -1.0);
    }
}

fn clamp_length(v: V3, max: f32) -> V3 {
    let size = len(v);
    if size > max { scale(v, max / size) } else { v }
}

/// Solves one angular row about the unit `axis` and returns the new accumulated impulse.
///
/// `error` is the angle to remove; `range` limits the accumulated impulse.
fn solve_angular_row(
    a: &mut SolverBody,
    b: &mut SolverBody,
    axis: V3,
    bias: f32,
    soft: Softness,
    lambda: f32,
    range: [f32; 2],
) -> f32 {
    let compliance = add(mat_vec(&a.inv_inertia, axis), mat_vec(&b.inv_inertia, axis));
    let mass = invert(dot(axis, compliance));
    let speed = dot(axis, sub(a.w, b.w));
    let wanted = lambda - mass * soft.mass_scale * (speed + bias) - soft.impulse_scale * lambda;
    let new = wanted.clamp(range[0], range[1]);
    let p = scale(axis, new - lambda);
    a.twist(p, 1.0);
    b.twist(p, -1.0);
    new
}

/// Point-to-point part shared by the ball joint and the hinge.
struct PointJoint {
    r_a: V3,
    r_b: V3,
    compliance: f32,
}

impl PointJoint {
    fn warm_start(&self, a: &mut SolverBody, b: &mut SolverBody, lambda: V3) {
        a.push(lambda, rotate(&a.q, self.r_a), 1.0);
        b.push(lambda, rotate(&b.q, self.r_b), -1.0);
    }

    fn solve(
        &self,
        a: &mut SolverBody,
        b: &mut SolverBody,
        lambda: &mut V3,
        h: f32,
        soft: Option<Softness>,
    ) {
        if self.compliance > 0.0 && soft.is_none() {
            return; // A spring has no push-out velocity to remove.
        }
        let (arm_a, arm_b) = (rotate(&a.q, self.r_a), rotate(&b.q, self.r_b));
        let error = sub(add(a.x, arm_a), add(b.x, arm_b));
        let speed = sub(a.velocity_at(arm_a), b.velocity_at(arm_b));
        let mut k = [0.0; 9];
        add_point_mobility(&mut k, a.inv_mass, &a.inv_inertia, arm_a);
        add_point_mobility(&mut k, b.inv_mass, &b.inv_inertia, arm_b);

        let change = if self.compliance > 0.0 {
            // Implicit Euler for a spring of stiffness 1 / compliance.
            let gamma = self.compliance / (h * h);
            for i in 0..3 {
                k[4 * i] += gamma;
            }
            let rhs = add(mul_add(speed, error, 1.0 / h), scale(*lambda, gamma));
            neg(solve3(&k, rhs))
        } else {
            let soft = soft.unwrap_or(Softness::RIGID);
            let rhs = mul_add(speed, error, soft.bias_rate);
            let change = scale(solve3(&k, rhs), -soft.mass_scale);
            mul_add(change, *lambda, -soft.impulse_scale)
        };
        *lambda = add(*lambda, change);
        a.push(change, arm_a, 1.0);
        b.push(change, arm_b, -1.0);
    }
}

impl PositionalConstraint {
    fn joint(&self) -> PointJoint {
        PointJoint {
            r_a: self.r_a,
            r_b: self.r_b,
            compliance: self.compliance,
        }
    }
}

/// World-space axes and errors of a hinge at the current pose.
pub(crate) struct HingeFrame {
    pub axis: V3,
    /// Two directions perpendicular to the axis.
    pub swing: [V3; 2],
    /// Rotation vector that carries B's axis onto A's.
    pub misalignment: V3,
    /// Angle of A relative to B about the axis, in (-π, π].
    pub angle: f32,
}

impl HingeFrame {
    /// `reference` is the orientation of A relative to B at angle zero.
    pub fn new(axis: V3, reference: &Quat, qa: &Quat, qb: &Quat) -> Self {
        // Orientation that A would have at angle zero.
        let rest = quat_mul(qb, reference);
        let (axis_a, axis_b) = (rotate(qa, axis), rotate(&rest, axis));
        let u = any_perpendicular(axis_a);
        let turn = quat_mul(qa, &conjugate(&rest));
        let along = turn[1] * axis_a[0] + turn[2] * axis_a[1] + turn[3] * axis_a[2];
        let angle = 2.0 * along.atan2(turn[0]);
        Self {
            axis: axis_a,
            swing: [u, cross(axis_a, u)],
            misalignment: cross(axis_b, axis_a),
            angle: wrap_angle(angle),
        }
    }
}

pub(crate) fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if a > PI {
        a - TAU
    } else if a <= -PI {
        a + TAU
    } else {
        a
    }
}

/// Fills in what a joint can only know once the bodies are in place.
pub(crate) fn capture_rest_poses(joints: &mut RigidConstraints<'_>, bodies: &[RigidBody]) {
    for j in joints.hinges.iter_mut().filter(|j| j.reference.is_none()) {
        let (a, b) = (&bodies[j.body_a], &bodies[j.body_b]);
        j.reference = Some(quat_mul(&conjugate(&b.q), &a.q));
    }
    for s in joints.springs.iter_mut().filter(|s| s.rest_length < 0.0) {
        let (a, b) = (&bodies[s.body_a], &bodies[s.body_b]);
        s.rest_length = len(sub(a.to_world(s.r_a), b.to_world(s.r_b)));
    }
}

impl RevoluteConstraint {
    fn joint(&self) -> PointJoint {
        PointJoint {
            r_a: self.r_a,
            r_b: self.r_b,
            compliance: self.compliance,
        }
    }

    pub(crate) fn frame(&self, qa: &Quat, qb: &Quat) -> HingeFrame {
        let reference = self.reference.unwrap_or(mathlib::math3d::QUAT_IDENTITY);
        HingeFrame::new(self.axis, &reference, qa, qb)
    }

    fn warm_start(&self, a: &mut SolverBody, b: &mut SolverBody) {
        let l = &self.lambda_accum;
        self.joint().warm_start(a, b, [l[0], l[1], l[2]]);
        let f = self.frame(&a.q, &b.q);
        let p = add(scale(f.swing[0], l[3]), scale(f.swing[1], l[4]));
        let p = mul_add(p, f.axis, l[5]);
        a.twist(p, 1.0);
        b.twist(p, -1.0);
    }

    /// Without `whole`, only the limits are left to do.
    fn solve(&mut self, [a, b]: [&mut SolverBody; 2], h: f32, soft: Option<Softness>, whole: bool) {
        if !whole && self.limits.is_none_or(|[lower, upper]| lower >= upper) {
            return;
        }
        let f = self.frame(&a.q, &b.q);
        let s = soft.unwrap_or(Softness::RIGID);
        let any = [f32::NEG_INFINITY, f32::INFINITY];

        if let Some([lower, upper]) = self.limits {
            let l = &mut self.lambda_accum[5];
            *l = if lower >= upper {
                let bias = s.bias_rate * wrap_angle(f.angle - lower);
                solve_angular_row(a, b, f.axis, bias, s, *l, any)
            } else {
                // Only the nearer limit can act: a positive impulse keeps the angle above it.
                let (gap, range) = if f.angle - lower < upper - f.angle {
                    (f.angle - lower, [0.0, f32::INFINITY])
                } else {
                    (f.angle - upper, [f32::NEG_INFINITY, 0.0])
                };
                let inside = f.angle > lower && f.angle < upper;
                let (bias, s) = if inside {
                    (gap / h, Softness::RIGID)
                } else {
                    (s.bias_rate * gap, s)
                };
                solve_angular_row(a, b, f.axis, bias, s, *l, range)
            };
        }
        if !whole {
            return;
        }
        for i in 0..2 {
            let bias = s.bias_rate * dot(f.misalignment, f.swing[i]);
            let l = &mut self.lambda_accum[3 + i];
            *l = solve_angular_row(a, b, f.swing[i], bias, s, *l, any);
        }
        let mut point = [0, 1, 2].map(|i| self.lambda_accum[i]);
        self.joint().solve(a, b, &mut point, h, soft);
        self.lambda_accum[..3].copy_from_slice(&point);
    }

    /// Breaks the joint when its force or torque over the substep `h` is too large.
    pub(crate) fn check_fracture(&mut self, h: f32) {
        let Some(limit) = self.fracture else {
            return;
        };
        let l = &self.lambda_accum;
        let strongest = len([l[0], l[1], l[2]]).max(len([l[3], l[4], l[5]]));
        if strongest > limit * h {
            self.disabled = true;
            self.reset_lambda();
        }
    }
}

impl RigidSpringConstraint {
    fn solve(&mut self, a: &mut SolverBody, b: &mut SolverBody, h: f32, soft: Option<Softness>) {
        if self.compliance > 0.0 && soft.is_none() {
            return;
        }
        let (arm_a, arm_b) = (rotate(&a.q, self.r_a), rotate(&b.q, self.r_b));
        let d = sub(add(a.x, arm_a), add(b.x, arm_b));
        let length = len(d);
        if length < 1e-9 {
            return;
        }
        let n = scale(d, 1.0 / length);
        let error = length - self.rest_length;
        let speed = dot(n, sub(a.velocity_at(arm_a), b.velocity_at(arm_b)));
        let k = a.mobility(arm_a, n) + b.mobility(arm_b, n);
        let old = self.lambda_accum;
        let change = if self.compliance > 0.0 {
            // Implicit Euler for stiffness k = 1 / compliance and damping c.
            let stiffness = 1.0 / self.compliance;
            let gamma = 1.0 / (h * (self.damping + h * stiffness));
            let bias = error * h * stiffness * gamma;
            -(speed + bias + gamma * old) / (k + gamma)
        } else {
            let s = soft.unwrap_or(Softness::RIGID);
            -invert(k) * s.mass_scale * (speed + s.bias_rate * error) - s.impulse_scale * old
        };
        self.lambda_accum = old + change;
        a.push(scale(n, change), arm_a, 1.0);
        b.push(scale(n, change), arm_b, -1.0);
    }

    fn warm_start(&self, a: &mut SolverBody, b: &mut SolverBody) {
        let (arm_a, arm_b) = (rotate(&a.q, self.r_a), rotate(&b.q, self.r_b));
        let d = sub(add(a.x, arm_a), add(b.x, arm_b));
        let p = scale(
            crate::math_util::normalize_or(d, [0.0; 3]),
            self.lambda_accum,
        );
        a.push(p, arm_a, 1.0);
        b.push(p, arm_b, -1.0);
    }
}

/// Reusable solver memory. Nothing in here allocates once the scene stops growing.
#[derive(Default)]
pub(crate) struct RigidSolver {
    pub bodies: Vec<SolverBody>,
    gyros: Vec<Gyro>,
    inertias: Vec<Inertia>,
    rows: Vec<ContactRow>,
    system: JointSystem,
    positions: PositionSolver,
    last_h: f32,
}

impl RigidSolver {
    /// Continues after a step with substeps of length `last_h`.
    pub fn after(last_h: f32) -> Self {
        Self {
            last_h,
            ..Self::default()
        }
    }

    pub fn joint_factor(&self) -> (&[usize], &[f64]) {
        self.system.factor()
    }

    pub fn last_h(&self) -> f32 {
        self.last_h
    }

    /// Copies the bodies in and prepares the contacts for a step with substeps of length `h`.
    pub fn begin(
        &mut self,
        bodies: &[RigidBody],
        joints: &mut RigidConstraints<'_>,
        config: &PhysicsConfig,
        h: f32,
    ) {
        self.bodies.clear();
        self.bodies.extend(bodies.iter().map(SolverBody::new));
        self.gyros.clear();
        self.inertias.clear();
        if config.solver == SolverKind::Avbd {
            self.inertias
                .extend(bodies.iter().map(|b| Inertia(b.inertia())));
        }
        for (body, b) in bodies.iter().enumerate() {
            if self.bodies[body].inv_mass > 0.0 && !is_isotropic(&b.inv_inertia) {
                self.gyros.push(Gyro {
                    body,
                    inertia: b.inertia(),
                    inv_inertia: b.inv_inertia,
                });
            }
        }

        // Impulses are force times substep length, so they scale with it.
        let warm = config.warmstart_gamma.clamp(0.0, 1.0)
            * if self.last_h > 0.0 {
                h / self.last_h
            } else {
                1.0
            };
        self.last_h = h;
        for c in joints.balls.iter_mut() {
            c.lambda_accum = scale(c.lambda_accum, warm);
        }
        for c in joints.hinges.iter_mut() {
            c.lambda_accum = c.lambda_accum.map(|l| l * warm);
        }
        for c in joints.springs.iter_mut() {
            c.lambda_accum *= warm;
        }
        for c in joints.motors.iter_mut() {
            c.lambda_accum *= warm;
        }
        for c in joints.joints.iter_mut() {
            c.lambda = c.lambda.map(|l| l * warm);
        }
        if config.rigid_bilateral_solver == RigidBilateralSolver::Direct {
            self.system.collect(joints, &self.bodies);
        } else {
            self.system.clear();
        }
        self.rows.clear();
        self.rows.extend(
            joints
                .contacts
                .iter()
                .map(|c| ContactRow::new(c, &self.bodies, bodies, config, warm)),
        );
    }

    /// Advances all bodies by one substep of length `h`.
    pub fn substep(&mut self, joints: &mut RigidConstraints<'_>, config: &PhysicsConfig, h: f32) {
        self.system.release(&mut self.bodies);
        self.integrate_velocities(config, h);
        self.system.steady(joints, &mut self.bodies, h);
        for j in joints.joints.iter_mut().filter(|j| !j.disabled) {
            j.begin_substep(&self.bodies[j.body_a], &self.bodies[j.body_b]);
        }
        for row in &mut self.rows {
            if !row.is_idle() {
                row.refresh_mass(&self.bodies);
            }
        }
        if config.solver == SolverKind::SoftStep {
            self.solve_impulses(joints, config, h);
        } else {
            let (bodies, rows) = (&mut self.bodies, &mut self.rows);
            let system = &mut self.system;
            self.positions
                .substep(bodies, &self.inertias, joints, rows, system, config, h);
        }
        for row in &mut self.rows {
            row.total = add(row.total, row.lambda);
        }
        for j in joints.hinges.iter_mut() {
            j.check_fracture(h);
        }
        for j in joints.joints.iter_mut() {
            j.finish_substep(&self.bodies[j.body_a], &self.bodies[j.body_b], h);
        }
    }

    fn solve_impulses(
        &mut self,
        joints: &mut RigidConstraints<'_>,
        config: &PhysicsConfig,
        h: f32,
    ) {
        self.warm_start(joints);

        let contact = Softness::new(CONTACT_HERTZ, CONTACT_DAMPING_RATIO, h);
        let fixed = Softness::new(2.0 * CONTACT_HERTZ, CONTACT_DAMPING_RATIO, h);
        let joint = Softness::new(JOINT_HERTZ, JOINT_DAMPING_RATIO, h);
        let max_push = if config.contact_max_correction > 0.0 {
            MAX_PUSH_SPEED.min(config.contact_max_correction / h)
        } else {
            MAX_PUSH_SPEED
        };

        let use_cg = config.rigid_bilateral_solver == RigidBilateralSolver::ConjugateGradient;
        self.system.prepare(joints, &self.bodies);
        for i in 0..config.solver_iterations.max(1) {
            if use_cg && i == 0 {
                let gamma = config.constraint_gamma;
                crate::schur_cg::solve_ball_joints(
                    joints.balls,
                    &mut self.bodies,
                    config,
                    h,
                    gamma,
                );
            }
            self.solve_joints(joints, h, Some(joint), !use_cg);
            for row in &mut self.rows {
                if !row.is_idle() {
                    let soft = if row.against_fixed { fixed } else { contact };
                    row.solve(&mut self.bodies, h, Some(soft), max_push);
                }
            }
        }

        for b in &mut self.bodies {
            if config.dim2 {
                b.v[2] = 0.0;
                b.w = [0.0, 0.0, b.w[2]];
            }
            b.x = mul_add(b.x, b.v, h);
            b.q = turn(&b.q, scale(b.w, h));
        }

        self.relax(joints, config, h, config.stabilization_iterations);
    }

    /// Takes away speeds that lead into a contact or out of a joint, and moves nothing.
    fn relax(
        &mut self,
        joints: &mut RigidConstraints<'_>,
        config: &PhysicsConfig,
        h: f32,
        times: u32,
    ) {
        // The bodies have moved since the joints were solved last.
        self.system.prepare(joints, &self.bodies);
        let use_cg = config.rigid_bilateral_solver == RigidBilateralSolver::ConjugateGradient;
        for i in 0..times {
            if use_cg && i == 0 {
                crate::schur_cg::solve_ball_joints(joints.balls, &mut self.bodies, config, h, 0.0);
            }
            self.solve_joints(joints, h, None, !use_cg);
            for row in &mut self.rows {
                if !row.is_idle() {
                    row.solve(&mut self.bodies, h, None, 0.0);
                }
            }
        }
    }

    /// Lets floors, walls and joints answer the last push of the particles. A body that water
    /// presses against a wall would seem to move into it otherwise.
    pub fn answer(&mut self, joints: &mut RigidConstraints<'_>, config: &PhysicsConfig, h: f32) {
        if config.solver != SolverKind::SoftStep {
            return;
        }
        for row in &mut self.rows {
            row.total = sub(row.total, row.lambda);
        }
        self.relax(joints, config, h, config.solver_iterations.max(1));
        for row in &mut self.rows {
            row.total = add(row.total, row.lambda);
        }
    }

    /// Applies bounces and copies the result back to the bodies and contacts.
    ///
    /// A body that moved farther than `still` does not count as resting. Its velocity alone would
    /// not tell, because overlaps and joint errors are removed without adding velocity.
    pub fn finish(
        &mut self,
        bodies: &mut [RigidBody],
        contacts: &mut [RigidContactConstraint],
        still: f32,
    ) {
        for row in &mut self.rows {
            if !row.is_idle() {
                let before = row.lambda;
                row.bounce(&mut self.bodies);
                row.total = add(row.total, sub(row.lambda, before));
            }
        }
        for (row, c) in self.rows.iter().zip(contacts) {
            c.total = if row.is_idle() { [0.0; 3] } else { row.total };
            if !row.is_idle() {
                c.lambda_accum = row.lambda;
                c.penalty = row.penalty;
                c.slip = row.slip;
                c.steady = row.steady;
            }
        }
        for (s, b) in self.bodies.iter().zip(bodies) {
            if len(sub(s.x, b.x)) > still {
                b.rest_time = 0.0;
            }
            b.x = s.x;
            b.q = s.q;
            b.v = s.v;
            b.omega = s.w;
            (b.force, b.torque) = ([0.0; 3], [0.0; 3]);
        }
    }

    fn integrate_velocities(&mut self, config: &PhysicsConfig, h: f32) {
        let gravity = config.gravity_vector();
        for b in self.bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
            let keep = |own: f32| 1.0 / (1.0 + h * (config.damping.max(0.0) + own.max(0.0)));
            let [push, turn] = b.load;
            let pull = mul_add(push, gravity, b.gravity_scale);
            b.v = scale(mul_add(b.v, pull, h), keep(b.damping[0]));
            let spun = mul_add(b.w, mat_vec(&b.inv_inertia, turn), h);
            b.w = scale(spun, keep(b.damping[1]));
        }
        for g in &self.gyros {
            let b = &mut self.bodies[g.body];
            b.inv_inertia = rotate_tensor(&g.inv_inertia, &b.q);
            b.w = gyroscopic_step(b.w, &b.q, &g.inertia, h);
        }
    }

    fn warm_start(&mut self, joints: &RigidConstraints<'_>) {
        let bodies = &mut self.bodies;
        for c in joints.balls.iter() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.joint().warm_start(a, b, c.lambda_accum);
            }
        }
        for c in joints.hinges.iter().filter(|c| !c.disabled) {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.warm_start(a, b);
            }
        }
        for c in joints.springs.iter() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.warm_start(a, b);
            }
        }
        for c in joints.motors.iter() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                let p = scale(rotate(&a.q, c.axis), c.lambda_accum);
                a.twist(p, 1.0);
                b.twist(p, -1.0);
            }
        }
        for c in joints.joints.iter() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.warm_start(a, b);
            }
        }
        for row in self.rows.iter().filter(|r| !r.is_idle()) {
            row.warm_start(bodies);
        }
    }

    fn solve_joints(
        &mut self,
        joints: &mut RigidConstraints<'_>,
        h: f32,
        soft: Option<Softness>,
        balls: bool,
    ) {
        let bodies = &mut self.bodies;
        for c in joints.motors.iter_mut() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                let axis = rotate(&a.q, c.axis);
                let limit = c.max_torque.abs() * h;
                c.lambda_accum = solve_angular_row(
                    a,
                    b,
                    axis,
                    -c.target_speed,
                    Softness::RIGID,
                    c.lambda_accum,
                    [-limit, limit],
                );
            }
        }
        for c in joints.springs.iter_mut() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.solve(a, b, h, soft);
            }
        }
        for c in joints.joints.iter_mut() {
            if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                c.solve(a, b, h, soft);
            }
        }
        let system = &mut self.system;
        for (i, c) in joints.hinges.iter_mut().enumerate() {
            if c.disabled {
                continue;
            }
            if let Some(ends) = pair(bodies, c.body_a, c.body_b) {
                c.solve(ends, h, soft, !system.has_hinge(i));
            }
        }
        system.solve(joints, bodies, soft.unwrap_or(Softness::RIGID));
        if balls {
            for (i, c) in joints.balls.iter_mut().enumerate() {
                if system.has_ball(i) {
                    continue;
                }
                if let Some([a, b]) = pair(bodies, c.body_a, c.body_b) {
                    c.joint().solve(a, b, &mut c.lambda_accum, h, soft);
                }
            }
        }
    }
}

/// Whether a tensor is the same in every direction, as for balls and cubes.
fn is_isotropic(m: &Mat3) -> bool {
    let tolerance = 1e-4 * m[0].abs();
    let near = |x: f32, y: f32| (x - y).abs() <= tolerance;
    near(m[0], m[4]) && near(m[0], m[8]) && [1, 2, 3, 5, 6, 7].iter().all(|&i| near(m[i], 0.0))
}

/// Body-frame inertia of a body.
pub(crate) struct Inertia(Mat3);

impl Inertia {
    pub fn world(&self, q: &Quat) -> Mat3 {
        rotate_tensor(&self.0, q)
    }
}

/// A body whose inertia depends on the direction, so its world-space tensor turns with it.
struct Gyro {
    body: usize,
    inertia: Mat3,
    inv_inertia: Mat3,
}

/// One implicit step of the gyroscopic torque `-ω × Iω`, which makes uneven bodies tumble.
///
/// The explicit formula gains energy and explodes for fast thin bodies. This is one Newton step on
/// the implicit equation, in the body frame where the inertia is constant. It loses energy, except
/// for bodies that turn by more than about half a radian per step, where it can overshoot by a
/// lot. The torque does no work, so the result never keeps more energy than there was.
pub(crate) fn gyroscopic_step(w: V3, q: &Quat, inertia: &Mat3, h: f32) -> V3 {
    let w = rotate_inv(q, w);
    let l = mat_vec(inertia, w);
    let residual = scale(cross(w, l), h);
    // J = I + h ([ω]× I − [Iω]×), built column by column.
    let mut j = *inertia;
    for c in 0..3 {
        let e = std::array::from_fn(|i| if i == c { 1.0 } else { 0.0 });
        let column = [inertia[c], inertia[3 + c], inertia[6 + c]];
        let d = sub(cross(w, column), cross(l, e));
        for r in 0..3 {
            j[3 * r + c] += h * d[r];
        }
    }
    let new = sub(w, solve3(&j, residual));
    let (before, after) = (dot(w, l), dot(new, mat_vec(inertia, new)));
    let new = if after <= before {
        new
    } else if after.is_finite() {
        scale(new, (before / after).sqrt())
    } else {
        w
    };
    rotate(q, new)
}

/// Speed used to decide whether a body rests: its center plus the rim of its bounding sphere.
pub(crate) fn motion(b: &RigidBody) -> f32 {
    let rim = b.shape.bounding_radius().min(1e6);
    (len_sq(b.v) + len_sq(b.omega) * rim * rim).sqrt()
}
