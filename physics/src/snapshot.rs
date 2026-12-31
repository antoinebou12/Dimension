//! Copies of a running world, to go back in time and to go on from there.

use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
use crate::buoyancy::Water;
use crate::events::Events;
use crate::joint::Joint;
use crate::solver::Memory;
use crate::state::PhysicsState;
use crate::world::PhysicsWorld;
use std::collections::HashSet;

/// Everything that decides how a [`PhysicsWorld`] goes on, except for particle constraints and
/// hooks, which are code and stay as they are.
///
/// # Examples
///
/// ```
/// use physics::PhysicsWorld;
///
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let ball = world.add_sphere([0.0, 1.0, 0.0], 0.5, 1.0);
/// let start = world.snapshot();
/// let mut fall = || {
///     (0..60).for_each(|_| world.step(1.0 / 60.0));
///     let end = world.state.rigid_bodies[ball].x;
///     world.restore(&start);
///     end
/// };
/// assert_eq!(fall(), fall());
/// ```
#[derive(Clone, Debug)]
pub struct Snapshot {
    state: PhysicsState,
    balls: Vec<PositionalConstraint>,
    hinges: Vec<RevoluteConstraint>,
    springs: Vec<RigidSpringConstraint>,
    motors: Vec<RigidMotorConstraint>,
    joints: Vec<Joint>,
    events: Events,
    water: Option<Water>,
    contacts: Vec<RigidContactConstraint>,
    ignored: HashSet<(usize, usize)>,
    memory: Memory,
    leftover: f32,
}

impl Snapshot {
    /// The bodies, particles and settings.
    #[must_use]
    pub fn state(&self) -> &PhysicsState {
        &self.state
    }

    /// Size in memory, without the solids that bodies share.
    #[must_use]
    pub fn bytes(&self) -> usize {
        let s = &self.state;
        let soft = |b: &crate::SoftBody| {
            size_of_val(b.mesh.tets.as_slice())
                + size_of_val(b.mesh.dm_inv.as_slice())
                + size_of_val(b.mesh.rest_volumes.as_slice())
        };
        size_of_val(s.particles.as_slice())
            + size_of_val(s.rigid_bodies.as_slice())
            + s.soft_bodies.iter().map(soft).sum::<usize>()
            + size_of_val(self.balls.as_slice())
            + size_of_val(self.hinges.as_slice())
            + size_of_val(self.springs.as_slice())
            + size_of_val(self.motors.as_slice())
            + size_of_val(self.joints.as_slice())
            + size_of_val(self.contacts.as_slice())
            + 16 * self.ignored.len()
            + self.memory.bytes()
    }
}

impl PhysicsWorld {
    /// Copies the present state. A world that is [restored](Self::restore) from it goes on
    /// exactly like this one.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let i = &self.integrator;
        Snapshot {
            state: self.state.clone(),
            balls: i.positional_constraints.clone(),
            hinges: i.revolute_constraints.clone(),
            springs: i.rigid_springs.clone(),
            motors: i.rigid_motors.clone(),
            joints: i.joints.clone(),
            events: self.events.clone(),
            water: self.water.clone(),
            contacts: i.rigid_contacts.clone(),
            ignored: self.pipeline.ignored().clone(),
            memory: i.memory(),
            leftover: self.leftover,
        }
    }

    /// Goes back to a copied state.
    pub fn restore(&mut self, snapshot: &Snapshot) {
        self.state.clone_from(&snapshot.state);
        let i = &mut self.integrator;
        i.clear_contacts();
        i.positional_constraints.clone_from(&snapshot.balls);
        i.revolute_constraints.clone_from(&snapshot.hinges);
        i.rigid_springs.clone_from(&snapshot.springs);
        i.rigid_motors.clone_from(&snapshot.motors);
        i.joints.clone_from(&snapshot.joints);
        self.events.clone_from(&snapshot.events);
        self.water.clone_from(&snapshot.water);
        i.rigid_contacts.clone_from(&snapshot.contacts);
        i.remember(&snapshot.memory, &snapshot.state);
        self.pipeline.set_ignored(&snapshot.ignored);
        self.leftover = snapshot.leftover;
    }
}
