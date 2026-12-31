//! Halley / QuIK-style IK solver for serial chains (6D pose goals).
//!
//! Based on “Fast and Robust Inverse Kinematics of Serial Robots Using Halley’s Method”
//! (S. Lloyd et al., IEEE T-RO 2022). Uses a damped Newton step followed by a
//! third-order correction via the geometric Hessian. Unlike the QuIK C++/ROS implementation
//! (DH parameters, tool frame), this solver works on the crate's tree armature with a
//! full 4×4 target pose.

use super::chain::{
    path_dofs, pose_jacobian, pose_jacobian_after, restricted, step_within_limits, stepped,
};
use super::util;
use crate::armature::Armature;
use mathlib::{
    Matrix, Matrix4f, Storage, Vector, clamp_twist, damped_least_squares, pose_twist_error,
};

/// Halley inverse-kinematics solver for serial chains.
pub struct HalleyIk<'a> {
    armature: &'a mut Armature,
    end_effector_idx: usize,
    target: Matrix4f,
    max_iters: usize,
    tolerance: f32,
    lambda_sq: f64,
    /// `None`: a quarter of the arm's length.
    max_linear_step: Option<f32>,
    max_angular_step: f32,
    min_step_norm: f32,
    /// When true, zero the angular error component so the solver focuses only on position.
    position_only: bool,
    iterations: usize,
}

impl<'a> HalleyIk<'a> {
    /// Creates a Halley IK solver with default tolerances.
    pub fn new(armature: &'a mut Armature, end_effector_idx: usize, target: Matrix4f) -> Self {
        Self {
            armature,
            end_effector_idx,
            target,
            max_iters: 32,
            tolerance: 1e-4,
            lambda_sq: 1e-8,
            max_linear_step: None,
            max_angular_step: 0.25,
            min_step_norm: 1e-6,
            position_only: false,
            iterations: 0,
        }
    }

    /// Sets maximum iterations.
    #[must_use]
    pub fn with_max_iters(mut self, max_iters: usize) -> Self {
        self.max_iters = max_iters;
        self
    }

    /// Sets convergence tolerance on the 6D twist norm.
    #[must_use]
    pub fn with_tolerance(mut self, tolerance: f32) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Sets the damping term (λ²) used by the damped least-squares solves.
    #[must_use]
    pub fn with_damping(mut self, lambda_sq: f64) -> Self {
        self.lambda_sq = lambda_sq;
        self
    }

    /// Sets how far the tip may move and turn per iteration (meters and radians). The default is
    /// a quarter of the arm's length and 0.25 rad.
    #[must_use]
    pub fn with_step_limits(mut self, max_linear: f32, max_angular: f32) -> Self {
        self.max_linear_step = Some(max_linear);
        self.max_angular_step = max_angular;
        self
    }

    /// Sets the minimum joint-space step norm before giving up.
    #[must_use]
    pub fn with_min_step(mut self, min_step_norm: f32) -> Self {
        self.min_step_norm = min_step_norm;
        self
    }

    /// When true, zero the angular error component so the solver focuses only on position.
    /// Use when the target has identity rotation (e.g. position-only goals).
    #[must_use]
    pub fn with_position_only(mut self, position_only: bool) -> Self {
        self.position_only = position_only;
        self
    }

    /// Updates the target pose.
    pub fn set_target(&mut self, target: Matrix4f) {
        self.target = target;
    }

    /// Iterations of the last [`solve`](Self::solve).
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Runs Halley iterations, returning the final pose error magnitude.
    pub fn solve(&mut self) -> f32 {
        let mut best_err = f32::MAX;
        self.armature.update_kinematics();
        if self.position_only {
            let path = self.armature.path_to(self.end_effector_idx);
            let target = [0, 1, 2].map(|k| self.target.get(k, 3));
            util::unlock(self.armature, &path, target);
        }
        let mut best_state = self.armature.pack();

        self.iterations = 0;
        while self.iterations < self.max_iters {
            self.armature.update_kinematics();
            let current_tf = self.current_transform();
            let mut error = pose_twist_error(&current_tf, &self.target);
            if self.position_only {
                for i in 3..6 {
                    error.set(i, 0.0);
                }
            }
            let err_norm = twist_norm(&error);
            if err_norm < best_err {
                best_err = err_norm;
                best_state = self.armature.pack();
            }
            if err_norm < self.tolerance {
                break;
            }
            self.iterations += 1;

            let path = self.armature.path_to(self.end_effector_idx);
            let dof_total: usize = path
                .iter()
                .map(|&i| self.armature.tree().nodes[i].data.joint.dof_count())
                .sum();
            if dof_total == 0 {
                break;
            }

            let dofs = path_dofs(self.armature, &path);
            let jacobian = pose_jacobian(&dofs);

            let mut solve_error = error.clone();
            let max_linear = self
                .max_linear_step
                .unwrap_or_else(|| 0.25 * util::reach(self.armature, &path));
            clamp_twist(&mut solve_error, max_linear, self.max_angular_step);
            let error_f64 = to_f64(&solve_error);

            // Without a goal for the orientation, the rows of the angular velocity do not count.
            // Keeping them with zero error would forbid any rotation of the tip.
            let rows = if self.position_only { 3 } else { 6 };
            let goal = Vector::from_slice(&error_f64.data()[..rows]);
            let solve = |jacobian: &Matrix<f64>| {
                step_within_limits(self.armature, &path, |blocked| {
                    let j = restricted(jacobian, blocked, rows);
                    damped_least_squares(&j, &goal, self.lambda_sq).ok()
                })
            };
            let Some(newton_step) = solve(&jacobian) else {
                break;
            };
            if vector_norm(&newton_step) < f64::from(self.min_step_norm) {
                break;
            }

            // Halley: solve again with the Jacobian expected halfway through the step.
            let mut half = newton_step.clone();
            scale_vector(&mut half, 0.5);
            let halley_step =
                solve(&pose_jacobian_after(&dofs, &half)).unwrap_or_else(|| newton_step.clone());

            match self.try_step(&halley_step, err_norm) {
                Some(new_err) => {
                    if new_err < best_err {
                        best_err = new_err;
                        best_state = self.armature.pack();
                    }
                }
                None => {
                    if let Some(new_err) = self.try_step(&newton_step, err_norm) {
                        if new_err < best_err {
                            best_err = new_err;
                            best_state = self.armature.pack();
                        }
                    } else {
                        break;
                    }
                }
            }
        }

        self.armature.unpack(&best_state);
        self.armature.update_kinematics();
        best_err
    }

    fn current_transform(&self) -> Matrix4f {
        self.armature.tree().nodes[self.end_effector_idx]
            .data
            .world_transform
            .clone()
    }

    fn try_step(&mut self, delta: &Vector<f64>, current_err: f32) -> Option<f32> {
        let path = self.armature.path_to(self.end_effector_idx);
        let theta = self.armature.pack();
        const ALPHAS: [f32; 6] = [1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125];
        for alpha in ALPHAS {
            let theta_new = stepped(self.armature, &path, &theta, delta, alpha);
            self.armature.unpack(&theta_new);
            let new_tf = self.current_transform();
            let mut new_twist = pose_twist_error(&new_tf, &self.target);
            if self.position_only {
                for i in 3..6 {
                    new_twist.set(i, 0.0);
                }
            }
            let new_err = twist_norm(&new_twist);
            if new_err < current_err {
                return Some(new_err);
            }
        }
        self.armature.unpack(&theta);
        self.armature.update_kinematics();
        None
    }
}

fn twist_norm(v: &Vector<f32>) -> f32 {
    let mut sum = 0.0;
    for i in 0..v.rows() {
        let val = v.get(i);
        sum += val * val;
    }
    sum.sqrt()
}

fn to_f64(v: &Vector<f32>) -> Vector<f64> {
    let mut out = Vector::with_capacity(v.rows());
    for i in 0..v.rows() {
        out.set(i, f64::from(v.get(i)));
    }
    out
}

fn vector_norm(v: &Vector<f64>) -> f64 {
    let mut sum = 0.0;
    for i in 0..v.rows() {
        let val = v.get(i);
        sum += val * val;
    }
    sum.sqrt()
}

fn scale_vector(v: &mut Vector<f64>, scale: f64) {
    for i in 0..v.rows() {
        v.set(i, v.get(i) * scale);
    }
}

/// Returns the Gauss-Newton Hessian H = J^T J from the 6×n geometric Jacobian, the size n,
/// and the 6D twist error norm. Use for visualization (e.g. heatmap) when using Halley solver.
///
/// Returns `None` if the path to the end-effector has zero DOF.
#[must_use]
pub fn halley_hessian_snapshot(
    armature: &mut Armature,
    end_effector_idx: usize,
    target: Matrix4f,
) -> Option<(Vec<f64>, usize, f32)> {
    armature.update_kinematics();
    let current_tf = armature.tree().nodes[end_effector_idx]
        .data
        .world_transform
        .clone();
    let path = armature.path_to(end_effector_idx);
    let dof_total: usize = path
        .iter()
        .map(|&i| armature.tree().nodes[i].data.joint.dof_count())
        .sum();
    if dof_total == 0 {
        return None;
    }
    let jacobian = pose_jacobian(&path_dofs(armature, &path));
    // H = J^T J: J is 6×n, J^T is n×6, H is n×n
    let n = jacobian.cols();
    let j_t = jacobian.transpose();
    let mut h = Matrix::with_storage(n, n, Storage::Column);
    j_t.mul_into(&jacobian, &mut h);
    let mut flat = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            flat.push(h.get(i, j));
        }
    }
    let error = pose_twist_error(&current_tf, &target);
    let err = twist_norm(&error);
    Some((flat, n, err))
}
