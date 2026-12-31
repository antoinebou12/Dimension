//! One step of the whole simulation: rigid bodies, particles and soft bodies.
//!
//! A step of length `dt` is cut into `config.substeps` substeps. Rigid bodies move first
//! ([`crate::rigid_solver`]), then particles and soft bodies ([`crate::particle_solver`]), which
//! push back on the rigid bodies they touch.

use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
use crate::constraint::Constraint;
use crate::hooks::SubstepHooks;
use crate::math_util::{add, mat_vec, mul_add, scale};
use crate::particle_solver::{ParticleConstraints, ParticleMemory, ParticleSolver};
use crate::rigid_solver::{RigidConstraints, RigidSolver, capture_rest_poses, gyroscopic_step};
use crate::sleep;
use crate::soft_cut::CutVertex;
use crate::state::PhysicsState;

/// Solver memory that is reused from step to step.
///
/// It also carries what makes the next step converge faster, so keep one per simulation.
#[derive(Default)]
pub(crate) struct Solver {
    rigid: RigidSolver,
    particles: ParticleSolver,
}

/// The part of the solver memory that the next step depends on.
#[derive(Clone, Debug, Default)]
pub(crate) struct Memory {
    last_h: f32,
    particles: ParticleMemory,
}

impl Memory {
    pub fn bytes(&self) -> usize {
        self.particles.bytes()
    }
}

impl Solver {
    pub fn memory(&self) -> Memory {
        Memory {
            last_h: self.rigid.last_h(),
            particles: self.particles.memory(),
        }
    }

    pub fn from_memory(memory: &Memory, state: &PhysicsState) -> Self {
        Self {
            rigid: RigidSolver::after(memory.last_h),
            particles: ParticleSolver::from_memory(&memory.particles, state),
        }
    }

    pub fn joint_factor(&self) -> (&[usize], &[f64]) {
        self.rigid.joint_factor()
    }

    pub fn particles_were_cut(
        &mut self,
        body: usize,
        range: std::ops::Range<usize>,
        origins: &[CutVertex],
    ) {
        self.particles.were_cut(body, range, origins);
    }

    pub fn step(
        &mut self,
        state: &mut PhysicsState,
        particle_constraints: &ParticleConstraints<'_>,
        joints: &mut RigidConstraints<'_>,
        dt: f32,
        hooks: &mut SubstepHooks,
    ) {
        // Also skips NaN, which would otherwise spread to every body.
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let substeps = state.config.substeps.max(1);
        let h = dt / substeps as f32;
        let threshold = state.config.sleep_threshold;

        capture_rest_poses(joints, &state.rigid_bodies);
        sleep::update_islands(&mut state.rigid_bodies, joints, threshold);
        self.rigid
            .begin(&state.rigid_bodies, joints, &state.config, h);
        self.particles.begin(state);
        for substep in 0..substeps {
            hooks.on_pre_substep(substep, h);
            self.particles
                .separate(state, particle_constraints, &mut self.rigid.bodies, h);
            self.rigid.substep(joints, &state.config, h);
            self.particles
                .substep(state, particle_constraints, &mut self.rigid.bodies, h);
            hooks.on_post_substep(substep, h);
        }
        if !particle_constraints.contacts.is_empty() {
            self.rigid.answer(joints, &state.config, h);
        }
        let still = threshold * dt;
        self.rigid
            .finish(&mut state.rigid_bodies, joints.contacts, still);
        for c in particle_constraints.contacts {
            let speed = collision::vec3::len(state.particles[c.particle].v);
            let body = &mut state.rigid_bodies[c.body];
            if body.sleeping && speed > threshold {
                body.wake();
            }
        }
        sleep::update_rest_times(&mut state.rigid_bodies, threshold, dt);
    }
}

/// Steps particles and bodies without any constraint.
pub fn step_pbd(state: &mut PhysicsState, dt: f32) {
    let hooks = &mut SubstepHooks::default();
    step_vbd(
        state,
        &[],
        &mut [],
        &mut [],
        &mut [],
        &mut [],
        &mut [],
        dt,
        hooks,
    );
}

/// Advances `state` by `dt` with the given constraints.
///
/// This entry point starts from empty solver memory each time. Prefer
/// [`XpbdIntegrator`](crate::XpbdIntegrator) or [`PhysicsWorld`](crate::PhysicsWorld) in a loop.
#[allow(clippy::too_many_arguments)]
pub fn step_vbd(
    state: &mut PhysicsState,
    particle_constraints: &[Box<dyn Constraint>],
    positional_constraints: &mut [PositionalConstraint],
    revolute_constraints: &mut [RevoluteConstraint],
    rigid_springs: &mut [RigidSpringConstraint],
    rigid_motors: &mut [RigidMotorConstraint],
    rigid_contacts: &mut [RigidContactConstraint],
    dt: f32,
    hooks: &mut SubstepHooks,
) {
    let particles = ParticleConstraints {
        soft: &[],
        constraints: particle_constraints,
        contacts: &[],
        pairs: &[],
    };
    let mut joints = RigidConstraints {
        balls: positional_constraints,
        hinges: revolute_constraints,
        springs: rigid_springs,
        motors: rigid_motors,
        joints: &mut [],
        contacts: rigid_contacts,
    };
    Solver::default().step(state, &particles, &mut joints, dt, hooks);
}

/// Semi-implicit Euler without constraints: `v += g·dt`, then `x += v·dt`.
pub fn step_explicit_euler(state: &mut PhysicsState, dt: f32) {
    let gravity = state.config.gravity_vector();
    for p in state.particles.iter_mut().filter(|p| !p.is_kinematic()) {
        p.v = mul_add(p.v, gravity, dt);
        p.x = mul_add(p.x, p.v, dt);
    }
    for b in &mut state.rigid_bodies {
        if !b.is_kinematic() {
            b.v = mul_add(b.v, add(gravity, scale(b.force, b.inv_mass)), dt);
            b.omega = mul_add(b.omega, mat_vec(&b.inv_inertia_world(), b.torque), dt);
            (b.force, b.torque) = ([0.0; 3], [0.0; 3]);
            b.omega = gyroscopic_step(b.omega, &b.q, &b.inertia(), dt);
        }
        b.advance_pose(dt);
    }
}
