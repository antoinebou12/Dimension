//! Armature: tree of joints with forward kinematics, pack/unpack, reroot.

use mathlib::cg::matrix4f_translation;
use mathlib::graph::{Node, Tree, path_to_traversal_mapping};
use mathlib::{Matrix4f, Vector3f};

use crate::joints::{
    Fixed2dJoint, FixedJoint, Joint, Prismatic2dJoint, PrismaticJoint, Revolute2dJoint,
    RevoluteJoint, SphericalJoint,
};

/// Joint variant for armature nodes.
#[derive(Clone, Debug)]
pub enum JointVariant {
    /// Fixed (0 DOF).
    Fixed(FixedJoint),
    /// Revolute (1 DOF).
    Revolute(RevoluteJoint),
    /// Prismatic (1 DOF).
    Prismatic(PrismaticJoint),
    /// Spherical (3 DOF).
    Spherical(SphericalJoint),
    /// Fixed in 2D (0 DOF, XY plane).
    Fixed2d(Fixed2dJoint),
    /// Revolute in 2D (1 DOF, rotation about Z).
    Revolute2d(Revolute2dJoint),
    /// Prismatic in 2D (1 DOF, slide in XY).
    Prismatic2d(Prismatic2dJoint),
}

impl Default for JointVariant {
    fn default() -> Self {
        Self::Fixed(FixedJoint::default())
    }
}

macro_rules! dispatch_joint {
    ($self:expr, $method:ident $(, $args:expr)*) => {
        match $self {
            JointVariant::Fixed(j) => j.$method($($args),*),
            JointVariant::Revolute(j) => j.$method($($args),*),
            JointVariant::Prismatic(j) => j.$method($($args),*),
            JointVariant::Spherical(j) => j.$method($($args),*),
            JointVariant::Fixed2d(j) => j.$method($($args),*),
            JointVariant::Revolute2d(j) => j.$method($($args),*),
            JointVariant::Prismatic2d(j) => j.$method($($args),*),
        }
    };
}

impl JointVariant {
    /// Local transform from the joint.
    #[must_use]
    pub fn local_transform(&self) -> Matrix4f {
        dispatch_joint!(self, local_transform)
    }

    /// Degrees of freedom.
    #[must_use]
    pub fn dof_count(&self) -> usize {
        dispatch_joint!(self, dof_count)
    }

    /// Pack state into slice.
    pub fn pack(&self, out: &mut [f32]) {
        dispatch_joint!(self, pack, out)
    }

    /// Unpack state from slice.
    pub fn unpack(&mut self, data: &[f32]) {
        dispatch_joint!(self, unpack, data)
    }

    /// Smallest and largest angle of a hinge in radians. `None` for other joints and for hinges
    /// without limits; a missing side is infinite.
    #[must_use]
    pub fn angle_limits(&self) -> Option<(f32, f32)> {
        let (min, max) = match self {
            Self::Revolute(r) => (r.angle_min, r.angle_max),
            Self::Revolute2d(r) => (r.angle_min, r.angle_max),
            _ => return None,
        };
        if min.is_none() && max.is_none() {
            return None;
        }
        Some((
            min.unwrap_or(f32::NEG_INFINITY),
            max.unwrap_or(f32::INFINITY),
        ))
    }

    /// Moves the angle of a hinge into its limits.
    pub fn clamp_to_limits(&mut self) {
        let Some((min, max)) = self.angle_limits() else {
            return;
        };
        match self {
            Self::Revolute(r) => r.angle = r.angle.max(min).min(max),
            Self::Revolute2d(r) => r.angle = r.angle.max(min).min(max),
            _ => {}
        }
    }

    /// Rotation (row by row) and translation of [`local_transform`](Self::local_transform),
    /// without allocating for the common joints.
    fn local_pose(&self) -> ([f32; 9], [f32; 3]) {
        let at = |t: &Vector3f| [t.get(0), t.get(1), t.get(2)];
        let within = |angle: f32| match self.angle_limits() {
            Some((min, max)) => angle.max(min).min(max),
            None => angle,
        };
        match self {
            Self::Revolute(j) => {
                let axis = [j.axis.0, j.axis.1, j.axis.2];
                (about(axis, within(j.angle)), at(&j.translation))
            }
            Self::Revolute2d(j) => (about([0.0, 0.0, 1.0], within(j.angle)), at(&j.translation)),
            Self::Spherical(j) => {
                let (w, v) = (j.quat.w, [j.quat.x, j.quat.y, j.quat.z]);
                (rodrigues(v, 2.0 * w, 2.0), at(&j.translation))
            }
            _ => {
                let m = self.local_transform();
                (
                    std::array::from_fn(|i| m.get(i / 3, i % 3)),
                    std::array::from_fn(|i| m.get(i, 3)),
                )
            }
        }
    }
}

/// Rotation matrix about a unit axis.
fn about(axis: [f32; 3], angle: f32) -> [f32; 9] {
    let (sin, cos) = angle.sin_cos();
    rodrigues(axis, sin, 1.0 - cos)
}

/// `I + s [v]ₓ + c [v]ₓ²`, which covers axis with angle and unit quaternions.
fn rodrigues([x, y, z]: [f32; 3], s: f32, c: f32) -> [f32; 9] {
    [
        1.0 - c * (y * y + z * z),
        c * x * y - s * z,
        c * x * z + s * y,
        c * x * y + s * z,
        1.0 - c * (x * x + z * z),
        c * y * z - s * x,
        c * x * z - s * y,
        c * y * z + s * x,
        1.0 - c * (x * x + y * y),
    ]
}

/// Data stored per node in the armature.
#[derive(Clone, Debug)]
pub struct JointData {
    /// Joint type and parameters.
    pub joint: JointVariant,
    /// World transform (computed by update_kinematics).
    pub world_transform: Matrix4f,
    /// Optional name.
    pub name: Option<String>,
    /// Whether this is an end-effector for IK.
    pub is_end_effector: bool,
}

impl Default for JointData {
    fn default() -> Self {
        Self {
            joint: JointVariant::default(),
            world_transform: mathlib::cg::matrix4f_identity(),
            name: None,
            is_end_effector: false,
        }
    }
}

impl JointData {
    /// Creates joint data with default world transform.
    #[must_use]
    pub fn new(joint: JointVariant) -> Self {
        Self {
            world_transform: mathlib::cg::matrix4f_identity(),
            joint,
            name: None,
            is_end_effector: false,
        }
    }

    /// Sets the name.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Marks as end-effector.
    #[must_use]
    pub fn with_end_effector(mut self, yes: bool) -> Self {
        self.is_end_effector = yes;
        self
    }
}

/// Armature: tree of joints with forward kinematics.
#[derive(Clone, Debug)]
pub struct Armature {
    /// Tree of joint data.
    pub tree: Tree<JointData>,
    /// DFS preorder for consistent traversal.
    dfs_order: Vec<usize>,
    /// Marks nodes during [`Self::update_kinematics_from`].
    updated: Vec<bool>,
}

impl Armature {
    /// Creates an armature with a root node.
    #[must_use]
    pub fn new(root_data: JointData) -> Self {
        let mut tree = Tree::new(0);
        tree.nodes[0] = Node {
            parent: None,
            children: Vec::new(),
            data: root_data,
        };
        let dfs_order = tree.dfs_preorder();
        Self {
            tree,
            dfs_order,
            updated: vec![false],
        }
    }

    /// Adds a child joint to a parent.
    pub fn add_child(&mut self, parent_idx: usize, child_idx: usize, data: JointData) {
        self.tree.add_child(parent_idx, child_idx);
        let need = child_idx + 1;
        while self.tree.nodes.len() < need {
            self.tree.nodes.push(Node {
                parent: None,
                children: Vec::new(),
                data: JointData::new(JointVariant::Fixed(FixedJoint::default())),
            });
        }
        self.tree.nodes[child_idx].data = data;
        self.dfs_order = self.tree.dfs_preorder();
        self.updated.resize(self.tree.nodes.len(), false);
    }

    /// Updates all world transforms (forward kinematics: world = parent · local).
    pub fn update_kinematics(&mut self) {
        if let Some(&root) = self.dfs_order.first() {
            self.update_kinematics_from(root);
        }
    }

    /// Updates the world transforms of `node` and everything below it.
    ///
    /// Call this after changing a single joint. The rest of the arm must be up to date.
    pub fn update_kinematics_from(&mut self, node: usize) {
        let Some(start) = self.dfs_order.iter().position(|n| *n == node) else {
            return;
        };
        // In preorder, everything below a node follows it directly.
        for k in start..self.dfs_order.len() {
            let idx = self.dfs_order[k];
            let parent = self.tree.nodes[idx].parent;
            if k > start && !parent.is_some_and(|p| self.updated[p]) {
                break;
            }
            self.updated[idx] = true;
            let (r, t) = self.tree.nodes[idx].data.joint.local_pose();
            let mut rows = [[0.0_f32; 4]; 3];
            match parent.map(|p| &self.tree.nodes[p].data.world_transform) {
                Some(m) => {
                    for (i, row) in rows.iter_mut().enumerate() {
                        let [a, b, c] = [m.get(i, 0), m.get(i, 1), m.get(i, 2)];
                        for j in 0..3 {
                            row[j] = a * r[j] + b * r[3 + j] + c * r[6 + j];
                        }
                        row[3] = a * t[0] + b * t[1] + c * t[2] + m.get(i, 3);
                    }
                }
                None => {
                    for (i, row) in rows.iter_mut().enumerate() {
                        *row = [r[3 * i], r[3 * i + 1], r[3 * i + 2], t[i]];
                    }
                }
            }
            let world = &mut self.tree.nodes[idx].data.world_transform;
            for (i, row) in rows.iter().enumerate() {
                for (j, value) in row.iter().enumerate() {
                    world.set(i, j, *value);
                }
            }
        }
        self.updated.fill(false);
    }

    /// Extracts end-effector position (translation part of world transform).
    #[must_use]
    pub fn end_effector_position(&self, node_idx: usize) -> Vector3f {
        matrix4f_translation(&self.tree.nodes[node_idx].data.world_transform)
    }

    /// Packs all joint DOFs into a flat vector (DFS order).
    #[must_use]
    pub fn pack(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for &idx in &self.dfs_order {
            let dof = self.tree.nodes[idx].data.joint.dof_count();
            let start = out.len();
            out.resize(start + dof, 0.0);
            self.tree.nodes[idx].data.joint.pack(&mut out[start..]);
        }
        out
    }

    /// Unpacks joint state from a flat vector (DFS order).
    pub fn unpack(&mut self, data: &[f32]) {
        let mut offset = 0;
        for &idx in &self.dfs_order {
            let dof = self.tree.nodes[idx].data.joint.dof_count();
            if offset + dof <= data.len() {
                self.tree.nodes[idx]
                    .data
                    .joint
                    .unpack(&data[offset..offset + dof]);
            }
            offset += dof;
        }
        self.update_kinematics();
    }

    /// Returns the path from root to the given node (root first, then ancestors to node).
    #[must_use]
    pub fn path_to(&self, end_idx: usize) -> Vec<usize> {
        self.tree.path_from_root(end_idx)
    }

    /// Returns DFS order for IK.
    #[must_use]
    pub fn dfs_order(&self) -> &[usize] {
        &self.dfs_order
    }

    /// Maps path DOF indices to DFS (pack) DOF indices.
    ///
    /// IK computes `d_theta` in path order (root to end-effector), but `pack()`
    /// returns DOFs in DFS preorder. For branched trees these differ, so this
    /// mapping is needed to apply IK updates to the correct joints.
    ///
    /// # Example
    ///
    /// ```text
    /// Tree: root(0) -> child(1), child(2)
    /// DFS order: [0, 1, 2]
    /// path_to(2): [0, 2]  // skips node 1
    ///
    /// If each joint has 1 DOF:
    /// - path DOF 0 (node 0) -> DFS DOF 0
    /// - path DOF 1 (node 2) -> DFS DOF 2
    /// ```
    #[must_use]
    pub fn path_to_dfs_dof_mapping(&self, path: &[usize]) -> Vec<usize> {
        path_to_traversal_mapping(path, &self.dfs_order, |idx| {
            self.tree.nodes[idx].data.joint.dof_count()
        })
    }

    /// Returns the tree.
    #[must_use]
    pub fn tree(&self) -> &Tree<JointData> {
        &self.tree
    }

    /// Returns the tree for changing joint data.
    ///
    /// Use [`Self::add_child`] to change the structure: the traversal order is cached there.
    pub fn tree_mut(&mut self) -> &mut Tree<JointData> {
        &mut self.tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mathlib::Quat4f;
    use mathlib::cg::vector3;

    #[test]
    fn fast_poses_equal_the_joint_matrices() {
        let t = || vector3(0.4, -0.3, 0.9);
        let joints = [
            JointVariant::Fixed(FixedJoint::default()),
            JointVariant::Revolute(RevoluteJoint::new(t(), (0.6, 0.0, 0.8), 1.3)),
            JointVariant::Revolute(
                RevoluteJoint::new(t(), (0.0, 1.0, 0.0), 1.3).with_angle_limits(-0.5, 0.5),
            ),
            JointVariant::Revolute2d(Revolute2dJoint::at(0.3, 0.2, -2.0)),
            JointVariant::Spherical(SphericalJoint::new(
                t(),
                Quat4f::from_euler_angles(0.3, -1.2, 2.2),
            )),
            JointVariant::Prismatic2d(Prismatic2dJoint::at(0.3, 0.2, (0.6, 0.8), 0.7)),
        ];
        for joint in joints {
            let want = joint.local_transform();
            let (r, t) = joint.local_pose();
            for i in 0..3 {
                for j in 0..3 {
                    assert!((r[3 * i + j] - want.get(i, j)).abs() < 1e-5, "{joint:?}");
                }
                assert!((t[i] - want.get(i, 3)).abs() < 1e-5, "{joint:?}");
            }
        }
    }

    #[test]
    fn partial_updates_only_need_the_changed_branch() {
        let hinge = |x| JointData::new(JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.2)));
        let mut arm = Armature::new(hinge(0.0));
        arm.add_child(0, 1, hinge(1.0));
        arm.add_child(1, 2, hinge(1.0));
        arm.add_child(0, 3, hinge(1.0));
        arm.add_child(3, 4, hinge(1.0));
        arm.update_kinematics();
        let JointVariant::Revolute2d(j) = &mut arm.tree_mut().nodes[1].data.joint else {
            unreachable!()
        };
        j.angle = 1.0;
        let mut whole = arm.clone();
        whole.update_kinematics();
        arm.update_kinematics_from(1);
        for i in 0..5 {
            let error = &arm.end_effector_position(i) - &whole.end_effector_position(i);
            assert!(error.norm() < 1e-6, "node {i}");
        }
    }
}
