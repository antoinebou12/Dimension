//! What the viewport gets to draw, and what a ray hits.

use super::Solid;
use super::build::{Actor, Part, Place, SoftPart, turned_bounds};
use super::cut::projector;
use super::document::{
    AS_SCENE, Color, Document, Haze, Kind, Lamp, Material, Node, Uv, UvMethod, shading_named,
};
use super::liquid::DROP;
use super::look;
use super::route;
use super::shape::{Key, Shape, Surface, blend, bounds_of};
use super::store::{Store, limit};
use super::vehicle;
use crate::space::{Drawing, Hit, Image, Item};
use crate::viewport::math::{
    Vec3, Y, add, cross, dot, inverse, length, scale, sub, turn, unit, up_to,
};
use collision::ray_triangle;
use exchange::stage::Texture;
use geometry::TriMesh;
use geometry::decal::{DecalMesh, Projector, project_decal};
use physics::CollisionShape;
use render::studio::{Light, LightKind, MeshData, Volume, VolumeKind};
use std::f32::consts::TAU;
use std::sync::Arc;

/// Radius of the ball that stands for an object without a surface.
const DOT: f32 = 0.09;
/// What shows where the paint is gone.
const STEEL: [u8; 3] = [178, 180, 184];
/// Steps between two pictures of the wear while the simulation runs.
const WEAR_STEPS: u64 = 6;

/// Width of a floor in the picture, in meters.
const ENDLESS: f32 = 8000.0;

type Matrix = [[f32; 4]; 4];

/// The picture of the wear of one body.
pub struct Worn {
    revision: u64,
    look: u64,
    steps: u64,
    images: [Image; 2],
}

pub fn matrix(place: &Place, size: Vec3) -> Matrix {
    let axis = |k: usize| {
        let mut way = [0.0; 3];
        way[k] = size[k];
        let [x, y, z] = turn(place.q, way);
        [x, y, z, 0.0]
    };
    let [x, y, z] = place.at;
    [axis(0), axis(1), axis(2), [x, y, z, 1.0]]
}

/// A color that tells numbers apart.
pub fn tint(number: u32) -> Vec3 {
    let hue = (number as f32 * 0.618_034).fract() * 6.0;
    let part = |shift: f32| {
        let away = ((hue + shift) % 6.0 - 3.0).abs() - 1.0;
        0.12 + 0.75 * away.clamp(0.0, 1.0)
    };
    [part(0.0), part(4.0), part(2.0)]
}

pub fn paint(material: &Material, uv: &Uv, textured: bool) -> render::studio::Material {
    let [r, g, b] = material.color.linear();
    render::studio::Material {
        base_color: [r, g, b, material.opacity.min(1.0 - 0.95 * material.glass)],
        refraction: if material.glass > 0.0 {
            material.ior
        } else {
            1.0
        },
        clear: material.clear,
        metallic: material.metal,
        roughness: material.roughness,
        emissive: scale(material.glow_color.linear(), material.glow),
        clearcoat: material.coat,
        clearcoat_roughness: material.coat_roughness,
        normal_strength: if textured { material.bump } else { 0.0 },
        uv_scale: [uv.repeat; 2],
        shading: shading_named(&material.shading),
        ..render::studio::Material::default()
    }
}

/// A coil of one meter from the origin down, one meter wide. Its wire is flat, because the length
/// of a spring stretches it.
pub fn coil() -> MeshData {
    const TURNS: usize = 9;
    const STEPS: usize = 14 * TURNS;
    const SIDES: usize = 6;
    let mut surface = Surface::default();
    for i in 0..=STEPS {
        let angle = TAU * i as f32 / 14.0;
        let y = -(i as f32) / STEPS as f32;
        for k in 0..SIDES {
            let around = TAU * k as f32 / SIDES as f32;
            let r = 1.0 + 0.16 * around.cos();
            let point = [r * angle.cos(), y + 0.013 * around.sin(), r * angle.sin()];
            surface.points.push(point);
        }
    }
    let at = |i: usize, k: usize| (i * SIDES + k % SIDES) as u32;
    for i in 0..STEPS {
        for k in 0..SIDES {
            surface
                .triangles
                .push([at(i, k), at(i, k + 1), at(i + 1, k + 1)]);
            surface
                .triangles
                .push([at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
        }
    }
    let uv = Uv {
        smooth: 90.0,
        ..Uv::default()
    };
    let uvs = look::uvs(&surface, &uv);
    look::build(&surface, &uv, &uvs)
}

/// Stretches the coil from `top` to `bottom`.
fn coil_between(top: Vec3, bottom: Vec3, radius: f32) -> Matrix {
    let way = sub(top, bottom);
    let place = Place {
        at: top,
        q: up_to(unit(way).unwrap_or(Y)),
    };
    matrix(&place, [radius, length(way).max(1e-3), radius])
}

fn decal_mesh(decal: &DecalMesh, points: &[Vec3], normals: &[Vec3]) -> MeshData {
    let triangles = &decal.triangles;
    let uvs: Vec<_> = triangles
        .iter()
        .map(|t| t.map(|i| decal.uvs[i as usize]))
        .collect();
    let normals: Vec<_> = triangles
        .iter()
        .map(|t| t.map(|i| normals[i as usize]))
        .collect();
    look::assemble(points, triangles, &uvs, &normals, |_, _| [1.0; 4])
}

/// The surface of a soft body as it is now, at the outside of the balls of its vertices, with the
/// normals of each triangle.
pub fn soft_surface(points: Vec<Vec3>, soft: &SoftPart) -> (Vec<Vec3>, Vec<[Vec3; 3]>) {
    let mut surface = Surface {
        points,
        triangles: soft.triangles.to_vec(),
        cut: soft.cut.to_vec(),
        ..Surface::default()
    };
    let mut faces = Vec::with_capacity(surface.triangles.len());
    for (t, triangle) in surface
        .triangles
        .iter()
        .enumerate()
        .filter(|(t, _)| !soft.cut[*t])
    {
        let [a, b, c] = surface.corners(t);
        faces.push((
            *triangle,
            unit(cross(sub(b, a), sub(c, a))).unwrap_or([0.0; 3]),
        ));
    }
    // Every plane around a vertex moves out by the radius, however many triangles it has. The small
    // share makes this solvable where all planes are the same.
    let mut planes = vec![([[0.0; 3]; 3], [0.0; 3]); surface.points.len()];
    for (triangle, n) in &faces {
        for i in triangle.map(|i| i as usize) {
            let (squares, sum) = &mut planes[i];
            *squares = [0, 1, 2].map(|k| add(squares[k], scale(*n, n[k])));
            *sum = add(*sum, *n);
        }
    }
    for (p, (mut squares, sum)) in surface.points.iter_mut().zip(planes) {
        let share = 0.01 * (squares[0][0] + squares[1][1] + squares[2][2]);
        (0..3).for_each(|k| squares[k][k] += share);
        let [a, b, c] = squares;
        let volume = dot(a, cross(b, c));
        if volume > 0.0 {
            let way = [cross(b, c), cross(c, a), cross(a, b)].map(|m| dot(sum, m) / volume);
            *p = add(*p, scale(way, soft.radius * (2.0 / length(way)).min(1.0)));
        }
    }
    let normals = look::normals(&surface, 50.0);
    (surface.points, normals)
}

impl Solid {
    pub(super) fn draw_all(&self, selection: &[u32], out: &mut Drawing) {
        let store = &mut *self.store.borrow_mut();
        let scene = self.scene();
        out.lights
            .extend(store.sky(&self.doc.sky).light(&self.doc.sky));
        let mut decals = Vec::new();
        for node in &scene.nodes {
            // A recorded pose shows the present colors.
            let look = self.doc.node(node.id).unwrap_or(node);
            if !scene.is_shown(look) {
                continue;
            }
            match &look.kind {
                Kind::Light { .. } => out.lights.extend(self.light(look)),
                Kind::Decal { layer, .. } => {
                    self.draw_decal(store, scene, look, |item| decals.push((*layer, item)));
                }
                Kind::Cloud { .. } => out.volumes.extend(self.volume(look)),
                _ => {
                    if let Some(actor) = self.cast.actor(node.id) {
                        self.draw_actor(store, look, actor, out);
                    }
                }
            }
        }
        // The renderer draws them in this order.
        decals.sort_by_key(|(layer, _)| *layer);
        out.items.extend(decals.into_iter().map(|(_, item)| item));
        self.draw_crew(store, selection, out);
        self.draw_lines(store, scene, selection, out);
    }

    pub(super) fn light(&self, node: &Node) -> Option<Light> {
        let Kind::Light {
            lamp,
            color,
            intensity,
            range,
            angle,
            blend,
            shadow,
        } = node.kind
        else {
            return None;
        };
        let place = self.place(node.id)?;
        let outer = angle.to_radians();
        let inner = outer * (1.0 - blend);
        Some(Light {
            id: node.id,
            kind: match lamp {
                Lamp::Sun => LightKind::Sun,
                Lamp::Point => LightKind::Point,
                Lamp::Spot => LightKind::Spot { inner, outer },
            },
            position: place.at,
            direction: turn(place.q, [0.0, -1.0, 0.0]),
            color: color.linear(),
            intensity,
            range,
            casts_shadow: shadow,
        })
    }

    fn volume(&self, node: &Node) -> Option<Volume> {
        let Kind::Cloud {
            style,
            size,
            color,
            density,
            scale: width,
            cover,
            softness,
            forward,
            wind,
            steps,
        } = &node.kind
        else {
            return None;
        };
        let place = self.place(node.id)?;
        let stretch = node.transform.scale;
        let time = self.steps as f32 * self.doc.world.dt();
        Some(Volume {
            kind: match style {
                Haze::Fog => VolumeKind::Fog,
                Haze::Cloud => VolumeKind::Cloud,
            },
            center: place.at,
            axes: [0, 1, 2].map(|k| turn(place.q, [0, 1, 2].map(|i| f32::from(i == k)))),
            half: [0, 1, 2].map(|k| 0.5 * size[k] * stretch[k]),
            color: color.linear(),
            density: *density,
            scale: *width,
            cover: *cover,
            softness: *softness,
            forward: *forward,
            drift: scale(*wind, -time),
            steps: *steps,
        })
    }

    fn draw_actor(&self, store: &mut Store, node: &Node, actor: &Actor, out: &mut Drawing) {
        let material = &node.material;
        if let Some(fluid) = actor.fluid {
            return self.draw_fluid(store, node, fluid, out);
        }
        let maps = store.images(material);
        let mut paint = paint(material, &node.uv, maps.is_some());
        let mut maps = maps.map(|m| m.map(Some)).unwrap_or_default();
        if node.physics.wear
            && let Some([base, orm]) = self.worn(store, node, &maps)
        {
            (maps[0], maps[2]) = (Some(base), Some(orm));
            paint.base_color = [1.0, 1.0, 1.0, paint.base_color[3]];
            (paint.metallic, paint.roughness) = (1.0, 1.0);
        }
        // A floor goes on until it fades into the sky.
        let mut wide = 1.0;
        if let Kind::Ground { size } = node.kind {
            paint.fades = size;
            wide = ENDLESS / size.max(1.0);
            paint.uv_scale = paint.uv_scale.map(|v| v * wide);
        }
        let mut item = |key: u64, mesh: Arc<MeshData>, transform, paint| {
            let [base_map, normal_map, orm_map] = maps.clone();
            out.items.push(Item {
                id: node.id,
                key,
                mesh,
                transform,
                material: paint,
                base_map,
                normal_map,
                orm_map,
                tint: tint(node.id),
                casts_shadow: !matches!(node.kind, Kind::Ground { .. }),
                decal: false,
            });
        };
        for (number, part) in actor.parts.iter().enumerate() {
            let look = store.look(&part.form, &node.uv);
            let place = self.part_place(node, number, part);
            let own = vehicle::dress(node, number).map(|m| self::paint(&m, &node.uv, false));
            let paint = own.unwrap_or(paint);
            let [x, y, z] = part.size;
            let size = [x * wide, y, z * wide];
            item(look.key, look.mesh, matrix(&place, size), paint);
        }
        if let Some(soft) = &actor.soft {
            let (points, normals) = soft_surface(self.points_of(actor), soft);
            let mut key = Key::new();
            key.add(soft.tets.key);
            points.iter().flatten().for_each(|v| key.number(*v));
            let shade = |t: usize, _| look::cut_shade(soft.cut[t]);
            let mesh = look::assemble(&points, &soft.triangles, &soft.uvs, &normals, shade);
            item(
                key.done(),
                Arc::new(mesh),
                matrix(&Place::HOME, [1.0; 3]),
                paint,
            );
        }
        if let Some(transform) = self.coil_of(node, actor) {
            let mesh = store.coil.get_or_insert_with(|| Arc::new(coil())).clone();
            item(1, mesh, transform, paint);
        }
    }

    /// Where a part is drawn. The wheels of a vehicle roll.
    pub(super) fn part_place(&self, node: &Node, number: usize, part: &Part) -> Place {
        let body = &self.world.state.rigid_bodies[part.body];
        let turned = vehicle::rolled(node, number, self.rolled(node.id));
        let Some(q) = turned else {
            return part.place(body);
        };
        let inner = Place { at: part.offset, q };
        Place::of_body(body).after(&inner)
    }

    pub(super) fn points_of(&self, actor: &Actor) -> Vec<Vec3> {
        let range = actor.particles.clone().unwrap_or(0..0);
        self.world.state.particles[range]
            .iter()
            .map(|p| p.x)
            .collect()
    }

    /// The coil of a spring, from its upper to its lower end.
    pub(super) fn coil_of(&self, node: &Node, actor: &Actor) -> Option<Matrix> {
        let bodies = &self.world.state.rigid_bodies;
        let radius = match node.kind {
            Kind::Spring { bob, .. } => (0.45 * bob).clamp(0.03, 0.4),
            _ => 0.06,
        };
        if let Kind::Spring {
            length,
            snapped: true,
            ..
        } = node.kind
        {
            let top = &bodies[actor.parts.first()?.body];
            let end = top.to_world([0.0, -0.6 * length, 0.0]);
            return Some(coil_between(top.x, end, radius));
        }
        let [a, b] = actor.coil?.map(|i| bodies[i].x);
        let [high, low] = if a[1] >= b[1] { [a, b] } else { [b, a] };
        Some(coil_between(high, low, radius))
    }

    pub(super) fn worn(
        &self,
        store: &mut Store,
        node: &Node,
        maps: &[Option<Image>; 3],
    ) -> Option<[Image; 2]> {
        let rubbing = self.wear.get(&node.id)?;
        let mut look = Key::new();
        look.look(&node.material);
        let look = look.done();
        let revision = rubbing.map.revision();
        if let Some(worn) = store.worn.get(&node.id) {
            let soon = worn.steps < self.steps && self.steps < worn.steps + WEAR_STEPS;
            if worn.look == look && (worn.revision == revision || soon) {
                return Some(worn.images.clone());
            }
        }
        let m = &node.material;
        let plain = |[r, g, b]: [u8; 3]| Texture {
            name: "plain".into(),
            width: 2,
            height: 2,
            rgba: [r, g, b, 255].repeat(4),
        };
        let map = |k: usize| maps[k].as_ref().map(|image| Texture::clone(&image.texture));
        let byte = |v: f32| (255.0 * v).round() as u8;
        let base = map(0).unwrap_or_else(|| plain(m.color.0));
        let orm = map(2).unwrap_or_else(|| plain([255, byte(m.roughness), byte(m.metal)]));
        let (base, orm) = rubbing.map.apply(&base, &orm, STEEL);
        let mut key = Key::new();
        [look, u64::from(node.id), revision]
            .iter()
            .for_each(|k| key.add(*k));
        let image = |part: u64, texture| Image {
            key: key.done() ^ part,
            texture: Arc::new(texture),
        };
        let images = [image(1, base), image(2, orm)];
        limit(&mut store.worn);
        let worn = Worn {
            revision,
            look,
            steps: self.steps,
            images: images.clone(),
        };
        store.worn.insert(node.id, worn);
        Some(images)
    }

    fn draw_decal(
        &self,
        store: &mut Store,
        scene: &Document,
        node: &Node,
        mut keep: impl FnMut(Item),
    ) {
        let Kind::Decal { picture, wide, .. } = &node.kind else {
            return;
        };
        let mut pieces: Vec<_> = self.stuck(store, scene, node).into_iter().collect();
        if *wide {
            let center = node.transform.position;
            let widest = |v: Vec3| v.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
            let reach = projector(node, &Place::HOME).map_or(0.0, |p| length(p.half));
            for other in scene.nodes.iter().filter(|n| scene.is_shown(n)) {
                let part = self.cast.actor(other.id).and_then(|a| a.parts.first());
                let Some(part) = part.filter(|_| Some(other.id) != node.parent) else {
                    continue;
                };
                let radius = part.form.bounds.map(length).into_iter().fold(0.0, f32::max);
                let away = length(sub(other.transform.position, center));
                if away < reach + radius * widest(part.size) {
                    pieces.extend(self.stuck_on(store, other, node));
                }
            }
        }
        if pieces.is_empty() {
            return;
        }
        let material = Material {
            texture: Some(picture.clone()),
            color: Color([255; 3]),
            metal: 1.0,
            roughness: 1.0,
            shading: match (node.material.shading.as_str(), node.parent) {
                (AS_SCENE, Some(below)) => {
                    let below = scene.node(below).map(|n| n.material.shading.clone());
                    below.unwrap_or_else(|| AS_SCENE.into())
                }
                (own, _) => own.into(),
            },
            ..node.material.clone()
        };
        let uv = Uv {
            repeat: 1.0,
            method: UvMethod::Own,
            ..node.uv
        };
        let maps = store.images(&material).map(|m| m.map(Some));
        let [base_map, normal_map, orm_map] = maps.unwrap_or_default();
        for (key, mesh, transform) in pieces {
            keep(Item {
                id: node.id,
                key,
                mesh,
                transform,
                material: paint(&material, &uv, true),
                base_map: base_map.clone(),
                normal_map: normal_map.clone(),
                orm_map: orm_map.clone(),
                tint: tint(node.id),
                casts_shadow: false,
                decal: true,
            });
        }
    }

    /// The mesh of a decal on the object that it belongs to.
    pub(super) fn stuck(
        &self,
        store: &mut Store,
        scene: &Document,
        node: &Node,
    ) -> Option<(u64, Arc<MeshData>, Matrix)> {
        self.stuck_on(store, scene.node(node.parent?)?, node)
    }

    /// The part of a decal that lies on this object.
    fn stuck_on(
        &self,
        store: &mut Store,
        parent: &Node,
        node: &Node,
    ) -> Option<(u64, Arc<MeshData>, Matrix)> {
        let actor = self.cast.actor(parent.id)?;
        let start = Place::of(&parent.transform);
        let to_parent = start.back().after(&Place::of(&node.transform));
        let projector = projector(node, &to_parent)?;
        let mut key = Key::new();
        key.text("decal");
        let vectors = [
            projector.center,
            projector.normal,
            projector.up,
            projector.half,
        ];
        vectors.iter().flatten().for_each(|v| key.number(*v));
        if let Some(soft) = &actor.soft {
            return stuck_to_soft(store, self.points_of(actor), soft, key, &projector);
        }
        let part = actor.parts.first()?;
        key.add(part.form.key);
        part.size.iter().for_each(|v| key.number(*v));
        let key = key.done();
        limit(&mut store.decals);
        let make = || {
            let mut surface = part.form.surface.clone();
            surface.stretch(part.size);
            let smooth = look::normals(&surface, parent.uv.smooth);
            let found = project_decal(&surface.to_mesh(), &projector).ok()?;
            if found.triangles.is_empty() {
                return None;
            }
            let mut normals = found.normals.clone();
            for (t, source) in found.triangles.iter().zip(&found.source) {
                let corners = surface.corners(*source as usize);
                for i in t.map(|i| i as usize) {
                    let shares = shares_of(found.positions[i], corners);
                    normals[i] = unit(blend(smooth[*source as usize], shares)).unwrap_or(Y);
                }
            }
            Some(Arc::new(decal_mesh(&found, &found.positions, &normals)))
        };
        let mesh = store.decals.entry(key).or_insert_with(make).clone()?;
        let place = part.place(&self.world.state.rigid_bodies[part.body]);
        Some((key, mesh, matrix(&place, [1.0; 3])))
    }

    // ---- Bounds and picking

    /// Smallest and largest corner of an object as it is drawn now.
    pub(super) fn corners(&self, id: u32) -> Option<[Vec3; 2]> {
        let state = &self.world.state;
        let actor = self.cast.actor(id)?;
        if let Some(range) = actor.particles.clone().filter(|r| !r.is_empty()) {
            let radius = match (&actor.soft, actor.fluid) {
                (Some(soft), _) => soft.radius,
                (_, Some(fluid)) => 0.5 * state.fluids[fluid].spacing,
                _ => 0.0,
            };
            let points: Vec<Vec3> = state.particles[range].iter().map(|p| p.x).collect();
            let [low, high] = bounds_of(&points);
            return Some([low.map(|v| v - radius), high.map(|v| v + radius)]);
        }
        let boxes = actor.parts.iter().map(|part| {
            let size = |p: Vec3| [0, 1, 2].map(|k| p[k] * part.size[k]);
            let place = part.place(&state.rigid_bodies[part.body]);
            turned_bounds(&place, part.form.bounds.map(size))
        });
        boxes.reduce(union)
    }

    /// Like [`Self::corners`], but around the surface and not around a turned box.
    pub(super) fn surface_box(&self, id: u32) -> Option<[Vec3; 2]> {
        let state = &self.world.state;
        let actor = self.cast.actor(id)?;
        if let Some(range) = actor.particles.clone().filter(|r| !r.is_empty()) {
            let Some(soft) = &actor.soft else {
                return self.corners(id);
            };
            let points: Vec<Vec3> = state.particles[range].iter().map(|p| p.x).collect();
            return Some(bounds_of(&soft_surface(points, soft).0));
        }
        let boxes = actor.parts.iter().map(|part| {
            let place = part.place(&state.rigid_bodies[part.body]);
            let put = |p: &Vec3| place.apply([0, 1, 2].map(|k| p[k] * part.size[k]));
            let points: Vec<Vec3> = part.form.surface.points.iter().map(put).collect();
            bounds_of(&points)
        });
        boxes.reduce(union)
    }

    pub(super) fn bounds_of_id(&self, id: Option<u32>) -> Option<[Vec3; 2]> {
        let scene = self.scene();
        let dot_at = |id: u32| {
            let at = self.place(id)?.at;
            Some([at.map(|v| v - DOT), at.map(|v| v + DOT)])
        };
        let box_of = |id: u32| {
            if let Some(route) = route::of(scene.node(id)?) {
                return Some(bounds_of(route.corners()));
            }
            if let Kind::Cloud { .. } = scene.node(id)?.kind {
                let cloud = self.volume(scene.node(id)?)?;
                let place = Place {
                    at: cloud.center,
                    q: self.place(id)?.q,
                };
                return Some(turned_bounds(&place, [cloud.half.map(|v| -v), cloud.half]));
            }
            let holds = matches!(scene.node(id)?.kind, Kind::Group | Kind::Robot { .. });
            self.corners(id).or_else(|| dot_at(id).filter(|_| !holds))
        };
        let [low, high] = match id {
            Some(id) => {
                scene.node(id)?;
                let all = scene
                    .family(id)
                    .into_iter()
                    .filter_map(box_of)
                    .reduce(union);
                all.or_else(|| dot_at(id))
            }
            None => {
                let counts = |n: &&Arc<Node>| {
                    let far = matches!(
                        n.kind,
                        Kind::Ground { .. }
                            | Kind::Light { .. }
                            | Kind::Camera { .. }
                            | Kind::Slam { .. }
                    );
                    !far && scene.is_shown(n)
                };
                let shown = scene.nodes.iter().filter(counts);
                shown.filter_map(|n| box_of(n.id)).reduce(union)
            }
        }?;
        Some([scale(add(low, high), 0.5), scale(sub(high, low), 0.5)])
    }

    pub(super) fn pick_first(&self, origin: Vec3, direction: Vec3) -> Option<Hit> {
        let direction = unit(direction)?;
        let scene = self.scene();
        let mut best: Option<Hit> = None;
        let mut keep = |id: u32, distance: f32, normal: Vec3| {
            if distance > 0.0 && best.is_none_or(|b| distance < b.distance) {
                let normal = unit(normal).unwrap_or(Y);
                let behind = dot(normal, direction) > 0.0;
                best = Some(Hit {
                    id,
                    distance,
                    point: add(origin, scale(direction, distance)),
                    normal: if behind { scale(normal, -1.0) } else { normal },
                });
            }
        };
        let store = &mut *self.store.borrow_mut();
        for node in scene.nodes.iter().filter(|n| scene.is_shown(n)) {
            if let Kind::Decal { .. } = node.kind {
                let hit = self
                    .stuck(store, scene, node)
                    .and_then(|(_, mesh, at)| ray_mesh(&mesh, &at, origin, direction));
                if let Some((distance, normal)) = hit {
                    // A decal lies on its surface, so it wins against that.
                    keep(node.id, distance - 2e-3, normal);
                }
                continue;
            }
            let actor = self.cast.actor(node.id).filter(|a| a.rest.is_some());
            let Some(actor) = actor else {
                let used = matches!(node.kind, Kind::Light { .. } | Kind::Slam { .. })
                    || scene.nodes.iter().any(|n| n.parent == Some(node.id));
                if let Some(place) = self.place(node.id).filter(|_| !used)
                    && let Some(distance) = ray_ball(origin, direction, place.at, DOT)
                {
                    let point = add(origin, scale(direction, distance));
                    keep(node.id, distance, sub(point, place.at));
                }
                continue;
            };
            let near = self.corners(node.id).is_some_and(|[low, high]| {
                let around = collision::Aabb::new(low.map(|v| v - 0.01), high.map(|v| v + 0.01));
                collision::ray_aabb(&origin, &direction, &around).is_some()
            });
            if near {
                self.pick_actor(node.id, actor, origin, direction, &mut keep);
            }
        }
        best
    }

    fn pick_actor(
        &self,
        id: u32,
        actor: &Actor,
        origin: Vec3,
        direction: Vec3,
        keep: &mut impl FnMut(u32, f32, Vec3),
    ) {
        let state = &self.world.state;
        for part in &actor.parts {
            let body = &state.rigid_bodies[part.body];
            if let CollisionShape::HeightField(_) = body.shape {
                // The grid finds it without a tree, which each stroke of the brush would make anew.
                let ground = body.world_shape();
                if let Some(distance) = ground.ray_intersect(origin, direction) {
                    let at = add(origin, scale(direction, distance));
                    keep(id, distance, ground.closest(at).1);
                }
                continue;
            }
            let place = part.place(body);
            if let Some((distance, normal)) =
                ray_form(&part.form, part.size, &place, origin, direction)
            {
                keep(id, distance, normal);
            }
        }
        if let Some(soft) = &actor.soft {
            let (points, _) = soft_surface(self.points_of(actor), soft);
            for t in soft.triangles.iter() {
                let [a, b, c] = t.map(|i| points[i as usize]);
                if let Some(distance) = ray_triangle(&origin, &direction, &a, &b, &c) {
                    keep(id, distance, cross(sub(b, a), sub(c, a)));
                }
            }
        }
        if let Some(fluid) = actor.fluid {
            let fluid = &state.fluids[fluid];
            for p in &state.particles[fluid.range()] {
                if let Some(distance) = ray_ball(origin, direction, p.x, DROP * fluid.spacing) {
                    let point = add(origin, scale(direction, distance));
                    keep(id, distance, sub(point, p.x));
                }
            }
        }
    }
}

fn stuck_to_soft(
    store: &mut Store,
    points: Vec<Vec3>,
    soft: &SoftPart,
    mut key: Key,
    projector: &Projector,
) -> Option<(u64, Arc<MeshData>, Matrix)> {
    key.add(soft.tets.key);
    limit(&mut store.soft_decals);
    let rest = &soft.tets.data.points;
    let make = || {
        let mesh = TriMesh {
            positions: rest.clone(),
            indices: soft.triangles.to_vec(),
            normals: None,
        };
        project_decal(&mesh, projector)
            .ok()
            .filter(|d| !d.triangles.is_empty())
            .map(Arc::new)
    };
    let decal = store
        .soft_decals
        .entry(key.done())
        .or_insert_with(make)
        .clone()?;
    let (points, normals) = soft_surface(points, soft);
    let mut places = decal.positions.clone();
    let mut turned = decal.normals.clone();
    for (t, source) in decal.triangles.iter().zip(&decal.source) {
        let corners = soft.triangles[*source as usize].map(|i| i as usize);
        for i in t.map(|i| i as usize) {
            let shares = shares_of(decal.positions[i], corners.map(|c| rest[c]));
            places[i] = blend(corners.map(|c| points[c]), shares);
            turned[i] = unit(blend(normals[*source as usize], shares)).unwrap_or(Y);
        }
    }
    let mesh = decal_mesh(&decal, &places, &turned);
    places.iter().flatten().for_each(|v| key.number(*v));
    Some((key.done(), Arc::new(mesh), matrix(&Place::HOME, [1.0; 3])))
}

pub fn union(a: [Vec3; 2], b: [Vec3; 2]) -> [Vec3; 2] {
    [
        [0, 1, 2].map(|k| a[0][k].min(b[0][k])),
        [0, 1, 2].map(|k| a[1][k].max(b[1][k])),
    ]
}

/// Shares of the corners of a triangle at a point in its plane.
pub fn shares_of(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let n = cross(sub(b, a), sub(c, a));
    let whole = dot(n, n).max(1e-20);
    let part = |q: Vec3, r: Vec3| dot(n, cross(sub(q, p), sub(r, p))) / whole;
    let (u, v) = (part(b, c), part(c, a));
    [u, v, 1.0 - u - v]
}

fn ray_ball(origin: Vec3, direction: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let to = sub(center, origin);
    let along = dot(to, direction);
    let half = radius * radius - (dot(to, to) - along * along);
    (half >= 0.0)
        .then(|| along - half.sqrt())
        .filter(|d| *d > 0.0)
}

/// Distance and triangle where a ray in the world meets a shape.
pub fn ray_face(
    form: &Shape,
    size: Vec3,
    place: &Place,
    origin: Vec3,
    direction: Vec3,
) -> Option<(f32, u32)> {
    let back = inverse(place.q);
    let shrink = |v: Vec3| [0, 1, 2].map(|k| v[k] / size[k]);
    let from = shrink(turn(back, sub(origin, place.at)));
    // The distance stays the same, because the direction shrinks with the shape.
    form.ray(from, shrink(turn(back, direction)))
}

/// Distance and normal in the world where a ray meets a shape.
pub fn ray_form(
    form: &Shape,
    size: Vec3,
    place: &Place,
    origin: Vec3,
    direction: Vec3,
) -> Option<(f32, Vec3)> {
    let (distance, t) = ray_face(form, size, place, origin, direction)?;
    let [a, b, c] = form.surface.corners(t as usize);
    let normal = cross(sub(b, a), sub(c, a));
    let normal = [0, 1, 2].map(|k| normal[k] / size[k]);
    Some((distance, turn(place.q, normal)))
}

fn ray_mesh(mesh: &MeshData, at: &Matrix, origin: Vec3, direction: Vec3) -> Option<(f32, Vec3)> {
    let [x, y, z, t] = at.map(|c| [c[0], c[1], c[2]]);
    let place = |p: Vec3| add(t, add(add(scale(x, p[0]), scale(y, p[1])), scale(z, p[2])));
    let hits = mesh.indices.as_chunks::<3>().0.iter().filter_map(|t| {
        let [a, b, c] = [0, 1, 2].map(|k| place(mesh.vertices[t[k] as usize].position));
        let distance = ray_triangle(&origin, &direction, &a, &b, &c)?;
        Some((distance, cross(sub(b, a), sub(c, a))))
    });
    hits.min_by(|a, b| a.0.total_cmp(&b.0))
}
