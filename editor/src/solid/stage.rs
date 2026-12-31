//! The 3D scene with its recorded motion, for glTF, USD and the other files.

use super::build::{Actor, Part, Place};
use super::document::{Color, Kind, Material, Node, Uv, UvMethod};
use super::draw::{coil, paint, soft_surface};
use super::land::{self, Cover};
use super::shape::Key;
use super::store::Store;
use super::{Pose, Solid, vehicle};
use crate::space::Image;
use crate::viewport::math::{Quat, Vec3, X, about, add, mul, scale, turn, unit, up_to};
use exchange::stage::{
    Body, Clip, Environment, Light, LightKind, Material as Surface, Mesh, Node as Object, Shape,
    Stage, Texture, Track,
};
use physics::{CollisionShape, PhysicsWorld, RigidBody};
use render::studio::{LightKind as Shines, MeshData};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// Decals lie this far above their surface, in meters.
const LIFT: f32 = 1e-3;

/// One object in all frames. Frame 0 is the present state, and the recording follows.
struct Thing {
    node: Arc<Node>,
    places: Vec<Option<Place>>,
    pieces: Vec<Piece>,
    light: Option<usize>,
}

/// A mesh that an object shows in some of the frames. After a cut, it is another one.
struct Piece {
    key: (u64, usize),
    mesh: usize,
    material: usize,
    body: Option<Body>,
    /// Which point each corner of the mesh is at, if the corners move.
    from: Vec<u32>,
    places: Vec<Option<Place>>,
    corners: Vec<Option<Vec<Vec3>>>,
}

/// Number of a node, and where it is in each frame.
type Written = (usize, Arc<Vec<Place>>);

/// What an object shows right now.
struct Found {
    key: (u64, usize),
    place: Place,
    body: Option<Body>,
    form: Form,
}

enum Form {
    /// A mesh in the coordinates of `place`.
    Still(Mesh),
    /// Points in the world, and the mesh with the point of each corner.
    Moving(Vec<Vec3>, Mesh, Vec<u32>),
}

struct Writer {
    look: Solid,
    only: Option<HashSet<u32>>,
    frames: usize,
    stage: Stage,
    things: Vec<Thing>,
    by_id: HashMap<u32, usize>,
    textures: HashMap<u64, usize>,
}

impl Solid {
    pub(super) fn to_stage(&self, only: Option<&[u32]>, clip: &[(f32, &Pose)]) -> Stage {
        let look = Solid {
            doc: self.doc.clone(),
            store: RefCell::new(self.store.take()),
            world: PhysicsWorld::new(),
            cast: self.cast.clone(),
            wear: self.wear.clone(),
            crew: self.crew.clone(),
            pulls: Vec::new(),
            held: None,
            key: RefCell::new(None),
            shown: None,
            ..*self
        };
        let clip = if clip.len() > 1 { clip } else { &[] };
        let mut writer = Writer {
            only: only.map(|ids| ids.iter().flat_map(|id| self.doc.family(*id)).collect()),
            frames: clip.len() + 1,
            stage: Stage {
                name: self.doc.name.clone(),
                gravity: self.doc.world.gravity,
                ..Stage::default()
            },
            things: Vec::new(),
            by_id: HashMap::new(),
            textures: HashMap::new(),
            look,
        };
        writer.look.show_pose(&self.capture_pose());
        writer.look.wear.clone_from(&self.wear);
        writer.record(0);
        for (k, (_, pose)) in clip.iter().enumerate() {
            writer.look.show_pose(pose);
            writer.record(k + 1);
        }
        if only.is_none() {
            writer.add_sky();
        }
        let (stage, store) = writer.finish(clip);
        self.store.replace(store);
        stage
    }
}

impl Writer {
    fn record(&mut self, frame: usize) {
        let scene = self.look.scene().clone();
        for node in &scene.nodes {
            let node = self.look.doc.node(node.id).unwrap_or(node).clone();
            let wanted = self
                .only
                .as_ref()
                .is_none_or(|only| only.contains(&node.id));
            if !wanted || !scene.is_shown(&node) {
                continue;
            }
            let Some(mut place) = self.look.place(node.id) else {
                continue;
            };
            let index = self.thing(&node);
            if let Kind::Light { .. } = node.kind {
                place.q = mul(place.q, down());
            }
            self.things[index].places[frame] = Some(place);
            for found in self.find(&node, place) {
                self.keep(index, frame, found);
            }
        }
    }

    fn thing(&mut self, node: &Arc<Node>) -> usize {
        if let Some(known) = self.by_id.get(&node.id) {
            return *known;
        }
        let light = self.look.light(node).map(|light| {
            self.stage.lights.push(Light {
                kind: match light.kind {
                    Shines::Sun => LightKind::Sun,
                    Shines::Point => LightKind::Point,
                    Shines::Spot { inner, outer } => LightKind::Spot { inner, outer },
                },
                color: light.color,
                intensity: light.intensity,
                range: light.range,
            });
            self.stage.lights.len() - 1
        });
        self.things.push(Thing {
            node: node.clone(),
            places: vec![None; self.frames],
            pieces: Vec::new(),
            light,
        });
        self.by_id.insert(node.id, self.things.len() - 1);
        self.things.len() - 1
    }

    fn find(&self, node: &Node, place: Place) -> Vec<Found> {
        let look = &self.look;
        let mut store = look.store.borrow_mut();
        let store = &mut *store;
        if let Kind::Decal { .. } = node.kind {
            return look.decal_piece(store, node, place).into_iter().collect();
        }
        if let Some((shape, place)) = look.sensor_case(node) {
            let form = store.form(&shape).into_iter();
            let case = form.map(|form| Found {
                key: (form.key, 0),
                place,
                body: None,
                form: Form::Still(plain(&store.look(&form, &node.uv).mesh)),
            });
            return case.collect();
        }
        let Some(actor) = look.cast.actor(node.id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (number, part) in actor.parts.iter().enumerate() {
            let body = &look.world.state.rigid_bodies[part.body];
            // A vehicle has many bits at one body.
            let first = actor.parts.iter().position(|p| p.body == part.body) == Some(number);
            let mut key = Key::new();
            key.add(part.form.key);
            part.size.iter().for_each(|v| key.number(*v));
            out.push(Found {
                key: (key.done(), number),
                place: look.part_place(node, number, part),
                body: first.then(|| rigid(node, body)),
                form: Form::Still(part_mesh(store, node, part)),
            });
        }
        let loose = |shape| Body {
            shape,
            dynamic: true,
            mass: actor.mass,
            friction: node.physics.friction,
            restitution: 0.0,
            velocity: node.physics.velocity,
        };
        if let Some(soft) = &actor.soft {
            let (points, normals) = soft_surface(look.points_of(actor), soft);
            let mut skin = Skin::default();
            for (t, triangle) in soft.triangles.iter().enumerate() {
                skin.add(*triangle, soft.uvs[t], normals[t]);
            }
            let (mesh, from) = skin.finish();
            out.push(Found {
                key: (soft.tets.key, 0),
                place,
                body: Some(loose(Shape::Soft)),
                form: Form::Moving(points, mesh, from),
            });
        }
        if let Some(fluid) = actor.fluid {
            let radius = super::liquid::DROP * look.world.state.fluids[fluid].spacing;
            let (points, mesh) = drops(&look.points_of(actor), radius);
            out.push(Found {
                key: (points.len() as u64, 0),
                place,
                body: Some(loose(Shape::Fluid)),
                form: moving(points, mesh),
            });
        }
        out.extend(look.coil_piece(store, node, actor, place));
        out
    }

    fn keep(&mut self, thing: usize, frame: usize, found: Found) {
        let pieces = &self.things[thing].pieces;
        let known = pieces.iter().position(|p| p.key == found.key);
        let (points, fresh) = match found.form {
            Form::Still(mesh) => (None, (mesh, Vec::new())),
            Form::Moving(points, mesh, from) => (Some(points), (mesh, from)),
        };
        let back = found.place.back();
        let local = |from: &[u32], points: &[Vec3]| -> Vec<Vec3> {
            from.iter()
                .map(|i| back.apply(points[*i as usize]))
                .collect()
        };
        let index = known.unwrap_or_else(|| {
            let node = self.things[thing].node.clone();
            let (mut mesh, from) = fresh;
            mesh.name.clone_from(&node.name);
            if let Some(points) = &points {
                mesh.positions = local(&from, points);
                mesh.normals.iter_mut().for_each(|n| *n = turn(back.q, *n));
            }
            self.stage.meshes.push(mesh);
            // The wheels of a vehicle look different from its body.
            let look = vehicle::dress(&node, found.key.1);
            let mut pieces = self.things[thing].pieces.iter();
            let same = pieces.find(|p| vehicle::dress(&node, p.key.1) == look);
            let same = same.map(|p| p.material);
            let material = same.unwrap_or_else(|| {
                let mut dressed = (*node).clone();
                dressed.material = look.unwrap_or(dressed.material);
                self.material(&dressed)
            });
            let pieces = &mut self.things[thing].pieces;
            pieces.push(Piece {
                key: found.key,
                mesh: self.stage.meshes.len() - 1,
                material,
                body: found.body,
                places: vec![None; self.frames],
                corners: if points.is_some() {
                    vec![None; self.frames]
                } else {
                    Vec::new()
                },
                from,
            });
            pieces.len() - 1
        });
        let piece = &mut self.things[thing].pieces[index];
        piece.places[frame] = Some(found.place);
        if let Some(points) = points {
            piece.corners[frame] = Some(local(&piece.from, &points));
        }
    }

    fn material(&mut self, node: &Node) -> usize {
        let store = &mut *self.look.store.borrow_mut();
        let own;
        let (material, uv) = if let Kind::Decal { picture, .. } = &node.kind {
            own = Material {
                texture: Some(picture.clone()),
                color: Color([255; 3]),
                metal: 1.0,
                roughness: 1.0,
                ..node.material.clone()
            };
            let uv = Uv {
                repeat: 1.0,
                method: UvMethod::Own,
                ..node.uv
            };
            (&own, uv)
        } else {
            (&node.material, node.uv)
        };
        let maps = store.images(material);
        let land = part_of_land(node).and_then(|grid| {
            let part = self.look.cast.actor(node.id)?.parts.first()?;
            Some(painted(&store.look(&part.form, &node.uv).mesh, grid).1)
        });
        let mut paint = paint(material, &uv, maps.is_some());
        let mut maps = maps.map(|m| m.map(Some)).unwrap_or_default();
        if node.physics.wear
            && let Some([base, orm]) = self.look.worn(store, node, &maps)
        {
            (maps[0], maps[2]) = (Some(base), Some(orm));
            paint.base_color = [1.0, 1.0, 1.0, paint.base_color[3]];
            (paint.metallic, paint.roughness) = (1.0, 1.0);
        }
        let (textures, stage) = (&mut self.textures, &mut self.stage);
        let mut texture = |image: Option<Image>| {
            let image = image?;
            Some(*textures.entry(image.key).or_insert_with(|| {
                stage.textures.push((*image.texture).clone());
                stage.textures.len() - 1
            }))
        };
        let [mut base_map, normal_map, orm_map] = maps.map(&mut texture);
        if let Some(land) = land {
            self.stage.textures.push(land);
            base_map = Some(self.stage.textures.len() - 1);
            paint.uv_scale = [1.0; 2];
        }
        self.stage.materials.push(Surface {
            name: node.name.clone(),
            base_color: paint.base_color,
            metallic: paint.metallic,
            roughness: paint.roughness,
            emissive: paint.emissive,
            clearcoat: paint.clearcoat,
            uv_scale: paint.uv_scale,
            base_map,
            normal_map,
            orm_map,
        });
        self.stage.materials.len() - 1
    }

    fn add_sky(&mut self) {
        let part = &self.look.doc.sky;
        if part.strength <= 0.0 {
            return;
        }
        let store = &mut *self.look.store.borrow_mut();
        let painted = store.sky(part);
        let picture = painted.sky.sharp.as_deref().unwrap_or(&painted.sky);
        self.stage.environment = Some(Environment {
            name: if part.picture.is_some() {
                "own".into()
            } else {
                part.preset.clone()
            },
            width: picture.width,
            height: picture.height,
            rgb: picture.rgb.to_vec(),
            intensity: part.strength,
            turn: part.turn.to_radians(),
        });
        // The sun is not in the picture, or shadows would have no edge.
        if let Some(sun) = painted.light(part) {
            self.stage.lights.push(Light {
                kind: LightKind::Sun,
                color: sun.color,
                intensity: sun.intensity,
                range: 0.0,
            });
            let up = scale(sun.direction, -1.0);
            self.stage.nodes.push(Object {
                name: "Sun of the sky".into(),
                translation: sun.position,
                rotation: xyzw(mul(up_to(up), down())),
                light: Some(self.stage.lights.len() - 1),
                ..Object::default()
            });
        }
    }

    // ---- From things to nodes

    /// Numbers of all things, parents before their children, and the parent of each.
    fn order(&self) -> Vec<(usize, Option<usize>)> {
        let parent = |i: usize| self.by_id.get(&self.things[i].node.parent?).copied();
        let mut children = vec![Vec::new(); self.things.len()];
        let mut open = Vec::new();
        for i in (0..self.things.len()).rev() {
            match parent(i) {
                Some(above) if above != i => children[above].push(i),
                _ => open.push((i, None)),
            }
        }
        let mut order = Vec::with_capacity(self.things.len());
        while let Some((i, above)) = open.pop() {
            order.push((i, above));
            open.extend(children[i].iter().map(|child| (*child, Some(i))));
        }
        order
    }

    fn finish(mut self, clip: &[(f32, &Pose)]) -> (Stage, Store) {
        let order = self.order();
        // An object must not hide what is below it, even if it is gone itself.
        let mut alive: Vec<Vec<bool>> = self
            .things
            .iter()
            .map(|t| t.places.iter().map(Option::is_some).collect())
            .collect();
        let mut has_children = vec![false; self.things.len()];
        for (i, above) in order.iter().rev() {
            if let Some(above) = *above {
                has_children[above] = true;
                for k in 0..self.frames {
                    alive[above][k] |= alive[*i][k];
                }
            }
        }
        let mut tracks = Vec::new();
        let mut done: HashMap<usize, Written> = HashMap::new();
        for (i, above) in order {
            let thing = &mut self.things[i];
            let pieces = std::mem::take(&mut thing.pieces);
            let simple = match &pieces[..] {
                [one] => !has_children[i] || one.places.iter().all(Option::is_some),
                _ => false,
            };
            let object = Object {
                name: thing.node.name.clone(),
                light: thing.light,
                tags: thing.node.tags.clone(),
                ..Object::default()
            };
            let above = above.and_then(|a| done.get(&a)).cloned();
            let mut write =
                |object, above: Option<&Written>, places: &[_], shown: &[_], corners| {
                    let node = self.stage.nodes.len();
                    let places = Arc::new(fill(places));
                    let (object, track) = settle(object, node, above, &places, shown, corners);
                    self.stage.nodes.push(object);
                    tracks.extend(track);
                    (node, places)
                };
            if simple {
                for piece in pieces {
                    let shown: Vec<bool> = piece.places.iter().map(Option::is_some).collect();
                    let object = Object {
                        mesh: Some(piece.mesh),
                        material: Some(piece.material),
                        body: piece.body,
                        ..object.clone()
                    };
                    done.insert(
                        i,
                        write(object, above.as_ref(), &piece.places, &shown, piece.corners),
                    );
                }
                continue;
            }
            let own = write(object, above.as_ref(), &thing.places, &alive[i], Vec::new());
            for (number, piece) in pieces.into_iter().enumerate() {
                let shown: Vec<bool> = piece.places.iter().map(Option::is_some).collect();
                let object = Object {
                    name: format!("{} part {}", thing.node.name, number + 1),
                    mesh: Some(piece.mesh),
                    material: Some(piece.material),
                    body: piece.body,
                    ..Object::default()
                };
                write(object, Some(&own), &piece.places, &shown, piece.corners);
            }
            done.insert(i, own);
        }
        if !clip.is_empty() {
            self.stage.clip = Some(Clip {
                name: "Simulation".into(),
                times: clip.iter().map(|(time, _)| *time).collect(),
                tracks: tracks.into_iter().filter(moves).collect(),
            });
        }
        (self.stage, self.look.store.into_inner())
    }
}

fn moves(track: &Track) -> bool {
    !(track.translations.is_empty()
        && track.rotations.is_empty()
        && track.visible.is_empty()
        && track.positions.is_empty())
}

/// Gives a node its place under its parent, and a track with what differs from that later.
fn settle(
    mut object: Object,
    node: usize,
    above: Option<&Written>,
    places: &[Place],
    shown: &[bool],
    corners: Vec<Option<Vec<Vec3>>>,
) -> (Object, Option<Track>) {
    let local = |(k, place): (usize, &Place)| match above {
        Some((_, above)) => above[k].back().after(place),
        None => *place,
    };
    let local: Vec<Place> = places.iter().enumerate().map(local).collect();
    object.parent = above.map(|a| a.0);
    object.translation = local[0].at;
    object.rotation = xyzw(local[0].q);
    object.visible = shown[0];
    if local.len() == 1 {
        return (object, None);
    }
    let mut track = Track {
        node,
        ..Track::default()
    };
    if local.iter().any(|p| p.at != local[0].at) {
        track.translations = local[1..].iter().map(|p| p.at).collect();
    }
    if local.iter().any(|p| p.q != local[0].q) {
        track.rotations = local[1..].iter().map(|p| xyzw(p.q)).collect();
    }
    if shown.iter().any(|s| *s != shown[0]) {
        track.visible = shown[1..].to_vec();
    }
    if !corners.is_empty() {
        let corners = fill(&corners);
        if corners.iter().any(|c| *c != corners[0]) {
            track.positions = corners[1..].to_vec();
        }
    }
    (object, Some(track))
}

/// Where nothing is known, the value before stays, or the first one that comes.
fn fill<T: Clone>(values: &[Option<T>]) -> Vec<T> {
    let first = values.iter().flatten().next();
    let mut last = first.cloned();
    let filled = values.iter().filter_map(|value| {
        if value.is_some() {
            last.clone_from(value);
        }
        last.clone()
    });
    filled.collect()
}

impl Solid {
    /// The coil of a spring. It stretches, so its corners move.
    fn coil_piece(
        &self,
        store: &mut Store,
        node: &Node,
        actor: &Actor,
        place: Place,
    ) -> Option<Found> {
        let at = self.coil_of(node, actor)?;
        let coil = store.coil.get_or_insert_with(|| Arc::new(coil())).clone();
        let turned = |v: Vec3, w: f32| {
            let mut out = scale([at[3][0], at[3][1], at[3][2]], w);
            for k in 0..3 {
                out = add(out, scale([at[k][0], at[k][1], at[k][2]], v[k]));
            }
            out
        };
        let mut mesh = plain(&coil);
        let points = mesh.positions.iter().map(|p| turned(*p, 1.0)).collect();
        for n in &mut mesh.normals {
            *n = unit(turned(*n, 0.0)).unwrap_or(*n);
        }
        Some(Found {
            key: (0, usize::MAX),
            place,
            body: None,
            form: moving(points, mesh),
        })
    }

    fn decal_piece(&self, store: &mut Store, node: &Node, place: Place) -> Option<Found> {
        let (key, mesh, _) = self.stuck(store, self.scene(), node)?;
        let actor = self.cast.actor(node.parent?)?;
        let lifted = |i: usize| {
            let v = &mesh.vertices[i];
            add(v.position, scale(v.normal, LIFT))
        };
        if actor.soft.is_some() {
            // How corners are shared changes while the body bends, so here they are not shared.
            let corners: Vec<usize> = mesh.indices.iter().map(|i| *i as usize).collect();
            let points = corners.iter().map(|i| lifted(*i)).collect();
            let own = Mesh {
                normals: corners.iter().map(|i| mesh.vertices[*i].normal).collect(),
                uvs: corners.iter().map(|i| mesh.vertices[*i].uv).collect(),
                triangles: (0..corners.len() as u32 / 3)
                    .map(|t| [3 * t, 3 * t + 1, 3 * t + 2])
                    .collect(),
                ..Mesh::default()
            };
            return Some(Found {
                key: (corners.len() as u64, 0),
                place,
                body: None,
                form: moving(points, own),
            });
        }
        let part = actor.parts.first()?;
        let to_decal = place
            .back()
            .after(&part.place(&self.world.state.rigid_bodies[part.body]));
        let mut own = plain(&mesh);
        for (i, p) in own.positions.iter_mut().enumerate() {
            *p = to_decal.apply(lifted(i));
        }
        own.normals
            .iter_mut()
            .for_each(|n| *n = turn(to_decal.q, *n));
        Some(Found {
            key: (key, 0),
            place,
            body: None,
            form: Form::Still(own),
        })
    }
}

fn part_mesh(store: &mut Store, node: &Node, part: &Part) -> Mesh {
    let data = store.look(&part.form, &node.uv).mesh;
    let mut mesh = plain(&data);
    if let Some(grid) = part_of_land(node) {
        mesh.uvs = painted(&data, grid).0;
    }
    if part.size != [1.0; 3] {
        let [x, y, z] = part.size;
        mesh.positions
            .iter_mut()
            .for_each(|p| *p = [p[0] * x, p[1] * y, p[2] * z]);
        for n in &mut mesh.normals {
            *n = unit([n[0] / x, n[1] / y, n[2] / z]).unwrap_or(*n);
        }
    }
    mesh
}

/// Size and corners of a terrain that has the colors of a land and no texture.
fn part_of_land(node: &Node) -> Option<(Vec3, [usize; 2])> {
    match &node.kind {
        Kind::Terrain {
            size, cells, cover, ..
        } if *cover != Cover::None && node.material.texture.is_none() => {
            Some((*size, land::count(*size, *cells)))
        }
        _ => None,
    }
}

/// Files know no colors of corners. A land is a grid, so a picture with a pixel for each corner holds
/// them, with one more row for its walls. Also gives the place of each vertex in it.
fn painted(data: &MeshData, (size, [nx, nz]): (Vec3, [usize; 2])) -> (Vec<[f32; 2]>, Texture) {
    let mut rgba = vec![255; 4 * nx * (nz + 1)];
    let place = |p: f32, side: f32, n: usize| {
        let at = (p / side + 0.5) * (n - 1) as f32;
        (at.round() as usize).min(n - 1)
    };
    let uvs = data.vertices.iter().map(|v| {
        let i = place(v.position[0], size[0], nx);
        let is_wall = v.normal[1] <= 1e-4;
        let j = if is_wall {
            nz
        } else {
            place(v.position[2], size[2], nz)
        };
        let [r, g, b, _] = v.color;
        rgba[4 * (j * nx + i)..][..3].copy_from_slice(&Color::from_linear([r, g, b]).0);
        let middle = |k: usize, n: usize| (k as f32 + 0.5) / n as f32;
        [middle(i, nx), middle(j, nz + 1)]
    });
    let uvs = uvs.collect();
    let texture = Texture {
        name: "land".into(),
        width: nx as u32,
        height: nz as u32 + 1,
        rgba,
    };
    (uvs, texture)
}

fn plain(data: &MeshData) -> Mesh {
    Mesh {
        name: String::new(),
        positions: data.vertices.iter().map(|v| v.position).collect(),
        normals: data.vertices.iter().map(|v| v.normal).collect(),
        uvs: data.vertices.iter().map(|v| v.uv).collect(),
        triangles: data.indices.as_chunks::<3>().0.to_vec(),
    }
}

fn moving(points: Vec<Vec3>, mesh: Mesh) -> Form {
    let from = (0..points.len() as u32).collect();
    Form::Moving(points, mesh, from)
}

fn rigid(node: &Node, body: &RigidBody) -> Body {
    let dynamic = body.inv_mass > 0.0;
    Body {
        shape: match &body.shape {
            CollisionShape::HalfSpace => Shape::Plane,
            CollisionShape::Box { half_extents } => Shape::Box {
                half: *half_extents,
            },
            CollisionShape::Sphere { radius } => Shape::Sphere { radius: *radius },
            CollisionShape::Capsule {
                radius,
                half_height,
            } => Shape::Capsule {
                radius: *radius,
                half_height: *half_height,
            },
            _ => Shape::Hull,
        },
        dynamic,
        mass: if dynamic { 1.0 / body.inv_mass } else { 0.0 },
        friction: node.physics.friction,
        restitution: node.physics.bounce,
        velocity: body.v,
    }
}

/// An octahedron for each particle.
fn drops(centers: &[Vec3], radius: f32) -> (Vec<Vec3>, Mesh) {
    const WAYS: [Vec3; 6] = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    const FACES: [[u32; 3]; 8] = [
        [0, 2, 4],
        [2, 1, 4],
        [1, 3, 4],
        [3, 0, 4],
        [2, 0, 5],
        [1, 2, 5],
        [3, 1, 5],
        [0, 3, 5],
    ];
    let mut mesh = Mesh::default();
    let mut points = Vec::with_capacity(6 * centers.len());
    for (first, center) in (0..).step_by(6).zip(centers) {
        points.extend(WAYS.iter().map(|way| add(*center, scale(*way, radius))));
        mesh.normals.extend(WAYS);
        mesh.uvs.extend([[0.0; 2]; 6]);
        mesh.triangles
            .extend(FACES.iter().map(|f| f.map(|i| first + i)));
    }
    (points, mesh)
}

/// Collects triangles whose corners keep their number while the points move.
#[derive(Default)]
struct Skin {
    known: HashMap<(u32, [u32; 2], [i16; 3]), u32>,
    mesh: Mesh,
    from: Vec<u32>,
}

impl Skin {
    fn add(&mut self, triangle: [u32; 3], uvs: [[f32; 2]; 3], normals: [Vec3; 3]) {
        let corners = [0, 1, 2].map(|k| {
            let rough = normals[k].map(|v| (100.0 * v).round() as i16);
            let key = (triangle[k], uvs[k].map(f32::to_bits), rough);
            *self.known.entry(key).or_insert_with(|| {
                self.from.push(triangle[k]);
                self.mesh.uvs.push(uvs[k]);
                self.mesh.normals.push(normals[k]);
                self.from.len() as u32 - 1
            })
        });
        self.mesh.triangles.push(corners);
    }

    fn finish(self) -> (Mesh, Vec<u32>) {
        (self.mesh, self.from)
    }
}

/// Lights shine along -Y in the Studio and along -Z in a stage.
pub(super) fn down() -> Quat {
    about(X, -FRAC_PI_2)
}

fn xyzw([w, x, y, z]: Quat) -> [f32; 4] {
    [x, y, z, w]
}
