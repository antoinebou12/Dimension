//! Opens files of the first Studio, `dimension.studio.scene/v2`.

use super::document::{
    Color, Document, Joined, Kind, Lamp, Material, Motion, Node, Pins, RopeStyle, Transform,
    UvMethod,
};
use super::shape::{Shape, Surface, TetData, Tets};
use crate::texture::Recipe;
use crate::viewport::math::{Vec3, X, about, mul, scale, unit};
use serde::Deserialize;
use serde_json::Value;

/// Density of all soft meshes back then, in kg/m³.
const SOFT_DENSITY: f32 = 950.0;

pub fn is_old(json: &Value) -> bool {
    let schema = json["schema"].as_str().unwrap_or_default();
    schema.ends_with("/v2")
        || schema.ends_with("/v1")
        || schema.is_empty() && json["sim"].is_object()
}

#[derive(Deserialize)]
#[serde(default)]
struct Scene {
    name: String,
    description: String,
    tags: Vec<String>,
    mode: String,
    sim: Sim,
    render: Look,
    nodes: Vec<Object>,
    joints: Vec<Link>,
    robot_control: Control,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            description: String::new(),
            tags: Vec::new(),
            mode: "3d".into(),
            sim: Sim::default(),
            render: Look::default(),
            nodes: Vec::new(),
            joints: Vec::new(),
            robot_control: Control::default(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Sim {
    solver: String,
    soft_solver: String,
    gravity: Vec3,
    dt: f32,
    substeps: u32,
    iterations: u32,
    global_friction: f32,
    global_restitution: f32,
    rolling_friction: f32,
    damping: f32,
    sleeping: bool,
    dim2: bool,
    self_collision: bool,
    asymmetric_friction: bool,
    mu_forward: f32,
    mu_backward: f32,
}

impl Default for Sim {
    fn default() -> Self {
        Self {
            solver: "soft-step".into(),
            soft_solver: "vbd".into(),
            gravity: [0.0, -9.81, 0.0],
            dt: 1.0 / 60.0,
            substeps: 4,
            iterations: 4,
            global_friction: 0.45,
            global_restitution: 0.15,
            rolling_friction: 0.02,
            damping: 0.01,
            sleeping: true,
            dim2: false,
            self_collision: false,
            asymmetric_friction: false,
            mu_forward: 0.15,
            mu_backward: 0.85,
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Look {
    algorithm: String,
    show_grid: bool,
    show_shadows: bool,
    show_velocities: bool,
    show_tets: bool,
    light_azimuth_deg: f32,
    light_elevation_deg: f32,
    ambient: f32,
    background: String,
    show_contact_clusters: bool,
    show_islands: bool,
    bump_strength: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            algorithm: "shaded".into(),
            show_grid: true,
            show_shadows: true,
            show_velocities: false,
            show_tets: false,
            light_azimuth_deg: 42.0,
            light_elevation_deg: 56.0,
            ambient: 0.34,
            background: "#eef3f9".into(),
            show_contact_clusters: false,
            show_islands: false,
            bump_strength: 0.45,
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Control {
    stiff_pd: bool,
    kinematic_path: bool,
    path_speed: f32,
    waypoints: Vec<Vec3>,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            stiff_pd: true,
            kinematic_path: true,
            path_speed: 0.65,
            waypoints: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct Link {
    name: String,
    kind: String,
    parent_id: u32,
    child_id: u32,
    anchor: Vec3,
    #[serde(default = "forward")]
    axis: Vec3,
}

fn forward() -> Vec3 {
    [0.0, 0.0, 1.0]
}

fn yes() -> bool {
    true
}

fn soft_young() -> f32 {
    28_000.0
}

fn soft_poisson() -> f32 {
    0.32
}

#[derive(Deserialize)]
struct Object {
    id: u32,
    name: String,
    #[serde(default)]
    parent: Option<u32>,
    #[serde(default = "yes")]
    visible: bool,
    kind: What,
    #[serde(flatten)]
    rest: Rest,
}

#[derive(Deserialize)]
#[serde(default)]
struct Rest {
    position: Vec3,
    rotation_deg: Vec3,
    scale: Vec3,
    color: String,
    roughness: f32,
    metallic: f32,
    texture: String,
    bump_scale: f32,
    physics: Body,
    source: Option<String>,
    role: String,
    tags: Vec<String>,
    comment: String,
}

impl Default for Rest {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation_deg: [0.0; 3],
            scale: [1.0; 3],
            color: "#5b8def".into(),
            roughness: 0.55,
            metallic: 0.0,
            texture: "noise".into(),
            bump_scale: 0.35,
            physics: Body::default(),
            source: None,
            role: String::new(),
            tags: Vec::new(),
            comment: String::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct Body {
    dynamic: bool,
    mass: f32,
    friction: f32,
    restitution: f32,
    velocity: Vec3,
    asymmetric_friction: bool,
    mu_forward: f32,
    mu_backward: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            dynamic: true,
            mass: 1.0,
            friction: 0.45,
            restitution: 0.15,
            velocity: [0.0; 3],
            asymmetric_friction: false,
            mu_forward: 0.15,
            mu_backward: 0.85,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum What {
    Group,
    Ground {
        y: f32,
    },
    Box {
        half: Vec3,
    },
    Sphere {
        radius: f32,
    },
    Capsule {
        radius: f32,
        half_height: f32,
    },
    Cylinder {
        radius: f32,
        length: f32,
    },
    Mesh {
        vertices: Vec<Vec3>,
        indices: Vec<[u32; 3]>,
        #[serde(default)]
        tet_vertices: Vec<Vec3>,
        #[serde(default)]
        tets: Vec<[u32; 4]>,
        #[serde(default)]
        simulate_soft: bool,
        #[serde(default = "soft_young")]
        young: f32,
        #[serde(default = "soft_poisson")]
        poisson: f32,
    },
    Water {
        count: [u32; 3],
        spacing: f32,
        density: f32,
    },
    Spring {
        rest_length: f32,
        stiffness: f32,
        damping: f32,
        bob_radius: f32,
    },
    Rod {
        segments: u32,
        length: f32,
        radius: f32,
    },
    Thin {
        cols: u32,
        rows: u32,
        spacing: f32,
        young: f32,
    },
    Light {
        kind: String,
        intensity: f32,
        range: f32,
    },
    Camera {
        fov_deg: f32,
        target: Vec3,
        #[serde(default)]
        active: bool,
    },
    StickFigure {
        muscle_arm: f32,
        muscle_leg: f32,
        stiffness: f32,
    },
    VoxelCsg {
        op: String,
        shape_a: String,
        shape_b: String,
        smooth_passes: u32,
        voxel_size: f32,
    },
}

pub fn read(json: &Value) -> Result<Document, String> {
    let old =
        Scene::deserialize(json).map_err(|e| format!("This is no scene of version 2: {e}"))?;
    let mut doc = Document {
        name: old.name,
        description: old.description,
        tags: old.tags,
        ..Document::default()
    };
    read_world(&mut doc, &old.sim, old.mode == "2d");
    read_view(&mut doc, &old.render);
    for object in old.nodes {
        let name = object.name.clone();
        let node = read_object(object, &old.sim, old.render.bump_strength);
        doc.nodes
            .push(node.map_err(|e| format!("{name}: {e}"))?.into());
    }
    for link in old.joints {
        let joint = match link.kind.as_str() {
            "hinge" => Joined::Hinge,
            "ball" => Joined::Ball,
            _ => Joined::Weld,
        };
        let mut kind = Kind::joint(joint, Some(link.parent_id), Some(link.child_id));
        if let Kind::Joint { axis, .. } = &mut kind {
            *axis = unit(link.axis).unwrap_or(forward());
        }
        let mut node = Node::new(doc.next_id(), link.name, kind).at(link.anchor);
        node.parent = top_of(&doc, link.parent_id);
        doc.nodes.push(node.into());
    }
    read_robot(&mut doc, &old.robot_control);

    let light = &old.render;
    let mut sun = Node::new(doc.next_id(), doc.free_name("Sun"), Kind::lamp(Lamp::Sun));
    if let Kind::Light {
        color, intensity, ..
    } = &mut sun.kind
    {
        (*color, *intensity) = (Color([0xff, 0xfa, 0xf0]), 2.4);
    }
    let away = 90.0 - light.light_elevation_deg;
    sun.transform.position = [3.0, 6.0, 3.0];
    let heading = about([0.0, 1.0, 0.0], light.light_azimuth_deg.to_radians());
    sun.transform
        .set_turn(mul(heading, about(X, away.to_radians())));
    doc.nodes.push(sun.into());
    Ok(doc)
}

/// The group around an object, if it is in one.
fn top_of(doc: &Document, id: u32) -> Option<u32> {
    let up = |id: &u32| doc.node(*id).and_then(|n| n.parent);
    std::iter::successors(Some(id), up)
        .take(64)
        .last()
        .filter(|id| doc.node(*id).is_some_and(|n| n.kind == Kind::Group))
}

fn read_world(doc: &mut Document, sim: &Sim, flat: bool) {
    let world = &mut doc.world;
    world.use_solver(match sim.solver.as_str() {
        "pbd" | "xpbd" => "xpbd",
        "avbd" => "avbd",
        _ => "soft-step",
    });
    match sim.solver.as_str() {
        "pbd" => world.post_stabilize = false,
        "cg" => (world.cg_iterations, world.joint_gamma) = (60, 0.35),
        "cr" => (world.cg_iterations, world.joint_gamma) = (80, 0.45),
        _ => {}
    }
    if matches!(sim.solver.as_str(), "cg" | "cr") {
        world.joint_solver = super::document::JointSolver::Cg;
    }
    world.soft_solver.clone_from(&sim.soft_solver);
    world.gravity = sim.gravity;
    world.rate = (100.0 / sim.dt.max(1e-6)).round() / 100.0;
    world.substeps = if sim.solver == "pbd" {
        sim.substeps.max(10)
    } else {
        sim.substeps
    };
    world.iterations = sim.iterations;
    world.friction = sim.global_friction;
    world.bounce = sim.global_restitution;
    world.rolling = sim.rolling_friction;
    world.damping = sim.damping;
    world.sleep = if sim.sleeping { 0.05 } else { 0.0 };
    world.flat = flat || sim.dim2;
}

fn read_view(doc: &mut Document, old: &Look) {
    let shading = match old.algorithm.as_str() {
        "flat" => "flat",
        "normals" => "normals",
        _ => "pbr",
    };
    doc.render.shading = shading.into();
    doc.render.wireframe = old.algorithm == "wireframe";
    doc.render.grid = old.show_grid;
    doc.render.shadows = old.show_shadows;
    doc.debug.contacts = old.show_contact_clusters || old.algorithm == "contacts";
    doc.debug.tets = old.show_tets || old.algorithm == "tet-wireframe";
    doc.debug.islands = old.show_islands;
    doc.debug.velocities = old.show_velocities;
    doc.sky.sun = false;
    doc.sky.background = false;
    doc.sky.strength = (2.0 * old.ambient).clamp(0.0, 2.0);
    if let Some(color) = Color::parse(&old.background) {
        let shade = |by: f32| Color::from_linear(scale(color.linear(), by));
        (doc.sky.top, doc.sky.bottom) = (color, shade(0.8));
    }
}

fn read_object(old: Object, sim: &Sim, bumps: f32) -> Result<Node, String> {
    let rest = old.rest;
    let mut node = Node::new(old.id, old.name, Kind::Group);
    node.parent = old.parent;
    node.visible = old.visible;
    node.transform = Transform {
        position: rest.position,
        rotation: rest.rotation_deg,
        scale: rest.scale,
    };
    node.source = rest.source.unwrap_or_default();
    node.tags = rest.tags;
    if !rest.role.is_empty() && !node.tags.contains(&rest.role) {
        node.tags.push(rest.role);
    }
    node.comment = rest.comment;
    let color = Color::parse(&rest.color).ok_or_else(|| format!("{} is no color", rest.color))?;
    node.material = Material {
        color,
        roughness: rest.roughness,
        metal: rest.metallic,
        bump: rest.bump_scale * bumps / 0.45,
        texture: tinted(&rest.texture),
        ..Material::default()
    };

    let body = rest.physics;
    let one_way = body.asymmetric_friction || sim.asymmetric_friction && body.dynamic;
    let own = body.asymmetric_friction;
    let physics = &mut node.physics;
    physics.motion = if body.dynamic {
        Motion::Dynamic
    } else {
        Motion::Static
    };
    physics.mass = body.mass;
    physics.friction = body.friction;
    physics.bounce = body.restitution;
    physics.velocity = body.velocity;
    physics.directional = one_way;
    physics.forward = if own { body.mu_forward } else { sim.mu_forward };
    physics.backward = if own {
        body.mu_backward
    } else {
        sim.mu_backward
    };
    node.soft.self_collision = sim.self_collision;

    node.kind = match old.kind {
        What::Group => Kind::Group,
        What::Ground { y } => {
            node.transform.position[1] = y;
            node.physics.motion = Motion::Static;
            Kind::Ground { size: 40.0 }
        }
        What::Box { half } => Kind::Box {
            size: scale(half, 2.0),
        },
        What::Sphere { radius } => Kind::Sphere { radius },
        What::Capsule {
            radius,
            half_height,
        } => Kind::Capsule {
            radius,
            height: 2.0 * half_height,
        },
        What::Cylinder { radius, length } => Kind::Cylinder {
            radius,
            height: length,
        },
        What::Mesh {
            vertices,
            indices,
            tet_vertices,
            tets,
            simulate_soft,
            young,
            poisson,
        } => {
            let mut surface = Surface {
                points: vertices,
                triangles: indices,
                ..Surface::default()
            };
            surface.check()?;
            surface.weld(1e-5);
            surface.face_outward();
            node.shape = Some(Shape::new(surface));
            node.uv.method = UvMethod::Box;
            node.soft.young = young;
            node.soft.poisson = poisson;
            node.soft.density = SOFT_DENSITY;
            if !tets.is_empty() {
                let data = TetData {
                    points: tet_vertices,
                    tets,
                    ..TetData::default()
                };
                data.check()?;
                node.tets = Some(Tets::new(data));
            }
            if simulate_soft {
                node.physics.motion = Motion::Soft;
            }
            Kind::Mesh
        }
        What::Water {
            count,
            spacing,
            density,
        } => Kind::Water {
            count: if sim.dim2 {
                [count[0], count[1], 1]
            } else {
                count
            },
            spacing,
            density,
            viscosity: 0.02,
        },
        What::Spring {
            rest_length,
            stiffness,
            damping,
            bob_radius,
        } => {
            // The ball started a bit to the side, so that it swings.
            node.transform.rotation[2] += 0.35_f32.atan2(rest_length).to_degrees();
            node.physics.mass = body.mass.max(0.4);
            Kind::Spring {
                length: rest_length.hypot(0.35),
                stiffness,
                damping,
                bob: bob_radius,
                snapped: false,
            }
        }
        What::Rod {
            segments,
            length,
            radius,
        } => {
            node.transform.rotation[2] += (0.06 * segments as f32).atan2(length).to_degrees();
            node.physics.motion = Motion::Dynamic;
            node.physics.mass = 0.65 * segments as f32;
            Kind::Rope {
                style: RopeStyle::Rod,
                segments,
                length,
                radius,
                hangs: true,
                snapped: Vec::new(),
            }
        }
        What::Thin {
            cols,
            rows,
            spacing,
            young,
        } => {
            // A sheet lies down, and this one stood up.
            node.transform
                .set_turn(mul(node.transform.turn(), about(X, 90_f32.to_radians())));
            node.physics.motion = Motion::Soft;
            node.soft.young = young;
            node.soft.poisson = 0.3;
            node.soft.density = 900.0;
            Kind::Sheet {
                size: [cols, rows].map(|n| n as f32 * spacing),
                thickness: spacing,
                cells: cols.max(rows),
                pins: Pins::None,
            }
        }
        What::Light {
            kind,
            intensity,
            range,
        } => {
            let (lamp, strength) = match kind.as_str() {
                "directional" => (Lamp::Sun, 1.8),
                "spot" => (Lamp::Spot, 40.0),
                _ => (Lamp::Point, 20.0),
            };
            let mut light = Kind::lamp(lamp);
            if let Kind::Light {
                color: shine,
                intensity: watts,
                range: reach,
                ..
            } = &mut light
            {
                (*shine, *watts, *reach) = (color, strength * intensity, range);
            }
            light
        }
        What::Camera {
            fov_deg,
            target,
            active,
        } => Kind::Camera {
            fov: fov_deg,
            target,
            active,
        },
        What::StickFigure {
            muscle_arm,
            muscle_leg,
            stiffness,
        } => Kind::Figure {
            arm: muscle_arm,
            leg: muscle_leg,
            stiffness,
        },
        What::VoxelCsg {
            op,
            shape_a,
            shape_b,
            smooth_passes,
            voxel_size,
        } => Kind::Voxel {
            op,
            a: shape_a,
            b: shape_b,
            smooth: smooth_passes,
            cell: voxel_size,
        },
    };
    Ok(node)
}

/// Patterns were shades of the color of the object, so they become gray.
fn tinted(name: &str) -> Option<Recipe> {
    let mut recipe = Recipe::preset(if name == "grid" { "tiles" } else { name })?;
    for color in &mut recipe.colors {
        let [r, g, b] = Color::parse(color)?.0.map(f32::from);
        let light = (0.3 * r + 0.59 * g + 0.11 * b) / 255.0;
        *color = Color([(255.0 * (0.62 + 0.38 * light)) as u8; 3]).hex();
    }
    recipe.roughness = [0.85, 1.0];
    recipe.metallic = 1.0;
    Some(recipe)
}

/// The group of the links of a robot becomes a robot, with the path in it.
fn read_robot(doc: &mut Document, control: &Control) {
    let is_link = |n: &Node| n.tags.iter().any(|t| t == "urdf-link");
    let mut groups: Vec<u32> = doc
        .nodes
        .iter()
        .filter(|n| is_link(n))
        .filter_map(|n| top_of(doc, n.id))
        .collect();
    groups.sort_unstable();
    groups.dedup();
    for id in groups {
        if let Some(node) = doc.node_mut(id) {
            node.kind = Kind::Robot {
                waypoints: control.waypoints.clone(),
                path_speed: if control.kinematic_path {
                    control.path_speed
                } else {
                    0.0
                },
                ik: control.stiff_pd,
            };
        }
    }
}
