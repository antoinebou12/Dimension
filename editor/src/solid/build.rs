//! Makes a physics world from a document, and remembers which body belongs to which object.

use super::document::{Collides, Document, Joined, Kind, Motion, Node, Pins, RopeStyle, Transform};
use super::figure::{self, PARTS};
use super::magnets::{self, Bar};
use super::robot::Robot;
use super::route::{self, Rider, leader};
use super::shape::{Shape, TetData, Tets, bounds_of, box_uvs};
use super::store::{Collider, How, Store};
use super::{land, liquid, vehicle};
use crate::viewport::math::{
    Quat, Vec3, X, Y, about, add, inverse, length, mul, scale, sub, turn, unit,
};
use geometry::path::Route;
use physics::{CollisionShape, PhysicsWorld, RigidBody, TetMesh, Wound};
use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;
use std::sync::Arc;

pub const STILL: Quat = [1.0, 0.0, 0.0, 0.0];
/// Radius of the balls that stand for the vertices of a soft body, in edges.
const VERTEX: f32 = 0.2;

/// Position and orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub q: Quat,
}

impl Place {
    pub const HOME: Self = Self {
        at: [0.0; 3],
        q: STILL,
    };

    pub fn of(transform: &Transform) -> Self {
        Self {
            at: transform.position,
            q: transform.turn(),
        }
    }

    pub fn of_body(body: &RigidBody) -> Self {
        Self {
            at: body.x,
            q: body.q,
        }
    }

    pub fn apply(&self, p: Vec3) -> Vec3 {
        add(self.at, turn(self.q, p))
    }

    /// First `inner`, then this one.
    pub fn after(&self, inner: &Self) -> Self {
        Self {
            at: self.apply(inner.at),
            q: mul(self.q, inner.q),
        }
    }

    pub fn back(&self) -> Self {
        let q = inverse(self.q);
        Self {
            at: turn(q, scale(self.at, -1.0)),
            q,
        }
    }

    pub fn write(&self, transform: &mut Transform) {
        transform.position = self.at;
        transform.set_turn(self.q);
    }
}

/// A rigid body and what is drawn at its place.
#[derive(Clone, Debug)]
pub struct Part {
    pub body: usize,
    pub form: Shape,
    /// From the form to the body: first the size, then the turn, then the offset.
    pub size: Vec3,
    pub turn: Quat,
    pub offset: Vec3,
    /// Where the body was at the start.
    pub rest: Place,
}

impl Part {
    /// Place of the form in the world.
    pub fn place(&self, body: &RigidBody) -> Place {
        let inner = Place {
            at: self.offset,
            q: self.turn,
        };
        Place::of_body(body).after(&inner)
    }
}

#[derive(Clone, Debug)]
pub struct SoftPart {
    pub index: usize,
    pub tets: Tets,
    /// Outside, with texture coordinates at rest and marks for the faces of cuts.
    pub triangles: Arc<Vec<[u32; 3]>>,
    pub uvs: Arc<Vec<super::shape::Uvs>>,
    pub cut: Arc<Vec<bool>>,
    /// How far the drawn surface lies outside of the vertices.
    pub radius: f32,
    /// The vertices at rest, in the coordinates of the object.
    pub rest: Arc<Vec<Vec3>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Ball(usize),
    Hinge(usize),
    Spring(usize),
}

/// Everything in the physics world that belongs to one object.
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub id: u32,
    pub parts: Vec<Part>,
    pub soft: Option<SoftPart>,
    pub fluid: Option<usize>,
    /// The particles of a soft body or of water.
    pub particles: Option<Range<usize>>,
    /// The bodies between which a coil is drawn, from center to center.
    pub coil: Option<[usize; 2]>,
    pub links: Vec<Link>,
    pub how: Option<How>,
    /// In kg.
    pub mass: f32,
    /// Where the first body, or the middle of all particles, was at the start.
    pub rest: Option<Place>,
}

/// What a world was made from. Recorded poses share it.
#[derive(Clone, Debug)]
pub struct Cast {
    /// Grows with each new cast.
    pub build: u64,
    /// Grows when objects come or go, or change their shape.
    pub structure: u64,
    /// Another number after each hit that broke something, and 0 while everything is whole. Only
    /// this document has the pieces. The one that the user works on keeps the whole objects.
    pub broken: u64,
    pub doc: Document,
    pub actors: Vec<Actor>,
    pub robots: Vec<Robot>,
    /// What follows a path.
    pub riders: Vec<Rider>,
    /// Object and first body of each stick figure.
    pub figures: Vec<(u32, usize)>,
    pub notes: Vec<(u32, String)>,
    /// Vehicle and the path that it drives along.
    tracks: Vec<(u32, Route)>,
    by_id: HashMap<u32, usize>,
    /// Object of each body, and the number of its part.
    pub owners: Vec<(u32, usize)>,
    pub magnets: Vec<Bar>,
}

impl Cast {
    pub fn actor(&self, id: u32) -> Option<&Actor> {
        self.by_id.get(&id).map(|i| &self.actors[*i])
    }

    pub fn rider(&self, id: u32) -> Option<&Rider> {
        self.riders.iter().find(|r| r.id == id)
    }

    /// Whether something else than the document says where it is before the first step.
    pub fn is_led(&self, id: u32) -> bool {
        let mut above = std::iter::successors(Some(id), |id| self.doc.node(*id)?.parent).take(70);
        !self.robots.is_empty()
            && above.any(|id| self.robots.iter().any(|r| r.links().any(|l| l == id)))
            || !self.riders.is_empty()
                && leader(&self.doc, id).is_some_and(|lead| self.rider(lead).is_some())
    }

    pub fn track(&self, id: u32) -> Option<&Route> {
        self.tracks.iter().find(|t| t.0 == id).map(|t| &t.1)
    }

    pub fn note(&self, id: u32) -> Option<&str> {
        self.notes.iter().find(|n| n.0 == id).map(|n| n.1.as_str())
    }
}

fn track(doc: &Document, node: &Node) -> Option<(u32, Route)> {
    let Kind::Vehicle { path, .. } = node.kind else {
        return None;
    };
    let route = route::of(doc.node(path?)?)?;
    (route.length() > 0.1).then_some((node.id, route))
}

struct Builder<'a> {
    store: &'a mut Store,
    world: PhysicsWorld,
    cast: Cast,
    fixed: Option<usize>,
}

/// Makes the bodies, lets `settle` move them to where they are now, and joins them there.
pub fn build(
    doc: &Document,
    store: &mut Store,
    build: u64,
    structure: u64,
    settle: impl FnOnce(&mut PhysicsWorld, &Cast),
) -> (PhysicsWorld, Cast) {
    let mut world = PhysicsWorld::new();
    world.state.config = doc.world.config();
    let robots = Robot::find_all(doc);
    let riders = Rider::find_all(doc, store);
    let cast = Cast {
        build,
        structure,
        broken: 0,
        doc: doc.clone(),
        actors: Vec::with_capacity(doc.nodes.len()),
        robots: Vec::new(),
        riders,
        figures: Vec::new(),
        notes: Vec::new(),
        tracks: doc.nodes.iter().filter_map(|n| track(doc, n)).collect(),
        by_id: HashMap::new(),
        owners: Vec::new(),
        magnets: Vec::new(),
    };
    let mut builder = Builder {
        store,
        world,
        cast,
        fixed: None,
    };
    let mut driven: Vec<u32> = robots.iter().flatten().flat_map(|r| r.links()).collect();
    driven.extend(builder.cast.riders.iter().flat_map(|r| &r.bodies));
    for node in &doc.nodes {
        builder.add(node, driven.contains(&node.id));
    }
    builder.make_room();
    builder.world.hold_rest_pose();
    let cast = &mut builder.cast;
    cast.magnets = magnets::bars(doc, &cast.actors, &builder.world);
    settle(&mut builder.world, &builder.cast);
    for node in &doc.nodes {
        builder.join(node, &driven);
    }
    for robot in robots {
        match robot {
            Ok(robot) => builder.cast.robots.push(robot),
            Err((id, why)) => builder.cast.notes.push((id, why)),
        }
    }
    let Builder {
        mut world, cast, ..
    } = builder;
    world.hold_rest_pose();
    (world, cast)
}

impl Builder<'_> {
    fn make_room(&mut self) {
        for actor in &self.cast.actors {
            let node = self.cast.doc.node(actor.id);
            if let (Some(Kind::Water { count, spacing, .. }), Some(drops), Some(place)) =
                (node.map(|n| &n.kind), &actor.particles, &actor.rest)
            {
                let count = count.map(|n| n.max(1) as usize);
                let up = sub(place.apply([0.0, *spacing, 0.0]), place.at);
                liquid::make_room(&mut self.world, drops.clone(), count, up);
            }
        }
    }

    fn place_actor(&mut self, actor: Actor) {
        for (k, part) in actor.parts.iter().enumerate() {
            let owners = &mut self.cast.owners;
            owners.resize(owners.len().max(part.body + 1), (0, 0));
            owners[part.body] = (actor.id, k);
        }
        self.cast.by_id.insert(actor.id, self.cast.actors.len());
        self.cast.actors.push(actor);
    }

    fn note(&mut self, node: &Node, why: impl Into<String>) {
        self.cast.notes.push((node.id, why.into()));
    }

    fn body(&mut self, node: &Node, mut body: RigidBody) -> usize {
        let p = &node.physics;
        body.friction = if p.directional { p.forward } else { p.friction };
        body.restitution = p.bounce;
        body.rolling_friction = p.rolling;
        body.gravity_scale = p.gravity;
        body.damping = [p.damping, p.spin_damping];
        let own = 1_u32 << p.layer.min(31);
        (body.groups, body.collides_with) = match p.collides {
            Collides::All => (own, u32::MAX),
            Collides::Others => (own, !own),
            Collides::Same => (own, own),
            Collides::None => (0, 0),
        };
        if matches!(node.kind, Kind::Ground { .. } | Kind::Terrain { .. }) {
            body.groups = u32::MAX;
        }
        self.world.add_body(body)
    }

    fn add(&mut self, node: &Arc<Node>, driven: bool) {
        let place = Place::of(&node.transform);
        let size = node.transform.scale;
        let mut actor = Actor {
            id: node.id,
            ..Actor::default()
        };
        match &node.kind {
            Kind::Ground { .. } => {
                let Some(form) = self.store.form(&node.kind) else {
                    return;
                };
                let floor = RigidBody::kinematic(place.at, CollisionShape::HalfSpace);
                let body = self.body(node, floor.with_orientation(place.q));
                actor.parts.push(Part {
                    body,
                    form,
                    size: [1.0; 3],
                    turn: STILL,
                    offset: [0.0; 3],
                    rest: place,
                });
            }
            Kind::Terrain { .. } => {
                let form = self.store.form(&node.kind);
                let field = form
                    .as_ref()
                    .and_then(|form| land::field(&node.kind, &form.surface, size));
                let (Some(form), Some(field)) = (form, field) else {
                    return self.note(node, "The terrain has no size");
                };
                let ground = CollisionShape::HeightField(Arc::new(field));
                let ground = RigidBody::kinematic(place.at, ground).with_orientation(place.q);
                let body = self.body(node, ground);
                actor.parts.push(Part {
                    body,
                    form,
                    size,
                    turn: STILL,
                    offset: [0.0; 3],
                    rest: place,
                });
            }
            Kind::Sheet {
                size: [x, z],
                thickness,
                cells,
                pins,
            } => {
                let edges = [x * size[0], thickness * size[1], z * size[2]];
                let tets = node.tets.clone().unwrap_or_else(|| sheet(edges, *cells));
                let held = |[px, _, pz]: Vec3| {
                    let [ex, ez] = [0.499 * edges[0], 0.499 * edges[2]];
                    node.cuts == 0
                        && match pins {
                            Pins::None => false,
                            Pins::Corners => px.abs() > ex && pz.abs() > ez,
                            Pins::Edge => pz < -ez,
                        }
                };
                self.add_soft(node, &mut actor, tets, held);
            }
            Kind::Water {
                count,
                spacing,
                density,
                ..
            } => {
                let count = count.map(|n| n.max(1) as usize);
                let first = self.world.state.particles.len();
                let index = self
                    .world
                    .add_fluid_box([0.0; 3], count, *spacing, *density);
                liquid::fill(&mut self.world.state.fluids[index], &node.kind);
                for p in &mut self.world.state.particles[first..] {
                    p.x = place.apply(p.x);
                    p.v = node.physics.velocity;
                }
                actor.fluid = Some(index);
                actor.particles = Some(first..self.world.state.particles.len());
                actor.mass = density * spacing.powi(3) * count.iter().product::<usize>() as f32;
                actor.rest = Some(place);
            }
            Kind::Spring {
                length,
                stiffness,
                damping,
                bob,
                snapped,
            } => {
                let top = [0.18, 0.08, 0.18];
                self.add_part(
                    node,
                    &mut actor,
                    &Kind::Box { size: top },
                    place,
                    STILL,
                    0.0,
                );
                let low = Place {
                    at: place.apply([0.0, -length, 0.0]),
                    q: place.q,
                };
                let ball = Kind::Sphere { radius: *bob };
                actor.mass = self.add_part(node, &mut actor, &ball, low, STILL, node.physics.mass);
                self.start_moving(node, &actor.parts[1..]);
                if let (false, [top, ball]) = (snapped, &actor.parts[..]) {
                    let (top, ball) = (top.body, ball.body);
                    let spring = self
                        .world
                        .add_spring(top, ball, place.at, low.at, *stiffness, *damping);
                    actor.links.push(Link::Spring(spring));
                    actor.coil = Some([top, ball]);
                }
            }
            Kind::Rope { .. } => self.add_rope(node, &mut actor, place),
            Kind::Vehicle { .. } => self.add_vehicle(node, &mut actor, place),
            Kind::Figure {
                arm,
                leg,
                stiffness,
            } => {
                self.cast
                    .figures
                    .push((node.id, self.world.state.rigid_bodies.len()));
                let poses = figure::poses(0.0, *arm, *leg, *stiffness);
                for (kind, pose) in PARTS.iter().zip(poses) {
                    self.add_part(node, &mut actor, kind, place.after(&pose), STILL, 0.0);
                }
            }
            kind if kind.is_body() => {
                let form = match kind {
                    Kind::Mesh => node.shape.clone(),
                    _ => self.store.form(kind),
                };
                let Some(form) = form else {
                    return self.note(node, "The mesh is missing");
                };
                if node.physics.motion == Motion::Soft {
                    let detail = node.soft.detail;
                    let tets = match &node.tets {
                        Some(tets) => Ok(tets.clone()),
                        None => self.store.inside(&form, size, detail),
                    };
                    match tets {
                        Ok(tets) => self.add_soft(node, &mut actor, tets, |_| false),
                        Err(why) => return self.note(node, why),
                    }
                } else {
                    let Some(collider) = self.store.collider(kind, &form, size) else {
                        return self.note(node, "The mesh has no size");
                    };
                    self.add_rigid(node, &mut actor, form, &collider, driven);
                }
            }
            _ => return,
        }
        for part in &mut actor.parts {
            part.rest = Place::of_body(&self.world.state.rigid_bodies[part.body]);
        }
        actor.rest = actor.parts.first().map(|p| p.rest).or(actor.rest);
        self.place_actor(actor);
    }

    fn add_rigid(
        &mut self,
        node: &Node,
        actor: &mut Actor,
        form: Shape,
        collider: &Collider,
        driven: bool,
    ) {
        let p = &node.physics;
        let mass = if p.by_density {
            p.density * collider.volume
        } else {
            p.mass
        };
        let moves = p.motion == Motion::Dynamic && !driven;
        let place = Place::of(&node.transform);
        let body = collider.body(place.at, place.q, if moves { mass } else { 0.0 });
        let body = self.body(node, body);
        actor.how = Some(collider.how);
        actor.mass = mass;
        actor.parts.push(Part {
            body,
            form,
            size: node.transform.scale,
            turn: STILL,
            offset: scale(collider.center, -1.0),
            rest: place,
        });
        if p.motion != Motion::Static && !driven {
            self.start_moving(node, &actor.parts);
        }
    }

    fn start_moving(&mut self, node: &Node, parts: &[Part]) {
        for part in parts {
            let body = &mut self.world.state.rigid_bodies[part.body];
            body.v = node.physics.velocity;
            body.omega = node.physics.spin.map(f32::to_radians);
            if node.physics.asleep && body.inv_mass > 0.0 {
                body.sleeping = true;
                body.rest_time = 10.0;
            }
        }
    }

    /// Adds a body with the shape of `kind` and returns its mass.
    fn add_part(
        &mut self,
        node: &Node,
        actor: &mut Actor,
        kind: &Kind,
        place: Place,
        turned: Quat,
        mass: f32,
    ) -> f32 {
        const PLAIN: Vec3 = [1.0; 3];
        let Some(form) = self.store.form(kind) else {
            return 0.0;
        };
        let Some(collider) = self.store.collider(kind, &form, PLAIN) else {
            return 0.0;
        };
        let body = self.body(node, collider.body(place.at, place.q, mass));
        actor.parts.push(Part {
            body,
            form,
            size: PLAIN,
            turn: turned,
            offset: [0.0; 3],
            rest: place,
        });
        mass
    }

    /// All bits of a vehicle are drawn at one body, which slides as if it had wheels.
    fn add_vehicle(&mut self, node: &Node, actor: &mut Actor, place: Place) {
        const PLAIN: Vec3 = [1.0; 3];
        let kind = vehicle::grown(node);
        let Some(hull) = vehicle::hull(&kind) else {
            return;
        };
        let form = self.store.form(&hull);
        let collider = form.and_then(|form| self.store.collider(&hull, &form, PLAIN));
        let Some(collider) = collider else {
            return self.note(node, "It has no size");
        };
        let moves = node.physics.motion == Motion::Dynamic;
        actor.mass = node.physics.mass;
        let mass = if moves { actor.mass } else { 0.0 };
        let index = self.body(node, collider.body(place.at, place.q, mass));
        let body = &mut self.world.state.rigid_bodies[index];
        (body.friction, body.rolling_friction) = (0.0, 0.0);
        for bit in vehicle::bits(&kind) {
            if let Some(form) = self.store.form(&bit.kind) {
                actor.parts.push(Part {
                    body: index,
                    form,
                    size: PLAIN,
                    turn: bit.q,
                    offset: bit.at,
                    rest: place,
                });
            }
        }
        if moves {
            self.start_moving(node, &actor.parts[..1]);
        }
    }

    fn add_rope(&mut self, node: &Node, actor: &mut Actor, place: Place) {
        let Kind::Rope {
            style,
            segments,
            length,
            radius,
            hangs,
            snapped,
        } = &node.kind
        else {
            return;
        };
        let count = (*segments).max(1);
        let link = length / count as f32;
        let radius = radius.min(0.45 * link);
        let at = |along: f32| Place {
            at: place.apply([0.0, -along, 0.0]),
            q: place.q,
        };
        let mut last = hangs.then(|| {
            let top = Kind::Box {
                size: [3.0 * radius, 2.0 * radius, 3.0 * radius],
            };
            self.add_part(node, actor, &top, at(0.0), STILL, 0.0);
            actor.parts[0].body
        });
        let mass = node.physics.mass / count as f32;
        let capsule = Kind::Capsule {
            radius,
            height: (link - 2.0 * radius).max(0.05 * link),
        };
        // A ring of the chain reaches a bit into the next one.
        let ring = Kind::Torus {
            radius: 1.6 * radius,
            tube: 0.6 * radius,
        };
        let stretch = (link + 1.2 * radius) / (4.4 * radius);
        for k in 0..count {
            self.add_part(
                node,
                actor,
                &capsule,
                at((k as f32 + 0.5) * link),
                STILL,
                mass,
            );
            let part = actor.parts.last_mut().expect("just added");
            if *style == RopeStyle::Chain
                && let Some(form) = self.store.form(&ring)
            {
                let quarter = if k % 2 == 0 { 0.0 } else { FRAC_PI_2 };
                part.form = form;
                part.size = [1.0, 1.0, stretch];
                part.turn = mul(about(Y, quarter), about(X, FRAC_PI_2));
            }
            let body = part.body;
            if let Some(before) = last.filter(|_| !snapped.contains(&k)) {
                let joint = self
                    .world
                    .add_ball_joint(before, body, at(k as f32 * link).at);
                actor.links.push(Link::Ball(joint));
            } else if let Some(before) = last {
                self.world.pipeline.ignore_pair(before, body);
            }
            last = Some(body);
        }
        actor.mass = node.physics.mass;
        let first = usize::from(*hangs);
        self.start_moving(node, &actor.parts[first..]);
    }

    fn add_soft(
        &mut self,
        node: &Node,
        actor: &mut Actor,
        tets: Tets,
        held: impl Fn(Vec3) -> bool,
    ) {
        let place = Place::of(&node.transform);
        let data = &tets.data;
        let wide = |t: &[u32; 4]| t.map(|i| i as usize);
        let mesh =
            TetMesh::from_vertices_and_tets(&data.points, data.tets.iter().map(wide).collect());
        let edge = |t: &[u32; 4]| {
            let p = t.map(|i| data.points[i as usize]);
            length(sub(p[1], p[0])) + length(sub(p[2], p[0])) + length(sub(p[3], p[0]))
        };
        let edges = data.tets.iter().map(edge).sum::<f32>() / (3 * data.tets.len()) as f32;
        let [low, high] = bounds_of(&data.points);
        // Balls larger than the body is thick would push through to the other side.
        let thin = [0, 1, 2]
            .map(|k| high[k] - low[k])
            .into_iter()
            .fold(f32::MAX, f32::min);
        let radius = if data.radius > 0.0 {
            data.radius
        } else {
            (VERTEX * edges).min(thin / 6.0)
        };
        let triangles: Vec<[u32; 3]> = mesh.surface().iter().map(|t| t.map(|i| i as u32)).collect();
        let corners = |t: &[u32; 3]| t.map(|i| data.points[i as usize]);
        let uvs = triangles.iter().map(|t| box_uvs(corners(t))).collect();
        let sorted = |t: &[u32; 3]| {
            let mut t = *t;
            t.sort_unstable();
            t
        };
        let cuts: HashSet<_> = data.cut_faces.iter().map(sorted).collect();
        let cut = triangles
            .iter()
            .map(|t| cuts.contains(&sorted(t)))
            .collect();

        // The surface is drawn at the outside of the balls, so they start that much further inside.
        let shrink =
            [0, 1, 2].map(|k| 1.0 - (2.0 * radius / (high[k] - low[k]).max(1e-6)).min(0.5));
        let shrink = if node.cuts == 0 { shrink } else { [1.0; 3] };
        let middle = scale(add(low, high), 0.5);
        let inner: Vec<Vec3> = data
            .points
            .iter()
            .map(|p| [0, 1, 2].map(|k| middle[k] + (p[k] - middle[k]) * shrink[k]))
            .collect();
        let mesh = if node.cuts == 0 {
            TetMesh::from_vertices_and_tets(&inner, data.tets.iter().map(wide).collect())
        } else {
            mesh
        };
        let points: Vec<Vec3> = inner.iter().map(|p| place.apply(*p)).collect();
        let soft = &node.soft;
        let first = self.world.state.particles.len();
        let index = self.world.add_soft_mesh(
            &points,
            mesh,
            radius,
            soft.density,
            soft.young,
            soft.poisson,
        );
        let body = &mut self.world.state.soft_bodies[index];
        body.damping = soft.damping;
        body.drag = soft.drag;
        body.self_collision = soft.self_collision;
        let three = |t: &[u32; 3]| t.map(|i| i as usize);
        body.cut_faces = data.cut_faces.iter().map(three).collect();
        body.wounds = data
            .wounds
            .iter()
            .map(|w| Wound {
                sides: [0, 1].map(|k| w[k].iter().map(three).collect()),
            })
            .collect();
        let mut mass = 0.0;
        let stays: HashSet<u32> = data.held.iter().copied().collect();
        let particles = self.world.state.particles[first..].iter_mut();
        for ((particle, rest), i) in particles.zip(&data.points).zip(0..) {
            mass += 1.0 / particle.inv_mass;
            particle.v = node.physics.velocity;
            if held(*rest) || stays.contains(&i) {
                *particle = physics::Particle::kinematic(particle.x).with_radius(radius);
            }
        }
        actor.mass = mass;
        actor.rest = Some(Place {
            at: scale(
                points.iter().fold([0.0; 3], |s, p| add(s, *p)),
                1.0 / points.len() as f32,
            ),
            q: STILL,
        });
        actor.particles = Some(first..self.world.state.particles.len());
        actor.soft = Some(SoftPart {
            index,
            tets,
            triangles: Arc::new(triangles),
            uvs: Arc::new(uvs),
            cut: Arc::new(cut),
            radius,
            rest: Arc::new(inner),
        });
    }

    /// A body that stays in the world and touches nothing, for joints with only one object.
    fn fixed(&mut self) -> usize {
        *self.fixed.get_or_insert_with(|| {
            let mut body = RigidBody::kinematic([0.0; 3], CollisionShape::Sphere { radius: 0.01 });
            (body.groups, body.collides_with) = (0, 0);
            self.world.add_body(body)
        })
    }

    /// The body of an object that is nearest to a point.
    fn body_at(&mut self, id: Option<u32>, point: Vec3) -> Result<usize, String> {
        let Some(id) = id else {
            return Ok(self.fixed());
        };
        let far = |part: &&Part| length(sub(self.world.state.rigid_bodies[part.body].x, point));
        let parts = self
            .cast
            .actor(id)
            .map(|a| &a.parts[..])
            .unwrap_or_default();
        let near = parts.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        near.map(|p| p.body)
            .ok_or_else(|| format!("Object {id} is no rigid body"))
    }

    fn join(&mut self, node: &Arc<Node>, driven: &[u32]) {
        let mut links = Vec::new();
        let mut coil = None;
        match &node.kind {
            Kind::Joint {
                a,
                b,
                joint,
                axis,
                limited,
                low,
                high,
                speed,
                torque,
                stiffness,
                damping,
                breaks,
                snapped: false,
            } => {
                let start = Place::of(&node.transform);
                let shift = a.and_then(|a| self.cast.actor(a)?.shift(&self.world));
                let place = shift.map_or(start, |shift| shift.after(&start));
                // The arm of a robot that follows a path is held by the path.
                if a.is_some_and(|a| driven.contains(&a)) || b.is_some_and(|b| driven.contains(&b))
                {
                    self.place_actor(Actor {
                        id: node.id,
                        ..Actor::default()
                    });
                    return;
                }
                let ends = self
                    .body_at(*a, place.at)
                    .and_then(|a| Ok([a, self.body_at(*b, place.at)?]));
                let [a, b] = match ends {
                    Ok([a, b]) if a != b => [a, b],
                    Ok(_) => return self.note(node, "It needs two different objects"),
                    Err(why) => return self.note(node, why),
                };
                let axis = turn(place.q, unit(*axis).unwrap_or(Y));
                match joint {
                    Joined::Ball => {
                        links.push(Link::Ball(self.world.add_ball_joint(a, b, place.at)))
                    }
                    Joined::Spring => {
                        let ends = [a, b].map(|i| self.world.state.rigid_bodies[i].x);
                        let spring = self
                            .world
                            .add_spring(a, b, ends[0], ends[1], *stiffness, *damping);
                        links.push(Link::Spring(spring));
                        coil = Some([a, b]);
                    }
                    Joined::Hinge | Joined::Weld | Joined::Motor => {
                        // Angles count for the second body, seen from the first one.
                        let hinge = if *joint == Joined::Weld {
                            self.world.add_weld(b, a, place.at)
                        } else {
                            self.world.add_hinge(b, a, place.at, axis)
                        };
                        let row = &mut self.world.integrator.revolute_constraints[hinge];
                        if *joint == Joined::Hinge && *limited {
                            row.limits =
                                Some([low.min(*high), low.max(*high)].map(f32::to_radians));
                        }
                        row.fracture = (*breaks > 0.0).then_some(*breaks);
                        links.push(Link::Hinge(hinge));
                        if *joint == Joined::Motor {
                            self.world
                                .add_motor(b, a, axis, speed.to_radians(), *torque);
                        }
                    }
                }
            }
            _ => return,
        }
        self.place_actor(Actor {
            id: node.id,
            links,
            coil,
            ..Actor::default()
        });
    }
}

impl Actor {
    /// From where it was at the start to where it is now, by its first body or by the middle of all
    /// of its particles.
    pub fn shift(&self, world: &PhysicsWorld) -> Option<Place> {
        let rest = self.rest?;
        if let Some(part) = self.parts.first() {
            let body = &world.state.rigid_bodies[part.body];
            return Some(Place::of_body(body).after(&rest.back()));
        }
        let points = &world.state.particles[self.particles.clone()?];
        let sum = points.iter().fold([0.0; 3], |s, p| add(s, p.x));
        let middle = scale(sum, 1.0 / points.len().max(1) as f32);
        Some(Place {
            at: sub(middle, rest.at),
            q: STILL,
        })
    }
}

/// A flat block of tetrahedra, one cell thick, with its middle at the origin.
fn sheet([x, y, z]: Vec3, cells: u32) -> Tets {
    let cell = x.max(z) / cells.max(1) as f32;
    let counts = [x, z].map(|v| ((v / cell).round() as usize).max(1));
    let (points, mesh) = TetMesh::cells([counts[0], 1, counts[1]], 1.0, |_| true);
    let place = |[i, j, k]: Vec3| {
        [
            x * (i / counts[0] as f32 - 0.5),
            y * (j - 0.5),
            z * (k / counts[1] as f32 - 0.5),
        ]
    };
    Tets::new(TetData {
        points: points.into_iter().map(place).collect(),
        tets: mesh.tets.iter().map(|t| t.map(|i| i as u32)).collect(),
        ..TetData::default()
    })
}

/// Smallest and largest corner of an object in its own coordinates, without its turn. `None` for one
/// without a surface.
pub fn extent(node: &Node, store: &mut Store) -> Option<[Vec3; 2]> {
    let size = node.transform.scale;
    let around = |half: Vec3| Some([scale(half, -1.0), half]);
    match &node.kind {
        Kind::Ground { .. } => Some([[0.0; 3]; 2]),
        kind @ Kind::Terrain { .. } => {
            let form = store.form(kind)?;
            let ends = bounds_of(&form.surface.points);
            Some(ends.map(|p| [0, 1, 2].map(|k| p[k] * size[k])))
        }
        Kind::Sheet {
            size: [x, z],
            thickness,
            ..
        } => around([
            0.5 * x * size[0],
            0.5 * thickness * size[1],
            0.5 * z * size[2],
        ]),
        Kind::Water { count, spacing, .. } => around(count.map(|n| 0.5 * n as f32 * spacing)),
        Kind::Spring { length, bob, .. } => {
            let r = bob.max(0.09);
            Some([[-r, -length - bob, -r], [r, 0.04, r]])
        }
        Kind::Rope { length, radius, .. } => {
            let r = 1.6 * radius;
            Some([[-r, -length, -r], [r, *radius, r]])
        }
        Kind::Figure { .. } => Some([[-0.6, -0.9, -0.2], [0.6, 0.95, 0.2]]),
        Kind::Vehicle { size: whole, .. } => around([0, 1, 2].map(|k| 0.5 * whole[k] * size[k])),
        kind if kind.is_body() => {
            let form = match kind {
                Kind::Mesh => node.shape.clone(),
                _ => store.form(kind),
            }?;
            let [low, high] = form.bounds;
            Some([
                [0, 1, 2].map(|k| low[k] * size[k]),
                [0, 1, 2].map(|k| high[k] * size[k]),
            ])
        }
        _ => None,
    }
}

/// Bounds in the world of a box that is turned.
pub fn turned_bounds(place: &Place, [low, high]: [Vec3; 2]) -> [Vec3; 2] {
    let corner =
        |i: usize| place.apply([0, 1, 2].map(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }));
    bounds_of(&[0, 1, 2, 3, 4, 5, 6, 7].map(corner))
}
