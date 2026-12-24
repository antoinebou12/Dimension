//! Derivatives of the tip of a chain with respect to its joints.
//!
//! Turning a joint about a world axis `w` through `p` moves the tip `e` with velocity
//! `w × (e − p)`; sliding along `w` moves it with velocity `w`. These are the columns of the
//! Jacobian. A spherical joint counts as three turns about its own x, y and z axis, one after
//! the other.

use mathlib::cg::vector3;
use mathlib::math3d::Vector3f;
use mathlib::{Matrix, Matrix4f, Quat4f, Storage, Vector, vec3_cross_f64};

use crate::armature::{Armature, JointVariant};

/// One degree of freedom of a chain.
#[derive(Clone, Copy, Debug)]
pub struct Dof {
    /// Velocity of the tip: a column of the position Jacobian.
    pub column: [f64; 3],
    /// Axis in world coordinates.
    pub axis: [f64; 3],
    /// Slides along the axis instead of turning about it.
    pub slides: bool,
}

/// Lists the degrees of freedom from the root to the last node of `path`.
pub fn path_dofs(armature: &Armature, path: &[usize]) -> Vec<Dof> {
    let nodes = &armature.tree().nodes;
    let Some(tip) = path.last().map(|n| origin(&nodes[*n].data.world_transform)) else {
        return Vec::new();
    };
    let mut dofs = Vec::new();
    for &idx in path {
        let node = &nodes[idx];
        let world = &node.data.world_transform;
        let from = origin(world);
        let arm = [0, 1, 2].map(|k| tip[k] - from[k]);
        let mut turn = |x: f32, y: f32, z: f32| {
            let axis = direction(world, [x, y, z]);
            dofs.push(Dof {
                column: vec3_cross_f64(&axis, &arm),
                axis,
                slides: false,
            });
        };
        let slide = |x: f32, y: f32, z: f32| {
            // The offset is applied before the joint's own rotation, so the parent's frame counts.
            let axis = match node.parent {
                Some(p) => direction(&nodes[p].data.world_transform, [x, y, z]),
                None => [x, y, z].map(f64::from),
            };
            Dof {
                column: axis,
                axis,
                slides: true,
            }
        };
        match &node.data.joint {
            JointVariant::Revolute(j) => turn(j.axis.0, j.axis.1, j.axis.2),
            JointVariant::Revolute2d(_) => turn(0.0, 0.0, 1.0),
            JointVariant::Spherical(_) => {
                turn(1.0, 0.0, 0.0);
                turn(0.0, 1.0, 0.0);
                turn(0.0, 0.0, 1.0);
            }
            JointVariant::Prismatic(j) => dofs.push(slide(j.axis.0, j.axis.1, j.axis.2)),
            JointVariant::Prismatic2d(j) => dofs.push(slide(j.axis.0, j.axis.1, 0.0)),
            JointVariant::Fixed(_) | JointVariant::Fixed2d(_) => {}
        }
    }
    dofs
}

fn origin(m: &Matrix4f) -> [f64; 3] {
    [0, 1, 2].map(|k| f64::from(m.get(k, 3)))
}

fn direction(m: &Matrix4f, v: [f32; 3]) -> [f64; 3] {
    [0, 1, 2].map(|r| {
        let sum = m.get(r, 0) * v[0] + m.get(r, 1) * v[1] + m.get(r, 2) * v[2];
        f64::from(sum)
    })
}

/// Position Jacobian (3 rows, one column per degree of freedom).
pub fn position_jacobian(dofs: &[Dof]) -> Matrix<f64> {
    let mut jac = Matrix::with_storage(3, dofs.len(), Storage::Column);
    for (col, dof) in dofs.iter().enumerate() {
        for (row, value) in dof.column.iter().enumerate() {
            jac.set(row, col, *value);
        }
    }
    jac
}

/// Pose Jacobian (6 rows): velocity of the tip, then its angular velocity.
pub fn pose_jacobian(dofs: &[Dof]) -> Matrix<f64> {
    let mut jac = Matrix::with_storage(6, dofs.len(), Storage::Column);
    for (col, dof) in dofs.iter().enumerate() {
        for row in 0..3 {
            jac.set(row, col, dof.column[row]);
            jac.set(row + 3, col, if dof.slides { 0.0 } else { dof.axis[row] });
        }
    }
    jac
}

/// Second derivative of the tip position with respect to two degrees of freedom.
///
/// The one closer to the root carries the motion of the other along: `w × column`.
pub fn curvature(dofs: &[Dof], i: usize, j: usize) -> [f64; 3] {
    let (near, far) = (&dofs[i.min(j)], &dofs[i.max(j)]);
    if near.slides {
        [0.0; 3]
    } else {
        vec3_cross_f64(&near.axis, &far.column)
    }
}

/// Pose Jacobian after a step, to first order in the step.
pub fn pose_jacobian_after(dofs: &[Dof], step: &Vector<f64>) -> Matrix<f64> {
    let mut jac = pose_jacobian(dofs);
    for k in 0..dofs.len() {
        for i in 0..dofs.len() {
            let bend = curvature(dofs, i, k);
            // Turning about an ancestor also turns the axis of joint k.
            let tilt = if i < k && !dofs[i].slides && !dofs[k].slides {
                vec3_cross_f64(&dofs[i].axis, &dofs[k].axis)
            } else {
                [0.0; 3]
            };
            for row in 0..3 {
                jac.set(row, k, jac.get(row, k) + step.get(i) * bend[row]);
                jac.set(row + 3, k, jac.get(row + 3, k) + step.get(i) * tilt[row]);
            }
        }
    }
    jac
}

/// Joint state, in the order of [`Armature::pack`], after moving the joints of `path` by
/// `alpha · step`. Limits are applied by [`Armature::unpack`].
pub fn stepped(
    armature: &Armature,
    path: &[usize],
    theta: &[f32],
    step: &Vector<f64>,
    alpha: f32,
) -> Vec<f32> {
    let mut out = theta.to_vec();
    let mapping = armature.path_to_dfs_dof_mapping(path);
    let mut at = 0;
    for &idx in path {
        let joint = &armature.tree().nodes[idx].data.joint;
        let dof = joint.dof_count();
        let by = |k: usize| alpha * step.get(at + k) as f32;
        if let JointVariant::Spherical(_) = joint {
            let start = mapping[at];
            let v = &theta[start..start + 3];
            let mut q = turn(vector3(v[0], v[1], v[2]));
            for (k, axis) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
                .iter()
                .enumerate()
            {
                let [x, y, z] = axis.map(|c: f32| c * by(k));
                q = q * turn(vector3(x, y, z));
            }
            let v = q.normalize().to_scaled_axis();
            for k in 0..3 {
                out[start + k] = v.get(k);
            }
        } else {
            for k in 0..dof {
                out[mapping[at + k]] += by(k);
            }
        }
        at += dof;
    }
    out
}

fn turn(scaled_axis: Vector3f) -> Quat4f {
    let angle = scaled_axis.norm();
    if angle < 1e-12 {
        return Quat4f::identity();
    }
    Quat4f::from_axis_angle(&(1.0 / angle * &scaled_axis), angle)
}

/// Solves for a step that does not push joints beyond their limits.
///
/// `solve` gets the degrees of freedom that may not move and returns a step. Joints that sit at
/// a limit and want to leave their range are blocked, and the others make up for them.
pub fn step_within_limits(
    armature: &Armature,
    path: &[usize],
    mut solve: impl FnMut(&[bool]) -> Option<Vector<f64>>,
) -> Option<Vector<f64>> {
    // Room to move down and up. Only hinges have limits.
    let mut room = Vec::new();
    for &idx in path {
        let joint = &armature.tree().nodes[idx].data.joint;
        let hinge = match joint {
            JointVariant::Revolute(j) => Some((j.angle, j.angle_min, j.angle_max)),
            JointVariant::Revolute2d(j) => Some((j.angle, j.angle_min, j.angle_max)),
            _ => None,
        };
        let free = (f32::INFINITY, f32::INFINITY);
        room.extend(match hinge {
            Some((a, min, max)) => vec![(
                min.map_or(f32::INFINITY, |m| a - m),
                max.map_or(f32::INFINITY, |m| m - a),
            )],
            None => vec![free; joint.dof_count()],
        });
    }
    let mut blocked = vec![false; room.len()];
    loop {
        let step = solve(&blocked)?;
        let mut changed = false;
        for (i, (down, up)) in room.iter().enumerate() {
            let s = step.get(i);
            if !blocked[i] && ((*down <= 1e-6 && s < 0.0) || (*up <= 1e-6 && s > 0.0)) {
                blocked[i] = true;
                changed = true;
            }
        }
        if !changed {
            return Some(step);
        }
    }
}

/// Copy of `jac` without the columns of blocked joints and with its first `rows` rows only.
pub fn restricted(jac: &Matrix<f64>, blocked: &[bool], rows: usize) -> Matrix<f64> {
    let mut out = Matrix::with_storage(rows, jac.cols(), Storage::Column);
    for (col, blocked) in blocked.iter().enumerate() {
        for row in 0..rows {
            out.set(row, col, if *blocked { 0.0 } else { jac.get(row, col) });
        }
    }
    out
}
