//! Puts resting groups of bodies to sleep.
//!
//! Bodies that touch or are joined form an *island*. An island sleeps only as a whole, once all
//! its bodies have been still for a while, because one moving body can disturb all the others.
//! Fixed bodies do not connect islands; otherwise the floor would join the whole world.

use crate::body::RigidBody;
use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidContactConstraint, RigidMotorConstraint,
    RigidSpringConstraint,
};
use crate::joint::Joint;
use crate::rigid_solver::{RigidConstraints, motion};
use mathlib::UnionFind;

/// Seconds of rest before an island falls asleep.
const TIME_TO_SLEEP: f32 = 0.5;

/// Everything that ties two rigid bodies together.
pub(crate) struct Links<'a> {
    pub balls: &'a [PositionalConstraint],
    pub hinges: &'a [RevoluteConstraint],
    pub springs: &'a [RigidSpringConstraint],
    pub motors: &'a [RigidMotorConstraint],
    pub joints: &'a [Joint],
    pub contacts: &'a [RigidContactConstraint],
}

impl Links<'_> {
    fn pairs(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let hinges = self.hinges.iter().filter(|c| !c.disabled);
        let joints = self.joints.iter().filter(|c| !c.disabled);
        (self.balls.iter().map(|c| (c.body_a, c.body_b)))
            .chain(hinges.map(|c| (c.body_a, c.body_b)))
            .chain(self.springs.iter().map(|c| (c.body_a, c.body_b)))
            .chain(self.motors.iter().map(|c| (c.body_a, c.body_b)))
            .chain(joints.map(|c| (c.body_a, c.body_b)))
            .chain(self.contacts.iter().map(|c| (c.body_a, c.body_b)))
    }

    /// Joins all bodies that can disturb each other.
    pub fn islands(&self, bodies: &[RigidBody]) -> UnionFind {
        let mut islands = UnionFind::new(bodies.len());
        for (a, b) in self.pairs() {
            if !bodies[a].is_kinematic() && !bodies[b].is_kinematic() {
                islands.union(a, b);
            }
        }
        islands
    }
}

/// Decides which bodies sleep during the next step.
pub(crate) fn update_islands(
    bodies: &mut [RigidBody],
    joints: &RigidConstraints<'_>,
    threshold: f32,
) {
    for b in bodies.iter_mut().filter(|b| b.sleeping) {
        // Somebody changed the velocity from outside.
        if b.v != [0.0; 3] || b.omega != [0.0; 3] {
            b.wake();
        }
    }
    if threshold <= 0.0 {
        bodies.iter_mut().for_each(|b| b.sleeping = false);
        return;
    }

    for m in joints.motors.iter().filter(|m| m.target_speed != 0.0) {
        bodies[m.body_a].rest_time = 0.0;
        bodies[m.body_b].rest_time = 0.0;
    }
    for j in joints.joints.iter().filter(|j| j.runs()) {
        bodies[j.body_a].rest_time = 0.0;
        bodies[j.body_b].rest_time = 0.0;
    }
    let links = Links {
        joints: joints.joints,
        balls: joints.balls,
        hinges: joints.hinges,
        springs: joints.springs,
        motors: joints.motors,
        contacts: joints.contacts,
    };
    for (a, b) in links.pairs() {
        // A moving platform keeps whatever rides on it awake.
        match (bodies[a].is_kinematic(), bodies[b].is_kinematic()) {
            (true, false) if motion(&bodies[a]) > 0.0 => bodies[b].rest_time = 0.0,
            (false, true) if motion(&bodies[b]) > 0.0 => bodies[a].rest_time = 0.0,
            _ => {}
        }
    }
    let mut islands = links.islands(bodies);

    let mut rest = vec![f32::INFINITY; bodies.len()];
    for (i, b) in bodies.iter().enumerate().filter(|(_, b)| !b.is_kinematic()) {
        let root = islands.find(i);
        rest[root] = rest[root].min(b.rest_time);
    }
    for (i, b) in bodies.iter_mut().enumerate() {
        b.sleeping = !b.is_kinematic() && rest[islands.find(i)] >= TIME_TO_SLEEP;
        if b.sleeping {
            b.v = [0.0; 3];
            b.omega = [0.0; 3];
        }
    }
}

/// Counts how long each awake body has been still.
pub(crate) fn update_rest_times(bodies: &mut [RigidBody], threshold: f32, dt: f32) {
    for b in bodies
        .iter_mut()
        .filter(|b| !b.sleeping && !b.is_kinematic())
    {
        b.rest_time = if motion(b) < threshold {
            b.rest_time + dt
        } else {
            0.0
        };
    }
}
