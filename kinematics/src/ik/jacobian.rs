//! Jacobian-based IK using damped least-squares (with SVD fallback) and line search.
//!
//! Uses [damped_least_squares](mathlib::damped_least_squares) on the 3×N position Jacobian for
//! speed; falls back to SVD pseudoinverse when the normal equations are singular (e.g.
//! CholError::NotSPD). Step size is capped via full-step scaling (inf-norm), preserving
//! direction while respecting [max_delta_rad](JacobianIk::with_max_delta_rad). Adaptive damping
//! increases when the line search fails to improve, reducing blow-up near singularities.
//! Relative-improvement stagnation exits early when improvement over consecutive steps is tiny.
//!
//! Joints that sit at a limit and would have to leave it are held, and the others make up for
//! them.
//! Early exit uses a configurable position tolerance, consistent with
//! [FabrikIk::with_tolerance](super::fabrik::FabrikIk::with_tolerance).

use mathlib::{Vector, Vector3f, damped_least_squares, svd_econ};

use super::chain::{path_dofs, position_jacobian, restricted, step_within_limits, stepped};
use super::util;
use crate::armature::Armature;

/// Relative improvement below this over consecutive steps triggers stagnation exit.
const RELATIVE_STAGNATION_THRESHOLD: f32 = 1e-4;
/// Maximum damping when adapting (avoid overly small steps).
const MAX_DAMPING: f64 = 1.0;
/// Damping multiplier when line search finds no improving step.
const DAMPING_INCREASE_FACTOR: f64 = 2.0;

/// Jacobian IK solver (damped least-squares + line search).
pub struct JacobianIk<'a> {
    armature: &'a mut Armature,
    end_effector_idx: usize,
    target: Vector3f,
    max_iters: usize,
    /// Position error threshold for early exit (stop when error < tolerance), same as FABRIK.
    tolerance: f32,
    /// Damping for damped least-squares; increased adaptively when line search fails.
    damping: f64,
    /// Cap on step size (inf-norm of d_theta in radians); None = no cap.
    max_delta_rad: Option<f32>,
    iterations: usize,
}

impl<'a> JacobianIk<'a> {
    /// Creates a Jacobian IK solver.
    pub fn new(armature: &'a mut Armature, end_effector_idx: usize, target: Vector3f) -> Self {
        Self {
            armature,
            end_effector_idx,
            target,
            max_iters: 50,
            tolerance: 1e-5,
            damping: 1e-2,
            max_delta_rad: Some(0.5),
            iterations: 0,
        }
    }

    /// Sets maximum iterations.
    #[must_use]
    pub fn with_max_iters(mut self, n: usize) -> Self {
        self.max_iters = n;
        self
    }

    /// Sets damping for damped least-squares (default 1e-2). Larger values give smaller steps.
    #[must_use]
    pub fn with_damping(mut self, damping: f64) -> Self {
        self.damping = damping;
        self
    }

    /// Sets maximum joint delta per step in radians (default 0.5). None disables clamping.
    #[must_use]
    pub fn with_max_delta_rad(mut self, max: Option<f32>) -> Self {
        self.max_delta_rad = max;
        self
    }

    /// Sets position tolerance for early exit; solver stops when error is below this (same as FABRIK).
    #[must_use]
    pub fn with_tolerance(mut self, tol: f32) -> Self {
        self.tolerance = tol;
        self
    }

    /// Updates the target position.
    pub fn set_target(&mut self, target: Vector3f) {
        self.target = target;
    }

    /// Iterations of the last [`solve`](Self::solve).
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Performs one or more IK steps; returns final error magnitude.
    ///
    /// Stops when error is below tolerance, or when relative improvement is below
    /// threshold for two consecutive improving steps, or after three non-improving steps, or max_iters.
    pub fn solve(&mut self) -> f32 {
        let mut best_err = f32::MAX;
        let mut stagnant = 0u32;
        let mut small_improvement_count = 0u32;
        let mut current_damping = self.damping;
        self.armature.update_kinematics();
        let path = self.armature.path_to(self.end_effector_idx);
        let target = [0, 1, 2].map(|k| self.target.get(k));
        util::unlock(self.armature, &path, target);
        let start =
            self.delta_to_target(&self.armature.end_effector_position(self.end_effector_idx));
        let start = self.norm3(start.get(0), start.get(1), start.get(2));
        self.iterations = 0;
        if start < self.tolerance {
            return start;
        }
        while self.iterations < self.max_iters {
            self.iterations += 1;
            let err = self.step(&mut current_damping);
            if err < self.tolerance {
                return err;
            }
            if err < best_err {
                let prev = best_err;
                best_err = err;
                stagnant = 0;
                if prev < f32::MAX {
                    let rel = (prev - err) / (prev + 1e-9f32);
                    if rel < RELATIVE_STAGNATION_THRESHOLD {
                        small_improvement_count += 1;
                        if small_improvement_count >= 2 {
                            break;
                        }
                    } else {
                        small_improvement_count = 0;
                    }
                }
            } else {
                stagnant += 1;
                small_improvement_count = 0;
                if stagnant >= 3 {
                    break;
                }
            }
        }
        best_err
    }

    /// Performs one IK step; returns error magnitude after the step.
    /// Updates `current_damping` when line search fails (increase) or succeeds (reset to base).
    pub fn step(&mut self, current_damping: &mut f64) -> f32 {
        self.armature.update_kinematics();
        let ee = self.armature.end_effector_position(self.end_effector_idx);
        let dx = self.delta_to_target(&ee);
        let err = self.norm3(dx.get(0), dx.get(1), dx.get(2));
        if err < 1e-6 {
            return err;
        }

        let path = self.armature.path_to(self.end_effector_idx);
        let dof_total: usize = path
            .iter()
            .map(|&i| self.armature.tree().nodes[i].data.joint.dof_count())
            .sum();
        if dof_total == 0 {
            return err;
        }

        let j_pos = position_jacobian(&path_dofs(self.armature, &path));
        let mut dx_v = Vector::with_capacity(3);
        dx_v.set(0, dx.get(0) as f64);
        dx_v.set(1, dx.get(1) as f64);
        dx_v.set(2, dx.get(2) as f64);

        let step = step_within_limits(self.armature, &path, |blocked| {
            let j = restricted(&j_pos, blocked, 3);
            Some(match damped_least_squares(&j, &dx_v, *current_damping) {
                Ok(x) => x,
                Err(_) => svd_solve(&svd_econ(&j), &dx, *current_damping),
            })
        });
        let Some(mut step) = step else {
            return err;
        };

        if let Some(max_d) = self.max_delta_rad {
            let largest = (0..step.rows()).fold(0.0_f64, |m, i| m.max(step.get(i).abs()));
            let max_d = f64::from(max_d);
            if largest > max_d {
                for i in 0..step.rows() {
                    step.set(i, step.get(i) * max_d / largest);
                }
            }
        }

        let theta = self.armature.pack();
        let mut best_err_new = err;
        let mut best_theta_new = theta.clone();
        const ALPHAS: [f32; 4] = [1.0, 0.5, 0.25, 0.125];
        for alpha in ALPHAS {
            let theta_new = stepped(self.armature, &path, &theta, &step, alpha);
            self.armature.unpack(&theta_new);
            let ee_new = self.armature.end_effector_position(self.end_effector_idx);
            let dx_new = self.delta_to_target(&ee_new);
            let err_new = self.norm3(dx_new.get(0), dx_new.get(1), dx_new.get(2));
            if err_new < err {
                *current_damping = self.damping;
                return err_new;
            }
            if err_new < best_err_new {
                best_err_new = err_new;
                best_theta_new = theta_new;
            }
        }
        *current_damping = (*current_damping * DAMPING_INCREASE_FACTOR).min(MAX_DAMPING);
        self.armature.unpack(&best_theta_new);
        self.armature.update_kinematics();
        best_err_new
    }

    fn delta_to_target(&self, ee: &Vector3f) -> Vector3f {
        let mut d = Vector3f::with_capacity(3);
        d.set(0, self.target.get(0) - ee.get(0));
        d.set(1, self.target.get(1) - ee.get(1));
        d.set(2, self.target.get(2) - ee.get(2));
        d
    }

    fn norm3(&self, x: f32, y: f32, z: f32) -> f32 {
        (x * x + y * y + z * z).sqrt()
    }
}

/// Damped pseudoinverse: `V · diag(σ / (σ² + λ²)) · Uᵀ · dx`.
fn svd_solve(svd: &mathlib::SvdEcon, dx: &Vector3f, damping: f64) -> Vector<f64> {
    let (u, v, sigma) = (svd.u(), svd.v(), svd.sigma());
    let mut step = Vector::with_capacity(v.rows());
    step.resize(v.rows());
    for k in 0..sigma.rows() {
        let s = sigma.get(k);
        let denominator = s * s + damping;
        if denominator < 1e-20 {
            continue;
        }
        let along: f64 = (0..3).map(|r| u.get(r, k) * f64::from(dx.get(r))).sum();
        for i in 0..v.rows() {
            step.set(i, step.get(i) + v.get(i, k) * s * along / denominator);
        }
    }
    step
}

/// Returns the position Jacobian J (3×n) for the current armature state and target.
/// Use for visualization (e.g. heatmap) when using the Jacobian solver.
///
/// Returns row-major flat data (3×n), rows=3, cols=n, and current position error magnitude.
/// Returns `None` if the path to the end-effector has zero DOF.
#[must_use]
pub fn jacobian_snapshot(
    armature: &mut Armature,
    end_effector_idx: usize,
    target: Vector3f,
) -> Option<(Vec<f64>, usize, usize, f32)> {
    armature.update_kinematics();
    let ee = armature.end_effector_position(end_effector_idx);
    let path = armature.path_to(end_effector_idx);
    let dof_total: usize = path
        .iter()
        .map(|&i| armature.tree().nodes[i].data.joint.dof_count())
        .sum();
    if dof_total == 0 {
        return None;
    }
    let j_pos = position_jacobian(&path_dofs(armature, &path));
    let rows = 3;
    let cols = j_pos.cols();
    let mut flat = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        for j in 0..cols {
            flat.push(j_pos.get(i, j));
        }
    }
    let r = [
        target.get(0) as f64 - ee.get(0) as f64,
        target.get(1) as f64 - ee.get(1) as f64,
        target.get(2) as f64 - ee.get(2) as f64,
    ];
    let err = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt() as f32;
    Some((flat, rows, cols, err))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::armature::{Armature, JointData, JointVariant};
    use crate::joints::{RevoluteJoint, SphericalJoint};
    use mathlib::Quat4f;
    use mathlib::cg::vector3;

    #[test]
    fn jacobian_snapshot_returns_3xn_and_error() {
        let root = JointData::new(JointVariant::Spherical(SphericalJoint::new(
            vector3(0.0, 0.0, 0.0),
            Quat4f::identity(),
        )));
        let mut arm = Armature::new(root);
        arm.add_child(
            0,
            1,
            JointData::new(JointVariant::Revolute(RevoluteJoint::new(
                vector3(0.5, 0.0, 0.0),
                (0.0, 1.0, 0.0),
                0.1,
            ))),
        );
        let target = vector3(0.6, 0.1, 0.0);
        let snap = jacobian_snapshot(&mut arm, 1, target);
        let Some((data, rows, cols, err)) = snap else {
            panic!("jacobian_snapshot should return Some for this chain");
        };
        assert_eq!(rows, 3);
        assert!(cols >= 1);
        assert_eq!(data.len(), rows * cols);
        assert!(err >= 0.0);
    }
}
