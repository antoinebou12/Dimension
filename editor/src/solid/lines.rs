//! Lines of the debug view and of the selection.

use super::Solid;
use super::build::{Actor, Place};
use super::document::{Document, Kind};
use super::draw::tint;
use super::sensors::sides;
use super::store::Store;
use crate::space::{Drawing, Space};
use crate::viewport::math::{
    Quat, Vec3, X, Y, Z, add, beside, dot, length, mul, scale, sub, turn, unit,
};
use physics::{CollisionShape, WorldShape, inspect::JointKind};
use render::studio::OverlayVertex;
use std::collections::HashMap;
use std::f32::consts::TAU;

const ORANGE: Vec3 = [1.0, 0.35, 0.05];
pub const YELLOW: Vec3 = [1.0, 0.75, 0.1];
const CYAN: Vec3 = [0.05, 0.7, 1.0];
const VIOLET: Vec3 = [0.6, 0.25, 1.0];
pub const GREEN: Vec3 = [0.1, 0.9, 0.35];
pub const BLUE: Vec3 = [0.15, 0.3, 0.9];
pub const RED: Vec3 = [1.0, 0.12, 0.1];
const WHITE: Vec3 = [0.9, 0.9, 0.9];

pub struct Ink<'a>(pub &'a mut Vec<OverlayVertex>);

impl Ink<'_> {
    pub fn line(&mut self, a: Vec3, b: Vec3, color: Vec3, alpha: f32) {
        let [r, g, bl] = color;
        self.0.extend([a, b].map(|position| OverlayVertex {
            position,
            color: [r, g, bl, alpha],
        }));
    }

    fn cross(&mut self, at: Vec3, size: f32, color: Vec3) {
        for axis in [X, Y, Z] {
            let arm = scale(axis, size);
            self.line(sub(at, arm), add(at, arm), color, 1.0);
        }
    }

    pub fn arrow(&mut self, from: Vec3, way: Vec3, color: Vec3) {
        let long = length(way);
        let Some(along) = unit(way).filter(|_| long > 1e-3) else {
            return;
        };
        let tip = add(from, way);
        self.line(from, tip, color, 1.0);
        let head = (0.25 * long).min(0.08);
        let (u, v) = beside(along);
        for side in [u, scale(u, -1.0), v, scale(v, -1.0)] {
            let back = add(scale(along, -head), scale(side, 0.45 * head));
            self.line(tip, add(tip, back), color, 1.0);
        }
    }

    fn cuboid(&mut self, [low, high]: [Vec3; 2], place: &Place, color: Vec3, alpha: f32) {
        let corner = |i: usize| {
            place.apply([0, 1, 2].map(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }))
        };
        for i in 0..8 {
            for k in (0..3).filter(|k| i >> k & 1 == 0) {
                self.line(corner(i), corner(i | 1 << k), color, alpha);
            }
        }
    }

    pub fn circle(&mut self, center: Vec3, [u, v]: [Vec3; 2], color: Vec3, alpha: f32) {
        let at = |i: u32| {
            let (sin, cos) = (TAU * i as f32 / 24.0).sin_cos();
            add(center, add(scale(u, cos), scale(v, sin)))
        };
        (0..24).for_each(|i| self.line(at(i), at(i + 1), color, alpha));
    }

    fn collider(&mut self, shape: &CollisionShape, place: &Place) {
        let axes = |radius: f32, q: Quat| [X, Y, Z].map(|a| turn(q, scale(a, radius)));
        match shape {
            CollisionShape::HalfSpace => {}
            CollisionShape::Sphere { radius } => {
                let [x, y, z] = axes(*radius, place.q);
                [[x, y], [y, z], [z, x]]
                    .into_iter()
                    .for_each(|p| self.circle(place.at, p, GREEN, 0.9));
            }
            CollisionShape::Capsule {
                radius,
                half_height,
            } => {
                let [x, y, z] = axes(*radius, place.q);
                let ends = [-1.0, 1.0].map(|s| place.apply([0.0, s * half_height, 0.0]));
                for end in ends {
                    [[x, y], [y, z], [z, x]]
                        .into_iter()
                        .for_each(|p| self.circle(end, p, GREEN, 0.9));
                }
                for side in [x, z, scale(x, -1.0), scale(z, -1.0)] {
                    self.line(add(ends[0], side), add(ends[1], side), GREEN, 0.9);
                }
            }
            CollisionShape::Box { half_extents: h } => {
                self.cuboid([scale(*h, -1.0), *h], place, GREEN, 0.9);
            }
            CollisionShape::Cylinder { .. } | CollisionShape::TaperedCapsule { .. } => {
                let shape = WorldShape::new(shape, place.at, &place.q);
                let ends = match &shape {
                    WorldShape::Cylinder(c) => [(c.a, c.radius_a), (c.b, c.radius_b)],
                    WorldShape::TaperedCapsule(c) => [(c.a, c.radius_a), (c.b, c.radius_b)],
                    _ => return,
                };
                for (end, radius) in ends {
                    let [x, _, z] = axes(radius, place.q);
                    self.circle(end, [x, z], GREEN, 0.9);
                }
                for side in [X, Z, scale(X, -1.0), scale(Z, -1.0)] {
                    let [a, b] = ends.map(|(p, r)| add(p, turn(place.q, scale(side, r))));
                    self.line(a, b, GREEN, 0.9);
                }
            }
            CollisionShape::Group(all) => {
                for part in &all.parts {
                    let at = Place {
                        at: place.apply(part.at),
                        q: mul(place.q, part.q),
                    };
                    self.collider(&part.shape, &at);
                }
            }
            CollisionShape::Mesh(mesh) => {
                for t in mesh.triangles() {
                    let [a, b, c] = t.map(|v| place.apply(mesh.positions()[v as usize]));
                    [(a, b), (b, c), (c, a)]
                        .into_iter()
                        .for_each(|(p, q)| self.line(p, q, GREEN, 0.4));
                }
            }
            CollisionShape::Polyhedron(solid) => self.solid(solid, place, GREEN),
            CollisionShape::HeightField(field) => {
                for i in 0..field.count()[0] {
                    for k in 0..field.count()[1] {
                        let at = |i, k| place.apply(field.corner(i, k));
                        if i > 0 {
                            self.line(at(i - 1, k), at(i, k), GREEN, 0.7);
                        }
                        if k > 0 {
                            self.line(at(i, k - 1), at(i, k), GREEN, 0.7);
                        }
                    }
                }
            }
            CollisionShape::Compound(all) => {
                for (k, (solid, center)) in all.parts.iter().enumerate() {
                    let at = Place {
                        at: place.apply(*center),
                        q: place.q,
                    };
                    self.solid(solid, &at, tint(k as u32));
                }
            }
        }
    }

    fn solid(&mut self, solid: &collision::Polyhedron, place: &Place, color: Vec3) {
        for face in solid.faces() {
            let c = face.corners;
            for k in 0..c.len() {
                let (a, b) = (c[k], c[(k + 1) % c.len()]);
                if a < b {
                    let [a, b] = [a, b].map(|i| place.apply(solid.vertices()[i as usize]));
                    self.line(a, b, color, 0.9);
                }
            }
        }
    }
}

impl Solid {
    pub(super) fn draw_lines(
        &self,
        store: &mut Store,
        scene: &Document,
        selection: &[u32],
        out: &mut Drawing,
    ) {
        let debug = &self.doc.debug;
        let world = &self.world;
        let bodies = &world.state.rigid_bodies;
        if debug.field {
            self.draw_field(&mut Ink(&mut out.lines));
        }
        let top = &mut Ink(&mut out.lines_on_top);
        if debug.contacts || debug.forces {
            for c in world.contact_points() {
                if debug.contacts {
                    top.cross(c.point, 0.025, ORANGE);
                    top.arrow(c.point, scale(c.normal, 0.14), ORANGE);
                }
                if debug.forces {
                    top.arrow(c.point, scale(c.force, 0.01 * debug.arrows), YELLOW);
                }
            }
            if debug.contacts {
                for c in &world.integrator.particle_contacts {
                    top.cross(world.state.particles[c.particle].x, 0.012, ORANGE);
                }
            }
        }
        for (id, curve) in self.curves() {
            let chosen = selection.contains(&id);
            let ink = &mut Ink(if chosen {
                &mut out.lines_on_top
            } else {
                &mut out.lines
            });
            for ends in curve.windows(2) {
                ink.line(ends[0], ends[1], VIOLET, if chosen { 1.0 } else { 0.8 });
            }
        }
        let top = &mut Ink(&mut out.lines_on_top);
        if debug.boxes || debug.sleeping {
            for (body, bounds) in bodies.iter().zip(world.body_boxes()) {
                let Some(b) = bounds else {
                    continue;
                };
                if debug.sleeping && body.sleeping {
                    top.cuboid([b.min, b.max], &Place::HOME, BLUE, 1.0);
                } else if debug.boxes {
                    top.cuboid([b.min, b.max], &Place::HOME, WHITE, 0.5);
                }
            }
        }
        if debug.tree {
            for part in world.tree_boxes() {
                let faint = 0.75_f32.powi(part.depth as i32).max(0.15);
                let color = if part.leaf { CYAN } else { VIOLET };
                top.cuboid(
                    [part.bounds.min, part.bounds.max],
                    &Place::HOME,
                    color,
                    faint,
                );
            }
        }
        if debug.islands {
            self.draw_islands(top);
        }
        if debug.velocities || debug.centers {
            for body in bodies
                .iter()
                .filter(|b| b.inv_mass > 0.0 || b.v != [0.0; 3])
            {
                if debug.velocities {
                    top.arrow(body.x, scale(body.v, debug.arrows), CYAN);
                    top.arrow(body.x, scale(body.omega, 0.5 * debug.arrows), VIOLET);
                }
                if debug.centers && body.inv_mass > 0.0 {
                    top.cross(body.x, 0.06, YELLOW);
                }
            }
        }
        if debug.colliders {
            for body in bodies {
                top.collider(&body.shape, &Place::of_body(body));
            }
        }
        if debug.joints {
            for joint in world.joint_lines() {
                let color = match joint.kind {
                    JointKind::Ball => GREEN,
                    JointKind::Hinge | JointKind::Joint => CYAN,
                    JointKind::Weld => WHITE,
                    JointKind::Spring => YELLOW,
                };
                let [a, p, q, b] = joint.points;
                top.line(a, p, color, 0.6);
                top.line(p, q, color, 1.0);
                top.line(q, b, color, 0.6);
                top.cross(p, 0.03, color);
                if let Some(axis) = joint.axis {
                    top.line(
                        sub(p, scale(axis, 0.2)),
                        add(p, scale(axis, 0.2)),
                        color,
                        1.0,
                    );
                }
            }
        }
        if debug.tets {
            self.draw_tets(top);
        }
        if debug.seams {
            self.draw_seams(store, scene, top);
        }
        for id in selection {
            self.draw_selected(scene, *id, top);
        }
        let cameras = scene
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, Kind::Camera { .. }));
        for node in cameras.filter(|n| scene.is_shown(n)) {
            self.draw_camera(node.id, scene, out);
        }
    }

    /// A box around each body and a line to the middle of its island, all in one color.
    fn draw_islands(&self, ink: &mut Ink<'_>) {
        let islands = self.world.islands();
        let bodies = &self.world.state.rigid_bodies;
        let mut middles: HashMap<usize, (Vec3, f32)> = HashMap::new();
        for (body, island) in bodies.iter().zip(&islands.of_body) {
            if let Some(island) = island {
                let sum = middles.entry(*island).or_insert(([0.0; 3], 0.0));
                *sum = (add(sum.0, body.x), sum.1 + 1.0);
            }
        }
        for ((body, bounds), island) in bodies
            .iter()
            .zip(self.world.body_boxes())
            .zip(&islands.of_body)
        {
            let (Some(island), Some(b)) = (island, bounds) else {
                continue;
            };
            let color = tint(*island as u32);
            ink.cuboid([b.min, b.max], &Place::HOME, color, 1.0);
            let (sum, count) = middles[island];
            ink.line(body.x, scale(sum, 1.0 / count), color, 0.8);
        }
    }

    fn draw_tets(&self, ink: &mut Ink<'_>) {
        for body in &self.world.state.soft_bodies {
            let at = |i: usize| self.world.state.particles[body.particle_offset + i].x;
            let mut edges = Vec::with_capacity(6 * body.mesh.tets.len());
            for t in &body.mesh.tets {
                for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
                    edges.push((t[a].min(t[b]), t[a].max(t[b])));
                }
            }
            edges.sort_unstable();
            edges.dedup();
            for (a, b) in edges {
                ink.line(at(a), at(b), CYAN, 0.55);
            }
        }
    }

    /// Edges where the texture does not go on from one triangle to the next.
    fn draw_seams(&self, store: &mut Store, scene: &Document, ink: &mut Ink<'_>) {
        for node in scene
            .nodes
            .iter()
            .filter(|n| n.kind.is_body() && scene.is_shown(n))
        {
            let Some(part) = self.cast.actor(node.id).and_then(|a| a.parts.first()) else {
                continue;
            };
            let place = part.place(&self.world.state.rigid_bodies[part.body]);
            let at = |i: u32| {
                let p = part.form.surface.points[i as usize];
                place.apply([0, 1, 2].map(|k| p[k] * part.size[k]))
            };
            let uvs = store.look(&part.form, &node.uv).uvs;
            for [a, b] in seams(&part.form.surface.triangles, &uvs) {
                ink.line(at(a), at(b), ORANGE, 1.0);
            }
        }
    }

    fn draw_camera(&self, id: u32, scene: &Document, out: &mut Drawing) {
        let Some(node) = scene.node(id) else {
            return;
        };
        let (Kind::Camera { fov, .. }, Some(target)) = (&node.kind, self.aim(node)) else {
            return;
        };
        let Some(at) = self.place(id).map(|p| p.at) else {
            return;
        };
        let along = unit(sub(target, at)).unwrap_or([0.0, 0.0, -1.0]);
        // Who looks through it would only see its frame.
        let looks = unit(sub(target, out.eye)).unwrap_or([0.0; 3]);
        if dot(along, looks) > 0.998 || length(sub(at, out.eye)) < 0.8 {
            return;
        }
        let mut ink = Ink(&mut out.lines);
        let [right, up] = sides(along);
        let half = 0.35 * (0.5 * fov.to_radians()).tan();
        let corner = |x: f32, y: f32| {
            let side = add(scale(right, 1.6 * half * x), scale(up, half * y));
            add(at, add(scale(along, 0.35), side))
        };
        let ring = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        for k in 0..4 {
            ink.line(at, ring[k], WHITE, 0.8);
            ink.line(ring[k], ring[(k + 1) % 4], WHITE, 0.8);
        }
        let roof = add(at, add(scale(along, 0.35), scale(up, 1.5 * half)));
        ink.line(ring[3], roof, WHITE, 0.8);
        ink.line(ring[2], roof, WHITE, 0.8);
    }

    /// What no outline shows: joints, decals, and the way of a robot.
    fn draw_selected(&self, scene: &Document, id: u32, ink: &mut Ink<'_>) {
        let (Some(node), Some(place)) = (scene.node(id), self.place(id)) else {
            return;
        };
        match &node.kind {
            Kind::Joint { a, b, axis, .. } => {
                for other in [a, b]
                    .into_iter()
                    .flatten()
                    .filter_map(|id| self.place(*id))
                {
                    ink.line(place.at, other.at, GREEN, 0.9);
                }
                ink.cross(place.at, 0.06, GREEN);
                let axis = turn(place.q, scale(unit(*axis).unwrap_or(Y), 0.35));
                ink.line(sub(place.at, axis), add(place.at, axis), CYAN, 1.0);
            }
            Kind::Decal { size, depth, .. } => {
                let [x, y, z] = node.transform.scale;
                let half = [0.5 * size * x, 0.5 * depth * y, 0.5 * size * z];
                ink.cuboid([scale(half, -1.0), half], &place, YELLOW, 0.8);
            }
            Kind::Cloud { size, .. } => {
                let half = [0, 1, 2].map(|k| 0.5 * size[k] * node.transform.scale[k]);
                ink.cuboid([scale(half, -1.0), half], &place, WHITE, 0.6);
            }
            Kind::Robot { waypoints, .. } => {
                for (k, p) in waypoints.iter().enumerate() {
                    ink.cross(*p, 0.05, YELLOW);
                    ink.line(*p, waypoints[(k + 1) % waypoints.len()], YELLOW, 0.8);
                }
            }
            Kind::Group => ink.cross(place.at, 0.12, WHITE),
            _ => {}
        }
        if let Some(actor) = self.cast.actor(id) {
            self.draw_sheet_pins(actor, ink);
        }
    }

    fn draw_sheet_pins(&self, actor: &Actor, ink: &mut Ink<'_>) {
        if let Some(range) = actor.particles.clone() {
            for p in self.world.state.particles[range]
                .iter()
                .filter(|p| p.inv_mass == 0.0)
            {
                ink.cross(p.x, 0.03, YELLOW);
            }
        }
    }
}

/// Edges, as pairs of points, whose two triangles have different texture coordinates there.
pub fn seams(triangles: &[[u32; 3]], uvs: &[super::shape::Uvs]) -> Vec<[u32; 2]> {
    let mut seen: HashMap<[u32; 2], [[f32; 2]; 2]> = HashMap::with_capacity(2 * triangles.len());
    let mut seams = Vec::new();
    for (t, uv) in triangles.iter().zip(uvs) {
        for k in 0..3 {
            let (i, j) = (k, (k + 1) % 3);
            let (i, j) = if t[i] < t[j] { (i, j) } else { (j, i) };
            let edge = [t[i], t[j]];
            let here = [uv[i], uv[j]];
            if let Some(there) = seen.insert(edge, here) {
                let gap = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
                if gap(here[0], there[0]) + gap(here[1], there[1]) > 1e-4 {
                    seams.push(edge);
                }
            }
        }
    }
    seams
}
