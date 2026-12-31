//! What goes on inside of a [`PhysicsWorld`], as data for a debug view.

use crate::joint::Joint;
use crate::math_util::{add, len, rotate, scale};
use crate::sleep::Links;
use crate::world::PhysicsWorld;
use collision::{Aabb, BvhTree};
use mathlib::math3d::quat_mul;

/// A place where two rigid bodies touch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactPoint {
    /// Index of the body that the normal points toward.
    pub a: usize,
    /// Index of the other body.
    pub b: usize,
    /// Place in the world, in the middle between both surfaces.
    pub point: [f32; 3],
    /// Unit normal from B toward A.
    pub normal: [f32; 3],
    /// Overlap when the contact was found. Negative for a gap.
    pub depth: f32,
    /// Force on A during the last substep, in N.
    pub force: [f32; 3],
    /// Push on A over the whole last step, in N s.
    pub impulse: [f32; 3],
}

/// Groups of bodies that touch or are joined. They sleep and wake together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Islands {
    /// Island of each body, or `None` for a fixed one.
    pub of_body: Vec<Option<usize>>,
    /// Number of islands.
    pub count: usize,
}

/// Kind of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointKind {
    /// Keeps two points together.
    Ball,
    /// Lets two bodies turn about one axis.
    Hinge,
    /// Holds two bodies in their pose.
    Weld,
    /// Pulls two points toward a distance.
    Spring,
    /// Any joint made with [`PhysicsWorld::joint`].
    Joint,
}

/// A joint as a line between its two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointLine {
    /// The kind.
    pub kind: JointKind,
    /// Index of the first body.
    pub a: usize,
    /// Index of the second body.
    pub b: usize,
    /// Center of A, the points where the joint holds A and B, and center of B.
    pub points: [[f32; 3]; 4],
    /// Unit axis of a hinge in the world.
    pub axis: Option<[f32; 3]>,
}

/// A box of the tree that finds pairs of bodies which are close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeBox {
    /// The box.
    pub bounds: Aabb,
    /// Distance from the root.
    pub depth: usize,
    /// The box holds a single body.
    pub leaf: bool,
}

impl PhysicsWorld {
    /// Contacts of the last step.
    #[must_use]
    pub fn contact_points(&self) -> Vec<ContactPoint> {
        let bodies = &self.state.rigid_bodies;
        let config = &self.state.config;
        let h = config.dt / config.substeps.max(1) as f32;
        let contacts = self.integrator.rigid_contacts.iter();
        contacts
            .map(|c| {
                let on_a = bodies[c.body_a].to_world(c.r_a);
                let on_b = bodies[c.body_b].to_world(c.r_b);
                ContactPoint {
                    a: c.body_a,
                    b: c.body_b,
                    point: scale(add(on_a, on_b), 0.5),
                    normal: c.normal,
                    depth: c.depth,
                    force: scale(c.impulse(), 1.0 / h),
                    impulse: c.step_impulse(),
                }
            })
            .collect()
    }

    /// The islands by which bodies fall asleep, numbered by their first body.
    #[must_use]
    pub fn islands(&self) -> Islands {
        let i = &self.integrator;
        let bodies = &self.state.rigid_bodies;
        let links = Links {
            balls: &i.positional_constraints,
            hinges: &i.revolute_constraints,
            springs: &i.rigid_springs,
            motors: &i.rigid_motors,
            joints: &i.joints,
            contacts: &i.rigid_contacts,
        };
        let mut joined = links.islands(bodies);
        let mut number = vec![None; bodies.len()];
        let mut count = 0;
        let mut of_body = Vec::with_capacity(bodies.len());
        for (k, body) in bodies.iter().enumerate() {
            of_body.push((!body.is_kinematic()).then(|| {
                *number[joined.find(k)].get_or_insert_with(|| {
                    count += 1;
                    count - 1
                })
            }));
        }
        Islands { of_body, count }
    }

    /// Box around each body, or `None` for an infinite one.
    #[must_use]
    pub fn body_boxes(&self) -> Vec<Option<Aabb>> {
        let bodies = self.state.rigid_bodies.iter();
        bodies.map(|b| b.world_shape().aabb()).collect()
    }

    /// The tree of boxes of the broad phase for the present poses.
    #[must_use]
    pub fn tree_boxes(&self) -> Vec<TreeBox> {
        let boxes = self.body_boxes().into_iter().enumerate();
        let boxes: Vec<(usize, Aabb)> = boxes.filter_map(|(i, b)| Some((i, b?))).collect();
        let tree = BvhTree::build(&boxes);
        let mut out = Vec::with_capacity(tree.nodes().len());
        let mut open = Vec::new();
        if !tree.nodes().is_empty() {
            open.push((0, 0));
        }
        while let Some((node, depth)) = open.pop() {
            let children = tree.children(node);
            out.push(TreeBox {
                bounds: tree.nodes()[node].bounds,
                depth,
                leaf: children.is_none(),
            });
            if let Some((left, right)) = children {
                open.extend([(right, depth + 1), (left, depth + 1)]);
            }
        }
        out
    }

    /// All joints that still hold.
    #[must_use]
    pub fn joint_lines(&self) -> Vec<JointLine> {
        let bodies = &self.state.rigid_bodies;
        let line = |kind, [a, b]: [usize; 2], [r_a, r_b]: [[f32; 3]; 2], axis| JointLine {
            kind,
            a,
            b,
            points: [
                bodies[a].x,
                bodies[a].to_world(r_a),
                bodies[b].to_world(r_b),
                bodies[b].x,
            ],
            axis,
        };
        let i = &self.integrator;
        let balls = i.positional_constraints.iter();
        let hinges = i.revolute_constraints.iter().filter(|c| !c.disabled);
        let springs = i.rigid_springs.iter();
        let joints = i.joints.iter().filter(|c| !c.disabled);
        let main = |c: &Joint| {
            rotate(
                &quat_mul(&bodies[c.body_b].q, &c.frame_b.q),
                [1.0, 0.0, 0.0],
            )
        };
        balls
            .map(|c| line(JointKind::Ball, [c.body_a, c.body_b], [c.r_a, c.r_b], None))
            .chain(hinges.map(|c| {
                let locked = c.limits.is_some_and(|[low, high]| low == high);
                let kind = if locked {
                    JointKind::Weld
                } else {
                    JointKind::Hinge
                };
                let axis = rotate(&bodies[c.body_a].q, c.axis);
                line(kind, [c.body_a, c.body_b], [c.r_a, c.r_b], Some(axis))
            }))
            .chain(springs.map(|c| {
                line(
                    JointKind::Spring,
                    [c.body_a, c.body_b],
                    [c.r_a, c.r_b],
                    None,
                )
            }))
            .chain(joints.map(|c| {
                line(
                    JointKind::Joint,
                    [c.body_a, c.body_b],
                    [c.frame_a.at, c.frame_b.at],
                    Some(main(c)),
                )
            }))
            .collect()
    }

    /// Largest speed of a rigid body.
    #[must_use]
    pub fn fastest(&self) -> f32 {
        let bodies = self.state.rigid_bodies.iter();
        bodies.map(|b| len(b.v)).fold(0.0, f32::max)
    }
}
