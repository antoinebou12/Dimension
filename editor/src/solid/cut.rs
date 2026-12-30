//! Cuts through bodies, soft bodies, ropes, springs and joints, all the way or partly.

use super::Solid;
use super::build::{Actor, Place};
use super::convex::{self, Half};
use super::document::{Document, Joined, Kind, Motion, Node, UvMethod};
use super::draw::shares_of;
use super::live::Carry;
use super::shape::{Shape, Surface, TetData, Tets, blend, blend_uv, box_uvs, closest};
use crate::viewport::math::{Vec3, Y, Z, add, cross, dot, inverse, length, scale, sub, turn, unit};
use geometry::decal::{Projector, project_decal};
use geometry::{InsideTest, TriMesh, csg_difference, loose_parts, split_by_plane};
use parse::json::{Value, json};
use std::sync::Arc;

/// Pieces smaller than this share of the body are dust.
const DUST: f32 = 2e-5;
/// Pieces that one cut may leave of one body.
const MOST_PIECES: usize = 200;

/// What the command says, in the world as it is now.
pub struct Blade {
    pub origin: Vec3,
    pub normal: Vec3,
    /// Direction in which it goes in.
    pub into: Vec3,
    pub depth: f32,
    pub until: Option<Vec3>,
    pub kerf: f32,
}

impl Blade {
    pub fn new(
        origin: Option<Vec3>,
        normal: Option<Vec3>,
        into: Option<Vec3>,
        depth: Option<f32>,
        until: Option<Vec3>,
        kerf: Option<f32>,
    ) -> Result<Self, String> {
        let point = |name: &str, p: Vec3| {
            let good = p.iter().all(|v| v.is_finite() && v.abs() < 1e5);
            good.then_some(p)
                .ok_or_else(|| format!("{name}: {p:?} is too far away"))
        };
        let origin = point(
            "origin",
            origin.ok_or("origin: a cut needs a point on the blade")?,
        )?;
        let normal = normal.ok_or("normal: a cut needs the direction across the blade")?;
        let normal = unit(point("normal", normal)?).ok_or("normal: it has no direction")?;
        let along = |way: Vec3| unit(sub(way, scale(normal, dot(way, normal))));
        let into = match into {
            Some(way) => {
                let way = unit(point("into", way)?).ok_or("into: it has no direction")?;
                along(way).ok_or("into: the blade cannot go along its normal")?
            }
            None => along(scale(Y, -1.0))
                .filter(|_| normal[1].abs() < 0.95)
                .or_else(|| along(scale(Z, -1.0)))
                .ok_or("normal: it has no direction")?,
        };
        let within = |name: &str, value: Option<f32>, usual: f32, low: f32, high: f32| {
            let value = value.unwrap_or(usual);
            let good = (low..=high).contains(&value);
            good.then_some(value)
                .ok_or_else(|| format!("{name}: {value} is not between {low} and {high}"))
        };
        Ok(Self {
            origin,
            normal,
            into,
            depth: within("depth", depth, 1.0, 0.0, 1.0)?,
            until: until.map(|p| point("until", p)).transpose()?,
            kerf: within("kerf", kerf, 0.0, 0.0, 1.0)?,
        })
    }

    /// The same blade in the coordinates of a place.
    fn seen_from(&self, place: &Place) -> Self {
        let back = place.back();
        let q = inverse(place.q);
        Self {
            origin: back.apply(self.origin),
            normal: turn(q, self.normal),
            into: turn(q, self.into),
            until: self.until.map(|p| back.apply(p)),
            ..*self
        }
    }

    /// Where the blade stops along its way through these points: `Some(None)` if it goes through,
    /// and `None` if it does not reach them.
    fn stop(&self, points: &[Vec3]) -> Option<Option<f32>> {
        let ways = points.iter().map(|p| dot(self.into, *p));
        let (low, high) = ways.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let stop = match self.until {
            Some(until) => dot(self.into, until),
            None => low + self.depth * (high - low),
        };
        let hardly = 1e-3 * (high - low);
        if stop <= low + hardly {
            None
        } else if stop >= high - hardly {
            Some(None)
        } else {
            Some(Some(stop))
        }
    }

    fn height(&self, p: Vec3) -> f32 {
        dot(self.normal, sub(p, self.origin))
    }

    /// Whether the blade goes between two points.
    fn parts(&self, a: Vec3, b: Vec3) -> bool {
        let (from, to) = (self.height(a), self.height(b));
        if from * to >= 0.0 {
            return false;
        }
        let at = add(a, scale(sub(b, a), from / (from - to)));
        match self.until {
            Some(until) => dot(self.into, at) <= dot(self.into, until),
            None => self.depth >= 0.5,
        }
    }
}

/// Changes of a document that go together.
pub struct Surgery {
    pub doc: Document,
    pub carry: Carry,
    pub ids: Vec<u32>,
    /// No piece keeps the id of the whole object.
    pub all_new: bool,
}

impl Surgery {
    pub fn new(doc: &Document) -> Self {
        Self {
            doc: doc.clone(),
            carry: Carry::default(),
            ids: Vec::new(),
            all_new: false,
        }
    }

    /// Puts pieces in place of a rigid body. They are given in its coordinates, with its size.
    pub fn replace(&mut self, id: u32, mut pieces: Vec<Surface>) -> Result<(), String> {
        let node = Arc::clone(self.doc.get(id)?);
        let home = Place::of(&node.transform);
        let weigh = |s: &Surface| convex::mass(&s.points, &s.triangles);
        if let [_] = pieces[..] {
            let only = pieces.remove(0);
            if let Some(node) = self.doc.node_mut(id) {
                reshape(node, only);
            }
            self.ids.push(id);
            return Ok(());
        }
        pieces.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
        let whole: f32 = pieces.iter().map(Surface::volume).sum();
        let mut meshes = Vec::with_capacity(pieces.len());
        for (k, mut piece) in pieces.into_iter().enumerate() {
            let mass = weigh(&piece);
            let mesh = piece.to_mesh().map_positions(|p| home.apply(p));
            piece.map(|p| sub(p, mass.center));
            let mut part = Node::clone(&node);
            reshape(&mut part, piece);
            // What is cut off falls from the path.
            part.follow.path = None;
            part.transform.position = home.apply(mass.center);
            part.physics.mass = (node.physics.mass * mass.volume / whole).max(1e-6);
            let spin = node.physics.spin.map(f32::to_radians);
            let arm = turn(home.q, mass.center);
            part.physics.velocity = add(part.physics.velocity, cross(spin, arm));
            if k > 0 || self.all_new {
                part.id = self.doc.next_id();
                part.name = self.doc.free_name(&node.name);
                self.carry.from.insert(part.id, id);
            }
            meshes.push((part.id, mesh));
            self.ids.push(part.id);
            self.put(part);
        }
        self.hand_over(id, &meshes);
        if self.all_new {
            self.doc.nodes.retain(|n| n.id != id);
            for child in self.doc.nodes.iter_mut().filter(|n| n.parent == Some(id)) {
                Arc::make_mut(child).parent = node.parent;
            }
        }
        Ok(())
    }

    pub fn put(&mut self, node: Node) {
        match self.doc.index(node.id) {
            Some(slot) => self.doc.nodes[slot] = Arc::new(node),
            None => self.doc.nodes.push(Arc::new(node)),
        }
    }

    /// Gives decals, joints and children to the pieces where they are. The meshes are in the
    /// coordinates of the document.
    pub fn hand_over(&mut self, old: u32, pieces: &[(u32, TriMesh)]) {
        let tests: Vec<InsideTest> = pieces.iter().map(|p| InsideTest::new(&p.1)).collect();
        let nearest = |p: Vec3| {
            let gap = |k: usize| {
                if tests[k].contains(p) {
                    return 0.0;
                }
                let mesh = &pieces[k].1;
                let far = |t: &[u32; 3]| closest(p, t.map(|i| mesh.positions[i as usize])).0;
                mesh.indices.iter().map(far).fold(f32::MAX, f32::min)
            };
            let gaps = (0..pieces.len()).map(|k| (gap(k), pieces[k].0));
            gaps.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(old, |g| g.1)
        };
        let mut copies = Vec::new();
        for slot in 0..self.doc.nodes.len() {
            let node = Arc::clone(&self.doc.nodes[slot]);
            let place = Place::of(&node.transform);
            let child = node.parent == Some(old);
            match node.kind {
                Kind::Joint { a, b, .. } if a == Some(old) || b == Some(old) => {
                    let to = nearest(place.at);
                    let node = Arc::make_mut(&mut self.doc.nodes[slot]);
                    if let Kind::Joint { a, b, .. } = &mut node.kind {
                        for end in [a, b] {
                            *end = if *end == Some(old) { Some(to) } else { *end };
                        }
                    }
                    if child {
                        node.parent = Some(to);
                    }
                }
                Kind::Decal { .. } if child => {
                    let mut under = pieces.iter().filter(|(_, mesh)| sticks_to(&node, mesh));
                    let first = under.next().map_or_else(|| nearest(place.at), |p| p.0);
                    copies.extend(under.map(|(id, _)| Node {
                        parent: Some(*id),
                        ..Node::clone(&node)
                    }));
                    Arc::make_mut(&mut self.doc.nodes[slot]).parent = Some(first);
                }
                _ if child && !node.kind.is_body() => {
                    Arc::make_mut(&mut self.doc.nodes[slot]).parent = Some(nearest(place.at));
                }
                _ => {}
            }
        }
        for mut copy in copies {
            copy.id = self.doc.next_id();
            copy.name = self.doc.free_name(&copy.name);
            self.put(copy);
        }
    }
}

/// Makes a node a mesh with its size already in it.
pub fn reshape(node: &mut Node, surface: Surface) {
    node.kind = Kind::Mesh;
    node.shape = Some(Shape::new(surface));
    node.transform.scale = [1.0; 3];
    node.uv.method = UvMethod::Own;
}

/// Where a decal projects, in the coordinates in which its place is given.
pub fn projector(node: &Node, place: &Place) -> Option<Projector> {
    let Kind::Decal { size, depth, .. } = node.kind else {
        return None;
    };
    let [x, y, z] = node.transform.scale;
    Some(Projector {
        center: place.at,
        normal: turn(place.q, Y),
        up: turn(place.q, scale(Z, -1.0)),
        half: [0.5 * size * x, 0.5 * size * z, 0.5 * depth * y],
        max_angle: 1.3,
    })
}

fn sticks_to(decal: &Node, mesh: &TriMesh) -> bool {
    projector(decal, &Place::of(&decal.transform))
        .and_then(|p| project_decal(mesh, &p).ok())
        .is_some_and(|found| !found.triangles.is_empty())
}

/// Gives a new mesh the texture coordinates, normals and marks of the surfaces that it was made
/// from. What lies on none of them is the face of a cut.
pub fn dress(mesh: &TriMesh, sources: &[&Shape], parts: Vec<Vec<Vec3>>) -> Surface {
    let mut surface = Surface::from_mesh(mesh);
    surface.weld(0.0);
    surface.parts = parts;
    let size = sources
        .iter()
        .map(|s| length(sub(s.bounds[1], s.bounds[0])))
        .fold(0.0, f32::max);
    let reach = 1e-4 * size;
    let smooth = sources.iter().any(|s| !s.surface.normals.is_empty());
    let count = surface.triangles.len();
    let (mut uvs, mut normals, mut cut) = (Vec::with_capacity(count), Vec::new(), Vec::new());
    for t in 0..count {
        let corners = surface.corners(t);
        let [a, b, c] = corners;
        let flat = unit(cross(sub(b, a), sub(c, a))).unwrap_or(Y);
        let middle = scale(add(add(a, b), c), 1.0 / 3.0);
        let found = sources.iter().find_map(|s| {
            let (t, _) = s.nearest(middle, reach)?;
            let old = s.surface.corners(t as usize);
            let faces = cross(sub(old[1], old[0]), sub(old[2], old[0]));
            (dot(unit(faces)?, flat) > 0.5).then_some((&s.surface, t as usize, old))
        });
        let shares = |old: [Vec3; 3]| corners.map(|p| shares_of(p, old));
        let sane = |all: &[Vec3; 3]| all.iter().flatten().all(|v| v.abs() < 1e3);
        let found = found
            .map(|(s, t, old)| (s, t, shares(old)))
            .filter(|f| sane(&f.2));
        let own = found.and_then(|(s, t, shares)| {
            Some((
                s.uvs.get(t)?,
                s.cut.get(t).copied().unwrap_or(false),
                shares,
            ))
        });
        match own {
            Some((uv, was_cut, shares)) => {
                uvs.push(shares.map(|s| blend_uv(*uv, s)));
                cut.push(was_cut);
            }
            None => {
                uvs.push(box_uvs(corners));
                cut.push(found.is_none());
            }
        }
        if smooth {
            let old = found.and_then(|(s, t, shares)| Some((*s.normals.get(t)?, shares)));
            normals.push(old.map_or([flat; 3], |(n, shares)| {
                shares.map(|s| unit(blend(n, s)).unwrap_or(flat))
            }));
        }
    }
    (surface.uvs, surface.normals, surface.cut) = (uvs, normals, cut);
    surface
}

/// Hands the convex parts to the pieces that they lie in.
pub fn share_parts(meshes: &[TriMesh], parts: &[Vec<Vec3>]) -> Vec<Vec<Vec<Vec3>>> {
    if parts.len() > convex::MOST {
        return vec![Vec::new(); meshes.len()];
    }
    if meshes.len() == 1 {
        return vec![if parts.len() == 1 {
            Vec::new()
        } else {
            parts.to_vec()
        }];
    }
    let mut shares = vec![Vec::new(); meshes.len()];
    let tests: Vec<InsideTest> = meshes.iter().map(InsideTest::new).collect();
    for part in parts {
        let middle = convex::center(part);
        if let Some(k) = tests.iter().position(|t| t.contains(middle)) {
            shares[k].push(part.clone());
        }
    }
    for share in &mut shares {
        if share.len() == 1 {
            // Its hull is the same.
            share.clear();
        }
    }
    shares
}

/// Loose parts without the dust.
pub fn loose(mesh: &TriMesh, least: f32) -> Vec<TriMesh> {
    let mut parts = loose_parts(mesh);
    parts.retain(|p| p.volume() > least);
    parts.truncate(MOST_PIECES);
    parts
}

/// The convex parts of a shape, or its hull if that is the shape itself.
pub fn parts_of(surface: &Surface) -> Vec<Vec<Vec3>> {
    if !surface.parts.is_empty() {
        return surface.parts.clone();
    }
    convex::if_convex(&surface.points, surface.volume())
        .into_iter()
        .collect()
}

/// Cuts a closed surface. Returns nothing if the blade misses it.
fn cut_surface(surface: &Surface, blade: &Blade) -> Result<Vec<Surface>, String> {
    let Some(stop) = blade.stop(&surface.points) else {
        return Ok(Vec::new());
    };
    let heights = surface.points.iter().map(|p| blade.height(*p));
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let hardly = 1e-3 * (high - low);
    if low > -hardly || high < hardly {
        return Ok(Vec::new());
    }
    let form = Shape::new(surface.clone());
    let mesh = surface.to_mesh();
    let offset = dot(blade.normal, blade.origin);
    let size = length(sub(form.bounds[1], form.bounds[0]));
    let least = DUST * surface.volume();
    let old_parts = parts_of(surface);
    let text = |e: geometry::GeometryError| e.to_string();
    let (meshes, parts) = match stop {
        None => {
            // Both sides lose half of the width of the blade, if something remains.
            let half = (0.5 * blade.kerf).min(0.25 * high).min(-0.25 * low);
            let [ahead, behind] = [offset + half, offset - half];
            let [front, _] = split_by_plane(&mesh, blade.normal, ahead).map_err(text)?;
            let [_, back] = split_by_plane(&mesh, blade.normal, behind).map_err(text)?;
            let mut meshes = loose(&front, least);
            meshes.extend(loose(&back, least));
            let halves = [
                Half::above(blade.normal, ahead),
                Half::below(blade.normal, behind),
            ];
            let cut = |part: &Vec<Vec3>| halves.map(|h| convex::clip(part, h));
            (
                meshes,
                old_parts.iter().flat_map(cut).flatten().collect::<Vec<_>>(),
            )
        }
        Some(stop) => {
            let half = (0.5 * blade.kerf).max(5e-4 * size);
            let side = cross(blade.normal, blade.into);
            let middle = scale(add(form.bounds[0], form.bounds[1]), 0.5);
            let start = dot(blade.into, middle) - size;
            let deep = 0.5 * (stop - start);
            let slab = TriMesh::cuboid([half, deep, size]).map_positions(|[x, y, z]| {
                let at = [offset + x, start + deep + y, dot(side, middle) + z];
                let p = add(scale(blade.normal, at[0]), scale(blade.into, at[1]));
                add(p, scale(side, at[2]))
            });
            let left = csg_difference(&mesh, &slab).map_err(text)?;
            let meshes = loose(&left, least);
            let region = [
                Half::below(blade.normal, offset + half),
                Half::above(blade.normal, offset - half),
                Half::below(blade.into, stop),
            ];
            let cut = |part: &Vec<Vec3>| convex::without(part, &region);
            (meshes, old_parts.iter().flat_map(cut).collect::<Vec<_>>())
        }
    };
    if meshes.is_empty() {
        return Err("Nothing would be left".into());
    }
    let shares = share_parts(&meshes, &parts);
    Ok(meshes
        .iter()
        .zip(shares)
        .map(|(mesh, parts)| dress(mesh, &[&form], parts))
        .collect())
}

#[derive(Default)]
struct Count {
    complete: u32,
    partial: u32,
    soft: u32,
    joints: u32,
    springs: u32,
    pieces: usize,
    open: Vec<String>,
}

impl Count {
    fn message(&self) -> String {
        let many = |n: u32, one: &str, more: &str| {
            (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { more }))
        };
        let parts = [
            many(self.complete, "body cut through", "bodies cut through"),
            many(self.partial, "body slit", "bodies slit"),
            many(self.soft, "soft body cut", "soft bodies cut"),
            many(self.joints, "joint", "joints"),
            many(self.springs, "spring", "springs"),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        let parts = parts.join(", ");
        if self.pieces > 1 {
            format!("{parts}, {} pieces", self.pieces)
        } else {
            parts
        }
    }
}

impl Solid {
    pub(super) fn cut(&mut self, blade: &Blade, ids: Option<&[u32]>) -> Result<Value, String> {
        let targets = match ids {
            Some(ids) => {
                for id in ids {
                    self.doc.get(*id)?;
                }
                ids.iter().flat_map(|id| self.doc.family(*id)).collect()
            }
            None => {
                let nodes = self.doc.nodes.iter();
                let free = nodes.filter(|n| !n.locked && self.doc.is_shown(n));
                free.map(|n| n.id).collect::<Vec<_>>()
            }
        };
        let mut work = Surgery::new(&self.doc);
        let mut count = Count::default();
        for (k, id) in targets.iter().enumerate() {
            if !targets[..k].contains(id) {
                self.cut_one(&mut work, *id, blade, &mut count)?;
            }
        }
        if work.ids.is_empty() {
            return Err(match count.open.first() {
                Some(name) => format!("{name} is open, so it has no inside to cut"),
                None => "The blade touches nothing".into(),
            });
        }
        self.doc = work.doc;
        self.rebuild(&work.carry, true);
        Ok(json!({
            "complete": count.complete,
            "partial": count.partial,
            "soft": count.soft,
            "joints": count.joints,
            "springs": count.springs,
            "pieces": count.pieces,
            "message": count.message(),
            "ids": work.ids,
        }))
    }

    fn cut_one(
        &mut self,
        work: &mut Surgery,
        id: u32,
        blade: &Blade,
        count: &mut Count,
    ) -> Result<(), String> {
        let cast = Arc::clone(&self.cast);
        let node = Arc::clone(self.doc.get(id)?);
        let Some(actor) = cast.actor(id) else {
            return Ok(());
        };
        let center = |part: usize| self.world.state.rigid_bodies[actor.parts[part].body].x;
        match &node.kind {
            Kind::Rope {
                segments,
                hangs,
                snapped,
                ..
            } => {
                // The top is a part of its own, in front of the links.
                let first = usize::from(*hangs);
                let loose = |k: &u32| {
                    let link = *k as usize + first;
                    link > 0 && !snapped.contains(k) && blade.parts(center(link - 1), center(link))
                };
                let found: Vec<u32> = (0..*segments).filter(loose).collect();
                if !found.is_empty() {
                    count.joints += found.len() as u32;
                    count.pieces += found.len() + 1;
                    work.ids.push(id);
                    if let Some(Kind::Rope { snapped, .. }) =
                        work.doc.node_mut(id).map(|n| &mut n.kind)
                    {
                        snapped.extend(found);
                    }
                }
            }
            Kind::Spring { snapped: false, .. } => {
                if blade.parts(center(0), center(1)) {
                    count.springs += 1;
                    count.pieces += 2;
                    snap(work, id);
                }
            }
            Kind::Joint { joint, .. } if !actor.links.is_empty() => {
                let bodies = &self.world.state.rigid_bodies;
                let ends = self.ends_of(actor).map(|e| e.map(|i| bodies[i].x));
                let Some([a, b]) = ends else {
                    return Ok(());
                };
                let anchor = self.place(id).map_or(a, |p| p.at);
                let near = blade.height(anchor).abs() < 0.02 + 0.2 * length(sub(a, b));
                let spring = *joint == Joined::Spring;
                if spring && blade.parts(a, b) || near && blade.parts(a, b) {
                    *(if spring {
                        &mut count.springs
                    } else {
                        &mut count.joints
                    }) += 1;
                    count.pieces += 2;
                    snap(work, id);
                }
            }
            _ if actor.soft.is_some() => self.cut_soft(work, &node, actor, blade, count)?,
            kind if kind.is_body() => {
                let Some(part) = actor.parts.first() else {
                    return Ok(());
                };
                let place = part.place(&self.world.state.rigid_bodies[part.body]);
                let surface = self.baked(&node, &part.form);
                if !Shape::new(surface.clone()).is_closed() {
                    count.open.push(node.name.clone());
                    return Ok(());
                }
                let pieces = cut_surface(&surface, &blade.seen_from(&place))
                    .map_err(|e| format!("{}: {e}", node.name))?;
                match pieces.len() {
                    0 => return Ok(()),
                    1 => count.partial += 1,
                    _ => count.complete += 1,
                }
                count.pieces += pieces.len();
                work.replace(id, pieces)?;
                for id in work.ids.clone() {
                    if work.carry.from.get(&id) == Some(&node.id) || id == node.id {
                        work.doc
                            .node_mut(id)
                            .into_iter()
                            .for_each(|n| n.cuts = node.cuts + 1);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The two bodies that a joint holds.
    fn ends_of(&self, actor: &Actor) -> Option<[usize; 2]> {
        use super::build::Link;
        let joints = &self.world.integrator;
        Some(match *actor.links.first()? {
            Link::Ball(i) => {
                let j = &joints.positional_constraints[i];
                [j.body_a, j.body_b]
            }
            Link::Hinge(i) => {
                let j = &joints.revolute_constraints[i];
                [j.body_a, j.body_b]
            }
            Link::Spring(i) => {
                let j = &joints.rigid_springs[i];
                [j.body_a, j.body_b]
            }
        })
    }

    /// The surface of an object with its size, and with the texture coordinates that it shows.
    pub(super) fn baked(&self, node: &Node, form: &Shape) -> Surface {
        let mut surface = form.surface.clone();
        surface.uvs = self.store.borrow_mut().look(form, &node.uv).uvs.to_vec();
        if node.transform.scale != [1.0; 3] {
            surface.stretch(node.transform.scale);
        }
        surface
    }

    fn cut_soft(
        &mut self,
        work: &mut Surgery,
        node: &Node,
        actor: &Actor,
        blade: &Blade,
        count: &mut Count,
    ) -> Result<(), String> {
        let Some(soft) = &actor.soft else {
            return Ok(());
        };
        let points = self.points_of(actor);
        let Some(stop) = blade.stop(&points) else {
            return Ok(());
        };
        let mut knife = physics::Blade::new(blade.normal, dot(blade.normal, blade.origin));
        if let Some(stop) = stop {
            knife = knife.until(blade.into, stop);
        }
        // The cut happens in a copy, and its pieces go into the document.
        let before = self.world.snapshot();
        let made = self.world.cut_soft_body_traced(soft.index, &knife);
        let state = &self.world.state;
        let read = |k: usize, vertices: &Vec<physics::CutVertex>| {
            let body = &state.soft_bodies[k];
            let range = body.particle_offset..body.particle_offset + body.num_vertices;
            let particles = &state.particles[range];
            let narrow = |t: &[usize; 3]| t.map(|i| i as u32);
            let side = |s: &Vec<[usize; 3]>| s.iter().map(narrow).collect();
            let data = TetData {
                points: vertices.iter().map(|v| v.mix(|i| soft.rest[i])).collect(),
                tets: body.mesh.tets.iter().map(|t| t.map(|i| i as u32)).collect(),
                held: (0..)
                    .zip(particles)
                    .filter(|(_, p)| p.inv_mass == 0.0)
                    .map(|p| p.0)
                    .collect(),
                radius: soft.radius,
                cut_faces: body.cut_faces.iter().map(narrow).collect(),
                wounds: body
                    .wounds
                    .iter()
                    .map(|w| [side(&w.sides[0]), side(&w.sides[1])])
                    .collect(),
            };
            let moving: Vec<[Vec3; 2]> = particles.iter().map(|p| [p.x, p.v]).collect();
            (data, moving)
        };
        let pieces: Result<Vec<_>, String> = made
            .map(|cut| {
                cut.pieces
                    .iter()
                    .zip(&cut.vertices)
                    .map(|(k, v)| read(*k, v))
                    .collect()
            })
            .map_err(|e| format!("{}: {e}", node.name));
        self.world.restore(&before);
        let pieces = pieces?;
        if pieces.is_empty() {
            return Ok(());
        }
        count.soft += 1;
        count.pieces += pieces.len();
        let home = Place::of(&node.transform);
        let mut meshes = Vec::with_capacity(pieces.len());
        for (k, (data, moving)) in pieces.into_iter().enumerate() {
            let mut part = Node::clone(node);
            if k > 0 {
                part.id = work.doc.next_id();
                part.name = work.doc.free_name(&node.name);
                work.carry.from.insert(part.id, node.id);
            }
            part.cuts += 1;
            work.carry.points.insert(part.id, moving);
            meshes.push((part.id, skin(&data).map_positions(|p| home.apply(p))));
            part.tets = Some(Tets::new(data));
            work.ids.push(part.id);
            work.put(part);
        }
        if meshes.len() > 1 {
            work.hand_over(node.id, &meshes);
        }
        Ok(())
    }
}

fn snap(work: &mut Surgery, id: u32) {
    work.ids.push(id);
    if let Some(Kind::Spring { snapped, .. } | Kind::Joint { snapped, .. }) =
        work.doc.node_mut(id).map(|n| &mut n.kind)
    {
        *snapped = true;
    }
}

/// The outside of tetrahedra.
fn skin(data: &TetData) -> TriMesh {
    let wide = data.tets.iter().map(|t| t.map(|i| i as usize)).collect();
    let mesh = physics::TetMesh::from_vertices_and_tets(&data.points, wide);
    TriMesh {
        positions: data.points.clone(),
        indices: mesh.surface().iter().map(|t| t.map(|i| i as u32)).collect(),
        normals: None,
    }
}

/// Whether tools for meshes work on this object.
pub fn check_rigid(node: &Node) -> Result<(), String> {
    if !node.kind.is_body() {
        return Err(format!("{} has no mesh of its own", node.name));
    }
    if node.physics.motion == Motion::Soft {
        return Err(format!("{} is soft. Make it rigid first", node.name));
    }
    Ok(())
}
