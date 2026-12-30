//! Adds models, robots, entity tables and skies from files to the scene.
//!
//! All formats become a [`Stage`] first, except for robots, whose joints it does not know.

use super::Solid;
use super::build::{Place, extent, turned_bounds};
use super::catalog::{Maker, PALETTE, plain};
use super::document::{Color, Document, Joined, Kind, Lamp, Material, Motion, Node};
use super::draw::union;
use super::live::Carry;
use super::primitives;
use super::shape::{Shape, Surface, bounds_of};
use super::sky::Picture;
use super::stage::down;
use super::store::Store;
use crate::viewport::math::{
    Quat, Vec3, X, about, add, cross, dot, inverse, mul, scale, sub, turn, unit,
};
use algorithms::robots::pose::Pose as Frame;
use algorithms::robots::urdf::{self, Geometry, Robot};
use exchange::ecs::World;
use exchange::stage::{self, LightKind, Mesh, Shape as Collides, Stage};
use exchange::{read_glb, read_usda};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::fmt::Display;

/// More triangles than this would stop the simulation for good.
const MOST: usize = 2_000_000;
/// Models without a unit get this size in meters if theirs makes no sense.
const FIT: f32 = 1.6;

type Added = Result<(Vec<u32>, String), String>;

/// `p ↦ x·p₀ + y·p₁ + z·p₂ + at`, with the columns x, y and z.
#[derive(Clone, Copy)]
struct Affine {
    columns: [Vec3; 3],
    at: Vec3,
}

impl Affine {
    fn of(node: &stage::Node) -> Self {
        let [x, y, z, w] = node.rotation;
        let axis = |k: usize| {
            let mut way = [0.0; 3];
            way[k] = node.scale[k];
            turn([w, x, y, z], way)
        };
        Self {
            columns: [axis(0), axis(1), axis(2)],
            at: node.translation,
        }
    }

    fn way(&self, v: Vec3) -> Vec3 {
        let [x, y, z] = self.columns;
        add(add(scale(x, v[0]), scale(y, v[1])), scale(z, v[2]))
    }

    fn after(&self, inner: &Self) -> Self {
        Self {
            columns: inner.columns.map(|c| self.way(c)),
            at: add(self.way(inner.at), self.at),
        }
    }

    /// The place without stretching, and the columns of what remains for the mesh.
    fn split(&self) -> Option<(Place, [Vec3; 3])> {
        let x = unit(self.columns[0])?;
        let y = unit(sub(self.columns[1], scale(x, dot(self.columns[1], x))))?;
        let z = cross(x, y);
        let rest = self.columns.map(|c| [dot(x, c), dot(y, c), dot(z, c)]);
        let volume = dot(cross(rest[0], rest[1]), rest[2]);
        let place = Place {
            at: self.at,
            q: quaternion([x, y, z]),
        };
        (volume.abs() > 1e-15).then_some((place, rest))
    }
}

/// The rotation that turns the axes into these.
fn quaternion([x, y, z]: [Vec3; 3]) -> Quat {
    let squares = [
        1.0 + x[0] + y[1] + z[2],
        1.0 + x[0] - y[1] - z[2],
        1.0 - x[0] + y[1] - z[2],
        1.0 - x[0] - y[1] + z[2],
    ];
    let largest = (0..4).max_by(|a, b| squares[*a].total_cmp(&squares[*b]));
    let q = match largest {
        Some(1) => [y[2] - z[1], squares[1], x[1] + y[0], z[0] + x[2]],
        Some(2) => [z[0] - x[2], x[1] + y[0], squares[2], y[2] + z[1]],
        Some(3) => [x[1] - y[0], z[0] + x[2], y[2] + z[1], squares[3]],
        _ => [squares[0], y[2] - z[1], z[0] - x[2], x[1] - y[0]],
    };
    let long = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    q.map(|v| v / long)
}

impl Solid {
    pub(super) fn import_file(&mut self, name: &str, bytes: &[u8]) -> Added {
        let lower = name.to_lowercase();
        let ends = |ending: &str| lower.ends_with(ending);
        let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let stem = file
            .split('.')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Model");
        if ends(".hdr") {
            self.doc.sky.picture = Some(Picture::new(bytes.to_vec()).map_err(|e| wrong(file, e))?);
            return Ok((Vec::new(), format!("{file} lights the scene now")));
        }
        let text = || std::str::from_utf8(bytes).map_err(|_| wrong(file, "this is not text"));
        self.go_on();
        self.keep_pieces();
        let mut doc = self.doc.clone();
        let floor = self.landing();
        let store = self.store.get_mut();
        let (ids, message) = if ends(".urdf") {
            add_robot(&mut doc, text()?, floor).map_err(|e| wrong(file, e))?
        } else {
            let (stage, is_model) = if ends(".glb") || ends(".gltf") {
                (read_glb(bytes).map_err(|e| wrong(file, e))?, false)
            } else if ends(".usda") {
                (read_usda(text()?).map_err(|e| wrong(file, e))?, false)
            } else if ends(".ecs.json") {
                let world = World::from_json(text()?).and_then(|world| world.to_stage());
                (world.map_err(|e| wrong(file, e))?, false)
            } else if ends(".obj") {
                let data = parse::obj::parse(bytes, None).map_err(|e| wrong(file, e))?;
                (model(&data.meshes), true)
            } else if ends(".stl") {
                let mesh = parse::stl::parse(bytes).map_err(|e| wrong(file, e))?;
                (model(&[mesh]), true)
            } else {
                return Err(wrong(
                    file,
                    "the 3D space opens .json, .glb, .gltf, .usda, .urdf, .obj, .stl, .hdr and \
                     .ecs.json",
                ));
            };
            exchange::check(&stage).map_err(|e| wrong(file, e))?;
            add_stage(&mut doc, store, &stage, stem, is_model, floor).map_err(|e| wrong(file, e))?
        };
        self.doc = doc;
        self.rebuild(&Carry::default(), true);
        Ok((ids, message))
    }
}

fn wrong(file: &str, why: impl Display) -> String {
    format!("{file}: {why}")
}

/// Meshes from formats that know neither objects nor units, as one object.
fn model(parts: &[parse::mesh::Mesh]) -> Stage {
    let mut mesh = Mesh::default();
    for vertex in parts.iter().flat_map(|m| &m.vertices) {
        let [p, n] =
            [&vertex.position.coords, &vertex.normal].map(|v| [v.get(0), v.get(1), v.get(2)]);
        mesh.positions.push(p);
        mesh.normals.push(n);
        // These formats count the picture from the bottom.
        mesh.uvs.push([vertex.uv.0, 1.0 - vertex.uv.1]);
    }
    let count = mesh.positions.len() as u32 / 3;
    mesh.triangles = (0..count).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
    if mesh.uvs.windows(2).all(|w| w[0] == w[1]) {
        mesh.uvs.clear();
    }
    let low = |k: usize| mesh.positions.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
    let high = |k: usize| mesh.positions.iter().map(|p| p[k]).fold(f32::MIN, f32::max);
    let long = [0, 1, 2]
        .map(|k| high(k) - low(k))
        .into_iter()
        .fold(0.0, f32::max);
    let size = if (0.05..=4.0).contains(&long) || long <= 0.0 {
        1.0
    } else {
        FIT / long
    };
    Stage {
        nodes: vec![stage::Node {
            mesh: Some(0),
            scale: [size; 3],
            ..stage::Node::default()
        }],
        meshes: vec![mesh],
        ..Stage::default()
    }
}

/// The triangles of a mesh under a stretch, or nothing if none has an area.
fn surface(mesh: &Mesh, stretch: &[Vec3; 3]) -> Option<Shape> {
    let affine = Affine {
        columns: *stretch,
        at: [0.0; 3],
    };
    let [x, y, z] = *stretch;
    let mirrors = dot(cross(x, y), z) < 0.0;
    // Normals turn with the cofactors.
    let side = if mirrors { -1.0 } else { 1.0 };
    let normals = Affine {
        columns: [cross(y, z), cross(z, x), cross(x, y)].map(|c| scale(c, side)),
        at: [0.0; 3],
    };
    let mut out = Surface {
        points: mesh.positions.iter().map(|p| affine.way(*p)).collect(),
        triangles: mesh.triangles.clone(),
        ..Surface::default()
    };
    if !mesh.uvs.is_empty() {
        out.uvs = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| mesh.uvs[i as usize]))
            .collect();
    }
    let turned: Option<Vec<Vec3>> = mesh.normals.iter().map(|n| unit(normals.way(*n))).collect();
    if let Some(turned) = turned.filter(|n| !n.is_empty()) {
        out.normals = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| turned[i as usize]))
            .collect();
    }
    if mirrors {
        out.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        out.uvs.iter_mut().for_each(|t| t.swap(1, 2));
        out.normals.iter_mut().for_each(|t| t.swap(1, 2));
    }
    let [low, high] = bounds_of(&out.points);
    let size = sub(high, low).into_iter().fold(0.0, f32::max);
    out.weld(size * 1e-5);
    if out.triangles.is_empty() {
        return None;
    }
    let shape = Shape::new(out);
    if shape.is_closed() && shape.surface.volume() < 0.0 {
        let mut turned = shape.surface.clone();
        turned.face_outward();
        return Some(Shape::new(turned));
    }
    Some(shape)
}

/// Whether a mesh is really the simple shape that it collides as. Those can be changed more easily.
fn simple(shape: &Shape, collides: Option<Collides>) -> Option<Kind> {
    let [low, high] = shape.bounds;
    let near = |a: f32, b: f32| (a - b).abs() <= 1e-3 * (a.abs() + b.abs()) + 1e-6;
    if !(0..3).all(|k| near(low[k], -high[k])) {
        return None;
    }
    let points = &shape.surface.points;
    match collides? {
        Collides::Box { .. } => {
            let at_corner = |p: &Vec3| (0..3).all(|k| near(p[k].abs(), high[k]));
            points.iter().all(at_corner).then_some(Kind::Box {
                size: scale(high, 2.0),
            })
        }
        Collides::Sphere { .. } => {
            let radius = high[1];
            let on_it = |p: &Vec3| near(dot(*p, *p).sqrt(), radius);
            points.iter().all(on_it).then_some(Kind::Sphere { radius })
        }
        Collides::Capsule { .. } => {
            let (radius, half) = (high[0], high[1] - high[0]);
            let on_it = |p: &Vec3| {
                let y = p[1] - p[1].clamp(-half, half);
                near(dot([p[0], y, p[2]], [p[0], y, p[2]]).sqrt(), radius)
            };
            (half > 0.0 && points.iter().all(on_it)).then_some(Kind::Capsule {
                radius,
                height: 2.0 * half,
            })
        }
        _ => None,
    }
}

fn material(source: Option<&stage::Material>, number: usize) -> Material {
    let Some(source) = source else {
        return plain(PALETTE[number % PALETTE.len()], 0.5);
    };
    let [r, g, b, opacity] = source.base_color;
    let glow = source.emissive.iter().fold(0.0_f32, |a, b| a.max(*b));
    Material {
        color: Color::from_linear([r, g, b]),
        opacity: opacity.clamp(0.0, 1.0),
        metal: source.metallic.clamp(0.0, 1.0),
        roughness: source.roughness.clamp(0.0, 1.0),
        coat: source.clearcoat.clamp(0.0, 1.0),
        glow: glow.clamp(0.0, 100.0),
        glow_color: Color::from_linear(scale(source.emissive, 1.0 / glow.max(1e-6))),
        ..Material::default()
    }
}

fn add_stage(
    doc: &mut Document,
    store: &mut Store,
    stage: &Stage,
    stem: &str,
    is_model: bool,
    floor: Vec3,
) -> Added {
    let count: usize = stage
        .nodes
        .iter()
        .filter_map(|n| Some(stage.meshes[n.mesh?].triangles.len()))
        .sum();
    if count > MOST {
        return Err(format!(
            "it has {count} triangles, and more than {MOST} are too many"
        ));
    }
    // Only some formats say what moves.
    let told = stage
        .nodes
        .iter()
        .any(|n| n.body.is_some_and(|b| b.dynamic));
    let mut world: Vec<Affine> = Vec::with_capacity(stage.nodes.len());
    let mut found: Vec<Option<(Place, Kind, Option<Shape>)>> = Vec::new();
    let mut shapes: HashMap<(usize, [[u32; 3]; 3]), Option<Shape>> = HashMap::new();
    let mut water = 0;
    for node in &stage.nodes {
        let own = Affine::of(node);
        let at = node.parent.map_or(own, |parent| world[parent].after(&own));
        world.push(at);
        found.push(None);
        let collides = node.body.map(|b| b.shape);
        let is_known_floor = collides == Some(Collides::Plane)
            && doc
                .nodes
                .iter()
                .any(|n| matches!(n.kind, Kind::Ground { .. }));
        if collides == Some(Collides::Fluid) {
            water += 1;
            continue;
        }
        if is_known_floor || !node.visible {
            continue;
        }
        let Some((place, stretch)) = at.split() else {
            continue;
        };
        *found.last_mut().unwrap() = if collides == Some(Collides::Plane) {
            Some((place, Kind::Ground { size: 40.0 }, None))
        } else if let Some(mesh) = node.mesh {
            let key = (mesh, stretch.map(|c| c.map(f32::to_bits)));
            let shape = shapes
                .entry(key)
                .or_insert_with(|| surface(&stage.meshes[mesh], &stretch));
            shape.clone().map(|shape| match simple(&shape, collides) {
                Some(kind) => (place, kind, None),
                None => (place, Kind::Mesh, Some(shape)),
            })
        } else {
            let light = node.light.filter(|_| node.name != "Sun of the sky");
            light.map(|light| (place, lamp(&stage.lights[light]), None))
        };
    }

    let bodies = found.iter().flatten().filter(|f| f.1.is_body()).count();
    let all = found.iter().flatten().count();
    if all == 0 {
        return Err("there is nothing in it that can be shown".into());
    }
    // Groups stay if something is below them.
    let mut useful: Vec<bool> = found.iter().map(Option::is_some).collect();
    for i in (0..useful.len()).rev() {
        if let Some(parent) = stage.nodes[i].parent.filter(|_| useful[i]) {
            useful[parent] = true;
        }
    }
    let mut maker = Maker::new(doc);
    let root = (all > 1).then(|| maker.group(stem));
    let mut id_of: Vec<Option<u32>> = Vec::with_capacity(found.len());
    for (i, (node, found)) in stage.nodes.iter().zip(found).enumerate() {
        let above = node.parent.and_then(|p| id_of[p]).or(root);
        if !useful[i] || (all == 1 && found.is_none()) {
            id_of.push(above);
            continue;
        }
        let name = if all == 1 || node.name.is_empty() {
            stem
        } else {
            &node.name
        };
        let (place, kind, shape) = found.unwrap_or_else(|| {
            let place = world[i].split().map_or(Place::HOME, |s| s.0);
            (place, Kind::Group, None)
        });
        let paint = node.material.map(|m| &stage.materials[m]);
        let id = maker.add(name, kind, |new| {
            new.parent = above;
            place.write(&mut new.transform);
            new.source = stem.into();
            new.tags.clone_from(&node.tags);
            new.uv.repeat = paint.map_or(1.0, |m| m.uv_scale[0]).clamp(0.01, 1000.0);
            if let Kind::Light { .. } = new.kind {
                new.transform.set_turn(mul(place.q, inverse(down())));
            } else {
                new.material = material(paint, i);
            }
            let closed = shape.as_ref().is_some_and(|s| s.is_closed());
            new.shape = shape;
            move_as(new, node.body.as_ref(), told, bodies == 1, closed);
        });
        id_of.push(Some(id));
    }

    let made = maker.made;
    if is_model || !told {
        let bounds = made.iter().filter_map(|id| {
            let node = doc.node(*id)?;
            Some(turned_bounds(
                &Place::of(&node.transform),
                extent(node, store)?,
            ))
        });
        if let Some([low, high]) = bounds.reduce(union) {
            let middle = [0.5 * (low[0] + high[0]), low[1], 0.5 * (low[2] + high[2])];
            shift(doc, &made, sub(floor, middle));
        }
    }
    let mut message = match all {
        1 => format!("Added {stem} with {count} triangles"),
        _ => format!("Added {stem} with {all} objects and {count} triangles"),
    };
    if !told && bodies > 1 {
        message += ". Its parts stay in place, because the file does not say what moves";
    }
    if !stage.textures.is_empty() {
        message += ". Its pictures are left out";
    }
    if water > 0 {
        message += ". Water is left out";
    }
    Ok((made[..1].to_vec(), message))
}

fn move_as(node: &mut Node, body: Option<&stage::Body>, told: bool, alone: bool, closed: bool) {
    let physics = &mut node.physics;
    physics.motion = match body {
        Some(body) if told => match body.shape {
            Collides::Soft if closed => Motion::Soft,
            Collides::Soft => Motion::Static,
            _ if body.dynamic => Motion::Dynamic,
            _ => Motion::Static,
        },
        _ if alone && !told => Motion::Dynamic,
        _ => Motion::Static,
    };
    if let Some(body) = body {
        if body.mass > 0.0 {
            physics.mass = body.mass;
        }
        physics.friction = body.friction.clamp(0.0, 2.0);
        physics.bounce = body.restitution.clamp(0.0, 1.0);
        physics.velocity = body.velocity;
    }
}

fn lamp(light: &stage::Light) -> Kind {
    let kind = match light.kind {
        LightKind::Sun => Lamp::Sun,
        LightKind::Point => Lamp::Point,
        LightKind::Spot { .. } => Lamp::Spot,
    };
    let brightest = light.color.iter().fold(1e-6_f32, |a, b| a.max(*b));
    let mut out = Kind::lamp(kind);
    if let Kind::Light {
        color,
        intensity,
        range,
        angle,
        blend,
        ..
    } = &mut out
    {
        *color = Color::from_linear(scale(light.color, 1.0 / brightest));
        *intensity = (light.intensity * brightest).clamp(0.0, 1e4);
        *range = light.range.max(0.0);
        if let LightKind::Spot { inner, outer } = light.kind {
            *angle = outer.to_degrees().clamp(1.0, 89.0);
            *blend = (1.0 - inner / outer.max(1e-3)).clamp(0.0, 1.0);
        }
    }
    out
}

fn shift(doc: &mut Document, ids: &[u32], by: Vec3) {
    for id in ids {
        if let Some(node) = doc.node_mut(*id) {
            node.transform.position = add(node.transform.position, by);
        }
    }
}

// ---- Robots

fn place_of(frame: &Frame) -> Place {
    let column = |k: usize| [0, 1, 2].map(|row: usize| frame.turn[row][k] as f32);
    Place {
        at: frame.place.map(|v| v as f32),
        q: quaternion([column(0), column(1), column(2)]),
    }
}

/// Round shapes stand along Z in URDF and along Y here.
fn form(shape: &urdf::Shape) -> (Kind, Place) {
    let place = place_of(&shape.origin);
    let upright = Place {
        q: mul(place.q, about(X, FRAC_PI_2)),
        ..place
    };
    match &shape.geometry {
        Geometry::Box(size) => (
            Kind::Box {
                size: size.map(|v| (v as f32).max(1e-3)),
            },
            place,
        ),
        Geometry::Sphere(radius) => (
            Kind::Sphere {
                radius: (*radius as f32).max(1e-3),
            },
            place,
        ),
        Geometry::Cylinder { radius, length } => (
            Kind::Cylinder {
                radius: (*radius as f32).max(1e-3),
                height: (*length as f32).max(1e-3),
            },
            upright,
        ),
        Geometry::Mesh(_) => (Kind::Box { size: [0.12; 3] }, place),
    }
}

/// All shapes of a link in one mesh, each one a convex part of its own.
fn joined(shapes: &[urdf::Shape]) -> Shape {
    let mut out = Surface::default();
    for shape in shapes {
        let (kind, place) = form(shape);
        let Some(mut part) = primitives::surface(&kind) else {
            continue;
        };
        part.fill_uvs();
        part.normals.clear();
        part.map(|p| place.apply(p));
        let first = out.points.len() as u32;
        out.parts.push(part.points.clone());
        out.points.append(&mut part.points);
        out.triangles
            .extend(part.triangles.iter().map(|t| t.map(|i| i + first)));
        out.uvs.append(&mut part.uvs);
    }
    Shape::new(out)
}

pub(super) fn add_robot(doc: &mut Document, text: &str, floor: Vec3) -> Added {
    let robot = Robot::read(text).map_err(|problems| {
        let lines = problems
            .iter()
            .take(3)
            .map(|p| format!("line {}: {}", p.line, p.text));
        lines.collect::<Vec<_>>().join("; ")
    })?;
    let zeros = vec![0.0; robot.moving().count()];
    let poses = robot.poses(&zeros);
    // Z is up in URDF.
    let base = Place {
        at: [0.0; 3],
        q: about(X, -FRAC_PI_2),
    };
    let mut maker = Maker::new(doc);
    // It hangs on its joints until somebody gives it a path.
    let kind = Kind::Robot {
        waypoints: Vec::new(),
        path_speed: 0.5,
        ik: false,
    };
    let root = maker.add(&robot.name, kind, |_| {});
    let mut parent = vec![root; robot.links.len()];
    let mut ids = vec![root; robot.links.len()];
    let mut low = f32::MAX;
    let order = std::iter::once(robot.root).chain(robot.joints.iter().map(|j| j.child));
    for (number, i) in order.enumerate() {
        if let Some(joint) = robot.joints.iter().find(|j| j.child == i) {
            parent[i] = ids[joint.parent];
        }
        let link = &robot.links[i];
        let shapes = if link.visual.is_empty() {
            &link.collision
        } else {
            &link.visual
        };
        let frame = base.after(&place_of(&poses[i]));
        let (kind, inner, shape) = match &shapes[..] {
            [] => (Kind::Sphere { radius: 0.02 }, Place::HOME, None),
            [one] => {
                let (kind, inner) = form(one);
                (kind, inner, None)
            }
            all => (Kind::Mesh, Place::HOME, Some(joined(all))),
        };
        let place = frame.after(&inner);
        let color = shapes.iter().find_map(|s| s.color);
        ids[i] = maker.add(&link.name, kind, |node| {
            node.parent = Some(parent[i]);
            node.source = "urdf".into();
            place.write(&mut node.transform);
            node.shape = shape;
            node.material = plain(PALETTE[number % PALETTE.len()], 0.45);
            if let Some([r, g, b, a]) = color {
                node.material.color = Color([r, g, b].map(|v| (255.0 * v).round() as u8));
                node.material.opacity = (a as f32).clamp(0.05, 1.0);
            }
            if i == robot.root {
                node.physics.motion = Motion::Static;
            }
            node.physics.mass = link
                .inertial
                .map_or(0.5, |m| (m.mass as f32).clamp(0.01, 1e5));
        });
        for shape in shapes {
            let (kind, inner) = form(shape);
            let points = primitives::surface(&kind).map_or(Vec::new(), |s| s.points);
            let place = frame.after(&inner);
            low = points
                .iter()
                .map(|p| place.apply(*p)[1])
                .fold(low, f32::min);
        }
    }
    let mut slides = 0;
    for joint in &robot.joints {
        let at = base.after(&place_of(&poses[joint.child]));
        let kind = match joint.kind {
            urdf::Kind::Revolute | urdf::Kind::Continuous => Joined::Hinge,
            urdf::Kind::Fixed => Joined::Weld,
            urdf::Kind::Prismatic => {
                slides += 1;
                Joined::Weld
            }
        };
        let id = maker.joint(
            kind,
            [ids[joint.parent], ids[joint.child]],
            at.at,
            Some(root),
        );
        maker.change(id, |node| {
            node.name.clone_from(&joint.name);
            if let Kind::Joint {
                axis,
                limited,
                low,
                high,
                ..
            } = &mut node.kind
            {
                *axis = turn(at.q, joint.axis.map(|v| v as f32));
                *limited = joint.kind == urdf::Kind::Revolute;
                // The others have no end, and a file cannot hold an infinite number.
                if *limited {
                    [*low, *high] = [joint.lower, joint.upper].map(|v| v.to_degrees() as f32);
                }
            }
        });
    }
    let made = maker.made;
    let low = if low == f32::MAX { 0.0 } else { low };
    shift(doc, &made, sub(floor, [0.0, low, 0.0]));

    let mut message = format!(
        "Added the robot {} with {} links and {} joints",
        robot.name,
        robot.links.len(),
        robot.joints.len()
    );
    let is_file = |s: &urdf::Shape| matches!(s.geometry, Geometry::Mesh(_));
    let files = robot
        .links
        .iter()
        .flat_map(|l| &l.visual)
        .filter(|s| is_file(s))
        .count();
    if files > 0 {
        message += &format!(". Small boxes stand for {files} meshes from other files");
    }
    if slides > 0 {
        message += &format!(". {slides} joints that slide are fixed");
    }
    Ok((vec![root], message))
}
