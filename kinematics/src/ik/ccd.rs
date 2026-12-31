//! CCD (Cyclic Coordinate Descent).
//!
//! Visits one joint at a time, from the tip to the root, and moves it to where the tip gets as
//! close to the target as this joint alone can bring it: hinges and spherical joints point the
//! tip at the target, sliding joints move it along their axis. Every visit reduces the error or
//! leaves it alone, which makes CCD very robust. It bends the joints near the tip most, so long
//! chains tend to curl up; [`with_max_rotation_rad`](CcdIk::with_max_rotation_rad) helps.

use mathlib::Vector3f;

use super::util::{self, V3, dot, len, sub};
use crate::armature::{Armature, JointVariant};

/// CCD solver for one tip and a target position.
pub struct CcdIk<'a> {
    armature: &'a mut Armature,
    end_effector_idx: usize,
    target: V3,
    max_iters: usize,
    tolerance: f32,
    max_rotation_rad: f32,
    iterations: usize,
}

impl<'a> CcdIk<'a> {
    /// Creates a CCD solver.
    pub fn new(armature: &'a mut Armature, end_effector_idx: usize, target: Vector3f) -> Self {
        Self {
            armature,
            end_effector_idx,
            target: [target.get(0), target.get(1), target.get(2)],
            max_iters: 20,
            tolerance: 1e-5,
            max_rotation_rad: std::f32::consts::PI,
            iterations: 0,
        }
    }

    /// Sets maximum iterations. One iteration visits every joint once.
    #[must_use]
    pub fn with_max_iters(mut self, n: usize) -> Self {
        self.max_iters = n;
        self
    }

    /// Sets the distance to the target at which the solver stops.
    #[must_use]
    pub fn with_tolerance(mut self, tol: f32) -> Self {
        self.tolerance = tol;
        self
    }

    /// Sets how far a joint may turn per visit, in radians. Small values spread the motion over
    /// more joints.
    #[must_use]
    pub fn with_max_rotation_rad(mut self, max: f32) -> Self {
        self.max_rotation_rad = max;
        self
    }

    /// Iterations of the last [`solve`](Self::solve).
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Moves the arm toward the target. Returns the remaining distance of the tip.
    pub fn solve(&mut self) -> f32 {
        self.solve_with(|_, _| {})
    }

    /// Like [`solve`](Self::solve), and calls `watch` with the index of each joint after its
    /// visit.
    pub fn solve_with(&mut self, mut watch: impl FnMut(usize, &Armature)) -> f32 {
        self.armature.update_kinematics();
        let path = self.armature.path_to(self.end_effector_idx);
        if path.len() > 1 {
            util::unlock(self.armature, &path, self.target);
        }
        self.iterations = 0;
        while self.iterations < self.max_iters {
            if self.error() <= self.tolerance {
                break;
            }
            self.iterations += 1;
            for &joint in path[..path.len() - 1].iter().rev() {
                self.visit(joint);
                watch(joint, self.armature);
            }
            // The tip itself cannot turn toward the target, but it may slide.
            if let Some(&tip) = path.last() {
                self.visit(tip);
            }
        }
        self.error()
    }

    fn visit(&mut self, node: usize) {
        let tip = util::position(self.armature, self.end_effector_idx);
        let axis = match &self.armature.tree().nodes[node].data.joint {
            JointVariant::Prismatic(j) => [j.axis.0, j.axis.1, j.axis.2],
            JointVariant::Prismatic2d(j) => [j.axis.0, j.axis.1, 0.0],
            _ => {
                let here = util::position(self.armature, node);
                let pair = (sub(tip, here), sub(self.target, here));
                util::turn_joint(self.armature, node, &[pair], self.max_rotation_rad);
                return;
            }
        };
        let world = util::parent_direction(self.armature, node, axis);
        let by = dot(world, sub(self.target, tip));
        match &mut self.armature.tree_mut().nodes[node].data.joint {
            JointVariant::Prismatic(j) => j.offset += by,
            JointVariant::Prismatic2d(j) => j.offset += by,
            _ => {}
        }
        self.armature.update_kinematics_from(node);
    }

    fn error(&self) -> f32 {
        len(sub(
            util::position(self.armature, self.end_effector_idx),
            self.target,
        ))
    }
}
