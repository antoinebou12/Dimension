//! Live editor session pairing a serializable [`SceneDoc`] with a running [`physics::PhysicsWorld`].

use crate::import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
use crate::presets::preset_doc;
use crate::scene::{
    NodeKind, RenderSettings, SceneDoc, SceneNode, SimSettings, euler_deg_to_quat, hex_to_rgb,
};
use physics::state::{SoftSolverKind, SolverKind};
use physics::{PhysicsWorld, RigidBody};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Live simulation statistics exposed to the inspector HUD.
#[derive(Clone, Debug, Serialize)]
pub struct SessionStats {
    /// Accumulated simulation time in seconds.
    pub time: f32,
    /// Number of physics steps taken.
    pub steps: u64,
    /// Total nodes in the scene tree.
    pub node_count: usize,
    /// Active rigid bodies in the physics world.
    pub body_count: usize,
    /// Active joints in the physics world.
    pub joint_count: usize,
    /// Approximate kinetic plus gravitational energy (J).
    pub energy: f32,
    /// Currently active rigid solver name.
    pub solver: String,
}

/// Manages the editable document and its synchronized physics simulation.
pub struct EditorSession {
    /// Authoritative editable scene document.
    pub doc: SceneDoc,
    /// Live physics world rebuilt whenever structural or material edits occur.
    pub world: PhysicsWorld,
    /// Maps `(node_id, physics_body_index)` for active simulated nodes.
    bindings: Vec<(u32, usize)>,
    /// Elapsed simulation time in seconds.
    pub sim_time: f32,
    /// Number of steps taken since last reset.
    pub step_count: u64,
    /// Next primitive counter for readable default names.
    spawn_counter: u32,
}

impl Default for EditorSession {
    fn default() -> Self {
        Self::new("friction-ramp")
    }
}

impl EditorSession {
    /// Creates a new session initialized from a built-in preset.
    #[must_use]
    pub fn new(preset: &str) -> Self {
        let mut session = Self {
            doc: preset_doc(preset),
            world: PhysicsWorld::new(),
            bindings: Vec::new(),
            sim_time: 0.0,
            step_count: 0,
            spawn_counter: 1,
        };
        session.rebuild_world();
        session
    }

    /// Loads a named preset and resets the simulation.
    pub fn load_preset(&mut self, preset: &str) {
        self.doc = preset_doc(preset);
        self.reset();
    }

    /// Replaces the document from JSON and rebuilds the simulation.
    ///
    /// # Errors
    /// Returns an error if the JSON is invalid.
    pub fn import_json(&mut self, json: &str) -> Result<(), String> {
        let doc = SceneDoc::from_json(json)?;
        self.doc = doc;
        self.reset();
        Ok(())
    }

    /// Exports the editable document as compact JSON.
    ///
    /// # Errors
    /// Returns an error if encoding fails.
    pub fn export_json(&self) -> Result<String, String> {
        self.doc.to_json()
    }

    /// Resets simulation time and rebuilds the physics world from `self.doc`.
    pub fn reset(&mut self) {
        self.sim_time = 0.0;
        self.step_count = 0;
        self.rebuild_world();
    }

    /// Reconstructs `self.world` from the current [`SceneDoc`].
    pub fn rebuild_world(&mut self) {
        self.doc.sanitize();
        let mut world = PhysicsWorld::new();
        apply_sim_settings(&mut world, &self.doc.sim);

        let mut id_to_body = HashMap::new();
        let mut bindings = Vec::new();
        let hidden = hidden_node_ids(&self.doc);

        for node in &self.doc.nodes {
            if !node.visible || hidden.contains(&node.id) {
                continue;
            }
            if matches!(node.kind, NodeKind::Group) {
                continue;
            }
            let mass = if node.physics.dynamic {
                node.physics.mass
            } else {
                0.0
            };
            let q = euler_deg_to_quat(node.rotation_deg);
            let body_idx = match &node.kind {
                NodeKind::Group => continue,
                NodeKind::Ground { y } => {
                    let b = world.add_ground(*y);
                    world.state.rigid_bodies[b].friction = node.physics.friction;
                    world.state.rigid_bodies[b].restitution = node.physics.restitution;
                    b
                }
                NodeKind::Box { half } => {
                    let b = world.add_box(node.position, *half, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    b
                }
                NodeKind::Sphere { radius } => {
                    let b = world.add_sphere(node.position, *radius, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    b
                }
                NodeKind::Capsule {
                    radius,
                    half_height,
                } => {
                    let b = world.add_capsule(node.position, *radius, *half_height, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    b
                }
                NodeKind::Cylinder { radius, length } => {
                    // Use a capsule collider with matching total span for smooth rigid contacts.
                    let half_height = (length * 0.5 - radius).max(0.02);
                    let b = world.add_capsule(node.position, *radius, half_height, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    b
                }
                NodeKind::Mesh { vertices, indices } => {
                    let maybe = if mass > 0.0 {
                        world.add_mesh(
                            vertices,
                            indices,
                            (mass / mesh_volume_hint(vertices)).clamp(10.0, 10_000.0),
                        )
                    } else {
                        None
                    };
                    let b = if let Some(idx) = maybe {
                        idx
                    } else {
                        let half = bounding_half_extents(vertices);
                        world.add_box(node.position, half, mass)
                    };
                    let body = &mut world.state.rigid_bodies[b];
                    body.x = node.position;
                    set_body_state(body, node, q);
                    b
                }
            };
            id_to_body.insert(node.id, body_idx);
            bindings.push((node.id, body_idx));
        }

        for joint in &self.doc.joints {
            let (Some(&a), Some(&b)) = (
                id_to_body.get(&joint.parent_id),
                id_to_body.get(&joint.child_id),
            ) else {
                continue;
            };
            if a == b {
                continue;
            }
            match joint.kind.as_str() {
                "hinge" => {
                    world.add_hinge(a, b, joint.anchor, joint.axis);
                }
                "ball" => {
                    world.add_ball_joint(a, b, joint.anchor);
                }
                _ => {
                    world.add_weld(a, b, joint.anchor);
                }
            }
        }

        self.world = world;
        self.bindings = bindings;
    }

    /// Steps the simulation forward by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let clamped = if dt.is_finite() {
            dt.clamp(1.0 / 240.0, 0.05)
        } else {
            self.doc.sim.dt
        };
        self.world.step(clamped);
        self.sim_time += clamped;
        self.step_count += 1;
    }

    /// Adds a new primitive node to the scene and rebuilds physics.
    pub fn add_primitive(&mut self, kind_name: &str) -> u32 {
        let id = self.doc.next_id();
        let n = self.spawn_counter;
        self.spawn_counter += 1;
        let jitter = ((n % 5) as f32 - 2.0) * 0.55;
        let palette = [
            "#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38b2ac",
        ];
        let color = palette[(n as usize) % palette.len()].to_string();

        let (label, kind, pos, rot, dynamic) = match kind_name {
            "sphere" => (
                format!("Sphere {n}"),
                NodeKind::Sphere { radius: 0.4 },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
            ),
            "capsule" => (
                format!("Capsule {n}"),
                NodeKind::Capsule {
                    radius: 0.28,
                    half_height: 0.42,
                },
                [jitter, 3.0, 0.3],
                [0.0; 3],
                true,
            ),
            "cylinder" => (
                format!("Cylinder {n}"),
                NodeKind::Cylinder {
                    radius: 0.34,
                    length: 0.78,
                },
                [jitter, 2.9, -0.3],
                [0.0; 3],
                true,
            ),
            "ramp" => (
                format!("Ramp {n}"),
                NodeKind::Box {
                    half: [2.2, 0.14, 1.1],
                },
                [jitter, 1.1, 0.0],
                [0.0, 0.0, -18.0],
                false,
            ),
            _ => (
                format!("Box {n}"),
                NodeKind::Box {
                    half: [0.42, 0.42, 0.42],
                },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
            ),
        };
        let mut node = SceneNode::new(id, label, kind);
        node.position = pos;
        node.rotation_deg = rot;
        node.color = color;
        node.physics.dynamic = dynamic;
        node.physics.friction = self.doc.sim.global_friction;
        node.physics.restitution = self.doc.sim.global_restitution;
        self.doc.nodes.push(node);
        self.rebuild_world();
        id
    }

    /// Duplicates a node (slightly offset) and returns the new id if found.
    pub fn duplicate_node(&mut self, id: u32) -> Option<u32> {
        let mut copy = self.doc.node(id)?.clone();
        let new_id = self.doc.next_id();
        copy.id = new_id;
        copy.name = format!("{} Copy", copy.name);
        copy.position[0] += 0.65;
        copy.position[1] += 0.4;
        self.doc.nodes.push(copy);
        self.rebuild_world();
        Some(new_id)
    }

    /// Deletes a node, all of its descendants, and any joints referencing them.
    pub fn delete_node(&mut self, id: u32) -> bool {
        let mut to_remove = HashSet::new();
        to_remove.insert(id);
        loop {
            let before = to_remove.len();
            for node in &self.doc.nodes {
                if let Some(pid) = node.parent
                    && to_remove.contains(&pid)
                {
                    to_remove.insert(node.id);
                }
            }
            if to_remove.len() == before {
                break;
            }
        }
        let orig = self.doc.nodes.len();
        self.doc.nodes.retain(|n| !to_remove.contains(&n.id));
        if self.doc.nodes.len() == orig {
            return false;
        }
        self.doc
            .joints
            .retain(|j| !to_remove.contains(&j.parent_id) && !to_remove.contains(&j.child_id));
        self.rebuild_world();
        true
    }

    /// Replaces a node's editable properties from a JSON representation and rebuilds physics.
    ///
    /// # Errors
    /// Returns an error if the JSON is malformed or the node does not exist.
    pub fn update_node_json(&mut self, id: u32, json: &str) -> Result<(), String> {
        let mut updated: SceneNode =
            serde_json::from_str(json).map_err(|e| format!("invalid node JSON: {e}"))?;
        let target = self
            .doc
            .node_mut(id)
            .ok_or_else(|| format!("node {id} not found"))?;
        updated.id = id;
        updated.sanitize();
        *target = updated;
        self.rebuild_world();
        Ok(())
    }

    /// Updates global simulation settings from JSON and applies them live.
    ///
    /// # Errors
    /// Returns an error if the JSON is malformed.
    pub fn update_sim_json(&mut self, json: &str) -> Result<(), String> {
        let mut sim: SimSettings =
            serde_json::from_str(json).map_err(|e| format!("invalid sim JSON: {e}"))?;
        sim.sanitize();
        self.doc.sim = sim;
        apply_sim_settings(&mut self.world, &self.doc.sim);
        self.world.state.wake_all();
        Ok(())
    }

    /// Updates global render settings from JSON.
    ///
    /// # Errors
    /// Returns an error if the JSON is malformed.
    pub fn update_render_json(&mut self, json: &str) -> Result<(), String> {
        let mut render: RenderSettings =
            serde_json::from_str(json).map_err(|e| format!("invalid render JSON: {e}"))?;
        render.sanitize();
        self.doc.render = render;
        Ok(())
    }

    /// Imports a URDF robot description into the active scene and rebuilds physics.
    ///
    /// # Errors
    /// Returns an error if parsing fails.
    pub fn import_urdf(&mut self, xml: &str) -> Result<ImportReport, String> {
        let report = import_urdf(&mut self.doc, xml, [0.0, 0.0, 0.0])?;
        self.rebuild_world();
        Ok(report)
    }

    /// Imports an ASCII USD (`.usda`) stage into the active scene and rebuilds physics.
    ///
    /// # Errors
    /// Returns an error if parsing fails.
    pub fn import_usda(&mut self, text: &str) -> Result<ImportReport, String> {
        let report = import_usda(&mut self.doc, text, [0.0, 0.0, 0.0])?;
        self.rebuild_world();
        Ok(report)
    }

    /// Imports a Wavefront OBJ mesh into the active scene and rebuilds physics.
    ///
    /// # Errors
    /// Returns an error if parsing fails.
    pub fn import_obj(&mut self, text: &str, name: &str) -> Result<ImportReport, String> {
        let report = import_obj(&mut self.doc, text, name, [0.0, 1.2, 0.0])?;
        self.rebuild_world();
        Ok(report)
    }

    /// Imports an ASCII or binary STL mesh into the active scene and rebuilds physics.
    ///
    /// # Errors
    /// Returns an error if parsing fails.
    pub fn import_stl(&mut self, bytes: &[u8], name: &str) -> Result<ImportReport, String> {
        let report = import_stl(&mut self.doc, bytes, name, [0.0, 1.2, 0.0])?;
        self.rebuild_world();
        Ok(report)
    }

    /// Packs live body states into a flat float array for fast rendering across WASM.
    ///
    /// Layout: 19 floats per active node:
    /// `[id, kind, px, py, pz, qw, qx, qy, qz, a, b, c, r, g, b_col, sleeping, vx, vy, vz]`.
    /// Kind codes: `0 = ground`, `1 = box`, `2 = sphere`, `3 = capsule`, `4 = cylinder`, `5 = mesh`.
    #[must_use]
    pub fn packed_body_state(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.bindings.len() * 19);
        for &(node_id, body_idx) in &self.bindings {
            let Some(node) = self.doc.node(node_id) else {
                continue;
            };
            let Some(body) = self.world.state.rigid_bodies.get(body_idx) else {
                continue;
            };
            let (kind_code, a, b, c) = match &node.kind {
                NodeKind::Ground { y } => (0.0, *y, 0.0, 0.0),
                NodeKind::Box { half } => (1.0, half[0], half[1], half[2]),
                NodeKind::Sphere { radius } => (2.0, *radius, 0.0, 0.0),
                NodeKind::Capsule {
                    radius,
                    half_height,
                } => (3.0, *radius, *half_height, 0.0),
                NodeKind::Cylinder { radius, length } => (4.0, *radius, *length, 0.0),
                NodeKind::Mesh { .. } => (5.0, 0.0, 0.0, 0.0),
                NodeKind::Group => continue,
            };
            let rgb = hex_to_rgb(&node.color);
            out.extend_from_slice(&[
                node.id as f32,
                kind_code,
                body.x[0],
                body.x[1],
                body.x[2],
                body.q[0],
                body.q[1],
                body.q[2],
                body.q[3],
                a,
                b,
                c,
                rgb[0],
                rgb[1],
                rgb[2],
                if body.sleeping { 1.0 } else { 0.0 },
                body.v[0],
                body.v[1],
                body.v[2],
            ]);
        }
        out
    }

    /// Returns flat `[x, y, z, ...]` vertices for a mesh node.
    #[must_use]
    pub fn mesh_vertices(&self, id: u32) -> Vec<f32> {
        let Some(NodeKind::Mesh { vertices, .. }) = self.doc.node(id).map(|n| &n.kind) else {
            return Vec::new();
        };
        vertices.iter().copied().flatten().collect()
    }

    /// Returns flat `[i0, i1, i2, ...]` triangle indices for a mesh node.
    #[must_use]
    pub fn mesh_indices(&self, id: u32) -> Vec<u32> {
        let Some(NodeKind::Mesh { indices, .. }) = self.doc.node(id).map(|n| &n.kind) else {
            return Vec::new();
        };
        indices.iter().copied().flatten().collect()
    }

    /// Returns the live bindings `(node_id, physics_body_index)` for native renderers.
    #[must_use]
    pub fn bindings(&self) -> &[(u32, usize)] {
        &self.bindings
    }

    /// Computes live simulation statistics.
    #[must_use]
    pub fn stats(&self) -> SessionStats {
        let g = self.doc.sim.gravity[1];
        let mut energy = 0.0_f32;
        for b in &self.world.state.rigid_bodies {
            if b.inv_mass > 0.0 {
                let m = 1.0 / b.inv_mass;
                let v2 = b.v[0] * b.v[0] + b.v[1] * b.v[1] + b.v[2] * b.v[2];
                energy += 0.5 * m * v2 + m * (-g) * b.x[1].max(0.0);
            }
        }
        SessionStats {
            time: self.sim_time,
            steps: self.step_count,
            node_count: self.doc.nodes.len(),
            body_count: self.world.state.rigid_bodies.len(),
            joint_count: self.doc.joints.len(),
            energy,
            solver: self.doc.sim.solver.clone(),
        }
    }
}

fn apply_sim_settings(world: &mut PhysicsWorld, sim: &SimSettings) {
    let solver = SolverKind::from_name(&sim.solver).unwrap_or(SolverKind::SoftStep);
    let soft_solver = SoftSolverKind::from_name(&sim.soft_solver).unwrap_or(SoftSolverKind::Vbd);
    let cfg = &mut world.state.config;
    *cfg = cfg.clone().with_solver(solver);
    cfg.soft_solver = soft_solver;
    cfg.dt = sim.dt;
    cfg.substeps = sim.substeps;
    cfg.solver_iterations = sim.iterations;
    cfg.gravity = sim.gravity;
    cfg.contact_friction = sim.global_friction;
    cfg.contact_restitution = sim.global_restitution;
    cfg.contact_rolling_friction = sim.rolling_friction;
    cfg.damping = sim.damping;
    cfg.sleep_threshold = if sim.sleeping { 0.05 } else { 0.0 };
    cfg.dim2 = sim.dim2;
}

fn set_body_state(body: &mut RigidBody, node: &SceneNode, q: [f32; 4]) {
    body.q = q;
    body.friction = node.physics.friction;
    body.restitution = node.physics.restitution;
    if node.physics.dynamic {
        body.v = node.physics.velocity;
    }
}

fn hidden_node_ids(doc: &SceneDoc) -> HashSet<u32> {
    let mut hidden: HashSet<u32> = doc
        .nodes
        .iter()
        .filter(|n| !n.visible)
        .map(|n| n.id)
        .collect();
    loop {
        let before = hidden.len();
        for node in &doc.nodes {
            if let Some(pid) = node.parent
                && hidden.contains(&pid)
            {
                hidden.insert(node.id);
            }
        }
        if hidden.len() == before {
            break;
        }
    }
    hidden
}

fn bounding_half_extents(vertices: &[[f32; 3]]) -> [f32; 3] {
    if vertices.is_empty() {
        return [0.3, 0.3, 0.3];
    }
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in vertices {
        for k in 0..3 {
            lo[k] = lo[k].min(v[k]);
            hi[k] = hi[k].max(v[k]);
        }
    }
    [
        (0.5 * (hi[0] - lo[0])).max(0.05),
        (0.5 * (hi[1] - lo[1])).max(0.05),
        (0.5 * (hi[2] - lo[2])).max(0.05),
    ]
}

fn mesh_volume_hint(vertices: &[[f32; 3]]) -> f32 {
    let h = bounding_half_extents(vertices);
    (8.0 * h[0] * h[1] * h[2]).max(1e-3)
}
