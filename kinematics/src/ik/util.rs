//! Turning single joints: the operation that FABRIK and CCD are made of.

use mathlib::Quat4f;
use mathlib::cg::vector3;

use super::chain::path_dofs;
use crate::armature::{Armature, JointVariant};

pub(crate) type V3 = [f32; 3];

/// Shorter vectors have no usable direction.
const EPS: f32 = 1e-9;

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|k| a[k] - b[k])
}

pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `a + s b`.
pub(crate) fn mul_add(a: V3, b: V3, s: f32) -> V3 {
    std::array::from_fn(|k| a[k] + s * b[k])
}

/// World position of a node.
pub(crate) fn position(armature: &Armature, node: usize) -> V3 {
    let m = &armature.tree().nodes[node].data.world_transform;
    [m.get(0, 3), m.get(1, 3), m.get(2, 3)]
}

/// Rotates `v` from the world into the frame of a node.
fn to_local(armature: &Armature, node: usize, v: V3) -> V3 {
    let m = &armature.tree().nodes[node].data.world_transform;
    std::array::from_fn(|k| m.get(0, k) * v[0] + m.get(1, k) * v[1] + m.get(2, k) * v[2])
}

fn rotation(axis: V3, angle: f32) -> Quat4f {
    if angle == 0.0 {
        return Quat4f::identity();
    }
    Quat4f::from_axis_angle(&vector3(axis[0], axis[1], axis[2]), angle)
}

/// Whether the joint can turn, so that its children swing around it.
pub(crate) fn can_turn(joint: &JointVariant) -> bool {
    matches!(
        joint,
        JointVariant::Revolute(_) | JointVariant::Revolute2d(_) | JointVariant::Spherical(_)
    )
}

/// Whether a hinge can turn `from` exactly onto `to`, which have the same length.
pub(crate) fn hinge_reaches(armature: &Armature, node: usize, from: V3, to: V3) -> bool {
    let axis = match &armature.tree().nodes[node].data.joint {
        JointVariant::Revolute(j) => [j.axis.0, j.axis.1, j.axis.2],
        JointVariant::Revolute2d(_) => [0.0, 0.0, 1.0],
        _ => return true,
    };
    let along = |v: V3| dot(to_local(armature, node, v), axis);
    let size = len(from);
    let turns = (size * size - along(from) * along(from)).max(0.0).sqrt() > 0.01 * size;
    turns && (along(from) - along(to)).abs() < 1e-3 * size
}

/// Turns a joint so that the first vector of each pair points along the second one.
///
/// The vectors start at the joint and are given in world coordinates. With several pairs, the
/// joint finds the best compromise. It respects its axis, its limits and `max_angle`. World
/// transforms below the joint are updated.
pub(crate) fn turn_joint(armature: &mut Armature, node: usize, pairs: &[(V3, V3)], max_angle: f32) {
    let local: Vec<(V3, V3)> = pairs
        .iter()
        .map(|(a, b)| (to_local(armature, node, *a), to_local(armature, node, *b)))
        .filter(|(a, b)| len(*a) > EPS && len(*b) > EPS)
        .collect();
    if local.is_empty() {
        return;
    }
    let joint = &mut armature.tree_mut().nodes[node].data.joint;
    let (axis, angle) = match joint {
        JointVariant::Revolute(j) => ([j.axis.0, j.axis.1, j.axis.2], &mut j.angle),
        JointVariant::Revolute2d(j) => ([0.0, 0.0, 1.0], &mut j.angle),
        JointVariant::Spherical(j) => {
            j.quat = (j.quat * best_rotation(&local, max_angle)).normalize();
            armature.update_kinematics_from(node);
            return;
        }
        _ => return,
    };
    // The best angle about a fixed axis has a closed form.
    let (mut sine, mut cosine) = (0.0, 0.0);
    for (a, b) in &local {
        sine += dot(axis, cross(*a, *b));
        cosine += dot(*a, *b) - dot(*a, axis) * dot(*b, axis);
    }
    if sine.abs() + cosine.abs() > EPS {
        *angle += sine.atan2(cosine).clamp(-max_angle, max_angle);
        joint.clamp_to_limits();
        armature.update_kinematics_from(node);
    }
}

/// Rotation that best aligns the vectors of each pair, at most `max_angle` large.
fn best_rotation(pairs: &[(V3, V3)], max_angle: f32) -> Quat4f {
    let total = if let [(a, b)] = pairs {
        shortest_rotation(*a, *b)
    } else {
        // Turn along the average misalignment until nothing is left to gain.
        let mut q = Quat4f::identity();
        for _ in 0..20 {
            let (mut turn, mut size) = ([0.0; 3], 0.0);
            for (a, b) in pairs {
                let a = rotate(&q, *a);
                turn = mul_add(turn, cross(a, *b), 1.0);
                size += len(a) * len(*b);
            }
            let sine = len(turn) / size;
            if sine < 1e-6 {
                break;
            }
            q = rotation(turn.map(|c| c / (size * sine)), sine.min(1.0).asin()) * q;
        }
        q
    };
    let axis = [total.x, total.y, total.z];
    let half_sine = len(axis);
    let angle = 2.0 * half_sine.atan2(total.w);
    if angle <= max_angle || half_sine < EPS {
        total
    } else {
        rotation(axis.map(|c| c / half_sine), max_angle)
    }
}

fn rotate(q: &Quat4f, v: V3) -> V3 {
    let u = [q.x, q.y, q.z];
    let t = cross(u, v).map(|c| 2.0 * c);
    mul_add(mul_add(v, t, q.w), cross(u, t), 1.0)
}

/// Rotates the direction of `a` onto that of `b` without any twist.
fn shortest_rotation(a: V3, b: V3) -> Quat4f {
    let axis = cross(a, b);
    let sine = len(axis);
    let cosine = dot(a, b);
    if sine > 1e-6 * cosine.abs() {
        return rotation(axis.map(|c| c / sine), sine.atan2(cosine));
    }
    if cosine >= 0.0 {
        return Quat4f::identity();
    }
    // Opposite directions: turn half a circle around any perpendicular axis.
    let other = if a[0].abs() < 0.7 * len(a) {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let axis = cross(a, other);
    let size = len(axis);
    rotation(axis.map(|c| c / size), std::f32::consts::PI)
}

/// Sum of the link lengths along a path.
pub(crate) fn reach(armature: &Armature, path: &[usize]) -> f32 {
    let link = |n: &[usize]| len(sub(position(armature, n[1]), position(armature, n[0])));
    path.windows(2).map(link).sum()
}

/// Bends the joints a little if the arm cannot start moving toward the target.
///
/// When all joints and the target lie on one line, no single turn brings the tip closer: the
/// gradient is zero and every solver would stop at once, although the arm could fold.
pub(crate) fn unlock(armature: &mut Armature, path: &[usize], target: V3) {
    let (Some(&root), Some(&tip)) = (path.first(), path.last()) else {
        return;
    };
    let reach = reach(armature, path);
    let missing = sub(target, position(armature, tip));
    let is_there = len(missing) < 1e-6 * reach;
    if is_there || len(sub(target, position(armature, root))) > 0.9999 * reach {
        return;
    }
    let useful = |column: V3| dot(column, missing).abs() > 1e-4 * reach.max(1e-6) * len(missing);
    if path_dofs(armature, path)
        .iter()
        .any(|d| useful(d.column.map(|c| c as f32)))
    {
        return;
    }
    for &node in &path[..path.len() - 1] {
        let joint = &mut armature.tree_mut().nodes[node].data.joint;
        match joint {
            JointVariant::Revolute(j) => j.angle = bend(j.angle, j.angle_max),
            JointVariant::Revolute2d(j) => j.angle = bend(j.angle, j.angle_max),
            JointVariant::Spherical(j) => {
                j.quat = j.quat * rotation([0.0, 0.6, 0.8], 0.05);
            }
            _ => {}
        }
    }
    armature.update_kinematics();
}

fn bend(angle: f32, max: Option<f32>) -> f32 {
    if max.is_some_and(|m| angle + 0.05 > m) {
        angle - 0.05
    } else {
        angle + 0.05
    }
}

/// Rotates `v` from the frame of the parent of `node` into the world.
pub(crate) fn parent_direction(armature: &Armature, node: usize, v: V3) -> V3 {
    let nodes = &armature.tree().nodes;
    match nodes[node].parent {
        Some(p) => {
            let m = &nodes[p].data.world_transform;
            std::array::from_fn(|k| m.get(k, 0) * v[0] + m.get(k, 1) * v[1] + m.get(k, 2) * v[2])
        }
        None => v,
    }
}
