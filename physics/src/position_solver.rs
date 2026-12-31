//! The two position-based rigid-body solvers: XPBD and AVBD.
//!
//! Both predict where the bodies go, correct the *positions* until the constraints hold, and read
//! the velocities back from the motion. They describe a constraint in the same way: a violation
//! `C`, the direction `J` in which it grows, and a force `λ`. They differ in what they solve for:
//!
//! - **XPBD** (Macklin 2016, Müller 2020) visits one constraint at a time and moves its two bodies
//!   by `Δλ = −(C + α λ) / (J M⁻¹ Jᵀ h² + α)`. A compliance `α` of zero means rigid.
//! - **AVBD** (Giles, Diaz and Yuksel 2025) visits one body at a time and solves a 6×6 system for
//!   all constraints on it: `(M/h² + Σ k J Jᵀ) Δx = −M/h² (x − y) + Σ J (λ − k C)`. After each
//!   sweep the force `λ` absorbs `k C` and the stiffness `k` grows where the error persists. A
//!   contact that has opened drops its force at once.
//!
//! Contacts are gentler than joints in AVBD. A joint pulls both ways, so any stiffness only holds
//! it better. A contact can open and close from one sweep to the next, and if it is very stiff it
//! still kicks after it has opened. So its stiffness stays close to what the inertia of the two
//! bodies resists. At the end of a substep, one pass over the speeds at all contacts takes out
//! the motion that only came from correcting positions.

use crate::joint::Law;
use crate::joint_system::JointSystem;
use crate::math_util::{
    Quat, V3, add, clamp_length2, conjugate, cross, dot, len, mat_vec, mul_add, rotate,
    rotation_vector, scale, solve3, sub, turn,
};
use crate::rigid_solver::{
    ContactRow, Inertia, MAX_PUSH_SPEED, RigidConstraints, SolverBody, pair, wrap_angle,
};
use crate::state::{PhysicsConfig, SolverKind};
use mathlib::math3d::quat_mul;

/// Shares of the forces and stiffnesses that AVBD keeps from substep to substep (α γ and γ).
const FORCE_DECAY: f32 = 0.999;
const STIFFNESS_DECAY: f32 = 0.99;
/// The same share for the force of a contact. With more, a stack sways for long; with less, it
/// sinks between two substeps.
const CONTACT_FORCE_DECAY: f32 = 0.99;
/// A contact that is open wider than this (in meters) carries no force in AVBD. The force from the
/// sweep before only fades slowly. Without this limit, a light piece that is pinched between heavy
/// ones is still pushed after it has slipped out, and flies away.
const OPEN_GAP: f32 = 1e-3;
/// Without post-stabilization, AVBD removes this share of old errors per substep (1 − α).
const AVBD_CORRECTION: f32 = 0.05;
/// AVBD stiffness of a new constraint, as a multiple of what the two bodies' inertia resists.
const START_STIFFNESS: f32 = 1.0;
/// Upper limit on the same scale. Far stiffer rows turn rounding errors into large forces.
const MAX_STIFFNESS: f32 = 1e2;
/// The limit for contacts. Twice as much still holds, but ten times lets a crowd of bodies jump.
const MAX_CONTACT_STIFFNESS: f32 = 3.0;

/// Position of a body at the start of the substep and where it is headed.
#[derive(Clone, Copy)]
struct Pose {
    x: V3,
    q: Quat,
    /// Position and orientation without any constraint force.
    goal_x: V3,
    goal_q: Quat,
    /// Rotation vector from the start of the substep to now.
    turned: V3,
}

#[derive(Clone, Copy)]
enum Source {
    Contact(usize),
    Ball(usize),
    Hinge(usize),
    Spring(usize),
    Motor(usize),
    /// The rows of a [`Joint`](crate::Joint) from 0 or from 6 on.
    Joint(usize, usize),
}

/// One scalar constraint at the current pose. Body B gets the opposite of `linear_b` and `arm_b`.
#[derive(Clone, Copy, Default)]
struct Row {
    error: f32,
    linear: V3,
    linear_b: V3,
    arm_a: V3,
    arm_b: V3,
}

impl Row {
    fn mobility(&self, a: &SolverBody, b: &SolverBody) -> f32 {
        let turn = |s: &SolverBody, arm: V3| dot(arm, mat_vec(&s.inv_inertia, arm));
        dot(self.linear, self.linear) * a.inv_mass
            + dot(self.linear_b, self.linear_b) * b.inv_mass
            + turn(a, self.arm_a)
            + turn(b, self.arm_b)
    }
}

/// Up to six rows that belong to one joint or contact point.
#[derive(Clone)]
struct Block {
    source: Source,
    a: usize,
    b: usize,
    rows: usize,
    /// Force (N) or torque (N·m) along each row.
    lambda: [f32; 6],
    range: [[f32; 2]; 6],
    compliance: [f32; 6],
    /// Error that the main solve leaves alone, because removing it would add velocity.
    offset: [f32; 6],
    /// Error that even the stabilization leaves for later substeps.
    leftover: [f32; 6],
    /// AVBD only: penalty stiffness `k` and its upper limit.
    stiffness: [f32; 6],
    max_stiffness: [f32; 6],
    /// Rows 1 and 2 are friction, limited by this times row 0.
    friction: Option<f32>,
    /// How the rows of a [`Joint`](crate::Joint) answer an error.
    laws: [Law; 6],
    /// Which end of each limited axis counts.
    sides: u16,
    /// The first three rows hold one point.
    point: bool,
}

/// Data that the rows are computed from.
struct Scene<'a, 'b> {
    joints: &'a RigidConstraints<'b>,
    contacts: &'a [ContactRow],
    poses: &'a [Pose],
}

impl Scene<'_, '_> {
    /// Evaluates the rows of a block at the current positions.
    fn rows(&self, block: &Block, a: &SolverBody, b: &SolverBody) -> [Row; 6] {
        let mut rows = [Row::default(); 6];
        match block.source {
            Source::Contact(i) => {
                let c = &self.contacts[i];
                let (pa, pb) = (&self.poses[block.a], &self.poses[block.b]);
                let moved =
                    |s: &SolverBody, p: &Pose, arm: V3| add(sub(s.x, p.x), cross(p.turned, arm));
                let slip = sub(moved(a, pa, c.arm_a), moved(b, pb, c.arm_b));
                for (row, n) in rows
                    .iter_mut()
                    .zip([c.normal, c.tangents[0], c.tangents[1]])
                {
                    *row = Row {
                        error: dot(slip, n),
                        linear: n,
                        linear_b: n,
                        arm_a: cross(c.arm_a, n),
                        arm_b: cross(c.arm_b, n),
                    };
                }
                rows[0].error = c.separation(a, b);
            }
            Source::Ball(i) => {
                let c = &self.joints.balls[i];
                point_rows(&mut rows, a, b, c.r_a, c.r_b);
            }
            Source::Hinge(i) => {
                let c = &self.joints.hinges[i];
                point_rows(&mut rows, a, b, c.r_a, c.r_b);
                let f = c.frame(&a.q, &b.q);
                for (row, axis) in rows[3..].iter_mut().zip(f.swing) {
                    *row = Row {
                        error: dot(f.misalignment, axis),
                        linear: [0.0; 3],
                        linear_b: [0.0; 3],
                        arm_a: axis,
                        arm_b: axis,
                    };
                }
                if let Some([lower, upper]) = c.limits {
                    // A one-sided row belongs to the limit whose force it may apply.
                    let limit = if block.range[5][0] == 0.0 || lower >= upper {
                        lower
                    } else {
                        upper
                    };
                    rows[5] = Row {
                        error: wrap_angle(f.angle - limit),
                        linear: [0.0; 3],
                        linear_b: [0.0; 3],
                        arm_a: f.axis,
                        arm_b: f.axis,
                    };
                }
            }
            Source::Spring(i) => {
                let c = &self.joints.springs[i];
                let (arm_a, arm_b) = (rotate(&a.q, c.r_a), rotate(&b.q, c.r_b));
                let d = sub(add(a.x, arm_a), add(b.x, arm_b));
                let length = len(d);
                if length > 1e-9 {
                    let n = scale(d, 1.0 / length);
                    rows[0] = Row {
                        error: length - c.rest_length,
                        linear: n,
                        linear_b: n,
                        arm_a: cross(arm_a, n),
                        arm_b: cross(arm_b, n),
                    };
                }
            }
            Source::Motor(i) => {
                let axis = rotate(&a.q, self.joints.motors[i].axis);
                let turned = sub(self.poses[block.a].turned, self.poses[block.b].turned);
                rows[0] = Row {
                    error: dot(turned, axis),
                    linear: [0.0; 3],
                    linear_b: [0.0; 3],
                    arm_a: axis,
                    arm_b: axis,
                };
            }
            Source::Joint(i, first) => {
                let (pa, pb) = (&self.poses[block.a], &self.poses[block.b]);
                let moved = [sub(a.x, pa.x), pa.turned, sub(b.x, pb.x), pb.turned];
                let all = self.joints.joints[i].rows(a, b, Some(block.sides), &moved);
                for (row, r) in rows.iter_mut().zip(&all[first..first + 6]) {
                    if let Some(r) = r {
                        *row = Row {
                            error: r.error,
                            linear: r.linear_a,
                            linear_b: r.linear_b,
                            arm_a: r.arm_a,
                            arm_b: r.arm_b,
                        };
                    }
                }
            }
        }
        rows
    }
}

/// Rows that keep one point of A on one point of B.
fn point_rows(rows: &mut [Row; 6], a: &SolverBody, b: &SolverBody, r_a: V3, r_b: V3) {
    let (arm_a, arm_b) = (rotate(&a.q, r_a), rotate(&b.q, r_b));
    let error = sub(add(a.x, arm_a), add(b.x, arm_b));
    for i in 0..3 {
        let mut axis = [0.0; 3];
        axis[i] = 1.0;
        rows[i] = Row {
            error: error[i],
            linear: axis,
            linear_b: axis,
            arm_a: cross(arm_a, axis),
            arm_b: cross(arm_b, axis),
        };
    }
}

/// XPBD force change that closes a point joint: the 3×3 version of the scalar formula.
fn point_change(block: &Block, rows: &[Row; 6], a: &SolverBody, b: &SolverBody, h: f32) -> V3 {
    let mut k = [0.0; 9];
    for (j, row) in rows.iter().enumerate().take(3) {
        let turn_a = mat_vec(&a.inv_inertia, row.arm_a);
        let turn_b = mat_vec(&b.inv_inertia, row.arm_b);
        for (i, other) in rows.iter().enumerate().take(3) {
            k[3 * i + j] = (dot(other.arm_a, turn_a) + dot(other.arm_b, turn_b)) * h * h;
        }
        k[4 * j] += (a.inv_mass + b.inv_mass) * h * h + block.compliance[j];
    }
    let size = k[0] + k[4] + k[8];
    let rhs = [0, 1, 2].map(|j| {
        let error = rows[j].error - block.leftover[j];
        -(error + block.compliance[j] * block.lambda[j]) / size
    });
    solve3(&k.map(|c| c / size), rhs)
}

impl Block {
    fn new(source: Source, a: usize, b: usize, rows: usize) -> Self {
        Self {
            source,
            a,
            b,
            rows,
            lambda: [0.0; 6],
            range: [[f32::NEG_INFINITY, f32::INFINITY]; 6],
            compliance: [0.0; 6],
            offset: [0.0; 6],
            leftover: [0.0; 6],
            stiffness: [0.0; 6],
            max_stiffness: [0.0; 6],
            friction: None,
            laws: [Law::Hard; 6],
            sides: 0,
            point: matches!(source, Source::Ball(_) | Source::Hinge(_)),
        }
    }

    /// Forces after the correction `−k C`, limited to what each row may apply.
    ///
    /// The second array holds the stiffness that is still active; a limited row gives way.
    fn forces(&self, rows: &[Row; 6], offset: &[f32; 6]) -> ([f32; 6], [f32; 6]) {
        let mut force = [0.0; 6];
        let mut active = self.stiffness;
        for i in 0..self.rows {
            let error = rows[i].error - offset[i];
            let keep = if self.compliance[i] > 0.0 {
                0.0
            } else {
                self.lambda[i]
            };
            let wanted = keep - self.stiffness[i] * error;
            force[i] = wanted.clamp(self.range[i][0], self.range[i][1]);
            if force[i] != wanted {
                active[i] = 0.0;
            }
        }
        if let Some(friction) = self.friction {
            if rows[0].error > OPEN_GAP {
                return ([0.0; 6], [0.0; 6]);
            }
            let wanted = [force[1], force[2]];
            let limited = clamp_length2(wanted, friction * force[0]);
            if limited != wanted {
                let share = len([limited[0], limited[1], 0.0]) / len([wanted[0], wanted[1], 0.0]);
                active[1] *= share;
                active[2] *= share;
            }
            [force[1], force[2]] = limited;
        }
        (force, active)
    }
}

/// Reusable memory of the XPBD and AVBD solvers.
#[derive(Default)]
pub(crate) struct PositionSolver {
    poses: Vec<Pose>,
    blocks: Vec<Block>,
    /// Blocks around body `i` are `around[starts[i]..starts[i + 1]]`.
    starts: Vec<usize>,
    around: Vec<usize>,
}

impl PositionSolver {
    /// Advances bodies whose velocities already contain gravity by one substep.
    #[allow(clippy::too_many_arguments)]
    pub fn substep(
        &mut self,
        bodies: &mut [SolverBody],
        inertias: &[Inertia],
        joints: &mut RigidConstraints<'_>,
        contacts: &mut [ContactRow],
        system: &mut JointSystem,
        config: &PhysicsConfig,
        h: f32,
    ) {
        self.predict(bodies, h);
        self.collect(bodies, joints, contacts, config, h);
        let scene = Scene {
            joints: &*joints,
            contacts: &*contacts,
            poses: &[],
        };
        let iterations = config.solver_iterations.max(1);
        if config.solver == SolverKind::Avbd {
            self.connect(bodies.len());
            for _ in 0..iterations {
                self.avbd_sweep(&scene, bodies, inertias, h, false);
                self.avbd_update_forces(&scene, bodies, config.avbd_penalty);
            }
        } else {
            for i in 0..iterations {
                self.xpbd_sweep(&scene, bodies, h, i % 2 == 1);
            }
        }
        // The sweeps pass a load along a chain only a bit at a time. This closes what they left.
        system.project(joints, bodies);
        for i in system.ends() {
            self.refresh_turn(i, &bodies[i].q);
        }
        self.read_velocities(bodies, config, h);
        if config.solver == SolverKind::Avbd && config.post_stabilize {
            // The velocities are final, so removing the old errors now adds no energy.
            self.avbd_sweep(&scene, bodies, inertias, h, true);
        }
        self.carry_slip(joints, contacts, bodies);
        self.write_back(joints, contacts, h);
        system.credit(joints, h);
        for c in contacts.iter_mut().filter(|c| !c.is_idle()) {
            if config.solver == SolverKind::Avbd {
                c.settle(bodies, h);
            } else {
                c.remove_push_velocity(bodies);
                c.resist_rolling(bodies);
            }
            c.rolling_lambda = [0.0; 3];
        }
    }

    fn predict(&mut self, bodies: &mut [SolverBody], h: f32) {
        self.poses.clear();
        for b in bodies {
            let (x, q) = (b.x, b.q);
            b.x = mul_add(b.x, b.v, h);
            b.q = turn(&b.q, scale(b.w, h));
            self.poses.push(Pose {
                x,
                q,
                goal_x: b.x,
                goal_q: b.q,
                turned: scale(b.w, h),
            });
        }
    }

    /// Turns joints and contacts into blocks and measures how wrong they are before the substep.
    fn collect(
        &mut self,
        bodies: &[SolverBody],
        joints: &RigidConstraints<'_>,
        contacts: &[ContactRow],
        config: &PhysicsConfig,
        h: f32,
    ) {
        let avbd = config.solver == SolverKind::Avbd;
        let limits = |max: f32| [-max, max];
        self.blocks.clear();
        let moves =
            |a: usize, b: usize| a != b && (bodies[a].inv_mass > 0.0 || bodies[b].inv_mass > 0.0);

        for (i, c) in joints.motors.iter().enumerate() {
            let mut block = Block::new(Source::Motor(i), c.body_a, c.body_b, 1);
            block.lambda[0] = c.lambda_accum / h;
            block.stiffness[0] = c.penalty;
            block.range[0] = limits(c.max_torque.abs());
            self.blocks.push(block);
        }
        for (i, c) in joints.springs.iter().enumerate() {
            let mut block = Block::new(Source::Spring(i), c.body_a, c.body_b, 1);
            block.lambda[0] = c.lambda_accum / h;
            block.stiffness[0] = c.penalty;
            block.compliance[0] = c.compliance;
            self.blocks.push(block);
        }
        for (i, c) in joints
            .hinges
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.disabled)
        {
            let rows = if c.limits.is_some() { 6 } else { 5 };
            let mut block = Block::new(Source::Hinge(i), c.body_a, c.body_b, rows);
            block.lambda = c.lambda_accum.map(|l| l / h);
            block.stiffness = c.penalty;
            block.compliance[..3].fill(c.compliance);
            if let Some([lower, upper]) = c.limits
                && lower < upper
            {
                let angle = c.frame(&bodies[c.body_a].q, &bodies[c.body_b].q).angle;
                block.range[5] = if angle - lower < upper - angle {
                    [0.0, f32::INFINITY]
                } else {
                    [f32::NEG_INFINITY, 0.0]
                };
            }
            self.blocks.push(block);
        }
        for (i, c) in joints
            .joints
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.disabled)
        {
            let (a, b) = (&self.poses[c.body_a], &self.poses[c.body_b]);
            let at = |k: usize, p: &Pose| SolverBody {
                x: p.x,
                q: p.q,
                ..bodies[k]
            };
            let (a, b) = (at(c.body_a, a), at(c.body_b, b));
            let rows = c.rows(&a, &b, None, &[[0.0; 3]; 4]);
            for first in [6, 0] {
                let mine = &rows[first..first + 6];
                if mine.iter().all(Option::is_none) {
                    continue;
                }
                let mut block = Block::new(Source::Joint(i, first), c.body_a, c.body_b, 6);
                for (k, row) in mine.iter().enumerate() {
                    block.range[k] = [0.0; 2];
                    if let Some(row) = row {
                        block.range[k] = row.range;
                        block.laws[k] = row.law;
                        block.lambda[k] = c.lambda[first + k] / h;
                        block.stiffness[k] = c.penalty[first + k];
                        if row.range[0] == 0.0 {
                            block.sides |= 1 << (first + k);
                        }
                    }
                }
                let hard = |k: usize| {
                    mine[k].is_some()
                        && block.laws[k] == Law::Hard
                        && block.range[k] == [f32::NEG_INFINITY, f32::INFINITY]
                };
                block.point = first == 0 && (0..3).all(hard);
                self.blocks.push(block);
            }
        }
        for (i, c) in joints.balls.iter().enumerate() {
            let mut block = Block::new(Source::Ball(i), c.body_a, c.body_b, 3);
            for k in 0..3 {
                block.lambda[k] = c.lambda_accum[k] / h;
                block.stiffness[k] = c.penalty[k];
                block.compliance[k] = c.compliance;
            }
            self.blocks.push(block);
        }
        for (i, c) in contacts.iter().enumerate() {
            let mut block = Block::new(Source::Contact(i), c.a, c.b, 3);
            // An impact force lasts for one substep. Starting the next one with it would throw the
            // body away again, so a force counts only as far as the substep before had it too.
            let share = if c.lambda[0] > c.steady {
                c.steady / c.lambda[0]
            } else {
                1.0
            };
            for k in 0..3 {
                block.lambda[k] = share * c.lambda[k] / h;
                block.stiffness[k] = c.penalty[k];
            }
            block.range[0] = [0.0, f32::INFINITY];
            block.friction = Some(c.friction);
            self.blocks.push(block);
        }
        self.blocks.retain(|b| moves(b.a, b.b));

        // Rows at the start of the substep, before the prediction moved anything.
        let before: Vec<SolverBody> = bodies
            .iter()
            .zip(&self.poses)
            .map(|(b, p)| SolverBody {
                x: p.x,
                q: p.q,
                ..*b
            })
            .collect();
        let still: Vec<Pose> = self
            .poses
            .iter()
            .map(|p| Pose {
                turned: [0.0; 3],
                ..*p
            })
            .collect();
        let scene = Scene {
            joints,
            contacts,
            poses: &still,
        };
        for block in &mut self.blocks {
            let (a, b) = (&before[block.a], &before[block.b]);
            let rows = scene.rows(block, a, b);
            for (i, row) in rows.iter().enumerate().take(block.rows) {
                block.prepare_row(
                    i,
                    row,
                    row.mobility(a, b),
                    joints,
                    contacts,
                    avbd,
                    config,
                    h,
                );
            }
        }
    }

    fn refresh_turn(&mut self, i: usize, q: &Quat) {
        let p = &mut self.poses[i];
        p.turned = rotation_vector(&quat_mul(q, &conjugate(&p.q)));
    }

    /// One Gauss–Seidel pass over all constraints.
    ///
    /// Every other pass runs backward. A fixed order would favor the same corner of a box each
    /// time and slowly tip it over.
    fn xpbd_sweep(
        &mut self,
        scene: &Scene<'_, '_>,
        bodies: &mut [SolverBody],
        h: f32,
        backward: bool,
    ) {
        let count = self.blocks.len();
        for k in 0..count {
            let k = if backward { count - 1 - k } else { k };
            let mut i = 0;
            let count = self.blocks[k].rows;
            while i < count {
                let scene = Scene {
                    poses: &self.poses,
                    ..*scene
                };
                let block = &self.blocks[k];
                let (ia, ib) = (block.a, block.b);
                let Some([a, b]) = pair(bodies, ia, ib) else {
                    break;
                };
                let rows = scene.rows(block, a, b);
                let block = &mut self.blocks[k];
                // The two friction rows share one limit and the three rows of a point joint depend
                // strongly on each other, so these groups are solved together.
                let group = match block.source {
                    Source::Contact(_) if i == 1 => 2,
                    _ if i == 0 && block.point => 3,
                    _ => 1,
                };
                let mut wanted = block.lambda;
                if group == 3 {
                    let change = point_change(block, &rows, a, b, h);
                    for (w, c) in wanted.iter_mut().zip(change) {
                        *w += c;
                    }
                }
                let single = if group == 3 { 0 } else { group };
                for (j, row) in rows.iter().enumerate().skip(i).take(single) {
                    let w = row.mobility(a, b) * h * h;
                    let (alpha, old) = (block.compliance[j], block.lambda[j]);
                    if w + alpha > 0.0 {
                        let error = row.error - block.leftover[j];
                        let new = old - (error + alpha * old) / (w + alpha);
                        wanted[j] = new.clamp(block.range[j][0], block.range[j][1]);
                    }
                }
                if let (Some(friction), 2) = (block.friction, group) {
                    let limited = clamp_length2([wanted[1], wanted[2]], friction * wanted[0]);
                    [wanted[1], wanted[2]] = limited;
                }
                let (mut push, mut turn_a, mut turn_b) = ([0.0; 3], [0.0; 3], [0.0; 3]);
                let mut push_b = [0.0; 3];
                for (j, row) in rows.iter().enumerate().skip(i).take(group) {
                    let change = (wanted[j] - block.lambda[j]) * h * h;
                    push = mul_add(push, row.linear, change);
                    push_b = mul_add(push_b, row.linear_b, -change);
                    turn_a = mul_add(turn_a, row.arm_a, change);
                    turn_b = mul_add(turn_b, row.arm_b, -change);
                }
                block.lambda = wanted;
                a.x = mul_add(a.x, push, a.inv_mass);
                b.x = mul_add(b.x, push_b, b.inv_mass);
                a.q = turn(&a.q, mat_vec(&a.inv_inertia, turn_a));
                b.q = turn(&b.q, mat_vec(&b.inv_inertia, turn_b));
                let (qa, qb) = (a.q, b.q);
                self.refresh_turn(ia, &qa);
                self.refresh_turn(ib, &qb);
                i += group;
            }
        }
    }

    /// Lists the blocks around each body.
    fn connect(&mut self, bodies: usize) {
        self.starts.clear();
        self.starts.resize(bodies + 1, 0);
        for b in &self.blocks {
            self.starts[b.a + 1] += 1;
            self.starts[b.b + 1] += 1;
        }
        for i in 0..bodies {
            self.starts[i + 1] += self.starts[i];
        }
        let mut next = self.starts.clone();
        self.around.clear();
        self.around.resize(2 * self.blocks.len(), 0);
        for (k, b) in self.blocks.iter().enumerate() {
            for body in [b.a, b.b] {
                self.around[next[body]] = k;
                next[body] += 1;
            }
        }
    }

    /// One pass over all bodies. Each solves for the pose that balances all forces on it.
    fn avbd_sweep(
        &mut self,
        scene: &Scene<'_, '_>,
        bodies: &mut [SolverBody],
        inertias: &[Inertia],
        h: f32,
        stabilize: bool,
    ) {
        let h2 = f64::from(h * h);
        for i in 0..bodies.len() {
            if bodies[i].inv_mass == 0.0 {
                continue;
            }
            let (pose, body) = (&self.poses[i], &bodies[i]);
            let inertia = inertias[i].world(&body.q);
            // After stabilization starts, inertia only has to keep the pose where it is.
            let (away, twisted) = if stabilize {
                ([0.0; 3], [0.0; 3])
            } else {
                let q = quat_mul(&body.q, &conjugate(&pose.goal_q));
                (sub(body.x, pose.goal_x), rotation_vector(&q))
            };
            let torque = mat_vec(&inertia, twisted);
            let mass = f64::from(1.0 / body.inv_mass);
            let mut lhs = [[0.0_f64; 6]; 6];
            let mut rhs = [0.0_f64; 6];
            for r in 0..3 {
                lhs[r][r] = mass / h2;
                rhs[r] = -mass / h2 * f64::from(away[r]);
                rhs[3 + r] = -f64::from(torque[r]) / h2;
                for c in 0..3 {
                    lhs[3 + r][3 + c] = f64::from(inertia[3 * r + c]) / h2;
                }
            }

            let scene = Scene {
                poses: &self.poses,
                ..*scene
            };
            for &k in &self.around[self.starts[i]..self.starts[i + 1]] {
                let block = &self.blocks[k];
                let (a, b) = (&bodies[block.a], &bodies[block.b]);
                let offset = if stabilize {
                    &block.leftover
                } else {
                    &block.offset
                };
                if let Source::Contact(c) = block.source {
                    // Most contacts are only close to touching. Without a normal force they have no
                    // friction either. The stabilization also needs forces that have just ended.
                    let gap = scene.contacts[c].separation(a, b);
                    let ends = block.lambda[0] <= block.stiffness[0] * (gap - offset[0]);
                    let held = stabilize && block.lambda[0] > 0.0;
                    if (gap > OPEN_GAP || ends) && !held {
                        continue;
                    }
                }
                let rows = scene.rows(block, a, b);
                let (force, stiffness) = block.forces(&rows, offset);
                for (j, row) in rows.iter().enumerate().take(block.rows) {
                    let jacobian = if block.a == i {
                        [row.linear, row.arm_a]
                    } else {
                        [scale(row.linear_b, -1.0), scale(row.arm_b, -1.0)]
                    };
                    let jacobian: [f64; 6] =
                        std::array::from_fn(|r| f64::from(jacobian[r / 3][r % 3]));
                    // In the stabilization, the held forces cancel; only the change matters.
                    let f = f64::from(if stabilize {
                        force[j] - block.lambda[j]
                    } else {
                        force[j]
                    });
                    let k = f64::from(stiffness[j]);
                    for r in 0..6 {
                        rhs[r] += f * jacobian[r];
                        // The matrix is symmetric, and its lower half is enough to solve it.
                        for c in 0..=r {
                            lhs[r][c] += k * jacobian[r] * jacobian[c];
                        }
                    }
                    // Turning also changes the lever arm. This diagonal bounds that effect and
                    // keeps the matrix positive definite.
                    if !matches!(block.source, Source::Contact(_)) {
                        let arm = if block.a == i { row.arm_a } else { row.arm_b };
                        let bend = f64::from(force[j].abs() * len(arm));
                        for (r, row) in lhs.iter_mut().enumerate().skip(3) {
                            row[r] += bend;
                        }
                    }
                }
            }
            let d = solve_spd6(&mut lhs, rhs).map(|x| x as f32);
            let body = &mut bodies[i];
            body.x = add(body.x, [d[0], d[1], d[2]]);
            body.q = turn(&body.q, [d[3], d[4], d[5]]);
            let q = body.q;
            self.refresh_turn(i, &q);
        }
    }

    /// Moves the penalty forces into `λ` and stiffens rows that are still violated.
    fn avbd_update_forces(&mut self, scene: &Scene<'_, '_>, bodies: &[SolverBody], growth: f32) {
        let scene = Scene {
            poses: &self.poses,
            ..*scene
        };
        for block in &mut self.blocks {
            let rows = scene.rows(block, &bodies[block.a], &bodies[block.b]);
            let (force, active) = block.forces(&rows, &block.offset);
            block.lambda = force;
            for i in 0..block.rows {
                if active[i] == block.stiffness[i] {
                    let error = (rows[i].error - block.offset[i]).abs();
                    block.stiffness[i] =
                        (block.stiffness[i] + growth * error).min(block.max_stiffness[i]);
                }
            }
        }
    }

    fn read_velocities(&mut self, bodies: &mut [SolverBody], config: &PhysicsConfig, h: f32) {
        for (b, p) in bodies.iter_mut().zip(&self.poses) {
            if b.inv_mass == 0.0 {
                continue;
            }
            b.v = scale(sub(b.x, p.x), 1.0 / h);
            b.w = scale(p.turned, 1.0 / h);
            if config.dim2 {
                b.v[2] = 0.0;
                b.w = [0.0, 0.0, b.w[2]];
                b.x[2] = p.x[2];
                b.q = turn(&p.q, scale(b.w, h));
            }
        }
    }

    /// Remembers slip that static friction still has to undo, so tiny errors do not add up.
    fn carry_slip(
        &self,
        joints: &RigidConstraints<'_>,
        contacts: &mut [ContactRow],
        bodies: &[SolverBody],
    ) {
        for block in &self.blocks {
            let (Source::Contact(i), Some(friction)) = (block.source, block.friction) else {
                continue;
            };
            let scene = Scene {
                joints,
                contacts,
                poses: &self.poses,
            };
            let rows = scene.rows(block, &bodies[block.a], &bodies[block.b]);
            let [n, t1, t2, ..] = block.lambda;
            // A sliding contact lets go; only a sticking one pulls back to where it was.
            let sticks = n > 0.0 && t1.hypot(t2) < 0.999 * friction * n;
            contacts[i].slip = if sticks {
                [1, 2].map(|k| rows[k].error - block.offset[k])
            } else {
                [0.0; 2]
            };
        }
    }

    /// Stores forces as impulses, so the next step or another solver can start from them.
    fn write_back(&self, joints: &mut RigidConstraints<'_>, contacts: &mut [ContactRow], h: f32) {
        for block in &self.blocks {
            let impulse = block.lambda.map(|l| l * h);
            let k = block.stiffness;
            match block.source {
                Source::Contact(i) => {
                    let c = &mut contacts[i];
                    c.steady = c.lambda[0];
                    c.lambda = [impulse[0], impulse[1], impulse[2]];
                    c.penalty = [k[0], k[1], k[2]];
                    c.peak_lambda = c.peak_lambda.max(impulse[0]);
                }
                Source::Ball(i) => {
                    let c = &mut joints.balls[i];
                    c.lambda_accum = [impulse[0], impulse[1], impulse[2]];
                    c.penalty = [k[0], k[1], k[2]];
                }
                Source::Hinge(i) => {
                    joints.hinges[i].lambda_accum = impulse;
                    joints.hinges[i].penalty = k;
                }
                Source::Spring(i) => {
                    joints.springs[i].lambda_accum = impulse[0];
                    joints.springs[i].penalty = k[0];
                }
                Source::Motor(i) => {
                    joints.motors[i].lambda_accum = impulse[0];
                    joints.motors[i].penalty = k[0];
                }
                Source::Joint(i, first) => {
                    let c = &mut joints.joints[i];
                    c.lambda[first..first + 6].copy_from_slice(&impulse);
                    c.penalty[first..first + 6].copy_from_slice(&k);
                }
            }
        }
    }
}

impl Block {
    /// Sets targets, stiffness and warm start of row `i` from its error before the substep.
    #[allow(clippy::too_many_arguments)]
    fn prepare_row(
        &mut self,
        i: usize,
        row: &Row,
        mobility: f32,
        joints: &RigidConstraints<'_>,
        contacts: &[ContactRow],
        avbd: bool,
        config: &PhysicsConfig,
        h: f32,
    ) {
        let start = row.error;
        match self.source {
            Source::Joint(..) if self.laws[i] != Law::Hard => {
                let target = match self.laws[i] {
                    Law::Spring { stiffness, damping } => {
                        let c = damping / h;
                        self.compliance[i] = 1.0 / (stiffness + c).max(f32::MIN_POSITIVE);
                        c * start / (stiffness + c).max(f32::MIN_POSITIVE)
                    }
                    Law::Speed(speed) => start + speed * h,
                    Law::Hard => 0.0,
                };
                (self.offset[i], self.leftover[i]) = (target, target);
            }
            Source::Motor(m) => {
                let target = joints.motors[m].target_speed * h;
                (self.offset[i], self.leftover[i]) = (target, target);
            }
            Source::Spring(s) if self.compliance[i] > 0.0 => {
                // Implicit Euler: damping acts like extra stiffness toward the old length.
                let (k, c) = (1.0 / self.compliance[i], joints.springs[s].damping / h);
                self.compliance[i] = 1.0 / (k + c);
                let target = c * start / (k + c);
                (self.offset[i], self.leftover[i]) = (target, target);
            }
            _ if self.compliance[i] > 0.0 => {}
            _ if self.friction.is_some() && i > 0 => {
                if let Source::Contact(c) = self.source {
                    let left = contacts[c].slip[i - 1];
                    (self.offset[i], self.leftover[i]) = (-left, -left);
                }
            }
            _ => {
                let limit = config.contact_max_correction;
                let push = if limit > 0.0 { limit } else { f32::INFINITY };
                let push = push.min(MAX_PUSH_SPEED * h);
                // Positive distance to a one-sided limit is room to move, not an error.
                let wrong = start.clamp(-self.range_sign(i, 1), self.range_sign(i, 0));
                self.leftover[i] = wrong - wrong.clamp(-push, push);
                self.offset[i] = if config.post_stabilize {
                    wrong
                } else {
                    wrong * (1.0 - AVBD_CORRECTION)
                };
            }
        }

        if !avbd {
            self.lambda[i] = 0.0;
            return;
        }
        if mobility <= 0.0 {
            return;
        }
        if self.compliance[i] > 0.0 {
            self.stiffness[i] = 1.0 / self.compliance[i];
            self.max_stiffness[i] = self.stiffness[i];
            return;
        }
        let natural = 1.0 / (mobility * h * h);
        let (limit, decay) = match self.source {
            Source::Contact(_) => (MAX_CONTACT_STIFFNESS, CONTACT_FORCE_DECAY),
            _ => (MAX_STIFFNESS, FORCE_DECAY),
        };
        self.max_stiffness[i] = limit * natural;
        self.stiffness[i] = (STIFFNESS_DECAY * self.stiffness[i])
            .clamp(START_STIFFNESS * natural, self.max_stiffness[i]);
        self.lambda[i] *= decay;
    }

    /// Infinity if row `i` may push in this direction (0 = negative, 1 = positive), else zero.
    fn range_sign(&self, i: usize, direction: usize) -> f32 {
        if self.range[i][direction] == 0.0 {
            0.0
        } else {
            f32::INFINITY
        }
    }
}

/// Solves `m x = b` for a symmetric positive definite matrix (LDLᵀ), from its lower half.
pub(crate) fn solve_spd6(m: &mut [[f64; 6]; 6], mut b: [f64; 6]) -> [f64; 6] {
    for c in 0..6 {
        let pivot = m[c][c].max(f64::MIN_POSITIVE);
        for r in c + 1..6 {
            let factor = m[r][c] / pivot;
            for k in c + 1..=r {
                m[r][k] -= factor * m[k][c];
            }
            b[r] -= factor * b[c];
        }
        // Keep the column scaled as L for the back substitution.
        for row in m.iter_mut().skip(c + 1) {
            row[c] /= pivot;
        }
        b[c] /= pivot;
    }
    for c in (0..6).rev() {
        for r in c + 1..6 {
            b[c] -= m[r][c] * b[r];
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spd6_solves_a_known_system() {
        let l: [[f64; 6]; 6] = std::array::from_fn(|r| {
            std::array::from_fn(|c| match r.cmp(&c) {
                std::cmp::Ordering::Less => 0.0,
                std::cmp::Ordering::Equal => 1.0 + r as f64,
                std::cmp::Ordering::Greater => 0.3 * (r as f64 - 2.0 * c as f64),
            })
        });
        let mut m = [[0.0; 6]; 6];
        for r in 0..6 {
            for c in 0..6 {
                m[r][c] = (0..6).map(|k| l[r][k] * l[c][k]).sum();
            }
        }
        let x = [1.0, -2.0, 0.5, 3.0, -1.0, 4.0];
        let b = std::array::from_fn(|r| (0..6).map(|c| m[r][c] * x[c]).sum());
        for (got, want) in solve_spd6(&mut m, b).iter().zip(x) {
            assert!((got - want).abs() < 1e-9, "{got} vs {want}");
        }
    }
}
