//! FABRIK (Forward And Backward Reaching Inverse Kinematics).
//!
//! After A. Aristidou and J. Lasenby, "FABRIK: A fast, iterative solver for the Inverse
//! Kinematics problem", *Graphical Models* 73(5), 2011. The solver treats joints as points that
//! are held together by links of fixed length. One iteration has three parts:
//!
//! 1. **Inward**: put the tip on the target, then drag each joint toward its child until the
//!    link has its length again. This moves the root away from its place.
//! 2. **Outward**: put the root back and do the same in the other direction.
//! 3. **Write back**: turn the real joints toward the points. Hinges only turn about their axis
//!    and within their limits, so the arm may not reach the points. The next iteration starts
//!    from where the arm really is.
//!
//! Without the third step in the loop, the points of an arm with hinges drift away from any
//! pose that the arm can take.
//!
//! An arm with several tips works the same way: where it branches, the inward pass takes the
//! average of what the branches ask for.
//!
//! Fixed and sliding joints keep their shape and move with the last joint that turns. A target
//! that is too far away is pulled onto the sphere the arm can reach.

use mathlib::Vector3f;

use super::util::{self, V3, dot, len, mul_add, sub};
use crate::armature::Armature;

/// Limits the direction from a joint to its child to a cone (section 4.3 of the paper).
#[derive(Clone, Debug)]
pub struct JointConeConstraint {
    /// Index of the joint.
    pub parent_idx: usize,
    /// Index of its child on the way to the tip.
    pub child_idx: usize,
    /// Axis of the cone in world coordinates. It does not have to be normalized.
    pub axis: Vector3f,
    /// Largest angle between the axis and the link, in radians.
    pub half_angle_rad: f32,
}

/// Part of a FABRIK iteration, for [`FabrikIk::solve_with`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FabrikPass {
    /// The points after dragging them from the target to the root.
    Inward,
    /// The points after dragging them back from the root to the tip.
    Outward,
    /// Where the joints of the arm are after turning them toward the points.
    WriteBack,
}

/// FABRIK solver for one tip and a target position.
///
/// # Examples
///
/// ```
/// use kinematics::{Armature, FabrikIk, JointData, JointVariant, Revolute2dJoint};
/// use mathlib::cg::vector3;
///
/// let joint = |x| JointData::new(JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.3)));
/// let mut arm = Armature::new(joint(0.0));
/// arm.add_child(0, 1, joint(1.0));
/// arm.add_child(1, 2, joint(1.0));
/// arm.update_kinematics();
/// let error = FabrikIk::new(&mut arm, 2, vector3(0.5, 1.2, 0.0)).solve();
/// assert!(error < 1e-3);
/// ```
pub struct FabrikIk<'a> {
    armature: &'a mut Armature,
    end_effector_idx: usize,
    target: V3,
    settings: Settings,
    iterations: usize,
}

struct Settings {
    max_iters: usize,
    tolerance: f32,
    stagnation_threshold: f32,
    cones: Vec<JointConeConstraint>,
}

impl<'a> FabrikIk<'a> {
    /// Creates a FABRIK solver.
    pub fn new(armature: &'a mut Armature, end_effector_idx: usize, target: Vector3f) -> Self {
        Self {
            armature,
            end_effector_idx,
            target: to_array(&target),
            settings: Settings {
                max_iters: 20,
                tolerance: 1e-5,
                stagnation_threshold: 1e-4,
                cones: Vec::new(),
            },
            iterations: 0,
        }
    }

    /// Keeps the link from `parent_idx` to `child_idx` within `half_angle_rad` of `axis`, which
    /// is given in world coordinates.
    #[must_use]
    pub fn with_joint_cone(
        mut self,
        parent_idx: usize,
        child_idx: usize,
        axis: Vector3f,
        half_angle_rad: f32,
    ) -> Self {
        self.settings.cones.push(JointConeConstraint {
            parent_idx,
            child_idx,
            axis,
            half_angle_rad,
        });
        self
    }

    /// Sets maximum iterations.
    #[must_use]
    pub fn with_max_iters(mut self, n: usize) -> Self {
        self.settings.max_iters = n;
        self
    }

    /// Sets the distance to the target at which the solver stops.
    #[must_use]
    pub fn with_tolerance(mut self, tol: f32) -> Self {
        self.settings.tolerance = tol;
        self
    }

    /// Stops when an iteration improves the error by less than this share of it.
    #[must_use]
    pub fn with_stagnation_threshold(mut self, threshold: f32) -> Self {
        self.settings.stagnation_threshold = threshold;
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

    /// Like [`solve`](Self::solve), and shows every pass to `watch`: which pass it was, and the
    /// points as pairs of node index and position.
    pub fn solve_with(&mut self, mut watch: impl FnMut(FabrikPass, &[(usize, [f32; 3])])) -> f32 {
        let targets = [(self.end_effector_idx, self.target)];
        self.iterations = 0;
        reach(self.armature, &targets, &self.settings, |pass, points| {
            self.iterations += usize::from(pass == FabrikPass::WriteBack);
            watch(pass, points);
        })
    }

    /// Solves for several tips at once, given as pairs of node index and target position.
    ///
    /// Returns the largest remaining distance of a tip.
    pub fn multi_target(
        armature: &mut Armature,
        targets: &[(usize, Vector3f)],
        max_iters: usize,
        tolerance: f32,
    ) -> f32 {
        let targets: Vec<(usize, V3)> = targets.iter().map(|(n, t)| (*n, to_array(t))).collect();
        let settings = Settings {
            max_iters,
            tolerance,
            stagnation_threshold: 1e-4,
            cones: Vec::new(),
        };
        reach(armature, &targets, &settings, |_, _| {})
    }
}

fn to_array(v: &Vector3f) -> V3 {
    [v.get(0), v.get(1), v.get(2)]
}

/// A joint that turns, or a tip.
struct Point {
    node: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    /// Distance to the parent point.
    length: f32,
    target: Option<V3>,
    cone: Option<(V3, f32)>,
}

/// Lists the points of all paths to the tips. Parents come before their children.
fn points(
    armature: &Armature,
    targets: &[(usize, V3)],
    cones: &[JointConeConstraint],
) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    for &(tip, target) in targets {
        let path = armature.path_to(tip);
        let mut parent: Option<usize> = None;
        let mut cone = None;
        for (k, &node) in path.iter().enumerate() {
            let joint = &armature.tree().nodes[node].data.joint;
            if node != tip && !util::can_turn(joint) {
                continue;
            }
            let known = points.iter().position(|p| p.node == node);
            let index = known.unwrap_or_else(|| {
                points.push(Point {
                    node,
                    parent,
                    children: Vec::new(),
                    length: 0.0,
                    target: None,
                    cone,
                });
                let index = points.len() - 1;
                if let Some(p) = parent {
                    let link = sub(
                        util::position(armature, node),
                        util::position(armature, points[p].node),
                    );
                    points[index].length = len(link);
                    points[p].children.push(index);
                }
                index
            });
            if node == tip {
                points[index].target = Some(target);
            }
            cone = cones
                .iter()
                .find(|c| c.parent_idx == node && path.get(k + 1) == Some(&c.child_idx))
                .map(|c| (to_array(&c.axis), c.half_angle_rad));
            parent = Some(index);
        }
    }
    points
}

fn reach(
    armature: &mut Armature,
    targets: &[(usize, V3)],
    settings: &Settings,
    mut watch: impl FnMut(FabrikPass, &[(usize, V3)]),
) -> f32 {
    armature.update_kinematics();
    if let [(tip, target)] = targets {
        let path = armature.path_to(*tip);
        util::unlock(armature, &path, *target);
    }
    let mut points = points(armature, targets, &settings.cones);
    let error = |armature: &Armature| {
        targets
            .iter()
            .map(|(n, t)| len(sub(util::position(armature, *n), *t)))
            .fold(0.0, f32::max)
    };
    let mut best = error(armature);
    let mut best_state = armature.pack();
    let mut last = best;
    if points.len() < 2 {
        return best;
    }

    // Pull targets that are too far away onto the sphere the arm can reach.
    let mut x: Vec<V3> = points
        .iter()
        .map(|p| util::position(armature, p.node))
        .collect();
    let mut reach = vec![0.0; points.len()];
    for i in 1..points.len() {
        reach[i] = points[i].length + points[i].parent.map_or(0.0, |p| reach[p]);
        if let Some(target) = &mut points[i].target {
            let away = sub(*target, x[0]);
            let distance = len(away);
            if distance > reach[i] {
                *target = mul_add(x[0], away, reach[i] / distance);
            }
        }
    }

    let mut shown = Vec::with_capacity(points.len());
    let mut show = |pass, x: &[V3]| {
        shown.clear();
        shown.extend(points.iter().map(|p| p.node).zip(x.iter().copied()));
        watch(pass, &shown);
    };
    let mut stalled = 0;
    for _ in 0..settings.max_iters {
        if best <= settings.tolerance {
            break;
        }
        let root = x[0];
        for i in (0..points.len()).rev() {
            // Tips and branches are pulled from several sides and take the average.
            let (mut sum, mut count) = ([0.0; 3], 0.0);
            if let Some(target) = points[i].target {
                (sum, count) = (target, 1.0);
            }
            for &c in &points[i].children {
                let back = place(x[c], x[i], points[c].length, points[c].cone, -1.0);
                (sum, count) = (mul_add(sum, back, 1.0), count + 1.0);
            }
            x[i] = sum.map(|s| s / count);
        }
        show(FabrikPass::Inward, &x);

        x[0] = root;
        for i in 1..points.len() {
            let from = x[points[i].parent.unwrap_or(0)];
            x[i] = place(from, x[i], points[i].length, points[i].cone, 1.0);
        }
        show(FabrikPass::Outward, &x);

        for (i, p) in points.iter().enumerate() {
            let here = util::position(armature, p.node);
            let pair = |c: usize| {
                let point = util::position(armature, points[c].node);
                (sub(point, here), sub(x[c], x[i]))
            };
            let mut pairs: Vec<(V3, V3)> = p.children.iter().map(|&c| pair(c)).collect();
            let exact = |(a, b): &(V3, V3)| util::hinge_reaches(armature, p.node, *a, *b);
            if !pairs.iter().all(exact) {
                // The axis does not allow it. Turn everything further out as close as possible,
                // so that a joint that only rolls its link still aims the hinges behind it.
                pairs.extend(
                    (i + 1..points.len())
                        .filter(|&c| descends(&points, c, i))
                        .map(pair),
                );
            }
            util::turn_joint(armature, p.node, &pairs, f32::INFINITY);
        }
        for (x, p) in x.iter_mut().zip(&points) {
            *x = util::position(armature, p.node);
        }
        show(FabrikPass::WriteBack, &x);

        let now = error(armature);
        if now < best {
            best = now;
            best_state = armature.pack();
        }
        // Hinges can make single iterations worse before it gets better.
        stalled = if last - now < settings.stagnation_threshold * last {
            stalled + 1
        } else {
            0
        };
        if stalled >= 3 {
            break;
        }
        last = now;
    }
    armature.unpack(&best_state);
    best
}

/// Whether point `c` hangs on point `i`, but not directly.
fn descends(points: &[Point], c: usize, i: usize) -> bool {
    let mut above = points[c].parent.and_then(|p| points[p].parent);
    while let Some(p) = above {
        if p == i {
            return true;
        }
        above = points[p].parent;
    }
    false
}

/// Puts a point at `length` from `anchor`, in the direction where it already is.
///
/// `sign` is −1 if the link points from the new point to the anchor, as in the inward pass.
fn place(anchor: V3, point: V3, length: f32, cone: Option<(V3, f32)>, sign: f32) -> V3 {
    let link = sub(point, anchor);
    let distance = len(link);
    let mut direction = if distance > 1e-9 {
        link.map(|c| c / distance)
    } else {
        [1.0, 0.0, 0.0]
    };
    if let Some((axis, half_angle)) = cone {
        let outward = into_cone(direction.map(|c| c * sign), axis, half_angle);
        direction = outward.map(|c| c * sign);
    }
    mul_add(anchor, direction, length)
}

/// Closest unit vector to `d` within the cone.
fn into_cone(d: V3, axis: V3, half_angle: f32) -> V3 {
    let size = len(axis);
    if size < 1e-9 {
        return d;
    }
    let a = axis.map(|c| c / size);
    let along = dot(d, a);
    if along.clamp(-1.0, 1.0).acos() <= half_angle {
        return d;
    }
    let mut side = mul_add(d, a, -along);
    if len(side) < 1e-6 {
        // Straight backward: any side is as good as another.
        let other = if a[0].abs() < 0.7 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        side = util::cross(a, other);
    }
    let size = len(side);
    let (sin, cos) = half_angle.sin_cos();
    mul_add(a.map(|c| c * cos), side, sin / size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cone_projection_lands_on_the_border() {
        let axis = [0.0, 2.0, 0.0];
        for d in [[1.0, 0.0, 0.0], [0.6, -0.8, 0.0], [0.0, -1.0, 0.0]] {
            let p = into_cone(d, axis, 0.4);
            assert!((len(p) - 1.0).abs() < 1e-5);
            assert!((p[1].acos() - 0.4).abs() < 1e-3, "{d:?} became {p:?}");
        }
        assert_eq!(into_cone([0.0, 1.0, 0.0], axis, 0.4), [0.0, 1.0, 0.0]);
    }
}
