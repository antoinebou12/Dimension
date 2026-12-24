//! Puts resting groups of bodies to sleep.
//!
//! Bodies that touch or are joined form an *island*. An island sleeps only as a whole, once all
//! its bodies have been still for a while, because one moving body can disturb all the others.
//! Fixed bodies do not connect islands; otherwise the floor would join the whole world.

use crate::body::RigidBody;
use crate::rigid_solver::{RigidConstraints, motion};
use mathlib::UnionFind;

/// Seconds of rest before an island falls asleep.
const TIME_TO_SLEEP: f32 = 0.5;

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
    let mut islands = UnionFind::new(bodies.len());
    let hinges = joints.hinges.iter().filter(|c| !c.disabled);
    let edges = (joints.balls.iter().map(|c| (c.body_a, c.body_b)))
        .chain(hinges.map(|c| (c.body_a, c.body_b)))
        .chain(joints.springs.iter().map(|c| (c.body_a, c.body_b)))
        .chain(joints.motors.iter().map(|c| (c.body_a, c.body_b)))
        .chain(joints.contacts.iter().map(|c| (c.body_a, c.body_b)));
    for (a, b) in edges {
        match (bodies[a].is_kinematic(), bodies[b].is_kinematic()) {
            (false, false) => islands.union(a, b),
            // A moving platform keeps whatever rides on it awake.
            (true, false) if motion(&bodies[a]) > 0.0 => bodies[b].rest_time = 0.0,
            (false, true) if motion(&bodies[b]) > 0.0 => bodies[a].rest_time = 0.0,
            _ => {}
        }
    }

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
