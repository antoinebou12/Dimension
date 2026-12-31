//! FABRIK, finished by constrained optimization.
//!
//! After Xu et al., "A Combined Inverse Kinematics Algorithm Using FABRIK with Optimization"
//! (arXiv:2209.02532). FABRIK gets close to the target in a few cheap iterations but is slow to
//! finish and handles joint limits poorly. If it has not arrived after
//! [`with_nl`](FabrikSqpIk::with_nl) iterations, its pose becomes the start of a sequential
//! quadratic program: each step minimizes the linearized error `‖J Δθ − r‖² + λ²‖Δθ‖²` subject
//! to the joint limits. Joints that would leave their range are held (*active set*) and the
//! step is solved again with the rest.

use mathlib::Vector3f;

use super::fabrik::FabrikIk;
use super::jacobian::JacobianIk;
use crate::armature::Armature;

/// FABRIK followed by a constrained least-squares solver.
pub struct FabrikSqpIk<'a> {
    armature: &'a mut Armature,
    end_effector_idx: usize,
    target: Vector3f,
    nl: usize,
    tolerance: f32,
    max_iters_fallback: usize,
    iterations: usize,
}

impl<'a> FabrikSqpIk<'a> {
    /// Creates a FABRIK+SQP solver.
    pub fn new(armature: &'a mut Armature, end_effector_idx: usize, target: Vector3f) -> Self {
        Self {
            armature,
            end_effector_idx,
            target,
            nl: 10,
            tolerance: 1e-5,
            max_iters_fallback: 50,
            iterations: 0,
        }
    }

    /// Sets how many FABRIK iterations to run before switching. The paper uses 5 in 2D and 15
    /// in 3D.
    #[must_use]
    pub fn with_nl(mut self, nl: usize) -> Self {
        self.nl = nl;
        self
    }

    /// Sets the distance to the target at which the solver stops.
    #[must_use]
    pub fn with_tolerance(mut self, tol: f32) -> Self {
        self.tolerance = tol;
        self
    }

    /// Sets maximum iterations of the optimization.
    #[must_use]
    pub fn with_max_iters_fallback(mut self, n: usize) -> Self {
        self.max_iters_fallback = n;
        self
    }

    /// Iterations of both parts in the last [`solve`](Self::solve).
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Moves the arm toward the target. Returns the remaining distance of the tip.
    pub fn solve(&mut self) -> f32 {
        let target = || self.target.clone();
        let mut start = FabrikIk::new(self.armature, self.end_effector_idx, target())
            .with_max_iters(self.nl)
            .with_tolerance(self.tolerance);
        let error = start.solve();
        self.iterations = start.iterations();
        if error <= self.tolerance {
            return error;
        }
        let mut finish = JacobianIk::new(self.armature, self.end_effector_idx, target())
            .with_max_iters(self.max_iters_fallback)
            .with_tolerance(self.tolerance)
            // FABRIK has done the long way, so small damping is safe and converges fast.
            .with_damping(1e-4);
        let error = finish.solve();
        self.iterations += finish.iterations();
        error
    }
}
