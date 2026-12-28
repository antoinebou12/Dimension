//! Live editor session pairing a serializable [`SceneDoc`] with a running [`physics::PhysicsWorld`].

use crate::graph_tool::{GraphResult, solve_graph};
use crate::import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
use crate::presets::{preset_doc, sample_graph};
use crate::scene::{
    GraphEdge, GraphVertex, NodeKind, RenderSettings, SceneDoc, SceneNode, SimSettings,
    euler_deg_to_quat, hex_to_rgb,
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
    /// Active fluid + soft particles in the physics world.
    pub particle_count: usize,
    /// Active soft bodies in the physics world.
    pub soft_count: usize,
    /// Active joints in the physics world.
    pub joint_count: usize,
    /// Approximate kinetic plus gravitational energy (J).
    pub energy: f32,
    /// Currently active rigid solver name.
    pub solver: String,
    /// Project dimension mode (`"2d"` or `"3d"`).
    pub mode: String,
}

/// Summary returned after dragging the Cut tool across the scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CutReport {
    /// Number of soft bodies successfully sliced into additional pieces.
    pub cut_soft_pieces: usize,
    /// Number of spring constraints snapped.
    pub snapped_springs: usize,
    /// Number of rod/ball joints snapped.
    pub snapped_joints: usize,
    /// Friendly feedback message for the editor HUD.
    pub message: String,
}

/// Manages the editable document and its synchronized physics simulation.
pub struct EditorSession {
    /// Authoritative editable scene document.
    pub doc: SceneDoc,
    /// Live physics world rebuilt whenever structural or material edits occur.
    pub world: PhysicsWorld,
    /// Maps `(node_id, physics_body_index)` for active rigid body bindings.
    bindings: Vec<(u32, usize)>,
    /// Tracks node color for each soft body index.
    soft_colors: Vec<[f32; 3]>,
    /// Tracks node ID owning each rigid spring index.
    spring_nodes: Vec<u32>,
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
            soft_colors: Vec::new(),
            spring_nodes: Vec::new(),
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

    /// Switches between `"2d"` and `"3d"` project modes.
    pub fn set_mode(&mut self, mode: &str) {
        let is_2d = mode == "2d";
        self.doc.mode = if is_2d { "2d" } else { "3d" }.to_string();
        self.doc.sim.dim2 = is_2d;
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
        let mut soft_colors = Vec::new();
        let mut spring_nodes = Vec::new();
        let hidden = hidden_node_ids(&self.doc);
        let is_2d = self.doc.mode == "2d";

        for node in &self.doc.nodes {
            if !node.visible || hidden.contains(&node.id) {
                continue;
            }
            let mass = if node.physics.dynamic {
                node.physics.mass
            } else {
                0.0
            };
            let q = euler_deg_to_quat(node.rotation_deg);
            match &node.kind {
                NodeKind::Group => continue,
                NodeKind::Ground { y } => {
                    let b = world.add_ground(*y);
                    world.state.rigid_bodies[b].friction = node.physics.friction;
                    world.state.rigid_bodies[b].restitution = node.physics.restitution;
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Box { half } => {
                    let b = world.add_box(node.position, *half, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Sphere { radius } => {
                    let b = world.add_sphere(node.position, *radius, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Capsule {
                    radius,
                    half_height,
                } => {
                    let b = world.add_capsule(node.position, *radius, *half_height, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Cylinder { radius, length } => {
                    let half_height = (length * 0.5 - radius).max(0.02);
                    let b = world.add_capsule(node.position, *radius, half_height, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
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
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Water {
                    count,
                    spacing,
                    density,
                } => {
                    let c = [
                        count[0] as usize,
                        count[1] as usize,
                        if is_2d { 1 } else { count[2] as usize },
                    ];
                    world.add_fluid_box(node.position, c, *spacing, *density);
                }
                NodeKind::Spring {
                    rest_length,
                    stiffness,
                    damping,
                    bob_radius,
                } => {
                    let anchor_pos = node.position;
                    let anchor = world.add_box(anchor_pos, [0.18, 0.12, 0.18], 0.0);
                    bindings.push((node.id, anchor));
                    let bob_pos = [
                        anchor_pos[0] + 0.35,
                        anchor_pos[1] - rest_length,
                        anchor_pos[2],
                    ];
                    let bob = world.add_sphere(bob_pos, *bob_radius, mass.max(0.4));
                    world.state.rigid_bodies[bob].friction = node.physics.friction;
                    world.state.rigid_bodies[bob].restitution = node.physics.restitution;
                    bindings.push((node.id, bob));
                    id_to_body.insert(node.id, bob);
                    world.add_spring(anchor, bob, anchor_pos, bob_pos, *stiffness, *damping);
                    spring_nodes.push(node.id);
                }
                NodeKind::Rod {
                    segments,
                    length,
                    radius,
                } => {
                    let segs = (*segments as usize).clamp(2, 12);
                    let seg_len = length / segs as f32;
                    let half_h = (seg_len * 0.42).max(0.05);
                    let anchor_pos = node.position;
                    let mut prev = world.add_box(anchor_pos, [0.14, 0.12, 0.14], 0.0);
                    bindings.push((node.id, prev));
                    let mut prev_tip = anchor_pos;
                    for i in 0..segs {
                        let center = [
                            anchor_pos[0] + 0.06 * (i + 1) as f32,
                            anchor_pos[1] - seg_len * (i as f32 + 0.5),
                            anchor_pos[2],
                        ];
                        let body = world.add_capsule(center, *radius, half_h, 0.65);
                        bindings.push((node.id, body));
                        world.add_ball_joint(prev, body, prev_tip);
                        prev_tip = [center[0], center[1] - seg_len * 0.5, center[2]];
                        prev = body;
                    }
                    id_to_body.insert(node.id, prev);
                }
                NodeKind::Thin {
                    cols,
                    rows,
                    spacing,
                    young,
                } => {
                    let idx = world.add_soft_box(
                        node.position,
                        [*cols as usize, *rows as usize, 1],
                        *spacing,
                        900.0,
                        *young,
                        0.3,
                    );
                    world.state.soft_bodies[idx].self_collision = true;
                    soft_colors.push(hex_to_rgb(&node.color));
                }
            }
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
        self.soft_colors = soft_colors;
        self.spring_nodes = spring_nodes;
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

    /// Cuts any soft sheets, springs, or rod joints crossed by the plane through `origin` with
    /// unit normal `normal`.
    pub fn cut_plane(&mut self, origin: [f32; 3], normal: [f32; 3]) -> CutReport {
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if len < 1e-5 {
            return CutReport {
                cut_soft_pieces: 0,
                snapped_springs: 0,
                snapped_joints: 0,
                message: "Drag a longer line to cut.".to_string(),
            };
        }
        let n = [normal[0] / len, normal[1] / len, normal[2] / len];
        let offset = n[0] * origin[0] + n[1] * origin[1] + n[2] * origin[2];

        let side = |p: [f32; 3]| n[0] * p[0] + n[1] * p[1] + n[2] * p[2] - offset;

        // 1. Snap springs crossing the plane.
        let mut snapped_springs = 0usize;
        let bodies = &self.world.state.rigid_bodies;
        let mut kept_springs = Vec::with_capacity(self.world.integrator.rigid_springs.len());
        let mut kept_nodes = Vec::with_capacity(self.spring_nodes.len());
        for (i, sp) in self.world.integrator.rigid_springs.iter().enumerate() {
            let pa = bodies[sp.body_a].to_world(sp.r_a);
            let pb = bodies[sp.body_b].to_world(sp.r_b);
            if side(pa) * side(pb) <= 0.0 {
                snapped_springs += 1;
            } else {
                kept_springs.push(sp.clone());
                kept_nodes.push(*self.spring_nodes.get(i).unwrap_or(&0));
            }
        }
        self.world.integrator.rigid_springs = kept_springs;
        self.spring_nodes = kept_nodes;

        // 2. Snap rod/ball joints whose bodies straddle the plane.
        let mut snapped_joints = 0usize;
        let bodies = &self.world.state.rigid_bodies;
        self.world.integrator.positional_constraints.retain(|j| {
            let pa = bodies[j.body_a].x;
            let pb = bodies[j.body_b].x;
            if side(pa) * side(pb) <= 0.0 {
                snapped_joints += 1;
                false
            } else {
                true
            }
        });

        // 3. Slice intersecting soft/thin sheets.
        let mut cut_soft_pieces = 0usize;
        let initial_soft = self.world.state.soft_bodies.len();
        for idx in 0..initial_soft {
            let color = self
                .soft_colors
                .get(idx)
                .copied()
                .unwrap_or([0.96, 0.45, 0.71]);
            if let Ok(pieces) = self.world.cut_soft_body(idx, n, offset)
                && pieces.len() > 1
            {
                cut_soft_pieces += pieces.len() - 1;
                for &piece_idx in &pieces {
                    if piece_idx >= self.soft_colors.len() {
                        self.soft_colors.resize(piece_idx + 1, color);
                    }
                    self.soft_colors[piece_idx] = color;
                }
            }
        }

        let total = cut_soft_pieces + snapped_springs + snapped_joints;
        let message = if total == 0 {
            "Cut line missed soft sheets, springs, and rods.".to_string()
        } else {
            format!(
                "Cut! {cut_soft_pieces} soft piece(s), {snapped_springs} spring(s), {snapped_joints} rod link(s)."
            )
        };
        CutReport {
            cut_soft_pieces,
            snapped_springs,
            snapped_joints,
            message,
        }
    }

    /// Adds a new primitive or algorithm object to the scene and rebuilds physics.
    pub fn add_primitive(&mut self, kind_name: &str) -> u32 {
        let id = self.doc.next_id();
        let n = self.spawn_counter;
        self.spawn_counter += 1;
        let jitter = ((n % 5) as f32 - 2.0) * 0.6;
        let palette = [
            "#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38b2ac",
        ];
        let color = palette[(n as usize) % palette.len()].to_string();

        if kind_name == "graph" {
            if self.doc.graph.nodes.is_empty() {
                sample_graph(&mut self.doc);
            }
            return id;
        }

        let (label, kind, pos, rot, dynamic, comment) = match kind_name {
            "sphere" => (
                format!("Sphere {n}"),
                NodeKind::Sphere { radius: 0.4 },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
                "Bouncy rigid sphere.",
            ),
            "capsule" => (
                format!("Capsule {n}"),
                NodeKind::Capsule {
                    radius: 0.28,
                    half_height: 0.42,
                },
                [jitter, 3.0, 0.2],
                [0.0; 3],
                true,
                "Smooth upright capsule collider.",
            ),
            "cylinder" => (
                format!("Cylinder {n}"),
                NodeKind::Cylinder {
                    radius: 0.34,
                    length: 0.78,
                },
                [jitter, 2.9, -0.2],
                [0.0; 3],
                true,
                "Cylinder shape backed by capsule contact.",
            ),
            "ramp" => (
                format!("Ramp {n}"),
                NodeKind::Box {
                    half: [2.2, 0.14, 1.1],
                },
                [jitter, 1.1, 0.0],
                [0.0, 0.0, -18.0],
                false,
                "Static sloped surface.",
            ),
            "water" => (
                format!("Water {n}"),
                NodeKind::Water {
                    count: [5, 4, 3],
                    spacing: 0.2,
                    density: 1000.0,
                },
                [jitter, 2.1, 0.0],
                [0.0; 3],
                true,
                "Fluid particle block (water = 1000 kg/m³).",
            ),
            "spring" => (
                format!("Spring {n}"),
                NodeKind::Spring {
                    rest_length: 1.4,
                    stiffness: 42.0,
                    damping: 1.0,
                    bob_radius: 0.3,
                },
                [jitter, 3.2, 0.0],
                [0.0; 3],
                true,
                "Cut across the coil to snap this spring!",
            ),
            "rod" => (
                format!("Rod {n}"),
                NodeKind::Rod {
                    segments: 5,
                    length: 2.1,
                    radius: 0.1,
                },
                [jitter, 3.2, 0.0],
                [0.0; 3],
                true,
                "Articulated rod chain; slice any link with Cut.",
            ),
            "thin" => (
                format!("Thin Sheet {n}"),
                NodeKind::Thin {
                    cols: 4,
                    rows: 3,
                    spacing: 0.3,
                    young: 20_000.0,
                },
                [jitter, 2.0, 0.0],
                [0.0; 3],
                true,
                "Thin deformable sheet; slice it with Cut!",
            ),
            _ => (
                format!("Box {n}"),
                NodeKind::Box {
                    half: [0.42, 0.42, 0.42],
                },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
                "Oriented rigid box.",
            ),
        };
        let mut node = SceneNode::new(id, label, kind);
        node.position = pos;
        node.rotation_deg = rot;
        node.color = if kind_name == "water" {
            "#38bdf8".to_string()
        } else if kind_name == "thin" {
            "#f472b6".to_string()
        } else {
            color
        };
        node.physics.dynamic = dynamic;
        node.physics.friction = self.doc.sim.global_friction;
        node.physics.restitution = self.doc.sim.global_restitution;
        node.comment = comment.to_string();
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

    /// Replaces a node's editable properties from JSON and rebuilds physics.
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

    /// Adds a vertex to the interactive graph and returns its ID.
    pub fn add_graph_vertex(&mut self, x: f32, y: f32) -> u32 {
        let id = self.doc.graph.next_id();
        let letter = ((b'A' + ((id - 1) % 26) as u8) as char).to_string();
        self.doc.graph.nodes.push(GraphVertex {
            id,
            label: letter,
            x,
            y,
        });
        if self.doc.graph.nodes.len() == 1 {
            self.doc.graph.start = id;
            self.doc.graph.goal = id;
        } else {
            self.doc.graph.goal = id;
        }
        id
    }

    /// Connects two graph vertices with an undirected weighted edge.
    pub fn add_graph_edge(&mut self, from: u32, to: u32, weight: f32) {
        if from == to {
            return;
        }
        let exists = self
            .doc
            .graph
            .edges
            .iter()
            .any(|e| (e.from == from && e.to == to) || (e.from == to && e.to == from));
        if !exists {
            self.doc.graph.edges.push(GraphEdge {
                from,
                to,
                weight: weight.max(0.1),
            });
        }
    }

    /// Replaces graph settings/topology from JSON.
    ///
    /// # Errors
    /// Returns an error if the JSON is invalid.
    pub fn update_graph_json(&mut self, json: &str) -> Result<(), String> {
        let mut graph: crate::scene::SceneGraph =
            serde_json::from_str(json).map_err(|e| format!("invalid graph JSON: {e}"))?;
        graph.sanitize();
        self.doc.graph = graph;
        Ok(())
    }

    /// Solves the active interactive graph.
    #[must_use]
    pub fn solve_graph(&self) -> GraphResult {
        solve_graph(&self.doc.graph)
    }

    /// Loads the built-in 7-node sample graph.
    pub fn load_sample_graph(&mut self) {
        sample_graph(&mut self.doc);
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
            let (kind_code, a, b, c) = match (&node.kind, &body.shape) {
                (NodeKind::Ground { y }, _) => (0.0, *y, 0.0, 0.0),
                (NodeKind::Box { half }, _) => (1.0, half[0], half[1], half[2]),
                (NodeKind::Sphere { radius }, _) => (2.0, *radius, 0.0, 0.0),
                (
                    NodeKind::Capsule {
                        radius,
                        half_height,
                    },
                    _,
                ) => (3.0, *radius, *half_height, 0.0),
                (NodeKind::Cylinder { radius, length }, _) => (4.0, *radius, *length, 0.0),
                (NodeKind::Mesh { .. }, _) => (5.0, 0.0, 0.0, 0.0),
                (_, physics::body::CollisionShape::Sphere { radius }) => (2.0, *radius, 0.0, 0.0),
                (
                    _,
                    physics::body::CollisionShape::Capsule {
                        radius,
                        half_height,
                    },
                ) => (3.0, *radius, *half_height, 0.0),
                (_, physics::body::CollisionShape::Box { half_extents }) => {
                    (1.0, half_extents[0], half_extents[1], half_extents[2])
                }
                _ => continue,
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

    /// Packs fluid particle positions `[x, y, z, radius, ...]`.
    #[must_use]
    pub fn packed_water_particles(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for fluid in &self.world.state.fluids {
            let end =
                (fluid.particle_offset + fluid.num_particles).min(self.world.state.particles.len());
            for p in &self.world.state.particles[fluid.particle_offset..end] {
                out.extend_from_slice(&[p.x[0], p.x[1], p.x[2], fluid.spacing * 0.52]);
            }
        }
        out
    }

    /// Packs active spring coil endpoints `[ax, ay, az, bx, by, bz, node_id, ...]`.
    #[must_use]
    pub fn packed_springs(&self) -> Vec<f32> {
        let bodies = &self.world.state.rigid_bodies;
        let mut out = Vec::with_capacity(self.world.integrator.rigid_springs.len() * 7);
        for (i, sp) in self.world.integrator.rigid_springs.iter().enumerate() {
            let pa = bodies[sp.body_a].to_world(sp.r_a);
            let pb = bodies[sp.body_b].to_world(sp.r_b);
            let node_id = *self.spring_nodes.get(i).unwrap_or(&0) as f32;
            out.extend_from_slice(&[pa[0], pa[1], pa[2], pb[0], pb[1], pb[2], node_id]);
        }
        out
    }

    /// Packs active deformable soft-body surface triangles:
    /// 12 floats per triangle `[x0,y0,z0, x1,y1,z1, x2,y2,z2, r,g,b]`.
    #[must_use]
    pub fn packed_soft_surfaces(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let particles = &self.world.state.particles;
        for (idx, body) in self.world.state.soft_bodies.iter().enumerate() {
            let rgb = self
                .soft_colors
                .get(idx)
                .copied()
                .unwrap_or([0.96, 0.45, 0.71]);
            for tri in body.mesh.surface() {
                let p0 = particles[body.global_index(tri[0])].x;
                let p1 = particles[body.global_index(tri[1])].x;
                let p2 = particles[body.global_index(tri[2])].x;
                out.extend_from_slice(&[
                    p0[0], p0[1], p0[2], p1[0], p1[1], p1[2], p2[0], p2[1], p2[2], rgb[0], rgb[1],
                    rgb[2],
                ]);
            }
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
            particle_count: self.world.state.particles.len(),
            soft_count: self.world.state.soft_bodies.len(),
            joint_count: self.doc.joints.len() + self.world.integrator.positional_constraints.len(),
            energy,
            solver: self.doc.sim.solver.clone(),
            mode: self.doc.mode.clone(),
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
