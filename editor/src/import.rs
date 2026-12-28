//! Scene importers: URDF, ASCII USD (`.usda`), Wavefront OBJ, and STL.
//!
//! URDF uses [`algorithms::robots::urdf::Robot`], while OBJ and STL use [`parse::obj`] and
//! [`parse::stl`]. The `.usda` importer is a lightweight pure-Rust ASCII stage reader covering
//! common scene, geometry, display color, and physics attributes.

use crate::scene::{NodeKind, SceneDoc, SceneJoint, SceneNode, quat_to_euler_deg, rgb_to_hex};
use algorithms::robots::urdf::{self, Geometry as UrdfGeometry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Summary returned after importing an asset into a [`SceneDoc`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// Identifier of the root node created for the import.
    pub root_id: u32,
    /// Total number of nodes added (including the root group).
    pub added_nodes: usize,
    /// Number of joints added.
    pub added_joints: usize,
    /// Non-fatal notes or warnings produced during import.
    pub warnings: Vec<String>,
}

/// Imports a URDF XML robot description into `doc` at `root_pos`.
///
/// # Errors
/// Returns a readable error string if the URDF XML or robot tree is invalid.
pub fn import_urdf(
    doc: &mut SceneDoc,
    xml: &str,
    root_pos: [f32; 3],
) -> Result<ImportReport, String> {
    let robot = urdf::Robot::read(xml).map_err(|problems| {
        problems
            .iter()
            .take(5)
            .map(|p| format!("line {}: {}", p.line, p.text))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let mut warnings = Vec::new();
    for note in &robot.notes {
        warnings.push(format!("line {}: {}", note.line, note.text));
    }

    let zeros = vec![0.0_f64; robot.moving().count()];
    let link_poses = robot.poses(&zeros);

    let root_id = doc.next_id();
    let mut root = SceneNode::new(root_id, format!("Robot: {}", robot.name), NodeKind::Group);
    root.position = root_pos;
    root.source = Some("urdf".to_string());
    root.physics.dynamic = false;
    doc.nodes.push(root);

    let mut link_to_node = HashMap::new();
    let mut added_nodes = 1usize;

    for (index, link) in robot.links.iter().enumerate() {
        let shape = link.visual.first().or_else(|| link.collision.first());
        let link_pose = &link_poses[index];
        let world_pose = match shape {
            Some(s) => link_pose.then(&s.origin),
            None => *link_pose,
        };
        let node_id = doc.next_id();
        let kind = match shape.map(|s| &s.geometry) {
            Some(UrdfGeometry::Box([x, y, z])) => NodeKind::Box {
                // URDF Z-up -> editor Y-up swaps Y and Z box extents so tall links stand upright.
                half: [(*x * 0.5) as f32, (*z * 0.5) as f32, (*y * 0.5) as f32],
            },
            Some(UrdfGeometry::Sphere(r)) => NodeKind::Sphere { radius: *r as f32 },
            Some(UrdfGeometry::Cylinder { radius, length }) => NodeKind::Cylinder {
                radius: *radius as f32,
                length: *length as f32,
            },
            Some(UrdfGeometry::Mesh(path)) => {
                warnings.push(format!(
                    "link '{}': external mesh '{path}' represented as placeholder box",
                    link.name
                ));
                NodeKind::Box {
                    half: [0.18, 0.18, 0.18],
                }
            }
            None => NodeKind::Box {
                half: [0.12, 0.12, 0.12],
            },
        };
        let mut node = SceneNode::new(node_id, link.name.clone(), kind);
        node.parent = Some(root_id);
        node.source = Some("urdf".to_string());
        node.role = "urdf-link".to_string();
        // URDF uses Z-up; map (x, y, z) -> Y-up (x, z, -y) so robots stand upright.
        let p = world_pose.place;
        node.position = [
            root_pos[0] + p[0] as f32,
            root_pos[1] + p[2] as f32,
            root_pos[2] - p[1] as f32,
        ];
        let q_zup = mat3_to_quat(world_pose.turn);
        let q_yup = rotate_zup_to_yup_quat(q_zup);
        node.rotation_deg = quat_to_euler_deg(q_yup);
        if let Some(rgba) = shape.and_then(|s| s.color) {
            node.color = rgb_to_hex([rgba[0] as f32, rgba[1] as f32, rgba[2] as f32]);
        } else {
            let palette = ["#4c8bf5", "#ff7f50", "#38b2ac", "#805ad5", "#f6ad55"];
            node.color = palette[index % palette.len()].to_string();
        }
        if let Some(inertial) = link.inertial {
            node.physics.mass = (inertial.mass as f32).clamp(0.05, 200.0);
        }
        node.physics.dynamic = index != robot.root;
        node.sanitize();
        doc.nodes.push(node);
        link_to_node.insert(index, node_id);
        added_nodes += 1;
    }

    // Nest child links under their joint parent so the Scene Tree mirrors the kinematic chain.
    let mut added_joints = 0usize;
    for joint in &robot.joints {
        let (Some(&parent_id), Some(&child_id)) = (
            link_to_node.get(&joint.parent),
            link_to_node.get(&joint.child),
        ) else {
            continue;
        };
        if let Some(child_node) = doc.node_mut(child_id) {
            child_node.parent = Some(parent_id);
        }
        let jp = link_poses[joint.parent].then(&joint.origin);
        let anchor = [
            root_pos[0] + jp.place[0] as f32,
            root_pos[1] + jp.place[2] as f32,
            root_pos[2] - jp.place[1] as f32,
        ];
        let ax = jp.turn;
        let world_ax_zup = [
            ax[0][0] * joint.axis[0] + ax[0][1] * joint.axis[1] + ax[0][2] * joint.axis[2],
            ax[1][0] * joint.axis[0] + ax[1][1] * joint.axis[1] + ax[1][2] * joint.axis[2],
            ax[2][0] * joint.axis[0] + ax[2][1] * joint.axis[1] + ax[2][2] * joint.axis[2],
        ];
        let axis = [
            world_ax_zup[0] as f32,
            world_ax_zup[2] as f32,
            -world_ax_zup[1] as f32,
        ];
        let kind = match joint.kind {
            urdf::Kind::Fixed => "weld",
            urdf::Kind::Revolute | urdf::Kind::Continuous => "hinge",
            urdf::Kind::Prismatic => {
                warnings.push(format!(
                    "joint '{}': prismatic joint approximated as hinge",
                    joint.name
                ));
                "hinge"
            }
        };
        doc.joints.push(SceneJoint {
            name: joint.name.clone(),
            kind: kind.to_string(),
            parent_id,
            child_id,
            anchor,
            axis,
        });
        added_joints += 1;
    }

    Ok(ImportReport {
        root_id,
        added_nodes,
        added_joints,
        warnings,
    })
}

/// Imports an ASCII USD (`.usda`) stage into `doc` at `root_pos`.
///
/// Supports nested `def Xform / Cube / Sphere / Capsule / Cylinder / Mesh / PhysicsScene` blocks,
/// transforms (`xformOp:translate`, `xformOp:rotateXYZ`, `xformOp:scale`), `primvars:displayColor`,
/// `size`, `radius`, `height`, `physics:mass`, `physics:staticFriction`, `physics:dynamicFriction`,
/// `physics:restitution`, and mesh `points` + `faceVertexIndices` + `faceVertexCounts`.
///
/// # Errors
/// Returns an error if the text contains no recognizable `def` prims or has unbalanced braces.
pub fn import_usda(
    doc: &mut SceneDoc,
    text: &str,
    root_pos: [f32; 3],
) -> Result<ImportReport, String> {
    let stage = parse_usda_prims(text)?;
    if stage.prims.is_empty() {
        return Err("no USD prims ('def <Type> \"<Name>\" { ... }') found".to_string());
    }
    let z_up = stage.up_axis.eq_ignore_ascii_case("Z");
    let mut warnings = Vec::new();
    if z_up {
        warnings.push("upAxis = Z detected; positions mapped to editor Y-up".to_string());
    }

    let root_id = doc.next_id();
    let mut root = SceneNode::new(root_id, "USD Stage", NodeKind::Group);
    root.position = root_pos;
    root.source = Some("usda".to_string());
    root.physics.dynamic = false;
    doc.nodes.push(root);

    let mut added_nodes = 1usize;
    for prim in &stage.prims {
        add_usda_prim(
            doc,
            prim,
            root_id,
            root_pos,
            z_up,
            &mut added_nodes,
            &mut warnings,
        );
    }

    Ok(ImportReport {
        root_id,
        added_nodes,
        added_joints: 0,
        warnings,
    })
}

/// Imports a Wavefront OBJ mesh string using [`parse::obj`].
///
/// # Errors
/// Returns an error if the OBJ text cannot be parsed or contains no triangles.
pub fn import_obj(
    doc: &mut SceneDoc,
    text: &str,
    name: &str,
    root_pos: [f32; 3],
) -> Result<ImportReport, String> {
    let data = parse::obj::parse_str(text, None).map_err(|e| format!("OBJ parse error: {e}"))?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for mesh in &data.meshes {
        append_parse_mesh(mesh, &mut vertices, &mut indices);
    }
    add_imported_mesh(doc, name, "obj", vertices, indices, root_pos)
}

/// Imports an ASCII or binary STL mesh using [`parse::stl`].
///
/// # Errors
/// Returns an error if the STL bytes cannot be parsed or contain no triangles.
pub fn import_stl(
    doc: &mut SceneDoc,
    bytes: &[u8],
    name: &str,
    root_pos: [f32; 3],
) -> Result<ImportReport, String> {
    let mesh = parse::stl::parse(bytes).map_err(|e| format!("STL parse error: {e}"))?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    append_parse_mesh(&mesh, &mut vertices, &mut indices);
    add_imported_mesh(doc, name, "stl", vertices, indices, root_pos)
}

fn append_parse_mesh(
    mesh: &parse::mesh::Mesh,
    vertices: &mut Vec<[f32; 3]>,
    indices: &mut Vec<[u32; 3]>,
) {
    let base = vertices.len() as u32;
    for v in &mesh.vertices {
        vertices.push([
            v.position.coords.get(0),
            v.position.coords.get(1),
            v.position.coords.get(2),
        ]);
    }
    let tri_count = mesh.vertices.len() / 3;
    for i in 0..tri_count {
        let k = base + (i * 3) as u32;
        indices.push([k, k + 1, k + 2]);
    }
}

fn add_imported_mesh(
    doc: &mut SceneDoc,
    name: &str,
    source: &str,
    mut vertices: Vec<[f32; 3]>,
    indices: Vec<[u32; 3]>,
    root_pos: [f32; 3],
) -> Result<ImportReport, String> {
    if vertices.is_empty() || indices.is_empty() {
        return Err(format!("{source} mesh contains no triangles"));
    }
    // Center at origin and fit oversized models gently into ~1.6 m.
    let (mut min_v, mut max_v) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in &vertices {
        for k in 0..3 {
            min_v[k] = min_v[k].min(v[k]);
            max_v[k] = max_v[k].max(v[k]);
        }
    }
    let center = [
        0.5 * (min_v[0] + max_v[0]),
        0.5 * (min_v[1] + max_v[1]),
        0.5 * (min_v[2] + max_v[2]),
    ];
    let extent = (max_v[0] - min_v[0])
        .max(max_v[1] - min_v[1])
        .max(max_v[2] - min_v[2]);
    let mut warnings = Vec::new();
    let fit = if extent > 4.0 {
        warnings.push(format!(
            "scaled large mesh (extent {extent:.2}) to fit 1.6 m"
        ));
        1.6 / extent
    } else {
        1.0
    };
    for v in &mut vertices {
        for k in 0..3 {
            v[k] = (v[k] - center[k]) * fit;
        }
    }
    let id = doc.next_id();
    let mut node = SceneNode::new(
        id,
        name,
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
    node.role = "imported-mesh".to_string();
    node.position = [root_pos[0], root_pos[1].max(0.8), root_pos[2]];
    node.color = "#8b5cf6".to_string();
    node.source = Some(source.to_string());
    node.physics.dynamic = true;
    node.sanitize();
    doc.nodes.push(node);
    Ok(ImportReport {
        root_id: id,
        added_nodes: 1,
        added_joints: 0,
        warnings,
    })
}

fn mat3_to_quat(m: [[f64; 3]; 3]) -> [f32; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    let (w, x, y, z) = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        (
            0.25 * s,
            (m[2][1] - m[1][2]) / s,
            (m[0][2] - m[2][0]) / s,
            (m[1][0] - m[0][1]) / s,
        )
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
        (
            (m[2][1] - m[1][2]) / s,
            0.25 * s,
            (m[0][1] + m[1][0]) / s,
            (m[0][2] + m[2][0]) / s,
        )
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
        (
            (m[0][2] - m[2][0]) / s,
            (m[0][1] + m[1][0]) / s,
            0.25 * s,
            (m[1][2] + m[2][1]) / s,
        )
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
        (
            (m[1][0] - m[0][1]) / s,
            (m[0][2] + m[2][0]) / s,
            (m[1][2] + m[2][1]) / s,
            0.25 * s,
        )
    };
    let (w, x, y, z) = (w as f32, x as f32, y as f32, z as f32);
    let len = (w * w + x * x + y * y + z * z).sqrt();
    if len > 1e-8 {
        [w / len, x / len, y / len, z / len]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    }
}

fn rotate_zup_to_yup_quat(q: [f32; 4]) -> [f32; 4] {
    // Change of basis R * q * R^-1 where R rotates -90 deg about X (maps Z -> Y, Y -> -Z)
    // so upright URDF cylinders/links stay upright in Y-up space.
    let s = -std::f32::consts::FRAC_1_SQRT_2;
    let c = std::f32::consts::FRAC_1_SQRT_2;
    let mul = |a: [f32; 4], b: [f32; 4]| {
        [
            a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
            a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
            a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
            a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
        ]
    };
    let r = [c, s, 0.0, 0.0];
    let r_inv = [c, -s, 0.0, 0.0];
    mul(mul(r, q), r_inv)
}

// --- Lightweight pure-Rust ASCII USD (.usda) parser ---

#[derive(Default)]
struct UsdaStage {
    up_axis: String,
    prims: Vec<UsdaPrim>,
}

#[derive(Default)]
struct UsdaPrim {
    kind: String,
    name: String,
    translate: [f32; 3],
    rotate_deg: [f32; 3],
    scale: [f32; 3],
    size: Option<f32>,
    radius: Option<f32>,
    height: Option<f32>,
    color: Option<[f32; 3]>,
    mass: Option<f32>,
    friction: Option<f32>,
    restitution: Option<f32>,
    has_rigid_body: bool,
    points: Vec<[f32; 3]>,
    face_vertex_counts: Vec<usize>,
    face_vertex_indices: Vec<u32>,
    children: Vec<UsdaPrim>,
}

impl UsdaPrim {
    fn new(kind: String, name: String) -> Self {
        Self {
            kind,
            name,
            scale: [1.0, 1.0, 1.0],
            ..Self::default()
        }
    }
}

fn add_usda_prim(
    doc: &mut SceneDoc,
    prim: &UsdaPrim,
    parent_id: u32,
    parent_pos: [f32; 3],
    z_up: bool,
    added: &mut usize,
    warnings: &mut Vec<String>,
) {
    let t = if z_up {
        [prim.translate[0], prim.translate[2], -prim.translate[1]]
    } else {
        prim.translate
    };
    let world_pos = [
        parent_pos[0] + t[0],
        parent_pos[1] + t[1],
        parent_pos[2] + t[2],
    ];

    if prim.kind.eq_ignore_ascii_case("PhysicsScene") {
        return;
    }

    let kind = match prim.kind.as_str() {
        "Cube" => {
            let s = prim.size.unwrap_or(1.0) * 0.5;
            NodeKind::Box {
                half: [s * prim.scale[0], s * prim.scale[1], s * prim.scale[2]],
            }
        }
        "Sphere" => NodeKind::Sphere {
            radius: prim.radius.unwrap_or(0.5)
                * prim.scale[0].max(prim.scale[1]).max(prim.scale[2]),
        },
        "Capsule" => NodeKind::Capsule {
            radius: prim.radius.unwrap_or(0.35),
            half_height: prim.height.unwrap_or(1.0) * 0.5,
        },
        "Cylinder" => NodeKind::Cylinder {
            radius: prim.radius.unwrap_or(0.35),
            length: prim.height.unwrap_or(1.0),
        },
        "Mesh" => {
            let indices =
                triangulate_usd_faces(&prim.face_vertex_counts, &prim.face_vertex_indices);
            if prim.points.is_empty() || indices.is_empty() {
                warnings.push(format!(
                    "USD Mesh '{}': missing points or face indices",
                    prim.name
                ));
                NodeKind::Group
            } else {
                let vertices = prim
                    .points
                    .iter()
                    .map(|p| {
                        let p = [
                            p[0] * prim.scale[0],
                            p[1] * prim.scale[1],
                            p[2] * prim.scale[2],
                        ];
                        if z_up { [p[0], p[2], -p[1]] } else { p }
                    })
                    .collect();
                NodeKind::Mesh {
                    vertices,
                    indices,
                    tet_vertices: Vec::new(),
                    tets: Vec::new(),
                    simulate_soft: false,
                    young: 28_000.0,
                    poisson: 0.32,
                }
            }
        }
        _ => NodeKind::Group,
    };

    let id = doc.next_id();
    let mut node = SceneNode::new(id, prim.name.clone(), kind);
    node.parent = Some(parent_id);
    node.source = Some("usda".to_string());
    node.position = world_pos;
    node.rotation_deg = prim.rotate_deg;
    if let Some(rgb) = prim.color {
        node.color = rgb_to_hex(rgb);
    }
    node.physics.dynamic = prim.has_rigid_body || prim.mass.is_some();
    if let Some(m) = prim.mass {
        node.physics.mass = m;
    }
    if let Some(f) = prim.friction {
        node.physics.friction = f;
    }
    if let Some(r) = prim.restitution {
        node.physics.restitution = r;
    }
    node.sanitize();
    doc.nodes.push(node);
    *added += 1;

    for child in &prim.children {
        add_usda_prim(doc, child, id, world_pos, z_up, added, warnings);
    }
}

fn triangulate_usd_faces(counts: &[usize], indices: &[u32]) -> Vec<[u32; 3]> {
    let mut tris = Vec::new();
    let mut cursor = 0usize;
    for &n in counts {
        if n < 3 || cursor + n > indices.len() {
            break;
        }
        let f0 = indices[cursor];
        for i in 1..(n - 1) {
            tris.push([f0, indices[cursor + i], indices[cursor + i + 1]]);
        }
        cursor += n;
    }
    if counts.is_empty() && indices.len() >= 3 {
        for &[a, b, c] in indices.as_chunks::<3>().0 {
            tris.push([a, b, c]);
        }
    }
    tris
}

fn parse_usda_prims(text: &str) -> Result<UsdaStage, String> {
    let mut stage = UsdaStage {
        up_axis: "Y".to_string(),
        prims: Vec::new(),
    };
    let mut stack: Vec<UsdaPrim> = Vec::new();
    let mut accum_line = String::new();

    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if stack.is_empty() && line.contains("upAxis") {
            if let Some(q) = extract_quoted(line) {
                stage.up_axis = q;
            }
            continue;
        }

        // Accumulate multi-line header metadata like `def Cube "Box" ( prepend apiSchemas = [...] )`
        if line.starts_with("def ") || !accum_line.is_empty() {
            if !accum_line.is_empty() {
                accum_line.push(' ');
            }
            accum_line.push_str(line);
            if accum_line.contains('{') {
                let (head, _rest) = accum_line.split_once('{').unwrap();
                let header = parse_def_header(head.trim());
                accum_line.clear();
                if let Some((kind, name, has_rb)) = header {
                    let mut p = UsdaPrim::new(kind, name);
                    p.has_rigid_body = has_rb;
                    stack.push(p);
                } else {
                    stack.push(UsdaPrim::new("Xform".to_string(), "Prim".to_string()));
                }
                if line.ends_with('}') && !stack.is_empty() {
                    let done = stack.pop().unwrap();
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(done);
                    } else {
                        stage.prims.push(done);
                    }
                }
            }
            continue;
        }

        if line == "}" {
            if let Some(done) = stack.pop() {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(done);
                } else {
                    stage.prims.push(done);
                }
            } else {
                return Err("unexpected '}' in USDA file".to_string());
            }
            continue;
        }

        if let Some(prim) = stack.last_mut() {
            parse_usda_attribute(prim, line);
        }
    }
    if !stack.is_empty() {
        return Err("unclosed '{' block in USDA file".to_string());
    }
    Ok(stage)
}

fn parse_def_header(head: &str) -> Option<(String, String, bool)> {
    let rest = head.strip_prefix("def ")?.trim();
    let mut parts = rest.split_whitespace();
    let kind = parts.next()?.to_string();
    let name = extract_quoted(rest).unwrap_or_else(|| kind.clone());
    let has_rb = head.contains("PhysicsRigidBodyAPI");
    Some((kind, name, has_rb))
}

fn parse_usda_attribute(prim: &mut UsdaPrim, line: &str) {
    let Some((lhs, rhs)) = line.split_once('=') else {
        return;
    };
    let key = lhs.split_whitespace().last().unwrap_or("");
    let val = rhs.trim();
    match key {
        "xformOp:translate" => {
            if let Some(v) = parse_vec3(val) {
                prim.translate = v;
            }
        }
        "xformOp:rotateXYZ" => {
            if let Some(v) = parse_vec3(val) {
                prim.rotate_deg = v;
            }
        }
        "xformOp:scale" => {
            if let Some(v) = parse_vec3(val) {
                prim.scale = v;
            }
        }
        "size" => prim.size = val.parse::<f32>().ok(),
        "radius" => prim.radius = val.parse::<f32>().ok(),
        "height" => prim.height = val.parse::<f32>().ok(),
        "primvars:displayColor" => {
            if let Some(v) = parse_first_vec3_in_array(val) {
                prim.color = Some(v);
            }
        }
        "physics:mass" => prim.mass = val.parse::<f32>().ok(),
        "physics:staticFriction" | "physics:dynamicFriction" => {
            if let Ok(f) = val.parse::<f32>() {
                prim.friction = Some(match prim.friction {
                    Some(prev) => 0.5 * (prev + f),
                    None => f,
                });
            }
        }
        "physics:restitution" => prim.restitution = val.parse::<f32>().ok(),
        "points" => prim.points = parse_vec3_array(val),
        "faceVertexCounts" => {
            prim.face_vertex_counts = parse_u32_array(val)
                .into_iter()
                .map(|v| v as usize)
                .collect();
        }
        "faceVertexIndices" => prim.face_vertex_indices = parse_u32_array(val),
        _ => {}
    }
}

fn extract_quoted(s: &str) -> Option<String> {
    let start = s.find('"')? + 1;
    let end = s[start..].find('"')? + start;
    Some(s[start..end].to_string())
}

fn parse_vec3(s: &str) -> Option<[f32; 3]> {
    let inner = s.strip_prefix('(')?.strip_suffix(')')?;
    let mut it = inner.split(',').map(|p| p.trim().parse::<f32>().ok());
    Some([it.next()??, it.next()??, it.next()??])
}

fn parse_first_vec3_in_array(s: &str) -> Option<[f32; 3]> {
    parse_vec3_array(s).into_iter().next()
}

fn parse_vec3_array(s: &str) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        rest = &rest[open..];
        let Some(close) = rest.find(')') else { break };
        if let Some(v) = parse_vec3(&rest[..=close]) {
            out.push(v);
        }
        rest = &rest[close + 1..];
    }
    out
}

fn parse_u32_array(s: &str) -> Vec<u32> {
    let Some(start) = s.find('[') else {
        return Vec::new();
    };
    let Some(end) = s[start..].find(']') else {
        return Vec::new();
    };
    s[start + 1..start + end]
        .split(',')
        .filter_map(|p| p.trim().parse::<u32>().ok())
        .collect()
}
