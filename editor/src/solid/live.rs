//! The running simulation: steps, recorded poses, and how a change of the document gets into it.

use super::Solid;
use super::build::{Actor, Cast, Link, Place, build};
use super::crew::Crew;
use super::document::{Document, Kind};
use super::figure;
use super::robot::drive;
use super::rubbing::Rubbing;
use crate::space::Grab;
use crate::viewport::math::{Vec3, add, cross, length, scale, sub};
use physics::{PhysicsWorld, Snapshot};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Steps between two complete copies of the simulation.
const KEY_STEPS: u64 = 30;
/// Radius around the grabbed point within which a soft body is held, in edges.
const HOLD: f32 = 2.0;

/// The simulation at one step. Copies share their memory.
#[derive(Clone, Debug)]
pub struct Pose(Arc<Frame>);

#[derive(Debug)]
struct Frame {
    key: Arc<KeyFrame>,
    step: u64,
    clock: f32,
    /// Position, orientation, velocity and spin of each body.
    bodies: Vec<[f32; 13]>,
    points: Vec<Vec3>,
    crew: Crew,
    /// Velocity and temperature of the drops of all fluids.
    drops: Vec<[f32; 4]>,
    /// What was pulled in each step since the key.
    pulls: Vec<Option<Held>>,
}

#[derive(Debug)]
pub(super) struct KeyFrame {
    snapshot: Snapshot,
    cast: Arc<Cast>,
    step: u64,
    clock: f32,
    wear: BTreeMap<u32, Arc<Rubbing>>,
    crew: Crew,
}

/// What the user pulls.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub id: u32,
    from: Vec3,
    pub to: Vec3,
    stiffness: f32,
    what: Handle,
}

#[derive(Clone, Debug, PartialEq)]
enum Handle {
    /// A body, and the point in its coordinates.
    Body(usize, Vec3),
    /// Vertices with their offset from the grabbed point and how firmly they are held.
    Points(Vec<(usize, Vec3, f32)>),
}

/// How objects of the new document continue those of the old one.
#[derive(Clone, Debug, Default)]
pub struct Carry {
    /// New object and the old one that it is a piece of.
    pub from: HashMap<u32, u32>,
    /// Objects that were put somewhere else, and the way there.
    pub moved: HashMap<u32, Place>,
    /// Joints that hold on anew where the bodies are now.
    pub fresh: Vec<u32>,
    /// Position and speed of all vertices of soft pieces.
    pub points: HashMap<u32, Vec<[Vec3; 2]>>,
}

impl Carry {
    fn is_empty(&self) -> bool {
        self.from.is_empty()
            && self.moved.is_empty()
            && self.fresh.is_empty()
            && self.points.is_empty()
    }
}

impl Pose {
    pub fn bytes(&self) -> usize {
        let frame = &self.0;
        size_of_val(&frame.bodies[..])
            + size_of_val(&frame.points[..])
            + size_of_val(&frame.drops[..])
            + size_of_val(&frame.pulls[..])
            + frame.crew.bytes()
            + 200
    }

    /// Address and size of the key.
    pub fn shared_bytes(&self) -> (usize, usize) {
        let key = &self.0.key;
        // A sculpt can leave a different mesh in every key. Charge edited terrain
        // conservatively even if consecutive keys still share the same surface.
        let mut bytes = key.snapshot.bytes();
        for node in &key.cast.doc.nodes {
            if let Kind::Terrain { hand, .. } = &node.kind
                && !hand.is_empty()
                && let Some(part) = key.cast.actor(node.id).and_then(|a| a.parts.first())
            {
                let surface = &part.form.surface;
                bytes += size_of_val(surface.points.as_slice())
                    + size_of_val(surface.triangles.as_slice())
                    + size_of_val(surface.normals.as_slice())
                    + size_of_val(surface.tones.as_slice())
                    + size_of_val(surface.uvs.as_slice());
                if let physics::CollisionShape::HeightField(field) =
                    &key.snapshot.state().rigid_bodies[part.body].shape
                {
                    // The collision samples and the hand offsets.
                    bytes += hand.bytes() + size_of_val(field.heights());
                }
            }
        }
        (Arc::as_ptr(key).addr(), bytes)
    }

    pub fn cast(&self) -> &Arc<Cast> {
        &self.0.key.cast
    }

    pub fn step(&self) -> u64 {
        self.0.step
    }

    pub fn body(&self, index: usize) -> Option<(Place, [Vec3; 2])> {
        let b = self.0.bodies.get(index)?;
        let place = Place {
            at: [b[0], b[1], b[2]],
            q: [b[3], b[4], b[5], b[6]],
        };
        Some((place, [[b[7], b[8], b[9]], [b[10], b[11], b[12]]]))
    }

    pub fn points(&self) -> &[Vec3] {
        &self.0.points
    }
}

impl Solid {
    /// Starts the simulation from the document.
    pub(super) fn restart(&mut self) {
        self.build += 1;
        self.structure += 1;
        let store = self.store.get_mut();
        let (world, cast) = build(&self.doc, store, self.build, self.structure, |_, _| {});
        self.world = world;
        self.cast = Arc::new(cast);
        self.steps = 0;
        self.clock = 0.0;
        self.held = None;
        self.shown = None;
        self.wear.clear();
        self.pulls.clear();
        *self.key.get_mut() = None;
        self.restarts += 1;
        self.start_robots();
        self.crew = Crew::default();
        self.man_robots();
    }

    /// Robots and figures start where their paths do.
    pub(super) fn start_robots(&mut self) {
        for (body, place) in self.driven(self.clock) {
            let body = &mut self.world.state.rigid_bodies[body];
            (body.x, body.q) = (place.at, place.q);
        }
    }

    /// Takes over a changed document. The simulation goes on if it has started.
    pub(super) fn rebuild(&mut self, carry: &Carry, reshaped: bool) {
        if let Some(late) = &mut self.gathers
            && (self.steps == 0 || carry.is_empty())
        {
            *late = Some(late.unwrap_or(false) | reshaped);
            return;
        }
        self.go_on();
        if self.steps == 0 {
            return self.restart();
        }
        self.build += 1;
        self.structure += u64::from(reshaped);
        self.replace_world(self.with_pieces(), self.cast.broken, carry);
        if !carry.moved.is_empty() || !self.cast.riders.is_empty() {
            self.start_robots();
        }
        self.man_robots();
    }

    /// Makes the world of a document in which everything goes on as it was. `broken` is the number
    /// of the hit that this document comes from.
    pub(super) fn replace_world(&mut self, doc: Document, broken: u64, carry: &Carry) {
        let store = self.store.get_mut();
        let (old_world, old_cast) = (&self.world, &self.cast);
        // Bodies that are the same as before, and may be somewhere else.
        let mut bodies = HashMap::new();
        let settle = |world: &mut PhysicsWorld, cast: &Cast| {
            for actor in &cast.actors {
                let origin = carry.from.get(&actor.id).copied().unwrap_or(actor.id);
                if let Some(old) = old_cast.actor(origin) {
                    let moved = carry.moved.get(&actor.id);
                    let same = take_bodies(world, actor, old_world, old, moved);
                    if origin == actor.id {
                        bodies.extend(same);
                    }
                    take_particles(world, actor, old_world, old, moved);
                }
                if let (Some(points), Some(range)) =
                    (carry.points.get(&actor.id), actor.particles.clone())
                {
                    for (p, [x, v]) in world.state.particles[range].iter_mut().zip(points) {
                        (p.x, p.v) = (*x, *v);
                    }
                }
            }
        };
        let (mut world, mut cast) = build(&doc, store, self.build, self.structure, settle);
        cast.broken = broken;
        for actor in &cast.actors {
            let kind = |doc: &Document| doc.node(actor.id).map(|n| n.kind.clone());
            if let Some(old) = old_cast.actor(actor.id)
                && !carry.fresh.contains(&actor.id)
                && kind(&cast.doc) == kind(&old_cast.doc)
            {
                take_links(&mut world, actor, old_world, old, &bodies);
            }
        }
        let old_world = std::mem::replace(&mut self.world, world);
        self.cast = Arc::new(cast);
        for contact in &old_world.integrator.rigid_contacts {
            let ends = (bodies.get(&contact.body_a), bodies.get(&contact.body_b));
            if let (Some(a), Some(b)) = ends {
                let mut contact = contact.clone();
                (contact.body_a, contact.body_b) = (*a, *b);
                self.world.integrator.rigid_contacts.push(contact);
            }
        }
        self.world.state.wake_all();
        let old_wear = std::mem::take(&mut self.wear);
        for node in doc.nodes.iter().filter(|n| n.physics.wear) {
            let origin = carry.from.get(&node.id).unwrap_or(&node.id);
            if let Some(wear) = old_wear.get(origin) {
                self.wear.insert(node.id, wear.clone());
            }
        }
        self.held = self.held.take().and_then(|mut held| {
            let Handle::Body(index, _) = &mut held.what else {
                return None;
            };
            *index = *bodies.get(&*index)?;
            Some(held)
        });
        self.start_over_keys();
    }

    /// Takes over settings that need no new bodies.
    pub(super) fn recast(&mut self) {
        self.go_on();
        self.build += 1;
        let mut cast = Cast::clone(&self.cast);
        cast.build = self.build;
        cast.doc = self.with_pieces();
        self.world.state.config = self.doc.world.config();
        self.world.state.wake_all();
        self.cast = Arc::new(cast);
        self.start_over_keys();
        if self.steps == 0 {
            self.restarts += 1;
        }
    }

    fn start_over_keys(&mut self) {
        self.pulls.clear();
        *self.key.get_mut() = None;
    }

    pub(super) fn advance_one(&mut self) {
        self.go_on();
        self.trim_pulls();
        let held = self.held.clone();
        self.one_step(held.as_ref());
        self.pulls.push(held);
    }

    fn one_step(&mut self, held: Option<&Held>) {
        let dt = self.cast.doc.world.dt();
        self.push_robots(dt);
        self.drive_vehicles(dt);
        self.brush();
        if let Some(held) = held {
            held.pull(&mut self.world, dt);
        }
        self.step_world(dt);
        self.note_rescued();
        self.steps += 1;
        self.clock += dt;
        self.rub(dt);
        self.shatter();
        self.sense(dt);
    }

    /// Tells which objects the last step could not compute.
    fn note_rescued(&mut self) {
        let rescued = self.world.rescued();
        if rescued.is_empty() {
            return;
        }
        let cast = Arc::make_mut(&mut self.cast);
        let mut ids: Vec<u32> = rescued.bodies.iter().map(|b| cast.owners[*b].0).collect();
        for actor in &cast.actors {
            let own = actor.particles.clone().unwrap_or_default();
            if rescued.particles.iter().any(|p| own.contains(p)) {
                ids.push(actor.id);
            }
        }
        for id in ids {
            if cast.note(id).is_none() {
                let why = "It moved so wildly that it was stopped and put back";
                cast.notes.push((id, why.into()));
            }
        }
    }

    /// Bodies of robots and figures, with the places where they should be at a time.
    fn driven(&self, time: f32) -> Vec<(usize, Place)> {
        let cast = &self.cast;
        let mut driven = Vec::new();
        for robot in &cast.robots {
            for (id, place) in robot.poses(&cast.doc, time) {
                if let Some(part) = cast.actor(id).and_then(|a| a.parts.first()) {
                    // The body sits at the center of mass.
                    let at = place.apply(scale(part.offset, -1.0));
                    driven.push((part.body, Place { at, q: place.q }));
                }
            }
        }
        for rider in &cast.riders {
            let shift = rider.shift(time);
            for id in &rider.bodies {
                let Some(node) = cast.doc.node(*id) else {
                    continue;
                };
                if let Some(part) = cast.actor(*id).and_then(|a| a.parts.first()) {
                    let place = shift.after(&Place::of(&node.transform));
                    let at = place.apply(scale(part.offset, -1.0));
                    driven.push((part.body, Place { at, q: place.q }));
                }
            }
        }
        for (id, first) in &cast.figures {
            let Some(node) = cast.doc.node(*id) else {
                continue;
            };
            if let Kind::Figure {
                arm,
                leg,
                stiffness,
            } = node.kind
            {
                let base = Place::of(&node.transform);
                let poses = figure::poses(time, arm, leg, stiffness);
                driven.extend(
                    poses
                        .iter()
                        .enumerate()
                        .map(|(k, p)| (first + k, base.after(p))),
                );
            }
        }
        driven
    }

    fn push_robots(&mut self, dt: f32) {
        for (index, place) in self.driven(self.clock + dt) {
            let body = &mut self.world.state.rigid_bodies[index];
            [body.v, body.omega] = drive(&Place::of_body(body), &place, dt);
        }
    }

    /// Friction that depends on the direction, as with hairs that lie down one way.
    fn brush(&mut self) {
        let cast = &self.cast;
        for node in cast.doc.nodes.iter().filter(|n| n.physics.directional) {
            for part in cast.actor(node.id).iter().flat_map(|a| &a.parts) {
                let body = &mut self.world.state.rigid_bodies[part.body];
                let along = Place::of_body(body);
                let ahead = sub(along.apply([1.0, 0.0, 0.0]), along.at);
                let forward = crate::viewport::math::dot(ahead, body.v) >= 0.0;
                body.friction = if forward {
                    node.physics.forward
                } else {
                    node.physics.backward
                };
            }
        }
    }

    pub(super) fn capture_pose(&self) -> Pose {
        if let Some(shown) = &self.shown {
            return shown.clone();
        }
        let mut slot = self.key.borrow_mut();
        let fits = |k: &Arc<KeyFrame>| {
            let since = self.steps.wrapping_sub(k.step);
            Arc::ptr_eq(&k.cast, &self.cast)
                && since < KEY_STEPS
                && since <= self.pulls.len() as u64
        };
        if !slot.as_ref().is_some_and(fits) {
            *slot = Some(Arc::new(KeyFrame {
                snapshot: self.world.snapshot(),
                cast: self.cast.clone(),
                step: self.steps,
                clock: self.clock,
                wear: self.wear.clone(),
                crew: self.crew.clone(),
            }));
        }
        let key = slot.clone().expect("made above");
        let state = &self.world.state;
        let body = |b: &physics::RigidBody| {
            let ([x, y, z], [w, i, j, k]) = (b.x, b.q);
            let ([a, b, c], [d, e, f]) = (b.v, b.omega);
            [x, y, z, w, i, j, k, a, b, c, d, e, f]
        };
        let drops = |fluid: &physics::Fluid| {
            let warm = fluid.heat.as_ref().map(|heat| heat.temperatures.clone());
            let own = state.particles[fluid.range()].iter().enumerate();
            let drops = own.map(move |(i, p)| {
                let t = warm.as_ref().and_then(|t| t.get(i)).copied();
                [p.v[0], p.v[1], p.v[2], t.unwrap_or_default()]
            });
            drops.collect::<Vec<_>>()
        };
        // The pulls of a new key start with the next step.
        let since = (self.steps - key.step) as usize;
        let pulls = &self.pulls[self.pulls.len() - since..];
        let pulls = if pulls.iter().any(Option::is_some) {
            pulls.to_vec()
        } else {
            Vec::new()
        };
        Pose(Arc::new(Frame {
            step: self.steps,
            clock: self.clock,
            bodies: state.rigid_bodies.iter().map(body).collect(),
            points: state.particles.iter().map(|p| p.x).collect(),
            crew: self.crew.clone(),
            drops: state.fluids.iter().flat_map(drops).collect(),
            pulls,
            key,
        }))
    }

    /// Forgets what was pulled before the last key.
    fn trim_pulls(&mut self) {
        let start = self.key.get_mut().as_ref().map_or(self.steps, |k| k.step);
        let since = (self.steps - start) as usize;
        if self.pulls.len() > since {
            self.pulls.drain(..self.pulls.len() - since);
        }
    }

    pub(super) fn show_pose(&mut self, pose: &Pose) {
        let frame = &pose.0;
        let same = self
            .shown
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(&s.0.key, &frame.key));
        if !same {
            self.world.restore(&frame.key.snapshot);
            self.cast = frame.key.cast.clone();
            self.wear = frame.key.wear.clone();
        }
        for (body, i) in self.world.state.rigid_bodies.iter_mut().zip(0..) {
            if let Some((place, [v, omega])) = pose.body(i) {
                (body.x, body.q, body.v, body.omega) = (place.at, place.q, v, omega);
            }
        }
        for (particle, x) in self.world.state.particles.iter_mut().zip(&frame.points) {
            particle.x = *x;
        }
        let mut drops = frame.drops.iter();
        for fluid in &mut self.world.state.fluids {
            fluid.forget();
            let own = &mut self.world.state.particles[fluid.range()];
            for (i, (particle, [a, b, c, t])) in own.iter_mut().zip(&mut drops).enumerate() {
                particle.v = [*a, *b, *c];
                if let Some(now) = fluid.heat.as_mut().and_then(|h| h.temperatures.get_mut(i)) {
                    *now = *t;
                }
            }
        }
        let PhysicsWorld {
            state,
            integrator,
            pipeline,
            ..
        } = &mut self.world;
        pipeline.update_rigid(state, &mut integrator.rigid_contacts, state.config.dt);
        self.crew = frame.crew.clone();
        (self.steps, self.clock) = (frame.step, frame.clock);
        self.held = None;
        self.shown = Some(pose.clone());
    }

    /// Makes a pose that was only shown the present state of the simulation.
    pub(super) fn go_on(&mut self) {
        let Some(shown) = self.shown.take() else {
            return;
        };
        let Frame {
            key, step, pulls, ..
        } = &*shown.0;
        self.world.restore(&key.snapshot);
        self.cast = key.cast.clone();
        self.wear = key.wear.clone();
        self.crew = key.crew.clone();
        (self.steps, self.clock) = (key.step, key.clock);
        for i in 0..(step - key.step) as usize {
            self.one_step(pulls.get(i).and_then(Option::as_ref));
        }
        self.start_over_keys();
        if self.cast.build == self.build {
            return;
        }
        if self.cast.structure == self.structure {
            // Only settings have changed since then, and they stay changed.
            self.rebuild(&Carry::default(), false);
            return;
        }
        // Objects have come, gone or been cut since then. That has not happened yet.
        let mut doc = self.cast.doc.clone();
        for node in &mut doc.nodes {
            if let Some(now) = self.doc.node(node.id) {
                let node = Arc::make_mut(node);
                node.name.clone_from(&now.name);
                node.material.clone_from(&now.material);
                (node.visible, node.locked) = (now.visible, now.locked);
            }
        }
        let now = &self.doc;
        doc.name.clone_from(&now.name);
        (doc.sky, doc.render) = (now.sky.clone(), now.render.clone());
        (doc.offline, doc.debug) = (now.offline.clone(), now.debug.clone());
        self.doc = doc;
        self.build += 1;
        self.structure = self.cast.structure;
        let mut cast = Cast::clone(&self.cast);
        (cast.build, cast.doc) = (self.build, self.doc.clone());
        self.cast = Arc::new(cast);
        self.keep_pieces();
    }

    pub(super) fn hold(&mut self, grab: Option<Grab>) {
        let Some(grab) = grab else {
            self.held = None;
            return;
        };
        self.go_on();
        if let Some(held) = &mut self.held
            && (held.id, held.from) == (grab.id, grab.from)
        {
            (held.to, held.stiffness) = (grab.to, self.stiffness);
            return;
        }
        let Some(actor) = self.cast.actor(grab.id) else {
            return;
        };
        let bodies = &self.world.state.rigid_bodies;
        let far = |p: &usize| length(sub(bodies[*p].x, grab.from));
        let movable = actor
            .parts
            .iter()
            .map(|p| p.body)
            .filter(|b| bodies[*b].inv_mass > 0.0);
        let what = if let Some(soft) = &actor.soft {
            let body = &self.world.state.soft_bodies[soft.index];
            let range = body.particle_offset..body.particle_offset + body.num_vertices;
            let reach = HOLD * soft.radius / 0.2;
            let points: Vec<_> = range
                .filter_map(|i| {
                    let offset = sub(self.world.state.particles[i].x, grab.from);
                    let share = 1.0 - length(offset) / reach;
                    (share > 0.0).then_some((i, offset, share))
                })
                .collect();
            Handle::Points(points)
        } else if let Some(body) = movable.min_by(|a, b| far(a).total_cmp(&far(b))) {
            Handle::Body(body, bodies[body].to_local(grab.from))
        } else {
            return;
        };
        self.held = Some(Held {
            id: grab.id,
            from: grab.from,
            to: grab.to,
            stiffness: self.stiffness,
            what,
        });
    }

    /// The object that carries this one, itself or one above it, and how far that has moved since
    /// the start.
    pub(super) fn carrier(&self, id: u32) -> Option<(u32, Place)> {
        let doc = self.scene();
        let mut next = Some(id);
        for _ in 0..70 {
            let node = doc.node(next?)?;
            next = match node.kind {
                Kind::Joint { a, .. } => a,
                _ => node.parent,
            };
            let shift = self
                .cast
                .actor(node.id)
                .and_then(|actor| actor.shift(&self.world));
            let shift = shift.or_else(|| Some(self.cast.rider(node.id)?.shift(self.clock)));
            if let Some(shift) = shift {
                return Some((node.id, shift));
            }
        }
        None
    }

    /// Whether it may be somewhere else than in the document.
    pub(super) fn is_away(&self, id: u32) -> bool {
        self.steps > 0 || self.cast.is_led(id)
    }

    /// Where an object is now.
    pub(super) fn place(&self, id: u32) -> Option<Place> {
        let start = Place::of(&self.scene().node(id)?.transform);
        if !self.is_away(id) {
            return Some(start);
        }
        if let Some(rider) = self.cast.rider(id).filter(|r| r.bodies.is_empty()) {
            return Some(rider.place(self.clock));
        }
        Some(
            self.carrier(id)
                .map_or(start, |(_, shift)| shift.after(&start)),
        )
    }

    /// The document that fits what is shown: an older one, if objects have changed since.
    pub(crate) fn scene(&self) -> &Document {
        if self.cast.structure == self.structure && self.cast.broken == 0 {
            &self.doc
        } else {
            &self.cast.doc
        }
    }
}

/// Puts new bodies where the old ones are. Returns pairs of an old and a new body with the same
/// center.
fn take_bodies(
    world: &mut PhysicsWorld,
    actor: &Actor,
    old_world: &PhysicsWorld,
    old: &Actor,
    moved: Option<&Place>,
) -> Vec<(usize, usize)> {
    let mut same = Vec::new();
    let before = &old_world.state.rigid_bodies;
    for (k, part) in actor.parts.iter().enumerate() {
        let body = &mut world.state.rigid_bodies[part.body];
        // Pieces, and shapes with another number of parts, all go on from the first one.
        let from = old
            .parts
            .get(k)
            .filter(|_| old.parts.len() == actor.parts.len());
        let Some(from) = from.or(old.parts.first()) else {
            // It was soft before.
            if let Some(shift) = old.shift(old_world) {
                body.x = shift.apply(body.x);
            }
            if body.inv_mass > 0.0 {
                body.v = mean_speed(old_world, old);
            }
            continue;
        };
        let was = &before[from.body];
        if part.offset == from.offset && part.size == from.size {
            same.push((from.body, part.body));
        }
        if let Some(way) = moved {
            let now = way.after(&Place::of_body(was));
            (body.x, body.q) = (now.at, now.q);
            continue;
        }
        // Both are given in the coordinates of the document, so the motion so far fits both.
        let shift = Place::of_body(was).after(&from.rest.back());
        let now = shift.after(&part.rest);
        (body.x, body.q) = (now.at, now.q);
        if body.inv_mass > 0.0 {
            body.v = add(was.v, cross(was.omega, sub(now.at, was.x)));
            body.omega = was.omega;
        }
    }
    same
}

fn mean_speed(world: &PhysicsWorld, actor: &Actor) -> Vec3 {
    if let Some(part) = actor.parts.first() {
        return world.state.rigid_bodies[part.body].v;
    }
    let points = &world.state.particles[actor.particles.clone().unwrap_or(0..0)];
    let sum = points.iter().fold([0.0; 3], |s, p| add(s, p.v));
    scale(sum, 1.0 / points.len().max(1) as f32)
}

fn take_particles(
    world: &mut PhysicsWorld,
    actor: &Actor,
    old_world: &PhysicsWorld,
    old: &Actor,
    moved: Option<&Place>,
) {
    let Some(new) = actor.particles.clone() else {
        return;
    };
    let old_fluid = old.fluid;
    if let Some(old) = old.particles.clone().filter(|r| r.len() == new.len()) {
        let from = &old_world.state.particles[old];
        for (p, was) in world.state.particles[new].iter_mut().zip(from) {
            (p.x, p.v) = match moved {
                Some(way) => (way.apply(was.x), [0.0; 3]),
                None => (was.x, was.v),
            };
        }
        if let (Some(new), Some(old)) = (actor.fluid, old_fluid)
            && let Some(new) = &mut world.state.fluids[new].heat
            && let Some(old) = &old_world.state.fluids[old].heat
            && new.reference == old.reference
        {
            new.temperatures.clone_from(&old.temperatures);
        }
        return;
    }
    // Another number of vertices: keep the place and the motion as a whole.
    let shift = old.shift(old_world).unwrap_or(Place::HOME);
    let v = mean_speed(old_world, old);
    for p in &mut world.state.particles[new] {
        (p.x, p.v) = (shift.apply(p.x), v);
    }
}

/// Joints hold on where they did before, if both of their bodies are still the same.
fn take_links(
    world: &mut PhysicsWorld,
    actor: &Actor,
    old_world: &PhysicsWorld,
    old: &Actor,
    bodies: &HashMap<usize, usize>,
) {
    if actor.links.len() != old.links.len() {
        return;
    }
    let (to, from) = (&mut world.integrator, &old_world.integrator);
    let fits = |old: [usize; 2], new: [usize; 2]| {
        old.iter().zip(&new).all(|(a, b)| bodies.get(a) == Some(b))
    };
    for (new, was) in actor.links.iter().zip(&old.links) {
        match (new, was) {
            (Link::Ball(a), Link::Ball(b)) => {
                let (to, from) = (
                    &mut to.positional_constraints[*a],
                    &from.positional_constraints[*b],
                );
                let ends = [to.body_a, to.body_b];
                if fits([from.body_a, from.body_b], ends) {
                    *to = from.clone();
                    [to.body_a, to.body_b] = ends;
                }
            }
            (Link::Hinge(a), Link::Hinge(b)) => {
                let (to, from) = (
                    &mut to.revolute_constraints[*a],
                    &from.revolute_constraints[*b],
                );
                let ends = [to.body_a, to.body_b];
                if fits([from.body_a, from.body_b], ends) {
                    *to = from.clone();
                    [to.body_a, to.body_b] = ends;
                }
            }
            (Link::Spring(a), Link::Spring(b)) => {
                let (to, from) = (&mut to.rigid_springs[*a], &from.rigid_springs[*b]);
                let ends = [to.body_a, to.body_b];
                if fits([from.body_a, from.body_b], ends) {
                    *to = from.clone();
                    [to.body_a, to.body_b] = ends;
                }
            }
            _ => {}
        }
    }
}

impl Held {
    /// Speeds up the body like a spring with just enough damping.
    fn pull(&self, world: &mut PhysicsWorld, dt: f32) {
        let pace = 6.0 + 24.0 * self.stiffness.clamp(0.0, 1.0);
        let toward = |x: Vec3, v: Vec3| {
            let wish = sub(self.to, x);
            let bottom = 1.0 + 2.0 * pace * dt + pace * pace * dt * dt;
            [0, 1, 2].map(|k| (v[k] + dt * pace * pace * wish[k]) / bottom - v[k])
        };
        match &self.what {
            Handle::Body(index, local) => {
                let body = &mut world.state.rigid_bodies[*index];
                body.wake();
                let point = body.to_world(*local);
                let change = toward(point, body.velocity_at(point));
                let arm = sub(point, body.x);
                // Mass that the point seems to have in each direction.
                let inertia = body.inv_inertia_world();
                let mut push = [0.0; 9];
                for k in 0..3 {
                    let mut unit = [0.0; 3];
                    unit[k] = 1.0;
                    let twist = cross(arm, unit);
                    let spin = [0, 1, 2].map(|r| {
                        inertia[3 * r] * twist[0]
                            + inertia[3 * r + 1] * twist[1]
                            + inertia[3 * r + 2] * twist[2]
                    });
                    let felt = add(scale(unit, body.inv_mass), cross(spin, arm));
                    (0..3).for_each(|r| push[3 * r + k] = felt[r]);
                }
                if let Some(mass) = mathlib::math3d::mat3_inverse(&push) {
                    let impulse = [0, 1, 2].map(|r| {
                        mass[3 * r] * change[0]
                            + mass[3 * r + 1] * change[1]
                            + mass[3 * r + 2] * change[2]
                    });
                    body.apply_impulse(impulse, point);
                }
                body.omega = scale(body.omega, (-8.0 * dt).exp());
            }
            Handle::Points(points) => {
                for (i, offset, share) in points {
                    let p = &mut world.state.particles[*i];
                    let change = toward(sub(p.x, *offset), p.v);
                    if p.inv_mass > 0.0 {
                        p.v = add(p.v, scale(change, *share));
                    }
                }
            }
        }
    }
}
