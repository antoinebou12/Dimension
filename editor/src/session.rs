//! Live editor session pairing a serializable [`SceneDoc`] with a running [`physics::PhysicsWorld`].

use crate::import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
use crate::model_ops::{
    MeshStats, SurfaceMesh, builtin_model, mesh_stats, smooth_mesh, tet_wireframe_edges,
    tetrahedralize_mesh, transform_mesh, voxel_csg_mesh,
};
use crate::presets::preset_doc;
use crate::scene::{
    NodeKind, RenderSettings, SceneDoc, SceneNode, SimSettings, euler_deg_to_quat, hex_to_rgb,
};
use algorithms::mechanics::manifolds::{RawContact, cluster_contacts};
use physics::state::{RigidBilateralSolver, SoftSolverKind, SolverKind};
use physics::{PhysicsWorld, RigidBody, TetMesh as PhysicsTetMesh};
use serde::Serialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// Live simulation statistics exposed to the inspector HUD and software API.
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
    /// Total tetrahedra across all tetrahedralized meshes and soft sheets.
    pub tet_count: usize,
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

/// Live editor rig handle for an articulated stick figure driven by muscle activations.
struct StickFigureRig {
    node_id: u32,
    base_pos: [f32; 3],
    pelvis: usize,
    torso: usize,
    head: usize,
    left_arm: usize,
    right_arm: usize,
    left_leg: usize,
    right_leg: usize,
    muscle_arm: f32,
    muscle_leg: f32,
    stiffness: f32,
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
    /// Tracks owning node ID for each soft body index (`Some(id)` for mesh soft bodies).
    soft_node_ids: Vec<Option<u32>>,
    /// Tracks node ID owning each rigid spring index.
    spring_nodes: Vec<u32>,
    /// Cached surface meshes generated for `NodeKind::VoxelCsg` nodes.
    voxel_meshes: HashMap<u32, SurfaceMesh>,
    /// URDF robot links tracked for stiff PD / kinematic path control.
    urdf_links: Vec<(usize, String)>,
    /// World origin of the URDF base link, if present.
    urdf_base_pos: Option<[f32; 3]>,
    /// Active articulated stick-figure rigs.
    stick_figures: Vec<StickFigureRig>,
    /// Phase parameter advancing along URDF robot waypoints.
    robot_phase: f32,
    /// Active 2D drag constraint target `(node_id, body_idx)`.
    drag_body: Option<(u32, usize)>,
    /// Local anchor point on the dragged body.
    drag_local: [f32; 3],
    /// Desired world-space position of the dragged anchor point.
    drag_target: [f32; 3],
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
            soft_node_ids: Vec::new(),
            spring_nodes: Vec::new(),
            voxel_meshes: HashMap::new(),
            urdf_links: Vec::new(),
            urdf_base_pos: None,
            stick_figures: Vec::new(),
            robot_phase: 0.0,
            drag_body: None,
            drag_local: [0.0; 3],
            drag_target: [0.0; 3],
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

    /// Exports the editable document as indented JSON for `.dimension.json` files.
    ///
    /// # Errors
    /// Returns an error if encoding fails.
    pub fn export_pretty_json(&self) -> Result<String, String> {
        self.doc.to_pretty_json()
    }

    /// Resets simulation time and rebuilds the physics world from `self.doc`.
    pub fn reset(&mut self) {
        self.sim_time = 0.0;
        self.step_count = 0;
        self.robot_phase = 0.0;
        self.drag_body = None;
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
        let mut soft_node_ids = Vec::new();
        let mut spring_nodes = Vec::new();
        let mut voxel_meshes = HashMap::new();
        let mut urdf_links = Vec::new();
        let mut urdf_base_pos = None;
        let mut stick_figures = Vec::new();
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
                    if node.role == "urdf-link" {
                        urdf_links.push((b, node.name.clone()));
                        if node.name == "base" {
                            urdf_base_pos = Some(node.position);
                        }
                    }
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Sphere { radius } => {
                    let b = world.add_sphere(node.position, *radius, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    if node.role == "urdf-link" {
                        urdf_links.push((b, node.name.clone()));
                    }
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
                    if node.role == "urdf-link" {
                        urdf_links.push((b, node.name.clone()));
                        if node.name == "base" {
                            urdf_base_pos = Some(node.position);
                        }
                    }
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
                }
                NodeKind::Mesh {
                    vertices,
                    indices,
                    tet_vertices,
                    tets,
                    simulate_soft,
                    young,
                    poisson,
                } => {
                    if *simulate_soft && !tet_vertices.is_empty() && !tets.is_empty() {
                        let world_verts: Vec<[f32; 3]> = tet_vertices
                            .iter()
                            .map(|&v| transform_point(v, q, node.position))
                            .collect();
                        let tets_usize: Vec<[usize; 4]> =
                            tets.iter().map(|t| t.map(|idx| idx as usize)).collect();
                        let tet_mesh =
                            PhysicsTetMesh::from_vertices_and_tets(&world_verts, tets_usize);
                        let radius = estimate_vertex_radius(&world_verts, tets).clamp(0.03, 0.14);
                        let idx = world.add_soft_mesh(
                            &world_verts,
                            tet_mesh,
                            radius,
                            950.0,
                            *young,
                            *poisson,
                        );
                        world.state.soft_bodies[idx].self_collision = self.doc.sim.self_collision;
                        soft_colors.push(hex_to_rgb(&node.color));
                        soft_node_ids.push(Some(node.id));
                    } else {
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
                    world.state.soft_bodies[idx].self_collision = self.doc.sim.self_collision;
                    soft_colors.push(hex_to_rgb(&node.color));
                    soft_node_ids.push(Some(node.id));
                }
                NodeKind::Light { .. } | NodeKind::Camera { .. } => continue,
                NodeKind::StickFigure {
                    muscle_arm,
                    muscle_leg,
                    stiffness,
                } => {
                    let bp = node.position;
                    let pelvis =
                        world.add_box([bp[0], bp[1] - 0.15, bp[2]], [0.16, 0.08, 0.11], 0.0);
                    let torso = world.add_capsule([bp[0], bp[1] + 0.25, bp[2]], 0.12, 0.28, 0.0);
                    let head = world.add_sphere([bp[0], bp[1] + 0.78, bp[2]], 0.18, 0.0);
                    let left_arm =
                        world.add_capsule([bp[0] - 0.34, bp[1] + 0.32, bp[2]], 0.07, 0.26, 0.0);
                    let right_arm =
                        world.add_capsule([bp[0] + 0.34, bp[1] + 0.32, bp[2]], 0.07, 0.26, 0.0);
                    let left_leg =
                        world.add_capsule([bp[0] - 0.16, bp[1] - 0.62, bp[2]], 0.08, 0.32, 0.0);
                    let right_leg =
                        world.add_capsule([bp[0] + 0.16, bp[1] - 0.62, bp[2]], 0.08, 0.32, 0.0);
                    for b in [
                        pelvis, torso, head, left_arm, right_arm, left_leg, right_leg,
                    ] {
                        world.state.rigid_bodies[b].friction = node.physics.friction;
                        bindings.push((node.id, b));
                    }
                    id_to_body.insert(node.id, torso);
                    stick_figures.push(StickFigureRig {
                        node_id: node.id,
                        base_pos: bp,
                        pelvis,
                        torso,
                        head,
                        left_arm,
                        right_arm,
                        left_leg,
                        right_leg,
                        muscle_arm: *muscle_arm,
                        muscle_leg: *muscle_leg,
                        stiffness: *stiffness,
                    });
                }
                NodeKind::VoxelCsg {
                    op,
                    shape_a,
                    shape_b,
                    smooth_passes,
                    voxel_size,
                } => {
                    let (verts, tris) =
                        voxel_csg_mesh(op, shape_a, shape_b, *smooth_passes as usize, *voxel_size);
                    let half = bounding_half_extents(&verts);
                    let b = world.add_box(node.position, half, mass);
                    set_body_state(&mut world.state.rigid_bodies[b], node, q);
                    voxel_meshes.insert(node.id, (verts, tris));
                    id_to_body.insert(node.id, b);
                    bindings.push((node.id, b));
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
        self.soft_node_ids = soft_node_ids;
        self.spring_nodes = spring_nodes;
        self.voxel_meshes = voxel_meshes;
        self.urdf_links = urdf_links;
        self.urdf_base_pos = urdf_base_pos;
        self.stick_figures = stick_figures;
        if self.doc.robot_control.stiff_pd && !self.urdf_links.is_empty() {
            self.apply_urdf_kinematics(0.0);
        }
        if !self.stick_figures.is_empty() {
            self.apply_stick_figure_muscles();
        }
    }

    /// Steps the simulation forward by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let clamped = if dt.is_finite() {
            dt.clamp(1.0 / 240.0, 0.05)
        } else {
            self.doc.sim.dt
        };

        // 1. Directional asymmetric friction update before contact solving.
        for &(node_id, body_idx) in &self.bindings {
            let Some(node) = self.doc.node(node_id) else {
                continue;
            };
            let Some(body) = self.world.state.rigid_bodies.get_mut(body_idx) else {
                continue;
            };
            if body.inv_mass <= 0.0 {
                continue;
            }
            if node.physics.asymmetric_friction {
                body.friction = if body.v[0] >= 0.0 {
                    node.physics.mu_forward
                } else {
                    node.physics.mu_backward
                };
            } else if self.doc.sim.asymmetric_friction {
                body.friction = if body.v[0] >= 0.0 {
                    self.doc.sim.mu_forward
                } else {
                    self.doc.sim.mu_backward
                };
            }
        }

        // 2. Active 2D drag constraint pull.
        if let Some((_, body_idx)) = self.drag_body
            && let Some(body) = self.world.state.rigid_bodies.get_mut(body_idx)
            && body.inv_mass > 0.0
        {
            body.wake();
            let anchor = transform_point(self.drag_local, body.q, body.x);
            let ex = self.drag_target[0] - anchor[0];
            let ey = self.drag_target[1] - anchor[1];
            let ez = if self.doc.mode == "2d" {
                -body.x[2]
            } else {
                self.drag_target[2] - anchor[2]
            };
            let gain = 18.0_f32;
            let vx = (ex * gain).clamp(-14.0, 14.0);
            let vy = (ey * gain).clamp(-14.0, 14.0);
            let vz = (ez * gain).clamp(-14.0, 14.0);
            body.v = [
                body.v[0] * 0.35 + vx * 0.65,
                body.v[1] * 0.35 + vy * 0.65,
                body.v[2] * 0.35 + vz * 0.65,
            ];
            body.omega = [
                body.omega[0] * 0.5,
                body.omega[1] * 0.5,
                body.omega[2] * 0.5,
            ];
        }

        // 3. Stiff PD / kinematic path tracking for URDF robots.
        if self.doc.robot_control.stiff_pd && !self.urdf_links.is_empty() {
            self.apply_urdf_kinematics(clamped);
        }

        // 4. Muscle-driven stick figures.
        if !self.stick_figures.is_empty() {
            self.apply_stick_figure_muscles();
        }

        self.world.step(clamped);
        self.sim_time += clamped;
        self.step_count += 1;

        // Re-pin stiff URDF links and stick figures so joint gravity never makes them collapse.
        if self.doc.robot_control.stiff_pd && !self.urdf_links.is_empty() {
            self.apply_urdf_kinematics(0.0);
        }
        if !self.stick_figures.is_empty() {
            self.apply_stick_figure_muscles();
        }
    }

    fn apply_urdf_kinematics(&mut self, dt: f32) {
        let rc = &self.doc.robot_control;
        if rc.kinematic_path && !rc.waypoints.is_empty() {
            self.robot_phase += dt * rc.path_speed;
        }
        let base = self.urdf_base_pos.unwrap_or([0.0, 0.12, 0.0]);
        let shoulder = [base[0], base[1] + 0.18, base[2]];
        let l1 = 0.88_f32;
        let l2 = 0.74_f32;

        let target = if !rc.waypoints.is_empty() {
            let n = rc.waypoints.len();
            if n == 1 {
                rc.waypoints[0]
            } else {
                let s = self.robot_phase.rem_euclid(n as f32);
                let i0 = s.floor() as usize % n;
                let i1 = (i0 + 1) % n;
                let frac = s - s.floor();
                // Smoothstep ease between waypoints.
                let t = frac * frac * (3.0 - 2.0 * frac);
                let a = rc.waypoints[i0];
                let b = rc.waypoints[i1];
                [
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ]
            }
        } else {
            let wave = (self.sim_time * 0.9).sin();
            [
                shoulder[0] + 0.76 + 0.14 * wave,
                shoulder[1] + 0.86 + 0.18 * (self.sim_time * 0.6).cos(),
                shoulder[2] + 0.18 * wave,
            ]
        };

        let dx = target[0] - shoulder[0];
        let dy = target[1] - shoulder[1];
        let dz = target[2] - shoulder[2];
        let yaw = (-dz).atan2(dx.max(0.05));
        let radial = dx.hypot(dz).max(0.05);
        let reach = radial.hypot(dy).clamp(0.22, l1 + l2 - 0.04);
        let cos_elbow = ((reach * reach - l1 * l1 - l2 * l2) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
        let elbow_angle = cos_elbow.acos();
        let shoulder_angle =
            dy.atan2(radial) + (l2 * elbow_angle.sin()).atan2(l1 + l2 * elbow_angle.cos());

        let (sy, cy) = yaw.sin_cos();
        let dir_u = [cy, 0.0, -sy];
        let dir1 = [
            dir_u[0] * shoulder_angle.cos(),
            shoulder_angle.sin(),
            dir_u[2] * shoulder_angle.cos(),
        ];
        let elbow_pos = [
            shoulder[0] + dir1[0] * l1,
            shoulder[1] + dir1[1] * l1,
            shoulder[2] + dir1[2] * l1,
        ];
        let fore_angle = shoulder_angle - elbow_angle;
        let dir2 = [
            dir_u[0] * fore_angle.cos(),
            fore_angle.sin(),
            dir_u[2] * fore_angle.cos(),
        ];
        let wrist_pos = [
            elbow_pos[0] + dir2[0] * l2,
            elbow_pos[1] + dir2[1] * l2,
            elbow_pos[2] + dir2[2] * l2,
        ];
        let upper_center = [
            0.5 * (shoulder[0] + elbow_pos[0]),
            0.5 * (shoulder[1] + elbow_pos[1]),
            0.5 * (shoulder[2] + elbow_pos[2]),
        ];
        let fore_center = [
            0.5 * (elbow_pos[0] + wrist_pos[0]),
            0.5 * (elbow_pos[1] + wrist_pos[1]),
            0.5 * (elbow_pos[2] + wrist_pos[2]),
        ];

        // Exact right-handed Y-up quaternions: q = R_y(yaw) * R_z(pitch) so links align
        // end-to-end with zero Euler-order drift.
        let q_yaw = axis_angle_quat([0.0, 1.0, 0.0], yaw);
        let q_upper = mul_quat(
            q_yaw,
            axis_angle_quat(
                [0.0, 0.0, 1.0],
                shoulder_angle - std::f32::consts::FRAC_PI_2,
            ),
        );
        let q_fore = mul_quat(q_yaw, axis_angle_quat([0.0, 0.0, 1.0], fore_angle));

        for (body_idx, name) in &self.urdf_links {
            let Some(body) = self.world.state.rigid_bodies.get_mut(*body_idx) else {
                continue;
            };
            body.v = [0.0; 3];
            body.omega = [0.0; 3];
            body.wake();
            match name.as_str() {
                "upper_arm" => {
                    body.x = upper_center;
                    body.q = q_upper;
                }
                "forearm" => {
                    body.x = fore_center;
                    body.q = q_fore;
                }
                "gripper" => {
                    body.x = wrist_pos;
                    body.q = q_fore;
                }
                _ => {}
            }
        }
    }

    fn apply_stick_figure_muscles(&mut self) {
        let t = self.sim_time;
        for rig in &self.stick_figures {
            let mut arm_act = rig.muscle_arm;
            let mut leg_act = rig.muscle_leg;
            let mut stiff = rig.stiffness;
            if let Some(NodeKind::StickFigure {
                muscle_arm,
                muscle_leg,
                stiffness,
            }) = self.doc.node(rig.node_id).map(|n| &n.kind)
            {
                arm_act = *muscle_arm;
                leg_act = *muscle_leg;
                stiff = *stiffness;
            }
            let bp = rig.base_pos;
            let flex_amp = (stiff / 42.0).clamp(0.4, 1.8);
            let arm_angle = arm_act * 65.0 * flex_amp + (t * 2.4).sin() * 14.0 * arm_act.abs();
            let leg_angle = leg_act * 38.0 * flex_amp + (t * 2.0).cos() * 10.0 * leg_act.abs();
            let squat = (leg_act.max(0.0) * 0.16).clamp(0.0, 0.22);
            let hip = [bp[0], bp[1] - 0.12 - squat, bp[2]];

            let place = |world: &mut PhysicsWorld, idx: usize, pos: [f32; 3], rot: [f32; 3]| {
                if let Some(b) = world.state.rigid_bodies.get_mut(idx) {
                    b.x = pos;
                    b.q = euler_deg_to_quat(rot);
                    b.v = [0.0; 3];
                    b.omega = [0.0; 3];
                }
            };
            place(&mut self.world, rig.pelvis, hip, [0.0, 0.0, 0.0]);
            place(
                &mut self.world,
                rig.torso,
                [hip[0], hip[1] + 0.36, hip[2]],
                [0.0, 0.0, 0.0],
            );
            place(
                &mut self.world,
                rig.head,
                [hip[0], hip[1] + 0.88, hip[2]],
                [0.0, 0.0, 0.0],
            );
            let la_rad = (28.0 + arm_angle).to_radians();
            place(
                &mut self.world,
                rig.left_arm,
                [
                    hip[0] - 0.18 - la_rad.sin() * 0.25,
                    hip[1] + 0.56 - la_rad.cos() * 0.25,
                    hip[2],
                ],
                [0.0, 0.0, -(28.0 + arm_angle)],
            );
            place(
                &mut self.world,
                rig.right_arm,
                [
                    hip[0] + 0.18 + la_rad.sin() * 0.25,
                    hip[1] + 0.56 - la_rad.cos() * 0.25,
                    hip[2],
                ],
                [0.0, 0.0, 28.0 + arm_angle],
            );
            let ll_rad = (12.0 + leg_angle).to_radians();
            place(
                &mut self.world,
                rig.left_leg,
                [
                    hip[0] - 0.14 - ll_rad.sin() * 0.30,
                    hip[1] - ll_rad.cos() * 0.36,
                    hip[2],
                ],
                [0.0, 0.0, -(12.0 + leg_angle)],
            );
            place(
                &mut self.world,
                rig.right_leg,
                [
                    hip[0] + 0.14 + ll_rad.sin() * 0.30,
                    hip[1] - ll_rad.cos() * 0.36,
                    hip[2],
                ],
                [0.0, 0.0, 12.0 + leg_angle],
            );
        }
    }

    /// Starts dragging the nearest dynamic rigid body in the 2D XY plane. Returns the grabbed
    /// node id, or `0` if nothing was within reach.
    pub fn begin_drag_2d(&mut self, x: f32, y: f32) -> u32 {
        let mut best: Option<(u32, usize, f32)> = None;
        for &(node_id, body_idx) in &self.bindings {
            let Some(body) = self.world.state.rigid_bodies.get(body_idx) else {
                continue;
            };
            if body.inv_mass <= 0.0 {
                continue;
            }
            let dist = (body.x[0] - x).hypot(body.x[1] - y);
            let reach = body.shape.bounding_radius().clamp(0.25, 1.4) + 0.35;
            if dist <= reach && best.is_none_or(|b| dist < b.2) {
                best = Some((node_id, body_idx, dist));
            }
        }
        if let Some((node_id, body_idx, _)) = best {
            let local = self.world.state.rigid_bodies[body_idx].to_local([x, y, 0.0]);
            self.world.state.rigid_bodies[body_idx].wake();
            self.drag_body = Some((node_id, body_idx));
            self.drag_local = local;
            self.drag_target = [x, y, 0.0];
            node_id
        } else {
            self.drag_body = None;
            0
        }
    }

    /// Updates the active 2D drag constraint target position.
    pub fn move_drag_2d(&mut self, x: f32, y: f32) {
        if self.drag_body.is_some() {
            self.drag_target = [x, y, 0.0];
        }
    }

    /// Releases the active 2D drag constraint.
    pub fn end_drag_2d(&mut self) {
        self.drag_body = None;
    }

    /// Returns the active drag tether endpoints `[ax, ay, az, tx, ty, tz]`, or empty when idle.
    #[must_use]
    pub fn packed_drag_segment(&self) -> Vec<f32> {
        let Some((_, body_idx)) = self.drag_body else {
            return Vec::new();
        };
        let Some(body) = self.world.state.rigid_bodies.get(body_idx) else {
            return Vec::new();
        };
        let anchor = transform_point(self.drag_local, body.q, body.x);
        vec![
            anchor[0],
            anchor[1],
            anchor[2],
            self.drag_target[0],
            self.drag_target[1],
            self.drag_target[2],
        ]
    }

    /// Replaces the URDF robot end-effector waypoint path.
    pub fn set_robot_waypoints(&mut self, waypoints: Vec<[f32; 3]>) {
        self.doc.robot_control.waypoints = waypoints;
        self.doc.robot_control.sanitize();
        self.robot_phase = 0.0;
    }

    /// Appends a world-space waypoint to the URDF robot path.
    pub fn append_robot_waypoint(&mut self, point: [f32; 3]) {
        self.doc.robot_control.waypoints.push(point);
        self.doc.robot_control.sanitize();
    }

    /// Clears all URDF robot path waypoints.
    pub fn clear_robot_waypoints(&mut self) {
        self.doc.robot_control.waypoints.clear();
        self.robot_phase = 0.0;
    }

    /// Returns flat `[x, y, z, ...]` coordinates of all URDF robot waypoints.
    #[must_use]
    pub fn packed_robot_path(&self) -> Vec<f32> {
        self.doc
            .robot_control
            .waypoints
            .iter()
            .copied()
            .flatten()
            .collect()
    }

    /// Converts a `VoxelCsg` node into a tetrahedralized `Mesh` node simulated as a soft body.
    ///
    /// # Errors
    /// Returns an error if the node is missing, is not a `VoxelCsg`, or tetrahedralization fails.
    pub fn convert_voxel_to_soft_tet(
        &mut self,
        id: u32,
        resolution: usize,
    ) -> Result<MeshStats, String> {
        let (op, shape_a, shape_b, smooth_passes, voxel_size) = {
            let node = self
                .doc
                .node(id)
                .ok_or_else(|| format!("node {id} not found"))?;
            let NodeKind::VoxelCsg {
                op,
                shape_a,
                shape_b,
                smooth_passes,
                voxel_size,
            } = &node.kind
            else {
                return Err("selected node is not a Voxel CSG solid".to_string());
            };
            (
                op.clone(),
                shape_a.clone(),
                shape_b.clone(),
                *smooth_passes as usize,
                *voxel_size,
            )
        };
        let (verts, tris) = voxel_csg_mesh(&op, &shape_a, &shape_b, smooth_passes, voxel_size);
        let res = resolution.clamp(3, 10);
        let (tet_vertices, tets, stats) = tetrahedralize_mesh(&verts, &tris, res)?;
        if let Some(node) = self.doc.node_mut(id) {
            node.kind = NodeKind::Mesh {
                vertices: verts,
                indices: tris,
                tet_vertices,
                tets,
                simulate_soft: true,
                young: 42_000.0,
                poisson: 0.32,
            };
            node.role = "soft-specimen".to_string();
        }
        self.doc.render.show_tets = true;
        self.rebuild_world();
        Ok(stats)
    }

    /// Computes live contact clusters (`algorithms::mechanics::manifolds::cluster_contacts`)
    /// and Union-Find simulation islands as JSON for viewport overlay visualization.
    #[must_use]
    pub fn debug_overlays_json(&self) -> String {
        let bodies = &self.world.state.rigid_bodies;
        let contacts = &self.world.integrator.rigid_contacts;

        let mut raw = Vec::with_capacity(contacts.len());
        for c in contacts {
            if let Some(ba) = bodies.get(c.body_a) {
                let p = ba.to_world(c.r_a);
                raw.push(RawContact {
                    pos: [p[0] as f64, p[1] as f64, p[2] as f64],
                    normal: [c.normal[0] as f64, c.normal[1] as f64, c.normal[2] as f64],
                    depth: c.depth.max(0.0) as f64,
                });
            }
        }
        let patches = cluster_contacts(&raw, 0.55, 30.0);
        let cluster_json: Vec<_> = patches
            .iter()
            .map(|p| {
                json!({
                    "centroid": p.centroid,
                    "normal": p.normal,
                    "tangent_u": p.tangent_u,
                    "tangent_v": p.tangent_v,
                    "extents": p.extents,
                    "count": p.member_indices.len(),
                    "max_depth": p.max_depth,
                })
            })
            .collect();

        // Union-Find simulation islands over dynamic rigid bodies only (never merge through static).
        let n = bodies.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |par: &mut [usize], mut x: usize| -> usize {
            while par[x] != x {
                par[x] = par[par[x]];
                x = par[x];
            }
            x
        };
        let unite = |par: &mut [usize], a: usize, b: usize| {
            if a >= n || b >= n || bodies[a].inv_mass <= 0.0 || bodies[b].inv_mass <= 0.0 {
                return;
            }
            let ra = find(par, a);
            let rb = find(par, b);
            if ra != rb {
                par[rb] = ra;
            }
        };
        for c in contacts {
            unite(&mut parent, c.body_a, c.body_b);
        }
        for j in &self.world.integrator.positional_constraints {
            unite(&mut parent, j.body_a, j.body_b);
        }
        for j in &self.world.integrator.revolute_constraints {
            unite(&mut parent, j.body_a, j.body_b);
        }

        let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
        for (idx, body) in bodies.iter().enumerate() {
            if body.inv_mass > 0.0 {
                let root = find(&mut parent, idx);
                groups.entry(root).or_default().push(idx);
            }
        }
        let palette = [
            "#6366f1", "#14b8a6", "#f59e0b", "#ec4899", "#06b6d4", "#8b5cf6", "#f97316",
        ];
        let mut island_json = Vec::new();
        for (island_id, (_, members)) in groups.into_iter().enumerate() {
            let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            let mut all_sleep = true;
            for &bi in &members {
                let b = &bodies[bi];
                all_sleep &= b.sleeping;
                let r = b.shape.bounding_radius().clamp(0.15, 2.5);
                for k in 0..3 {
                    lo[k] = lo[k].min(b.x[k] - r * 0.72);
                    hi[k] = hi[k].max(b.x[k] + r * 0.72);
                }
            }
            island_json.push(json!({
                "id": island_id + 1,
                "count": members.len(),
                "sleeping": all_sleep,
                "aabb_min": lo,
                "aabb_max": hi,
                "color": palette[island_id % palette.len()],
            }));
        }

        json!({
            "raw_contacts": raw.len(),
            "clusters": cluster_json,
            "islands": island_json,
        })
        .to_string()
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

        // 3. Slice intersecting soft/thin sheets and tetrahedralized bodies.
        let mut cut_soft_pieces = 0usize;
        let initial_soft = self.world.state.soft_bodies.len();
        for idx in 0..initial_soft {
            let color = self
                .soft_colors
                .get(idx)
                .copied()
                .unwrap_or([0.96, 0.45, 0.71]);
            let owner = self.soft_node_ids.get(idx).copied().flatten();
            if let Ok(pieces) = self.world.cut_soft_body(idx, n, offset)
                && pieces.len() > 1
            {
                cut_soft_pieces += pieces.len() - 1;
                for &piece_idx in &pieces {
                    if piece_idx >= self.soft_colors.len() {
                        self.soft_colors.resize(piece_idx + 1, color);
                        self.soft_node_ids.resize(piece_idx + 1, owner);
                    }
                    self.soft_colors[piece_idx] = color;
                    self.soft_node_ids[piece_idx] = owner;
                }
            }
        }

        let total = cut_soft_pieces + snapped_springs + snapped_joints;
        let message = if total == 0 {
            "Cut line missed soft bodies, springs, and rods.".to_string()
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

    /// Adds a new primitive or physics object to the scene and rebuilds physics.
    pub fn add_primitive(&mut self, kind_name: &str) -> u32 {
        let id = self.doc.next_id();
        let n = self.spawn_counter;
        self.spawn_counter += 1;
        let jitter = ((n % 5) as f32 - 2.0) * 0.6;
        let palette = [
            "#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38b2ac",
        ];
        let color = palette[(n as usize) % palette.len()].to_string();

        let (label, kind, pos, rot, dynamic, role, comment) = match kind_name {
            "sphere" => (
                format!("Sphere {n}"),
                NodeKind::Sphere { radius: 0.4 },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
                "rigid-sphere",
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
                "rigid-capsule",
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
                "rigid-cylinder",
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
                "ramp",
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
                "fluid-emitter",
                "Fluid particle block (water = 1000 kg/m^3).",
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
                "spring",
                "Cut across the coil to snap this spring.",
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
                "rod",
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
                "cuttable-sheet",
                "Thin deformable sheet; slice it with Cut.",
            ),
            "light" => (
                format!("Light {n}"),
                NodeKind::Light {
                    kind: "point".to_string(),
                    intensity: 1.6,
                    range: 16.0,
                },
                [jitter + 1.8, 3.6, 2.0],
                [0.0; 3],
                false,
                "light",
                "Placeable studio light affecting viewport and offline Mist render.",
            ),
            "camera" => (
                format!("Camera {n}"),
                NodeKind::Camera {
                    fov_deg: 45.0,
                    target: [0.0, 1.0, 0.0],
                    active: false,
                },
                [jitter + 3.2, 2.6, 4.8],
                [0.0; 3],
                false,
                "camera",
                "Placeable camera; select it and click Look Through Camera.",
            ),
            "stick-figure" => (
                format!("Stick Figure {n}"),
                NodeKind::StickFigure {
                    muscle_arm: 0.5,
                    muscle_leg: 0.2,
                    stiffness: 42.0,
                },
                [jitter, 1.35, 0.0],
                [0.0; 3],
                false,
                "stick-figure",
                "Articulated stick figure with arm and leg muscle activation sliders.",
            ),
            "voxel-csg" => (
                format!("Voxel CSG {n}"),
                NodeKind::VoxelCsg {
                    op: "subtract".to_string(),
                    shape_a: "box".to_string(),
                    shape_b: "sphere".to_string(),
                    smooth_passes: 0,
                    voxel_size: 0.09,
                },
                [jitter, 1.4, 0.0],
                [0.0; 3],
                true,
                "voxel-csg",
                "Boolean voxel solid; smooth it or click Convert to Soft Tet.",
            ),
            _ => (
                format!("Box {n}"),
                NodeKind::Box {
                    half: [0.42, 0.42, 0.42],
                },
                [jitter, 2.8, 0.0],
                [0.0; 3],
                true,
                "rigid-box",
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
        } else if kind_name == "light" {
            "#fde047".to_string()
        } else if kind_name == "camera" {
            "#22d3ee".to_string()
        } else {
            color
        };
        node.physics.dynamic = dynamic;
        node.physics.friction = self.doc.sim.global_friction;
        node.physics.restitution = self.doc.sim.global_restitution;
        node.role = role.to_string();
        node.comment = comment.to_string();
        self.doc.nodes.push(node);
        self.rebuild_world();
        id
    }

    /// Adds one of the built-in watertight models (`"torus"`, `"l-bracket"`, `"icosphere"`,
    /// `"cylinder"`, `"cube"`) as an editable mesh node.
    ///
    /// # Errors
    /// Returns an error if the model name is unknown.
    pub fn add_builtin_model(&mut self, name: &str) -> Result<u32, String> {
        let (vertices, indices) = builtin_model(name)?;
        let id = self.doc.next_id();
        let n = self.spawn_counter;
        self.spawn_counter += 1;
        let pretty = match name {
            "torus" => "Torus",
            "l-bracket" => "L-Bracket",
            "icosphere" => "Icosphere",
            "cylinder" => "Cylinder Mesh",
            "cube" => "Cube Mesh",
            _ => "Model",
        };
        let mut node = SceneNode::new(
            id,
            format!("{pretty} {n}"),
            NodeKind::Mesh {
                vertices,
                indices,
                tet_vertices: Vec::new(),
                tets: Vec::new(),
                simulate_soft: false,
                young: 28_000.0,
                poisson: 0.32,
            },
        );
        node.position = [((n % 5) as f32 - 2.0) * 0.45, 1.85, 0.0];
        node.color = "#8b5cf6".to_string();
        node.source = Some("builtin".to_string());
        node.role = "editable-mesh".to_string();
        node.tags = vec!["model".to_string(), name.to_string()];
        node.comment = "Open Model & Tet tab to smooth, scale, or tetrahedralize.".to_string();
        self.doc.nodes.push(node);
        self.rebuild_world();
        Ok(id)
    }

    /// Tetrahedralizes a mesh node in place using `geometry::TetMesh::tetrahedralize_surface`.
    ///
    /// # Errors
    /// Returns an error if the node is missing, is not a mesh, or produces no interior tets.
    pub fn tetrahedralize_node(
        &mut self,
        id: u32,
        resolution: usize,
        simulate_soft: bool,
    ) -> Result<MeshStats, String> {
        let node = self
            .doc
            .node_mut(id)
            .ok_or_else(|| format!("node {id} not found"))?;
        let NodeKind::Mesh {
            vertices,
            indices,
            tet_vertices,
            tets,
            simulate_soft: soft_flag,
            ..
        } = &mut node.kind
        else {
            return Err(
                "selected node is not a mesh; pick a mesh or add a built-in model".to_string(),
            );
        };
        let (tv, ts, stats) = tetrahedralize_mesh(vertices, indices, resolution)?;
        *tet_vertices = tv;
        *tets = ts;
        *soft_flag = simulate_soft;
        self.doc.render.show_tets = true;
        self.rebuild_world();
        Ok(stats)
    }

    /// Applies uniform Laplacian smoothing to a mesh node via `geometry::smooth_uniform`.
    ///
    /// # Errors
    /// Returns an error if the node is not a mesh or smoothing fails.
    pub fn smooth_node(
        &mut self,
        id: u32,
        iterations: usize,
        lambda: f32,
    ) -> Result<MeshStats, String> {
        let node = self
            .doc
            .node_mut(id)
            .ok_or_else(|| format!("node {id} not found"))?;
        let NodeKind::Mesh {
            vertices,
            indices,
            tet_vertices,
            tets,
            ..
        } = &mut node.kind
        else {
            return Err("selected node is not a mesh".to_string());
        };
        let (new_v, new_i) = smooth_mesh(vertices, indices, iterations, lambda)?;
        *vertices = new_v;
        *indices = new_i;
        let stats = mesh_stats(vertices, indices, tet_vertices, tets);
        self.rebuild_world();
        Ok(stats)
    }

    /// Uniformly scales a mesh node's vertices and optionally re-centers them at local origin.
    ///
    /// # Errors
    /// Returns an error if the node is not a mesh.
    pub fn scale_node_mesh(
        &mut self,
        id: u32,
        factor: f32,
        center_to_origin: bool,
    ) -> Result<MeshStats, String> {
        let node = self
            .doc
            .node_mut(id)
            .ok_or_else(|| format!("node {id} not found"))?;
        let NodeKind::Mesh {
            vertices,
            indices,
            tet_vertices,
            tets,
            ..
        } = &mut node.kind
        else {
            return Err("selected node is not a mesh".to_string());
        };
        transform_mesh(vertices, factor, center_to_origin);
        if !tet_vertices.is_empty() {
            transform_mesh(tet_vertices, factor, center_to_origin);
        }
        let stats = mesh_stats(vertices, indices, tet_vertices, tets);
        self.rebuild_world();
        Ok(stats)
    }

    /// Computes live mesh diagnostics for a mesh node, if present.
    #[must_use]
    pub fn node_mesh_stats(&self, id: u32) -> Option<MeshStats> {
        let NodeKind::Mesh {
            vertices,
            indices,
            tet_vertices,
            tets,
            ..
        } = &self.doc.node(id)?.kind
        else {
            return None;
        };
        Some(mesh_stats(vertices, indices, tet_vertices, tets))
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
                (NodeKind::Mesh { .. }, _) | (NodeKind::VoxelCsg { .. }, _) => (5.0, 0.0, 0.0, 0.0),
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

    /// Packs live deformed tetrahedral wireframe edges for soft bodies plus rigid tet meshes:
    /// `[ax, ay, az, bx, by, bz, ...]`.
    #[must_use]
    pub fn packed_tet_edges(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let particles = &self.world.state.particles;
        // 1. Live soft bodies (includes soft tet meshes & thin sheets).
        for body in &self.world.state.soft_bodies {
            let mut seen: HashSet<(usize, usize)> =
                HashSet::with_capacity(body.mesh.tets.len() * 3);
            const PAIRS: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
            for tet in &body.mesh.tets {
                for (a_i, b_i) in PAIRS {
                    let ga = body.global_index(tet[a_i]);
                    let gb = body.global_index(tet[b_i]);
                    let key = if ga < gb { (ga, gb) } else { (gb, ga) };
                    if seen.insert(key) {
                        let pa = particles[ga].x;
                        let pb = particles[gb].x;
                        out.extend_from_slice(&[pa[0], pa[1], pa[2], pb[0], pb[1], pb[2]]);
                    }
                }
            }
        }
        // 2. Rigid tetrahedralized meshes (transformed by live rigid body pose).
        for &(node_id, body_idx) in &self.bindings {
            let Some(node) = self.doc.node(node_id) else {
                continue;
            };
            let NodeKind::Mesh {
                tet_vertices,
                tets,
                simulate_soft: false,
                ..
            } = &node.kind
            else {
                continue;
            };
            if tet_vertices.is_empty() || tets.is_empty() {
                continue;
            }
            let Some(body) = self.world.state.rigid_bodies.get(body_idx) else {
                continue;
            };
            let world_verts: Vec<[f32; 3]> = tet_vertices
                .iter()
                .map(|&v| transform_point(v, body.q, body.x))
                .collect();
            out.extend_from_slice(&tet_wireframe_edges(&world_verts, tets));
        }
        out
    }

    /// Returns flat `[x, y, z, ...]` vertices for a mesh or voxel CSG node.
    #[must_use]
    pub fn mesh_vertices(&self, id: u32) -> Vec<f32> {
        if let Some((verts, _)) = self.voxel_meshes.get(&id) {
            return verts.iter().copied().flatten().collect();
        }
        let Some(NodeKind::Mesh { vertices, .. }) = self.doc.node(id).map(|n| &n.kind) else {
            return Vec::new();
        };
        vertices.iter().copied().flatten().collect()
    }

    /// Returns flat `[i0, i1, i2, ...]` triangle indices for a mesh or voxel CSG node.
    #[must_use]
    pub fn mesh_indices(&self, id: u32) -> Vec<u32> {
        if let Some((_, indices)) = self.voxel_meshes.get(&id) {
            return indices.iter().copied().flatten().collect();
        }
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
        let mut tet_count = self
            .world
            .state
            .soft_bodies
            .iter()
            .map(|b| b.mesh.tets.len())
            .sum::<usize>();
        for node in &self.doc.nodes {
            if let NodeKind::Mesh {
                tets,
                simulate_soft: false,
                ..
            } = &node.kind
            {
                tet_count += tets.len();
            }
        }
        SessionStats {
            time: self.sim_time,
            steps: self.step_count,
            node_count: self.doc.nodes.len(),
            body_count: self.world.state.rigid_bodies.len(),
            particle_count: self.world.state.particles.len(),
            soft_count: self.world.state.soft_bodies.len(),
            tet_count,
            joint_count: self.doc.joints.len() + self.world.integrator.positional_constraints.len(),
            energy,
            solver: self.doc.sim.solver.clone(),
            mode: self.doc.mode.clone(),
        }
    }
}

fn axis_angle_quat(axis: [f32; 3], angle: f32) -> [f32; 4] {
    let (s, c) = (angle * 0.5).sin_cos();
    [c, axis[0] * s, axis[1] * s, axis[2] * s]
}

fn mul_quat(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

fn transform_point(v: [f32; 3], q: [f32; 4], t: [f32; 3]) -> [f32; 3] {
    let [w, x, y, z] = q;
    let ix = w * v[0] + y * v[2] - z * v[1];
    let iy = w * v[1] + z * v[0] - x * v[2];
    let iz = w * v[2] + x * v[1] - y * v[0];
    let iw = -x * v[0] - y * v[1] - z * v[2];
    [
        ix * w + iw * -x + iy * -z - iz * -y + t[0],
        iy * w + iw * -y + iz * -x - ix * -z + t[1],
        iz * w + iw * -z + ix * -y - iy * -x + t[2],
    ]
}

fn estimate_vertex_radius(verts: &[[f32; 3]], tets: &[[u32; 4]]) -> f32 {
    if let Some(first) = tets.first() {
        let a = verts[first[0] as usize];
        let b = verts[first[1] as usize];
        let dist = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        return dist * 0.38;
    }
    0.05
}

fn apply_sim_settings(world: &mut PhysicsWorld, sim: &SimSettings) {
    let (solver, bilateral, post_stab, cg_iter, gamma) = match sim.solver.as_str() {
        "pbd" => (SolverKind::Xpbd, RigidBilateralSolver::Pgs, false, 50, 0.3),
        "xpbd" => (SolverKind::Xpbd, RigidBilateralSolver::Pgs, true, 50, 0.3),
        "avbd" => (SolverKind::Avbd, RigidBilateralSolver::Pgs, true, 50, 0.3),
        "cg" => (
            SolverKind::SoftStep,
            RigidBilateralSolver::ConjugateGradient,
            true,
            60,
            0.35,
        ),
        "cr" => (
            SolverKind::SoftStep,
            RigidBilateralSolver::ConjugateGradient,
            true,
            80,
            0.45,
        ),
        _ => (
            SolverKind::SoftStep,
            RigidBilateralSolver::Pgs,
            true,
            50,
            0.3,
        ),
    };
    let soft_solver = SoftSolverKind::from_name(&sim.soft_solver).unwrap_or(SoftSolverKind::Vbd);
    let cfg = &mut world.state.config;
    *cfg = cfg.clone().with_solver(solver);
    cfg.soft_solver = soft_solver;
    cfg.rigid_bilateral_solver = bilateral;
    cfg.cg_max_iter = cg_iter;
    cfg.constraint_gamma = gamma;
    cfg.post_stabilize = post_stab;
    cfg.dt = sim.dt;
    cfg.substeps = if sim.solver == "pbd" {
        sim.substeps.max(10)
    } else {
        sim.substeps
    };
    cfg.solver_iterations = sim.iterations;
    cfg.gravity = sim.gravity;
    cfg.contact_friction = sim.global_friction;
    cfg.contact_restitution = sim.global_restitution;
    cfg.contact_rolling_friction = sim.rolling_friction;
    cfg.damping = sim.damping;
    cfg.sleep_threshold = if sim.sleeping { 0.05 } else { 0.0 };
    cfg.dim2 = sim.dim2;
    for soft in &mut world.state.soft_bodies {
        soft.self_collision = sim.self_collision;
    }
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
