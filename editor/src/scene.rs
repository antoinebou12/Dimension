//! Serializable scene document for the Dimension editor.
//!
//! Designed to round-trip cleanly through compact JSON so an entire scene (hierarchy, colors,
//! physics parameters, solver choice, and render settings) can be shared in a URL GET parameter.

use serde::{Deserialize, Serialize};

/// Current scene schema version.
pub const SCHEMA_VERSION: u32 = 2;

/// Complete editable scene document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneDoc {
    /// Self-describing schema identifier for software and future AI agents.
    #[serde(default = "default_schema")]
    pub schema: String,
    /// Schema version.
    #[serde(default = "default_version")]
    pub v: u32,
    /// Human-readable scene title.
    #[serde(default = "default_scene_name")]
    pub name: String,
    /// Descriptive summary explaining what the scene demonstrates.
    #[serde(default)]
    pub description: String,
    /// Searchable tags describing algorithms and objects in this scene.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Project mode: `"3d"` (default) or `"2d"` (XY plane orthographic simulation).
    #[serde(default = "default_mode")]
    pub mode: String,
    /// Global simulation settings.
    #[serde(default)]
    pub sim: SimSettings,
    /// Global rendering settings.
    #[serde(default)]
    pub render: RenderSettings,
    /// Scene hierarchy nodes (flat list linked by `parent`).
    #[serde(default)]
    pub nodes: Vec<SceneNode>,
    /// Joints connecting pairs of nodes.
    #[serde(default)]
    pub joints: Vec<SceneJoint>,
    /// Stiff PD and waypoint path controls for articulated URDF robots.
    #[serde(default)]
    pub robot_control: RobotControl,
}

/// Stiff PD and kinematic waypoint-path controls for URDF robots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RobotControl {
    /// Keep URDF links upright and stiff using PD torque/pose stabilization.
    #[serde(default = "default_true")]
    pub stiff_pd: bool,
    /// Proportional stiffness gain.
    #[serde(default = "default_robot_kp")]
    pub kp: f32,
    /// Derivative damping gain.
    #[serde(default = "default_robot_kd")]
    pub kd: f32,
    /// Continuously move end-effector along `waypoints` when present.
    #[serde(default = "default_true")]
    pub kinematic_path: bool,
    /// Traversal speed along the waypoint path (segments/s).
    #[serde(default = "default_path_speed")]
    pub path_speed: f32,
    /// World-space target waypoints for the robot arm end-effector.
    #[serde(default)]
    pub waypoints: Vec<[f32; 3]>,
}

fn default_robot_kp() -> f32 {
    48.0
}
fn default_robot_kd() -> f32 {
    10.0
}
fn default_path_speed() -> f32 {
    0.65
}

impl Default for RobotControl {
    fn default() -> Self {
        Self {
            stiff_pd: true,
            kp: default_robot_kp(),
            kd: default_robot_kd(),
            kinematic_path: true,
            path_speed: default_path_speed(),
            waypoints: Vec::new(),
        }
    }
}

impl RobotControl {
    /// Clamps robot controller parameters into safe finite ranges.
    pub fn sanitize(&mut self) {
        self.kp = sanitize_unit_range(self.kp, 2.0, 200.0, 48.0);
        self.kd = sanitize_unit_range(self.kd, 0.5, 60.0, 10.0);
        self.path_speed = sanitize_unit_range(self.path_speed, 0.05, 4.0, 0.65);
        for wp in &mut self.waypoints {
            for c in wp {
                if !c.is_finite() {
                    *c = 0.0;
                }
                *c = c.clamp(-6.0, 6.0);
            }
        }
    }
}

fn default_schema() -> String {
    "dimension.studio.scene/v2".to_string()
}

fn default_mode() -> String {
    "3d".to_string()
}

fn default_version() -> u32 {
    SCHEMA_VERSION
}

fn default_scene_name() -> String {
    "Untitled Scene".to_string()
}

impl Default for SceneDoc {
    fn default() -> Self {
        Self {
            schema: default_schema(),
            v: SCHEMA_VERSION,
            name: default_scene_name(),
            description: String::new(),
            tags: Vec::new(),
            mode: default_mode(),
            sim: SimSettings::default(),
            render: RenderSettings::default(),
            nodes: Vec::new(),
            joints: Vec::new(),
            robot_control: RobotControl::default(),
        }
    }
}

impl SceneDoc {
    /// Allocates the next unused node identifier.
    #[must_use]
    pub fn next_id(&self) -> u32 {
        self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1
    }

    /// Looks up a node by id.
    #[must_use]
    pub fn node(&self, id: u32) -> Option<&SceneNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Looks up a mutable node by id.
    pub fn node_mut(&mut self, id: u32) -> Option<&mut SceneNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// Serializes the document to compact JSON suitable for share links.
    ///
    /// # Errors
    /// Returns an error if serialization fails.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("failed to encode scene: {e}"))
    }

    /// Serializes the document to readable indented JSON for `.dimension.json` export files.
    ///
    /// # Errors
    /// Returns an error if serialization fails.
    pub fn to_pretty_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("failed to encode scene: {e}"))
    }

    /// Parses and sanitizes a scene document from JSON.
    ///
    /// # Errors
    /// Returns an error if the JSON is malformed or does not match the schema.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut doc: Self =
            serde_json::from_str(text).map_err(|e| format!("failed to decode scene: {e}"))?;
        doc.sanitize();
        Ok(doc)
    }

    /// Clamps numeric fields into safe ranges so imported or edited URLs cannot destabilize the solver.
    pub fn sanitize(&mut self) {
        self.schema = default_schema();
        self.v = SCHEMA_VERSION;
        if self.mode != "2d" {
            self.mode = "3d".to_string();
        }
        self.sim.sanitize();
        self.render.sanitize();
        self.robot_control.sanitize();
        for node in &mut self.nodes {
            node.sanitize();
        }
    }
}

/// Global physics simulation settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SimSettings {
    /// Rigid-body solver: `"soft-step"`, `"pbd"`, `"xpbd"`, `"avbd"`, `"cg"`, or `"cr"`.
    #[serde(default = "default_solver")]
    pub solver: String,
    /// Soft-body solver: `"vbd"`, `"xpbd"`, or `"neural"`.
    #[serde(default = "default_soft_solver")]
    pub soft_solver: String,
    /// Gravity vector in m/s².
    #[serde(default = "default_gravity")]
    pub gravity: [f32; 3],
    /// Fixed step size in seconds.
    #[serde(default = "default_dt")]
    pub dt: f32,
    /// Number of substeps per step.
    #[serde(default = "default_substeps")]
    pub substeps: u32,
    /// Solver iterations per substep.
    #[serde(default = "default_iterations")]
    pub iterations: u32,
    /// Default Coulomb friction coefficient.
    #[serde(default = "default_friction")]
    pub global_friction: f32,
    /// Default restitution coefficient.
    #[serde(default = "default_restitution")]
    pub global_restitution: f32,
    /// Rolling friction coefficient for spheres and capsules.
    #[serde(default = "default_rolling_friction")]
    pub rolling_friction: f32,
    /// Linear and angular velocity damping per second.
    #[serde(default = "default_damping")]
    pub damping: f32,
    /// Whether resting bodies may fall asleep.
    #[serde(default = "default_true")]
    pub sleeping: bool,
    /// Whether motion is constrained to the XY plane.
    #[serde(default)]
    pub dim2: bool,
    /// Enable self-collision on deformable soft bodies.
    #[serde(default)]
    pub self_collision: bool,
    /// Enable directional asymmetric friction globally across dynamic bodies.
    #[serde(default)]
    pub asymmetric_friction: bool,
    /// Friction coefficient when sliding forward (`vx >= 0`).
    #[serde(default = "default_mu_forward")]
    pub mu_forward: f32,
    /// Friction coefficient when sliding backward (`vx < 0`).
    #[serde(default = "default_mu_backward")]
    pub mu_backward: f32,
}

fn default_mu_forward() -> f32 {
    0.15
}
fn default_mu_backward() -> f32 {
    0.85
}

fn default_solver() -> String {
    "soft-step".to_string()
}
fn default_soft_solver() -> String {
    "vbd".to_string()
}
fn default_gravity() -> [f32; 3] {
    [0.0, -9.81, 0.0]
}
fn default_dt() -> f32 {
    1.0 / 60.0
}
fn default_substeps() -> u32 {
    4
}
fn default_iterations() -> u32 {
    4
}
fn default_friction() -> f32 {
    0.45
}
fn default_restitution() -> f32 {
    0.15
}
fn default_rolling_friction() -> f32 {
    0.02
}
fn default_damping() -> f32 {
    0.01
}
fn default_true() -> bool {
    true
}

impl Default for SimSettings {
    fn default() -> Self {
        Self {
            solver: default_solver(),
            soft_solver: default_soft_solver(),
            gravity: default_gravity(),
            dt: default_dt(),
            substeps: default_substeps(),
            iterations: default_iterations(),
            global_friction: default_friction(),
            global_restitution: default_restitution(),
            rolling_friction: default_rolling_friction(),
            damping: default_damping(),
            sleeping: true,
            dim2: false,
            self_collision: false,
            asymmetric_friction: false,
            mu_forward: default_mu_forward(),
            mu_backward: default_mu_backward(),
        }
    }
}

impl SimSettings {
    /// Clamps simulation settings into valid finite ranges.
    pub fn sanitize(&mut self) {
        if !matches!(
            self.solver.as_str(),
            "soft-step" | "pbd" | "xpbd" | "avbd" | "cg" | "cr"
        ) {
            self.solver = default_solver();
        }
        if !matches!(self.soft_solver.as_str(), "vbd" | "xpbd" | "neural") {
            self.soft_solver = default_soft_solver();
        }
        for c in &mut self.gravity {
            if !c.is_finite() {
                *c = 0.0;
            }
            *c = c.clamp(-40.0, 40.0);
        }
        self.dt = if self.dt.is_finite() {
            self.dt.clamp(1.0 / 240.0, 1.0 / 20.0)
        } else {
            default_dt()
        };
        self.substeps = self.substeps.clamp(1, 24);
        self.iterations = self.iterations.clamp(1, 32);
        self.global_friction = sanitize_unit_range(self.global_friction, 0.0, 2.0, 0.45);
        self.global_restitution = sanitize_unit_range(self.global_restitution, 0.0, 1.0, 0.15);
        self.rolling_friction = sanitize_unit_range(self.rolling_friction, 0.0, 1.0, 0.02);
        self.damping = sanitize_unit_range(self.damping, 0.0, 1.0, 0.01);
        self.mu_forward = sanitize_unit_range(self.mu_forward, 0.0, 2.0, 0.15);
        self.mu_backward = sanitize_unit_range(self.mu_backward, 0.0, 2.0, 0.85);
    }
}

/// Global rendering and shading settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderSettings {
    /// Shading mode: `"shaded"`, `"flat"`, `"wireframe"`, `"normals"`, `"contacts"`, or `"tet-wireframe"`.
    #[serde(default = "default_render_algo")]
    pub algorithm: String,
    /// Show the ground reference grid.
    #[serde(default = "default_true")]
    pub show_grid: bool,
    /// Show world XYZ axes.
    #[serde(default = "default_true")]
    pub show_axes: bool,
    /// Project soft shadows onto the ground plane.
    #[serde(default = "default_true")]
    pub show_shadows: bool,
    /// Draw linear velocity arrows on dynamic bodies.
    #[serde(default)]
    pub show_velocities: bool,
    /// Draw interior tetrahedral wireframe edges over tetrahedralized meshes.
    #[serde(default)]
    pub show_tets: bool,
    /// Directional light azimuth angle in degrees.
    #[serde(default = "default_azimuth")]
    pub light_azimuth_deg: f32,
    /// Directional light elevation angle in degrees.
    #[serde(default = "default_elevation")]
    pub light_elevation_deg: f32,
    /// Ambient light strength in `[0, 1]`.
    #[serde(default = "default_ambient")]
    pub ambient: f32,
    /// Viewport background tint hex color.
    #[serde(default = "default_background")]
    pub background: String,
    /// Preferred real-time rendering backend (`"auto"`, `"webgpu"`, or `"webgl2"`).
    #[serde(default = "default_backend")]
    pub backend: String,
    /// Overlay oriented contact-cluster patches computed from live contacts.
    #[serde(default)]
    pub show_contact_clusters: bool,
    /// Overlay Union-Find simulation island bounding hulls.
    #[serde(default)]
    pub show_islands: bool,
    /// Show gizmos for placeable scene lights.
    #[serde(default = "default_true")]
    pub show_lights: bool,
    /// Show frustum gizmos for placeable scene cameras.
    #[serde(default = "default_true")]
    pub show_cameras: bool,
    /// Exponential atmospheric mist density used in offline Mist rendering.
    #[serde(default = "default_mist_density")]
    pub mist_density: f32,
    /// Global procedural bump-map strength multiplier.
    #[serde(default = "default_bump_strength")]
    pub bump_strength: f32,
}

fn default_backend() -> String {
    "auto".to_string()
}
fn default_mist_density() -> f32 {
    0.024
}
fn default_bump_strength() -> f32 {
    0.45
}

fn default_render_algo() -> String {
    "shaded".to_string()
}
fn default_azimuth() -> f32 {
    42.0
}
fn default_elevation() -> f32 {
    56.0
}
fn default_ambient() -> f32 {
    0.34
}
fn default_background() -> String {
    "#eef3f9".to_string()
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            algorithm: default_render_algo(),
            show_grid: true,
            show_axes: true,
            show_shadows: true,
            show_velocities: false,
            show_tets: false,
            light_azimuth_deg: default_azimuth(),
            light_elevation_deg: default_elevation(),
            ambient: default_ambient(),
            background: default_background(),
            backend: default_backend(),
            show_contact_clusters: false,
            show_islands: false,
            show_lights: true,
            show_cameras: true,
            mist_density: default_mist_density(),
            bump_strength: default_bump_strength(),
        }
    }
}

impl RenderSettings {
    /// Clamps rendering parameters into valid ranges.
    pub fn sanitize(&mut self) {
        if !matches!(
            self.algorithm.as_str(),
            "shaded" | "flat" | "wireframe" | "normals" | "contacts" | "tet-wireframe"
        ) {
            self.algorithm = default_render_algo();
        }
        self.light_azimuth_deg = sanitize_unit_range(self.light_azimuth_deg, -180.0, 180.0, 42.0);
        self.light_elevation_deg = sanitize_unit_range(self.light_elevation_deg, 5.0, 88.0, 56.0);
        self.ambient = sanitize_unit_range(self.ambient, 0.0, 1.0, 0.34);
        if !is_hex_color(&self.background) {
            self.background = default_background();
        }
        if !matches!(self.backend.as_str(), "auto" | "webgpu" | "webgl2") {
            self.backend = default_backend();
        }
        self.mist_density = sanitize_unit_range(self.mist_density, 0.0, 0.4, 0.045);
        self.bump_strength = sanitize_unit_range(self.bump_strength, 0.0, 1.5, 0.45);
    }
}

/// Geometry kind of a scene node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum NodeKind {
    /// Transform-only group node (used for URDF robots and USD Xforms).
    Group,
    /// Infinite horizontal ground plane at `y`.
    Ground {
        /// Plane height along Y.
        y: f32,
    },
    /// Oriented box with half-extents.
    Box {
        /// Half-size along local X, Y, and Z.
        half: [f32; 3],
    },
    /// Sphere with radius.
    Sphere {
        /// Sphere radius in meters.
        radius: f32,
    },
    /// Upright capsule aligned to local Y.
    Capsule {
        /// Cap radius in meters.
        radius: f32,
        /// Half-height of the cylindrical shaft in meters.
        half_height: f32,
    },
    /// Upright cylinder aligned to local Y.
    Cylinder {
        /// Cylinder radius in meters.
        radius: f32,
        /// Total length along Y in meters.
        length: f32,
    },
    /// Imported or built-in editable triangle mesh with optional tetrahedralization.
    Mesh {
        /// Vertex positions in local space.
        vertices: Vec<[f32; 3]>,
        /// Triangle index triplets.
        indices: Vec<[u32; 3]>,
        /// Tetrahedralized interior vertex positions in local space.
        #[serde(default)]
        tet_vertices: Vec<[f32; 3]>,
        /// Tetrahedron vertex index quadruplets.
        #[serde(default)]
        tets: Vec<[u32; 4]>,
        /// When true and `tets` is non-empty, simulate as a deformable FEM soft body.
        #[serde(default)]
        simulate_soft: bool,
        /// Young's modulus stiffness in Pa for soft-body tetrahedral mode.
        #[serde(default = "default_mesh_young")]
        young: f32,
        /// Poisson ratio in `[0, 0.48]` for soft-body tetrahedral mode.
        #[serde(default = "default_mesh_poisson")]
        poisson: f32,
    },
    /// Particle fluid block (`PhysicsWorld::add_fluid_box`).
    Water {
        /// Number of particles along X, Y, and Z.
        count: [u32; 3],
        /// Spacing between particles in meters.
        spacing: f32,
        /// Liquid density in kg/m³ (water is 1000).
        density: f32,
    },
    /// Suspended anchor + bob connected by a damped Hookean spring (cuttable).
    Spring {
        /// Rest length in meters.
        rest_length: f32,
        /// Spring stiffness in N/m.
        stiffness: f32,
        /// Velocity damping.
        damping: f32,
        /// Radius of the suspended mass sphere.
        bob_radius: f32,
    },
    /// Articulated chain of capsules linked by ball joints (cuttable).
    Rod {
        /// Number of rigid segments.
        segments: u32,
        /// Total length in meters.
        length: f32,
        /// Segment radius in meters.
        radius: f32,
    },
    /// Thin deformable soft sheet backed by a tetrahedral mesh (cuttable with `cut_soft_body`).
    Thin {
        /// Cells along X.
        cols: u32,
        /// Cells along Y.
        rows: u32,
        /// Cell edge length in meters.
        spacing: f32,
        /// Young's modulus stiffness in Pa.
        young: f32,
    },
    /// Placeable studio light used by WebGL2/WebGPU shading and the offline Mist renderer.
    Light {
        /// Light type: `"point"`, `"directional"`, or `"spot"`.
        kind: String,
        /// Radiant intensity multiplier.
        intensity: f32,
        /// Effective attenuation range in meters.
        range: f32,
    },
    /// Placeable switchable camera with a visible frustum gizmo.
    Camera {
        /// Vertical field of view in degrees.
        fov_deg: f32,
        /// Look-at target in world coordinates.
        target: [f32; 3],
        /// Whether this camera is marked active.
        #[serde(default)]
        active: bool,
    },
    /// Articulated stick figure driven by arm and leg muscle activations.
    StickFigure {
        /// Arm muscle activation in `[-1, 1]`.
        muscle_arm: f32,
        /// Leg muscle activation in `[-1, 1]`.
        muscle_leg: f32,
        /// Joint PD stiffness factor.
        stiffness: f32,
    },
    /// Fast voxel CSG boolean solid (`algorithms::shapes::fast_voxels`) convertible to soft tet.
    VoxelCsg {
        /// Boolean op: `"union"`, `"subtract"`, or `"intersect"`.
        op: String,
        /// Primary shape: `"sphere"`, `"box"`, `"cylinder"`, or `"torus"`.
        shape_a: String,
        /// Secondary shape: `"sphere"`, `"box"`, `"cylinder"`, or `"torus"`.
        shape_b: String,
        /// Number of 3x3x3 density smoothing passes.
        smooth_passes: u32,
        /// World-space voxel edge length in meters.
        voxel_size: f32,
    },
}

/// Per-body physics material and initial motion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyPhysics {
    /// Dynamic bodies move under gravity and contacts; static bodies stay pinned.
    #[serde(default = "default_true")]
    pub dynamic: bool,
    /// Mass in kilograms (ignored for static bodies).
    #[serde(default = "default_mass")]
    pub mass: f32,
    /// Local Coulomb friction coefficient.
    #[serde(default = "default_friction")]
    pub friction: f32,
    /// Local restitution (bounciness) in `[0, 1]`.
    #[serde(default = "default_restitution")]
    pub restitution: f32,
    /// Initial linear velocity in m/s.
    #[serde(default)]
    pub velocity: [f32; 3],
    /// Enable directional asymmetric friction for this body.
    #[serde(default)]
    pub asymmetric_friction: bool,
    /// Friction when sliding forward (`vx >= 0`).
    #[serde(default = "default_mu_forward")]
    pub mu_forward: f32,
    /// Friction when sliding backward (`vx < 0`).
    #[serde(default = "default_mu_backward")]
    pub mu_backward: f32,
}

fn default_mass() -> f32 {
    1.0
}
fn default_mesh_young() -> f32 {
    28_000.0
}
fn default_mesh_poisson() -> f32 {
    0.32
}

impl Default for BodyPhysics {
    fn default() -> Self {
        Self {
            dynamic: true,
            mass: 1.0,
            friction: 0.45,
            restitution: 0.15,
            velocity: [0.0; 3],
            asymmetric_friction: false,
            mu_forward: default_mu_forward(),
            mu_backward: default_mu_backward(),
        }
    }
}

/// Single node in the scene tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneNode {
    /// Unique identifier within the document.
    pub id: u32,
    /// Optional parent node id (`None` means child of world root).
    #[serde(default)]
    pub parent: Option<u32>,
    /// Display name shown in the hierarchy tree.
    pub name: String,
    /// Visibility and simulation participation toggle.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Shape or group kind.
    pub kind: NodeKind,
    /// Local or world position in meters (editor stores world placement for simulated bodies).
    #[serde(default)]
    pub position: [f32; 3],
    /// Euler XYZ rotation in degrees.
    #[serde(default)]
    pub rotation_deg: [f32; 3],
    /// Non-uniform scale factor.
    #[serde(default = "default_scale")]
    pub scale: [f32; 3],
    /// Hex color string (`#rrggbb`).
    #[serde(default = "default_color")]
    pub color: String,
    /// Surface roughness in `[0, 1]`.
    #[serde(default = "default_roughness")]
    pub roughness: f32,
    /// Metallic sheen in `[0, 1]`.
    #[serde(default)]
    pub metallic: f32,
    /// Procedural material texture: `"none"`, `"checker"`, `"wood"`, `"brick"`, `"noise"`, or `"grid"`.
    #[serde(default = "default_texture")]
    pub texture: String,
    /// Per-node bump-map normal perturbation scale in `[0, 1.5]`.
    #[serde(default = "default_bump_scale")]
    pub bump_scale: f32,
    /// Physics material properties.
    #[serde(default)]
    pub physics: BodyPhysics,
    /// Optional import source label (`"urdf"`, `"usda"`, `"obj"`, `"stl"`, `"builtin"`).
    #[serde(default)]
    pub source: Option<String>,
    /// Semantic role descriptor for software and future AI agents (e.g. `"ramp"`, `"soft-specimen"`).
    #[serde(default)]
    pub role: String,
    /// Searchable tags describing this node.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Friendly user note/comment attached to this object.
    #[serde(default)]
    pub comment: String,
}

fn default_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn default_color() -> String {
    "#5b8def".to_string()
}
fn default_roughness() -> f32 {
    0.55
}
fn default_texture() -> String {
    "noise".to_string()
}
fn default_bump_scale() -> f32 {
    0.35
}

impl SceneNode {
    /// Creates a new visible node with sensible defaults.
    #[must_use]
    pub fn new(id: u32, name: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            id,
            parent: None,
            name: name.into(),
            visible: true,
            kind,
            position: [0.0; 3],
            rotation_deg: [0.0; 3],
            scale: [1.0; 3],
            color: default_color(),
            roughness: default_roughness(),
            metallic: 0.0,
            texture: default_texture(),
            bump_scale: default_bump_scale(),
            physics: BodyPhysics::default(),
            source: None,
            role: String::new(),
            tags: Vec::new(),
            comment: String::new(),
        }
    }

    /// Clamps numeric fields and colors into safe ranges.
    pub fn sanitize(&mut self) {
        for c in &mut self.position {
            if !c.is_finite() {
                *c = 0.0;
            }
        }
        for c in &mut self.rotation_deg {
            if !c.is_finite() {
                *c = 0.0;
            }
        }
        for c in &mut self.scale {
            *c = if c.is_finite() {
                c.clamp(0.05, 25.0)
            } else {
                1.0
            };
        }
        if !is_hex_color(&self.color) {
            self.color = default_color();
        }
        self.roughness = sanitize_unit_range(self.roughness, 0.0, 1.0, 0.55);
        self.metallic = sanitize_unit_range(self.metallic, 0.0, 1.0, 0.0);
        if !matches!(
            self.texture.as_str(),
            "none" | "checker" | "wood" | "brick" | "noise" | "grid"
        ) {
            self.texture = default_texture();
        }
        self.bump_scale = sanitize_unit_range(self.bump_scale, 0.0, 1.5, 0.35);
        self.physics.mass = sanitize_unit_range(self.physics.mass, 0.01, 500.0, 1.0);
        self.physics.friction = sanitize_unit_range(self.physics.friction, 0.0, 2.0, 0.45);
        self.physics.restitution = sanitize_unit_range(self.physics.restitution, 0.0, 1.0, 0.15);
        self.physics.mu_forward = sanitize_unit_range(self.physics.mu_forward, 0.0, 2.0, 0.15);
        self.physics.mu_backward = sanitize_unit_range(self.physics.mu_backward, 0.0, 2.0, 0.85);
        for c in &mut self.physics.velocity {
            if !c.is_finite() {
                *c = 0.0;
            }
            *c = c.clamp(-50.0, 50.0);
        }
        match &mut self.kind {
            NodeKind::Box { half } => {
                for c in half {
                    *c = sanitize_unit_range(*c, 0.02, 25.0, 0.5);
                }
            }
            NodeKind::Sphere { radius } => {
                *radius = sanitize_unit_range(*radius, 0.02, 15.0, 0.45);
            }
            NodeKind::Capsule {
                radius,
                half_height,
            } => {
                *radius = sanitize_unit_range(*radius, 0.02, 10.0, 0.3);
                *half_height = sanitize_unit_range(*half_height, 0.02, 15.0, 0.45);
            }
            NodeKind::Cylinder { radius, length } => {
                *radius = sanitize_unit_range(*radius, 0.02, 10.0, 0.35);
                *length = sanitize_unit_range(*length, 0.04, 20.0, 0.8);
            }
            NodeKind::Ground { y } => {
                if !y.is_finite() {
                    *y = 0.0;
                }
            }
            NodeKind::Group => {}
            NodeKind::Mesh { young, poisson, .. } => {
                *young = sanitize_unit_range(*young, 1_000.0, 500_000.0, 28_000.0);
                *poisson = sanitize_unit_range(*poisson, 0.0, 0.48, 0.32);
            }
            NodeKind::Water {
                count,
                spacing,
                density,
            } => {
                for c in count {
                    *c = (*c).clamp(1, 14);
                }
                *spacing = sanitize_unit_range(*spacing, 0.08, 0.45, 0.16);
                *density = sanitize_unit_range(*density, 100.0, 4000.0, 1000.0);
            }
            NodeKind::Spring {
                rest_length,
                stiffness,
                damping,
                bob_radius,
            } => {
                *rest_length = sanitize_unit_range(*rest_length, 0.3, 5.0, 1.4);
                *stiffness = sanitize_unit_range(*stiffness, 2.0, 400.0, 45.0);
                *damping = sanitize_unit_range(*damping, 0.0, 20.0, 1.2);
                *bob_radius = sanitize_unit_range(*bob_radius, 0.12, 1.0, 0.3);
            }
            NodeKind::Rod {
                segments,
                length,
                radius,
            } => {
                *segments = (*segments).clamp(2, 12);
                *length = sanitize_unit_range(*length, 0.6, 6.0, 2.4);
                *radius = sanitize_unit_range(*radius, 0.05, 0.4, 0.1);
            }
            NodeKind::Thin {
                cols,
                rows,
                spacing,
                young,
            } => {
                *cols = (*cols).clamp(2, 10);
                *rows = (*rows).clamp(2, 10);
                *spacing = sanitize_unit_range(*spacing, 0.12, 0.6, 0.28);
                *young = sanitize_unit_range(*young, 1_000.0, 200_000.0, 24_000.0);
            }
            NodeKind::Light {
                kind,
                intensity,
                range,
            } => {
                if !matches!(kind.as_str(), "point" | "directional" | "spot") {
                    *kind = "point".to_string();
                }
                *intensity = sanitize_unit_range(*intensity, 0.1, 8.0, 1.5);
                *range = sanitize_unit_range(*range, 1.0, 60.0, 14.0);
            }
            NodeKind::Camera {
                fov_deg, target, ..
            } => {
                *fov_deg = sanitize_unit_range(*fov_deg, 20.0, 95.0, 45.0);
                for c in target {
                    if !c.is_finite() {
                        *c = 0.0;
                    }
                    *c = c.clamp(-40.0, 40.0);
                }
            }
            NodeKind::StickFigure {
                muscle_arm,
                muscle_leg,
                stiffness,
            } => {
                *muscle_arm = sanitize_unit_range(*muscle_arm, -1.0, 1.0, 0.4);
                *muscle_leg = sanitize_unit_range(*muscle_leg, -1.0, 1.0, 0.2);
                *stiffness = sanitize_unit_range(*stiffness, 4.0, 120.0, 36.0);
            }
            NodeKind::VoxelCsg {
                op,
                shape_a,
                shape_b,
                smooth_passes,
                voxel_size,
            } => {
                if !matches!(op.as_str(), "union" | "subtract" | "intersect") {
                    *op = "subtract".to_string();
                }
                for sh in [shape_a, shape_b] {
                    if !matches!(sh.as_str(), "sphere" | "box" | "cylinder" | "torus") {
                        *sh = "sphere".to_string();
                    }
                }
                *smooth_passes = (*smooth_passes).min(4);
                *voxel_size = sanitize_unit_range(*voxel_size, 0.04, 0.22, 0.09);
            }
        }
    }
}

/// Joint linking two nodes in the physics world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneJoint {
    /// Display name.
    pub name: String,
    /// Joint kind: `"hinge"`, `"ball"`, `"weld"`, or `"fixed"`.
    pub kind: String,
    /// Parent node id.
    pub parent_id: u32,
    /// Child node id.
    pub child_id: u32,
    /// World-space anchor point.
    pub anchor: [f32; 3],
    /// World-space axis (used by hinges).
    #[serde(default = "default_axis")]
    pub axis: [f32; 3],
}

fn default_axis() -> [f32; 3] {
    [0.0, 0.0, 1.0]
}

/// Converts Euler XYZ angles (degrees) into a unit quaternion `[w, x, y, z]`.
#[must_use]
pub fn euler_deg_to_quat(deg: [f32; 3]) -> [f32; 4] {
    let (hx, hy, hz) = (
        deg[0].to_radians() * 0.5,
        deg[1].to_radians() * 0.5,
        deg[2].to_radians() * 0.5,
    );
    let (sx, cx) = hx.sin_cos();
    let (sy, cy) = hy.sin_cos();
    let (sz, cz) = hz.sin_cos();
    let w = cx * cy * cz + sx * sy * sz;
    let x = sx * cy * cz - cx * sy * sz;
    let y = cx * sy * cz + sx * cy * sz;
    let z = cx * cy * sz - sx * sy * cz;
    let len = (w * w + x * x + y * y + z * z).sqrt();
    if len > 1e-8 {
        [w / len, x / len, y / len, z / len]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    }
}

/// Converts a unit quaternion `[w, x, y, z]` into Euler XYZ angles (degrees).
#[must_use]
pub fn quat_to_euler_deg(q: [f32; 4]) -> [f32; 3] {
    let [w, x, y, z] = q;
    let sinr_cosp = 2.0 * (w * x + y * z);
    let cosr_cosp = 1.0 - 2.0 * (x * x + y * y);
    let rx = sinr_cosp.atan2(cosr_cosp);
    let sinp = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0);
    let ry = sinp.asin();
    let siny_cosp = 2.0 * (w * z + x * y);
    let cosy_cosp = 1.0 - 2.0 * (y * y + z * z);
    let rz = siny_cosp.atan2(cosy_cosp);
    [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()]
}

/// Converts a `#rrggbb` color string into normalized RGB floats in `[0, 1]`.
#[must_use]
pub fn hex_to_rgb(hex: &str) -> [f32; 3] {
    let clean = hex.trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
    }
    [0.36, 0.55, 0.94]
}

/// Formats normalized RGB floats in `[0, 1]` as a `#rrggbb` string.
#[must_use]
pub fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        to_u8(rgb[0]),
        to_u8(rgb[1]),
        to_u8(rgb[2])
    )
}

/// Returns true for valid `#rrggbb` strings.
#[must_use]
pub fn is_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

fn sanitize_unit_range(val: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        fallback
    }
}
