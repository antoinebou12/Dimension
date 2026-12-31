//! WebAssembly bindings for kinematics.
//!
//! Enable with `--features wasm`. Build with:
//! ```bash
//! wasm-pack build --target web --features wasm
//! ```
//!
//! Exposes [`WasmArmature`] for building kinematic chains, forward kinematics,
//! and all IK methods from JavaScript:
//!
//! ```js
//! const arm = new WasmArmature(4, 1);          // four hinges, one meter apart
//! arm.setAngleLimits(1, -2, 2);
//! const left = arm.solve("fabrik", 3, 1.5, 0, 1, 20); // distance to the target
//! arm.positions();                             // x, y, z of every joint
//! ```

use wasm_bindgen::prelude::*;

use crate::armature::{Armature, JointData, JointVariant};
use crate::ik::{CcdIk, FabrikIk, FabrikPass, Follower, IkMethod, JacobianIk};
use crate::joints::{
    Prismatic2dJoint, PrismaticJoint, Revolute2dJoint, RevoluteJoint, SphericalJoint,
};
use mathlib::Vector3f;
use mathlib::cg::vector3;

fn method_named(name: &str) -> Result<IkMethod, JsError> {
    IkMethod::from_name(name).ok_or_else(|| JsError::new(&format!("Unknown IK method {name:?}")))
}

/// Armature accessible from JavaScript: joints, forward kinematics and inverse kinematics.
#[wasm_bindgen]
#[derive(Clone)]
pub struct WasmArmature {
    inner: Armature,
}

impl WasmArmature {
    fn check_node(&self, node: usize) -> Result<(), JsError> {
        let n = self.inner.tree().num_nodes();
        if node < n {
            return Ok(());
        }
        Err(JsError::new(&format!(
            "Node index {node} out of range [0, {n})"
        )))
    }

    /// Adds a joint. New nodes are numbered in order.
    fn add(&mut self, parent: usize, child: usize, joint: JointVariant) -> Result<(), JsError> {
        self.check_node(parent)?;
        let next = self.inner.tree().num_nodes();
        if child != next {
            return Err(JsError::new(&format!(
                "The next node must have index {next}, got {child}"
            )));
        }
        self.inner.add_child(parent, child, JointData::new(joint));
        self.inner.update_kinematics();
        Ok(())
    }

    fn flat_positions(arm: &Armature) -> impl Iterator<Item = f32> + '_ {
        (0..arm.tree().num_nodes()).flat_map(|i| {
            let p = arm.end_effector_position(i);
            [p.get(0), p.get(1), p.get(2)]
        })
    }
}

#[wasm_bindgen]
impl WasmArmature {
    /// Creates a chain of `n` revolute joints along X, axis Y, link length `link_length`.
    #[wasm_bindgen(constructor)]
    pub fn new(n: usize, link_length: f32) -> Result<WasmArmature, JsError> {
        if n == 0 {
            return Err(JsError::new("n must be >= 1"));
        }
        let root = JointData::new(JointVariant::Revolute(RevoluteJoint::new(
            vector3(0.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            0.0,
        )));
        let mut arm = Armature::new(root);
        for i in 1..n {
            arm.add_child(
                i - 1,
                i,
                JointData::new(JointVariant::Revolute(RevoluteJoint::new(
                    vector3(link_length, 0.0, 0.0),
                    (0.0, 1.0, 0.0),
                    0.0,
                ))),
            );
        }
        arm.update_kinematics();
        Ok(WasmArmature { inner: arm })
    }

    /// Adds a revolute joint: parent idx, child idx, translation (x,y,z), axis (x,y,z), initial angle (rad).
    #[wasm_bindgen(js_name = addRevoluteJoint)]
    #[allow(clippy::too_many_arguments)] // plain numbers are the cheapest thing to pass from JavaScript
    pub fn add_revolute_joint(
        &mut self,
        parent_idx: usize,
        child_idx: usize,
        tx: f32,
        ty: f32,
        tz: f32,
        ax: f32,
        ay: f32,
        az: f32,
        angle: f32,
    ) -> Result<(), JsError> {
        let joint = RevoluteJoint::new(vector3(tx, ty, tz), (ax, ay, az), angle);
        self.add(parent_idx, child_idx, JointVariant::Revolute(joint))
    }

    /// Adds a ball joint (shoulder): parent idx, child idx, translation (x,y,z).
    #[wasm_bindgen(js_name = addSphericalJoint)]
    pub fn add_spherical_joint(
        &mut self,
        parent_idx: usize,
        child_idx: usize,
        tx: f32,
        ty: f32,
        tz: f32,
    ) -> Result<(), JsError> {
        let joint = SphericalJoint::from_euler(vector3(tx, ty, tz), 0.0, 0.0, 0.0);
        self.add(parent_idx, child_idx, JointVariant::Spherical(joint))
    }

    /// Adds a slide: parent idx, child idx, translation (x,y,z), axis (x,y,z), offset.
    #[wasm_bindgen(js_name = addPrismaticJoint)]
    #[allow(clippy::too_many_arguments)] // plain numbers are the cheapest thing to pass from JavaScript
    pub fn add_prismatic_joint(
        &mut self,
        parent_idx: usize,
        child_idx: usize,
        tx: f32,
        ty: f32,
        tz: f32,
        ax: f32,
        ay: f32,
        az: f32,
        offset: f32,
    ) -> Result<(), JsError> {
        let t = vector3(tx, ty, tz);
        let joint = PrismaticJoint::new(t, (ax, ay, az), (0.0, 0.0, 0.0), offset);
        self.add(parent_idx, child_idx, JointVariant::Prismatic(joint))
    }

    /// Keeps the angle of a hinge between `min` and `max` (rad).
    #[wasm_bindgen(js_name = setAngleLimits)]
    pub fn set_angle_limits(&mut self, node: usize, min: f32, max: f32) -> Result<(), JsError> {
        self.check_node(node)?;
        if min.is_nan() || max.is_nan() || min > max {
            return Err(JsError::new("min must not be larger than max"));
        }
        let limits = (Some(min), Some(max));
        let joint = &mut self.inner.tree_mut().nodes[node].data.joint;
        match joint {
            JointVariant::Revolute(j) => (j.angle_min, j.angle_max) = limits,
            JointVariant::Revolute2d(j) => (j.angle_min, j.angle_max) = limits,
            _ => return Err(JsError::new("Only hinges have angle limits")),
        }
        joint.clamp_to_limits();
        self.inner.update_kinematics();
        Ok(())
    }

    /// Adds a 2D revolute joint (XY plane, rotation about Z): parent idx, child idx, position (x, y), initial angle (rad).
    #[wasm_bindgen(js_name = addRevolute2dJoint)]
    pub fn add_revolute2d_joint(
        &mut self,
        parent_idx: usize,
        child_idx: usize,
        x: f32,
        y: f32,
        angle: f32,
    ) -> Result<(), JsError> {
        let joint = Revolute2dJoint::at(x, y, angle);
        self.add(parent_idx, child_idx, JointVariant::Revolute2d(joint))
    }

    /// Adds a 2D prismatic joint (XY plane): parent idx, child idx, position (x, y), axis (ax, ay) unit vector, offset.
    #[wasm_bindgen(js_name = addPrismatic2dJoint)]
    #[allow(clippy::too_many_arguments)] // plain numbers are the cheapest thing to pass from JavaScript
    pub fn add_prismatic2d_joint(
        &mut self,
        parent_idx: usize,
        child_idx: usize,
        x: f32,
        y: f32,
        axis_x: f32,
        axis_y: f32,
        offset: f32,
    ) -> Result<(), JsError> {
        let joint = Prismatic2dJoint::at(x, y, (axis_x, axis_y), offset);
        self.add(parent_idx, child_idx, JointVariant::Prismatic2d(joint))
    }

    /// Updates all world transforms (forward kinematics).
    #[wasm_bindgen(js_name = updateKinematics)]
    pub fn update_kinematics(&mut self) {
        self.inner.update_kinematics();
    }

    /// Returns end-effector position [x, y, z] for the given node index.
    #[wasm_bindgen(js_name = getEndEffectorPosition)]
    pub fn get_end_effector_position(&self, node_idx: usize) -> Result<Vec<f32>, JsError> {
        self.check_node(node_idx)?;
        let v = self.inner.end_effector_position(node_idx);
        Ok(vec![v.get(0), v.get(1), v.get(2)])
    }

    /// Packs joint DOFs into a flat array (Float32Array in JS).
    #[wasm_bindgen(js_name = pack)]
    pub fn pack(&self) -> Vec<f32> {
        self.inner.pack()
    }

    /// Unpacks joint state from a flat array.
    #[wasm_bindgen(js_name = unpack)]
    pub fn unpack(&mut self, data: &[f32]) {
        self.inner.unpack(data);
    }

    /// Solves Jacobian IK to reach target (x,y,z). Returns final error.
    #[wasm_bindgen(js_name = solveJacobianIk)]
    pub fn solve_jacobian_ik(
        &mut self,
        end_effector_idx: usize,
        target_x: f32,
        target_y: f32,
        target_z: f32,
        max_iters: usize,
    ) -> Result<f32, JsError> {
        self.check_node(end_effector_idx)?;
        let target: Vector3f = vector3(target_x, target_y, target_z);
        let err = JacobianIk::new(&mut self.inner, end_effector_idx, target)
            .with_max_iters(max_iters)
            .solve();
        Ok(err)
    }

    /// Names of the methods that [`solve`](Self::solve) knows.
    #[must_use]
    pub fn methods() -> Vec<String> {
        IkMethod::ALL.map(|m| m.name().to_owned()).to_vec()
    }

    /// Moves node `tip` toward a target with the named method. Returns the remaining distance.
    pub fn solve(
        &mut self,
        method: &str,
        tip: usize,
        x: f32,
        y: f32,
        z: f32,
        max_iters: usize,
    ) -> Result<f32, JsError> {
        self.check_node(tip)?;
        let method = method_named(method)?;
        Ok(method.solve(&mut self.inner, tip, vector3(x, y, z), max_iters))
    }

    /// Runs FABRIK and records every pass.
    ///
    /// Each record holds the kind (0 = from the target inward, 1 = from the root outward,
    /// 2 = the arm itself), the number of points, and four numbers per point: node, x, y, z.
    #[wasm_bindgen(js_name = traceFabrik)]
    pub fn trace_fabrik(
        &mut self,
        tip: usize,
        x: f32,
        y: f32,
        z: f32,
        max_iters: usize,
    ) -> Result<Vec<f32>, JsError> {
        self.check_node(tip)?;
        let mut out = Vec::new();
        FabrikIk::new(&mut self.inner, tip, vector3(x, y, z))
            .with_max_iters(max_iters)
            .solve_with(|pass, points| {
                let kind = match pass {
                    FabrikPass::Inward => 0.0,
                    FabrikPass::Outward => 1.0,
                    FabrikPass::WriteBack => 2.0,
                };
                out.extend([kind, points.len() as f32]);
                for (node, p) in points {
                    out.extend([*node as f32, p[0], p[1], p[2]]);
                }
            });
        Ok(out)
    }

    /// Runs CCD and records the arm after each joint has turned.
    ///
    /// Each record holds the joint that turned, then x, y, z of every node.
    #[wasm_bindgen(js_name = traceCcd)]
    pub fn trace_ccd(
        &mut self,
        tip: usize,
        x: f32,
        y: f32,
        z: f32,
        max_iters: usize,
    ) -> Result<Vec<f32>, JsError> {
        self.check_node(tip)?;
        let mut out = Vec::new();
        CcdIk::new(&mut self.inner, tip, vector3(x, y, z))
            .with_max_iters(max_iters)
            .solve_with(|joint, arm| {
                out.push(joint as f32);
                out.extend(Self::flat_positions(arm));
            });
        Ok(out)
    }

    /// Position of every node, three numbers each.
    #[must_use]
    pub fn positions(&self) -> Vec<f32> {
        Self::flat_positions(&self.inner).collect()
    }

    /// Parent of every node; the root is its own parent.
    #[must_use]
    pub fn parents(&self) -> Vec<u32> {
        let nodes = self.inner.tree().nodes.iter().enumerate();
        nodes.map(|(i, n)| n.parent.unwrap_or(i) as u32).collect()
    }

    /// An independent copy.
    #[wasm_bindgen(js_name = clone)]
    #[must_use]
    pub fn copy(&self) -> WasmArmature {
        self.clone()
    }

    /// Returns the number of nodes.
    #[wasm_bindgen(getter, js_name = numNodes)]
    pub fn num_nodes(&self) -> usize {
        self.inner.tree().num_nodes()
    }
}

/// An arm that follows a moving target with one method. See [`Follower`].
#[wasm_bindgen]
pub struct WasmFollower {
    inner: Follower,
}

#[wasm_bindgen]
impl WasmFollower {
    /// Takes a copy of the arm. `tip` is the node that has to reach the target.
    #[wasm_bindgen(constructor)]
    pub fn new(arm: &WasmArmature, tip: usize, method: &str) -> Result<WasmFollower, JsError> {
        arm.check_node(tip)?;
        let inner = Follower::new(arm.inner.clone(), tip, method_named(method)?);
        Ok(Self { inner })
    }

    /// Changes the method, the most iterations in one step, and the distance that is good enough.
    pub fn set(&mut self, method: &str, max_iters: usize, tolerance: f32) -> Result<(), JsError> {
        self.inner.method = method_named(method)?;
        self.inner.max_iters = max_iters;
        self.inner.tolerance = tolerance;
        Ok(())
    }

    /// Moves toward the target. Returns the distance that is left, the iterations, the largest turn
    /// of a joint and the largest jolt in radians, and the number of joints at a limit.
    pub fn step(&mut self, x: f32, y: f32, z: f32) -> Vec<f32> {
        let s = self.inner.step(vector3(x, y, z));
        vec![
            s.distance,
            s.iterations as f32,
            s.turn,
            s.jolt,
            s.at_limit as f32,
        ]
    }

    /// Solves the same step several times without moving the arm, to measure how long it takes.
    pub fn rehearse(&self, x: f32, y: f32, z: f32, times: usize) {
        self.inner.rehearse(vector3(x, y, z), times);
    }

    /// Puts the joints somewhere, in the order of [`WasmArmature::pack`], and forgets how they moved.
    pub fn place(&mut self, joints: &[f32]) {
        self.inner.place(joints);
    }

    /// The state of the joints.
    #[must_use]
    pub fn pack(&self) -> Vec<f32> {
        self.inner.arm().pack()
    }

    /// For every node its position, and then the axis of its hinge in the world, or three zeros.
    #[must_use]
    pub fn hinges(&self) -> Vec<f32> {
        let nodes = &self.inner.arm().tree().nodes;
        let mut out = Vec::with_capacity(6 * nodes.len());
        for node in nodes {
            let m = &node.data.world_transform;
            let axis = match &node.data.joint {
                JointVariant::Revolute(j) => [j.axis.0, j.axis.1, j.axis.2],
                JointVariant::Revolute2d(_) => [0.0, 0.0, 1.0],
                _ => [0.0; 3],
            };
            out.extend([0, 1, 2].map(|r| m.get(r, 3)));
            out.extend([0, 1, 2].map(|r| (0..3).map(|c| m.get(r, c) * axis[c]).sum::<f32>()));
        }
        out
    }
}
