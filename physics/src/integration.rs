//! Integrator trait and implementations.

use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
use crate::constraint::Constraint;
use crate::hooks::SubstepHooks;
use crate::joint::Joint;
use crate::particle_solver::{ParticleConstraints, ParticleContact};
use crate::rigid_solver::RigidConstraints;
use crate::soft_contact::SoftContact;
use crate::soft_cut::CutVertex;
use crate::solver::{Memory, Solver};
use crate::state::PhysicsState;

/// Integrator for advancing physics state by a time step.
pub trait Integrator: Send + Sync {
    /// Advances the state by `dt` seconds.
    fn step(&mut self, state: &mut PhysicsState, dt: f32);
}

/// PBD integrator with particle constraints only.
#[derive(Default)]
pub struct PbdIntegrator {
    particle_constraints: Vec<Box<dyn Constraint>>,
    hooks: SubstepHooks,
    solver: Solver,
}

impl PbdIntegrator {
    /// Creates a new PBD integrator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a particle constraint.
    pub fn add_constraint(&mut self, c: Box<dyn Constraint>) {
        self.particle_constraints.push(c);
    }

    /// Access hooks.
    pub fn hooks_mut(&mut self) -> &mut SubstepHooks {
        &mut self.hooks
    }
}

impl Integrator for PbdIntegrator {
    fn step(&mut self, state: &mut PhysicsState, dt: f32) {
        let particles = ParticleConstraints {
            constraints: &self.particle_constraints,
            contacts: &[],
            pairs: &[],
            soft: &[],
        };
        let mut joints = RigidConstraints {
            balls: &mut [],
            hinges: &mut [],
            springs: &mut [],
            motors: &mut [],
            joints: &mut [],
            contacts: &mut [],
        };
        self.solver
            .step(state, &particles, &mut joints, dt, &mut self.hooks);
    }
}

/// Full integrator: particles, rigid bodies, and soft bodies.
///
/// It solves the constraints it is given. [`PhysicsWorld`](crate::PhysicsWorld) also finds the
/// contacts.
#[derive(Default)]
pub struct XpbdIntegrator {
    /// Particle-level constraints.
    pub particle_constraints: Vec<Box<dyn Constraint>>,
    /// Rigid body positional constraints (ball joints, etc.).
    pub positional_constraints: Vec<PositionalConstraint>,
    /// Revolute constraints (hinge joints with angle).
    pub revolute_constraints: Vec<RevoluteConstraint>,
    /// Rigid body spring constraints.
    pub rigid_springs: Vec<RigidSpringConstraint>,
    /// Rigid body motor constraints.
    pub rigid_motors: Vec<RigidMotorConstraint>,
    /// Joints with six axes, ropes, pulleys and gears.
    pub joints: Vec<Joint>,
    /// Rigid body contact constraints.
    pub rigid_contacts: Vec<RigidContactConstraint>,
    /// Particles that may touch a rigid body.
    pub particle_contacts: Vec<ParticleContact>,
    /// Pairs of particles that may touch each other.
    pub particle_pairs: Vec<(usize, usize)>,
    /// Vertices of soft bodies that may touch the surface of another one.
    pub soft_contacts: Vec<SoftContact>,
    /// Substep hooks.
    pub hooks: SubstepHooks,
    solver: Solver,
}

impl XpbdIntegrator {
    /// Creates an integrator without constraints.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a particle constraint.
    pub fn add_particle_constraint(&mut self, c: Box<dyn Constraint>) {
        self.particle_constraints.push(c);
    }

    /// Add a rigid body positional constraint.
    pub fn add_positional_constraint(&mut self, c: PositionalConstraint) {
        self.positional_constraints.push(c);
    }

    /// Add a revolute constraint.
    pub fn add_revolute_constraint(&mut self, c: RevoluteConstraint) {
        self.revolute_constraints.push(c);
    }

    /// Add a rigid body spring constraint.
    pub fn add_rigid_spring(&mut self, c: RigidSpringConstraint) {
        self.rigid_springs.push(c);
    }

    /// Add a rigid body motor constraint.
    pub fn add_rigid_motor(&mut self, c: RigidMotorConstraint) {
        self.rigid_motors.push(c);
    }

    /// Clear transient contact constraints.
    pub fn clear_contacts(&mut self) {
        self.rigid_contacts.clear();
        self.particle_contacts.clear();
        self.particle_pairs.clear();
        self.soft_contacts.clear();
    }

    /// Forgets all impulses and everything else that the solver knows from earlier steps.
    pub(crate) fn forget(&mut self) {
        self.clear_contacts();
        for c in &mut self.positional_constraints {
            c.reset_lambda();
        }
        for c in &mut self.revolute_constraints {
            (c.lambda_accum, c.penalty) = ([0.0; 6], [0.0; 6]);
        }
        for c in &mut self.rigid_springs {
            (c.lambda_accum, c.penalty) = (0.0, 0.0);
        }
        for c in &mut self.rigid_motors {
            (c.lambda_accum, c.penalty) = (0.0, 0.0);
        }
        for j in &mut self.joints {
            (j.lambda, j.penalty) = ([0.0; 12], [0.0; 12]);
        }
        self.solver = Solver::default();
    }

    pub(crate) fn joint_factor(&self) -> (&[usize], &[f64]) {
        self.solver.joint_factor()
    }

    pub(crate) fn memory(&self) -> Memory {
        self.solver.memory()
    }

    pub(crate) fn remember(&mut self, memory: &Memory, state: &PhysicsState) {
        self.solver = Solver::from_memory(memory, state);
    }

    /// Follows the new numbers of the particles after soft body `body` was cut.
    pub(crate) fn particles_were_cut(
        &mut self,
        body: usize,
        range: std::ops::Range<usize>,
        origins: &[CutVertex],
    ) {
        self.particle_contacts.clear();
        self.particle_pairs.clear();
        self.soft_contacts.clear();
        self.solver.particles_were_cut(body, range, origins);
    }
}

impl Integrator for XpbdIntegrator {
    fn step(&mut self, state: &mut PhysicsState, dt: f32) {
        let particles = ParticleConstraints {
            constraints: &self.particle_constraints,
            contacts: &self.particle_contacts,
            pairs: &self.particle_pairs,
            soft: &self.soft_contacts,
        };
        let mut joints = RigidConstraints {
            balls: &mut self.positional_constraints,
            hinges: &mut self.revolute_constraints,
            springs: &mut self.rigid_springs,
            motors: &mut self.rigid_motors,
            joints: &mut self.joints,
            contacts: &mut self.rigid_contacts,
        };
        self.solver
            .step(state, &particles, &mut joints, dt, &mut self.hooks);
    }
}

/// Alias for the main integrator.
pub type VbdIntegrator = XpbdIntegrator;

/// Explicit (semi-implicit) Euler integrator.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ExplicitEulerIntegrator;

impl ExplicitEulerIntegrator {
    /// Creates a new explicit Euler integrator.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Integrator for ExplicitEulerIntegrator {
    fn step(&mut self, state: &mut PhysicsState, dt: f32) {
        crate::solver::step_explicit_euler(state, dt);
    }
}
