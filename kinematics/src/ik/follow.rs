//! An arm that follows a moving target, and numbers that tell how well it does.
//!
//! A robot rarely solves for one far target. It gets a new one, close to the last, many times per
//! second, and starts from where it is. Then more than the distance counts: a method that bends the
//! arm in another way at every step reaches all targets, but no motor can follow it.

use mathlib::Vector3f;

use super::{IkMethod, Solution};
use crate::armature::{Armature, JointVariant};

/// One step of a [`Follower`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follow {
    /// Distance that is left between the tip and the target.
    pub distance: f32,
    /// Iterations of the solver.
    pub iterations: usize,
    /// The largest turn of a joint in this step, in radians.
    pub turn: f32,
    /// How much the turn of a joint differs from its turn in the last step, in radians, for the
    /// joint where that is most. It is 0 if all joints keep their speed.
    pub jolt: f32,
    /// How many hinges stand at one of their limits.
    pub at_limit: usize,
}

/// An arm that follows a target with one method. It is meant for arms made of hinges.
///
/// # Examples
///
/// ```
/// use kinematics::{Armature, Follower, IkMethod, JointData, JointVariant, Revolute2dJoint};
/// use mathlib::cg::vector3;
///
/// let hinge = |x| JointData::new(JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.4)));
/// let mut arm = Armature::new(hinge(0.0));
/// arm.add_child(0, 1, hinge(1.0));
/// arm.add_child(1, 2, hinge(1.0));
/// let mut follower = Follower::new(arm, 2, IkMethod::Jacobian);
/// for step in 0..60 {
///     let angle = 0.02 * step as f32;
///     let end = follower.step(vector3(1.5 * angle.cos(), 1.5 * angle.sin(), 0.0));
///     assert!(end.distance < 0.01);
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Follower {
    /// How it finds the angles.
    pub method: IkMethod,
    /// The most iterations in one step.
    pub max_iters: usize,
    /// The distance to the target that is good enough.
    pub tolerance: f32,
    arm: Armature,
    tip: usize,
    /// How far each joint turned in the last step.
    turns: Option<Vec<f32>>,
}

impl Follower {
    /// An arm whose node `tip` will follow. It takes at most 20 iterations to get within 1 mm.
    #[must_use]
    pub fn new(mut arm: Armature, tip: usize, method: IkMethod) -> Self {
        arm.update_kinematics();
        Self {
            method,
            max_iters: 20,
            tolerance: 1e-3,
            arm,
            tip,
            turns: None,
        }
    }

    /// The arm as it is now.
    #[must_use]
    pub fn arm(&self) -> &Armature {
        &self.arm
    }

    /// Puts the joints somewhere, in the order of [`Armature::pack`], and forgets how they moved.
    pub fn place(&mut self, joints: &[f32]) {
        self.arm.unpack(joints);
        self.turns = None;
    }

    /// Moves from the current pose toward the target.
    pub fn step(&mut self, target: Vector3f) -> Follow {
        let before = self.arm.pack();
        let found = self.solve(target);
        let after = self.arm.pack();
        let turns: Vec<f32> = after.iter().zip(&before).map(|(a, b)| a - b).collect();
        let last = self.turns.as_ref().unwrap_or(&turns);
        let largest = |sum: f32, value: f32| sum.max(value.abs());
        let follow = Follow {
            distance: found.distance,
            iterations: found.iterations,
            turn: turns.iter().copied().fold(0.0, largest),
            jolt: turns
                .iter()
                .zip(last)
                .map(|(a, b)| a - b)
                .fold(0.0, largest),
            at_limit: self.at_limit(),
        };
        self.turns = Some(turns);
        follow
    }

    /// Solves the same step `times` times from the current pose and leaves the arm where it is, to
    /// measure how long it takes.
    pub fn rehearse(&self, target: Vector3f, times: usize) {
        let start = self.arm.pack();
        let mut copy = self.clone();
        for _ in 0..times {
            copy.arm.unpack(&start);
            copy.solve(target.clone());
        }
    }

    fn solve(&mut self, target: Vector3f) -> Solution {
        let (most, near) = (self.max_iters, self.tolerance);
        self.method
            .solve_to(&mut self.arm, self.tip, target, most, near)
    }

    fn at_limit(&self) -> usize {
        let stands = |joint: &JointVariant| {
            joint.angle_limits().is_some_and(|(min, max)| {
                let mut angle = [0.0];
                joint.pack(&mut angle);
                angle[0] - min < 1e-4 || max - angle[0] < 1e-4
            })
        };
        let nodes = self.arm.tree().nodes.iter();
        nodes.filter(|node| stands(&node.data.joint)).count()
    }
}
