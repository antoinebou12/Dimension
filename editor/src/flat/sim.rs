//! The running simulation of a document.

use super::document::{Document, End, Joint, Kind, Link, Motion, Node};
use super::paint::Mesh;
use super::shape;
use crate::space::{Grab, Moving};
use physics::flat::{
    self, BodyDef, Bounds, JointDef, Link as Tie, Motor, Place, Shape, Spring, Vec2, World,
};
use std::collections::HashMap;
use std::sync::Arc;

/// What an object is in the world of the solver.
#[derive(Clone, Debug)]
pub enum Part {
    Body {
        body: usize,
        /// Origin of the object, seen from the frame of the body.
        origin: Vec2,
    },
    Soft(usize),
    Water {
        first: usize,
        count: usize,
    },
    /// `None` if it was cut before the start.
    Joint(Option<usize>),
    Chain(Chain),
}

/// A rope, a chain or a bridge.
#[derive(Clone, Debug)]
pub struct Chain {
    pub bodies: Vec<usize>,
    /// One before each body and one after the last.
    pub joints: Vec<Option<usize>>,
    /// Keeps the ends from going farther apart than the rope is long.
    pub stay: Option<usize>,
    pub half: f32,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub node: Arc<Node>,
    pub part: Part,
    pub mesh: Option<Arc<Mesh>>,
    /// The body that it was a part of before a hit broke it. The document still has only that one.
    pub whole: Option<Arc<Whole>>,
}

#[derive(Clone, Debug)]
pub struct Whole {
    pub node: Arc<Node>,
    /// Its origin, seen from the frame of the body, which all pieces share.
    pub origin: Vec2,
}

/// Everything that stays the same between two cuts. Poses share it.
#[derive(Clone, Debug, Default)]
pub struct Base {
    pub world: Arc<World>,
    pub items: Vec<Item>,
    /// How often something broke so far.
    pub breaks: u32,
}

impl Base {
    pub fn bytes(&self) -> usize {
        let world = &self.world;
        size_of_val(&world.bodies[..])
            + size_of_val(&world.joints[..])
            + size_of_val(&world.grains.position[..]) * 4
            + size_of_val(&self.items[..])
    }
}

#[derive(Clone, Copy, Debug)]
struct Move {
    position: Vec2,
    angle: f32,
    velocity: Vec2,
    spin: f32,
    still: f32,
    awake: bool,
}

/// Pose of everything at one step.
#[derive(Clone, Debug)]
pub struct Pose {
    base: Arc<Base>,
    bodies: Arc<[Move]>,
    grains: Arc<[[Vec2; 2]]>,
    broken: Arc<[usize]>,
    time: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Sim {
    pub world: World,
    pub base: Arc<Base>,
    /// Why the document could not be simulated.
    pub problem: Option<String>,
    /// The joint that pulls a body, or nothing for a soft body.
    hold: Option<Option<usize>>,
    /// Bodies that can break, with the numbers of their items. Read again after changes.
    pub(super) fragile: Option<Arc<HashMap<usize, usize>>>,
}

impl Pose {
    pub fn base(&self) -> &Arc<Base> {
        &self.base
    }

    pub fn bytes(&self) -> usize {
        size_of_val(&*self.bodies) + size_of_val(&*self.grains) + size_of_val(&*self.broken) + 64
    }
}

impl Sim {
    /// Builds the world of a document. Looks of objects that did not change come from `old`.
    pub fn new(doc: &Document, old: Option<&Self>) -> Result<Self, String> {
        let mut sim = Self {
            world: World::new(doc.settings()),
            ..Self::default()
        };
        sim.insert(doc, &doc.nodes, old)?;
        Ok(sim)
    }

    /// An empty world for a document that cannot be simulated.
    pub fn broken(problem: String) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    /// Adds nodes of the document to the running world, all or nothing.
    pub fn insert(
        &mut self,
        doc: &Document,
        nodes: &[Arc<Node>],
        old: Option<&Self>,
    ) -> Result<(), String> {
        doc.check_water()?;
        self.release();
        let known: HashMap<u32, &Item> = old
            .iter()
            .flat_map(|sim| &sim.base.items)
            .map(|item| (item.node.id, item))
            .collect();
        let mut world = self.world.clone();
        let mut items = self.base.items.clone();
        // Of a broken body the first piece, like `item`.
        let both = |i: &Item| (i.node.id, i.part.clone());
        let mut parts: HashMap<u32, Part> = items.iter().rev().map(both).collect();
        for node in nodes {
            let at = |e: String| format!("{}: {e}", node.name);
            let part = if node.is_soft() {
                let def = shape::soft(node).map_err(at)?;
                let velocity = node.physics.velocity.into();
                Part::Soft(
                    world
                        .add_soft(&def, velocity)
                        .map_err(|e| at(e.to_string()))?,
                )
            } else if node.kind.is_solid() {
                let body = world.add(body_of(node)).map_err(|e| at(e.to_string()))?;
                Part::Body {
                    body,
                    origin: Vec2::ZERO,
                }
            } else if let Kind::Water { .. } = node.kind {
                let place = node.transform.place();
                let area = shape::extent(node);
                let first = world.grains.len();
                let around = Bounds {
                    min: area.min + place.position,
                    max: area.max + place.position,
                };
                let count = world.pour(around, node.physics.velocity.into());
                for p in &mut world.grains.position[first..] {
                    *p = place.apply(*p - place.position);
                }
                Part::Water { first, count }
            } else {
                continue;
            };
            parts.insert(node.id, part);
        }
        for node in nodes {
            if let Some(joint) = node.joint() {
                let at = |e: flat::FlatError| format!("{}: {e}", node.name);
                let part = connect(&mut world, doc, node, joint, &parts).map_err(at)?;
                parts.insert(node.id, part);
            }
        }
        items.extend(nodes.iter().filter_map(|node| {
            let part = parts.remove(&node.id)?;
            let old = known.get(&node.id).filter(|i| Arc::ptr_eq(&i.node, node));
            let mesh = match (&part, old) {
                (Part::Body { .. }, Some(item)) => item.mesh.clone(),
                (Part::Body { .. }, None) => Some(Arc::new(Mesh::new(node, doc.render.round))),
                _ => None,
            };
            Some(Item {
                node: node.clone(),
                part,
                mesh,
                whole: None,
            })
        }));
        world.refresh();
        self.world = world;
        self.rebase(items);
        Ok(())
    }

    /// Takes objects out of the running world. Water and soft bodies cannot leave it: then nothing
    /// happens, and the answer is `false`.
    pub fn remove(&mut self, ids: &[u32]) -> bool {
        self.release();
        let (gone, stay): (Vec<Item>, Vec<Item>) = self
            .base
            .items
            .iter()
            .cloned()
            .partition(|item| ids.contains(&item.node.id));
        if gone
            .iter()
            .any(|i| matches!(i.part, Part::Soft(_) | Part::Water { .. }))
        {
            return false;
        }
        for item in &gone {
            match &item.part {
                Part::Body { body, .. } => self.world.remove(*body),
                Part::Chain(chain) => chain.bodies.iter().for_each(|&b| self.world.remove(b)),
                Part::Joint(Some(joint)) => {
                    let joint = &mut self.world.joints[*joint];
                    joint.broken = true;
                    let ends = [Some(joint.b), joint.a];
                    ends.into_iter()
                        .flatten()
                        .for_each(|b| self.world.bodies[b].wake());
                }
                _ => {}
            }
        }
        self.rebase(stay);
        true
    }

    pub fn items(&self) -> &[Item] {
        &self.base.items
    }

    /// An object, or the first piece of a broken one.
    pub fn item(&self, id: u32) -> Option<&Item> {
        self.base.items.iter().find(|item| item.node.id == id)
    }

    /// An object, or all pieces of a broken one.
    pub fn all(&self, id: u32) -> impl Iterator<Item = &Item> {
        self.base.items.iter().filter(move |i| i.node.id == id)
    }

    /// How many pieces a hit made of an object, or 0.
    pub fn pieces(&self, id: u32) -> usize {
        self.all(id).filter(|item| item.whole.is_some()).count()
    }

    /// Makes the present state the start of the poses from now on, after a cut.
    pub fn rebase(&mut self, items: Vec<Item>) {
        self.fragile = None;
        let mut world = self.world.clone();
        // Who pulls a body now does not belong to the start of the poses.
        match self.hold {
            Some(Some(joint)) if joint + 1 == world.joints.len() => {
                world.joints.pop();
            }
            Some(None) => world.grains.take(None),
            _ => {}
        }
        self.base = Arc::new(Base {
            world: Arc::new(world),
            items,
            breaks: self.base.breaks,
        });
    }

    /// Gives a body the present shapes of its node, where it is now. False if it has no body.
    pub fn reshape(&mut self, node: &Arc<Node>, round: f32) -> bool {
        self.replace_shape(node, round, false).is_ok()
    }

    /// A single piece keeps the body's slot and all joint anchors in World::split.
    pub fn replace_hills(&mut self, node: &Arc<Node>, round: f32) -> Result<(), String> {
        self.replace_shape(node, round, true)
    }

    fn replace_shape(&mut self, node: &Arc<Node>, round: f32, hills: bool) -> Result<(), String> {
        let found = self.items().iter().position(|i| i.node.id == node.id);
        let Some((i, Part::Body { body, origin })) =
            found.map(|i| (i, self.items()[i].part.clone()))
        else {
            return Err(format!("Object {} has no live collider", node.id));
        };
        let old = &self.world.bodies[body];
        if hills
            && (!matches!(node.kind, Kind::Hills { .. })
                || !matches!(self.items()[i].node.kind, Kind::Hills { .. })
                || node.physics.motion != Motion::Static
                || old.kind != flat::Kind::Static
                || self.items()[i].whole.is_some())
        {
            return Err(format!(
                "Select an intact fixed Hills object instead of {}",
                node.id
            ));
        }
        let bounds = hills.then(|| old.bounds());
        let shapes = shape::shapes(node);
        let shapes = shapes.iter().map(|s| s.moved(origin)).collect();
        let mesh = Arc::new(Mesh::new(node, round));
        self.world
            .split(body, vec![shapes])
            .map_err(|e| e.to_string())?;
        if let Some(bounds) = bounds {
            // Split wakes old contacts. A raised surface can reach sleepers without one.
            let area = bounds
                .union(self.world.bodies[body].bounds())
                .grow(self.world.settings.speculative.max(1e-3));
            for other in &mut self.world.bodies {
                if other.present
                    && other.kind == flat::Kind::Dynamic
                    && area.touches(other.bounds())
                {
                    other.wake();
                }
            }
        }
        let mut items = self.base.items.clone();
        items[i].mesh = Some(mesh);
        items[i].node = node.clone();
        self.rebase(items);
        Ok(())
    }

    /// Paints objects again, for example with other corners. The world of the base stays, so that
    /// older poses still fit.
    pub fn repaint(&mut self, doc: &Document, changed: impl Fn(&Node) -> bool) {
        let mut items = self.base.items.clone();
        for item in items.iter_mut().filter(|i| i.mesh.is_some()) {
            if let Some(node) = doc.node(item.node.id).filter(|n| changed(n)) {
                let mut own = (*item.node).clone();
                own.material.pattern = node.material.pattern;
                item.node = Arc::new(own);
                item.mesh = Some(Arc::new(Mesh::new(&item.node, doc.render.round)));
            }
        }
        self.base = Arc::new(Base {
            world: self.base.world.clone(),
            items,
            breaks: self.base.breaks,
        });
    }

    pub fn step(&mut self, dt: f32) {
        self.world.step(dt);
        for item in &self.base.items {
            if let Part::Chain(chain) = &item.part
                && let Some(stay) = chain.stay
            {
                let joints = &mut self.world.joints;
                joints[stay].broken |= chain.joints.iter().flatten().any(|&j| joints[j].broken);
            }
        }
    }

    /// Takes over everything from the document that can change while the simulation runs.
    pub fn tune(&mut self, doc: &Document) {
        self.world.settings = doc.settings();
        self.fragile = None;
        let base = self.base.clone();
        let nodes: HashMap<u32, &Arc<Node>> = doc.nodes.iter().map(|n| (n.id, n)).collect();
        for item in &base.items {
            let Some(node) = nodes.get(&item.node.id) else {
                continue;
            };
            let p = &node.physics;
            match &item.part {
                Part::Body { body, .. } => {
                    let own = &mut self.world.bodies[*body];
                    own.kind = match item.whole {
                        Some(_) => flat::Kind::Dynamic,
                        None => kind_of(p.motion),
                    };
                    if own.kind == flat::Kind::Static {
                        (own.velocity, own.spin) = (Vec2::ZERO, 0.0);
                    }
                    self.tune_body(*body, node);
                }
                Part::Chain(chain) => {
                    for &body in &chain.bodies {
                        self.tune_body(body, node);
                    }
                }
                Part::Soft(soft) => {
                    let body = &mut self.world.grains.softs[*soft];
                    body.stiffness = node.soft.stiffness;
                    body.area_stiffness = node.soft.area;
                    body.bending = node.soft.bending;
                    body.damping = node.soft.damping;
                    body.friction = p.friction;
                    body.refresh();
                }
                Part::Joint(Some(number)) => {
                    if let Some(joint) = node.joint() {
                        let own = &mut self.world.joints[*number];
                        own.link = tie(joint, doc.ends(joint));
                        own.strength = strength(joint);
                        own.collide = joint.collide;
                    }
                }
                Part::Joint(None) | Part::Water { .. } => {}
            }
        }
        self.world.wake_all();
    }

    /// Gives a body the speed of the document, as if it started now.
    pub fn push(&mut self, node: &Node) {
        let p = &node.physics;
        let base = self.base.clone();
        for item in base.items.iter().filter(|i| i.node.id == node.id) {
            if let Part::Body { body, .. } = item.part
                && p.motion != Motion::Static
            {
                let own = &mut self.world.bodies[body];
                (own.velocity, own.spin) = (p.velocity.into(), p.spin.to_radians());
            }
        }
    }

    fn tune_body(&mut self, body: usize, node: &Node) {
        let p = &node.physics;
        let own = &mut self.world.bodies[body];
        own.density = p.density;
        own.friction = p.friction;
        own.backward_friction = p.directional.then_some(p.backward);
        own.restitution = p.bounce;
        own.rolling = p.rolling;
        own.belt = p.belt;
        own.gravity_scale = p.gravity;
        own.damping = p.damping;
        own.spin_damping = p.spin_damping;
        own.group = group_of(node);
        own.collides = p.collides;
        if own.kind == flat::Kind::Kinematic {
            own.velocity = p.velocity.into();
            own.spin = p.spin.to_radians();
        }
    }

    // ---- Poses

    pub fn capture(&self) -> Pose {
        let hold = self.hold.flatten();
        let moves = self.world.bodies.iter().map(|b| Move {
            position: b.position,
            angle: b.angle,
            velocity: b.velocity,
            spin: b.spin,
            still: b.still,
            awake: b.awake,
        });
        let grains = &self.world.grains;
        let joints = self.world.joints.iter().enumerate();
        Pose {
            base: self.base.clone(),
            bodies: moves.collect(),
            grains: grains
                .position
                .iter()
                .zip(&grains.velocity)
                .map(|(p, v)| [*p, *v])
                .collect(),
            broken: joints
                .filter(|(i, j)| j.broken && Some(*i) != hold)
                .map(|(i, _)| i)
                .collect(),
            time: self.world.time,
        }
    }

    pub fn show(&mut self, pose: &Pose) {
        self.release();
        if !Arc::ptr_eq(&self.base, &pose.base) {
            self.world = (*pose.base.world).clone();
            self.base = pose.base.clone();
            self.fragile = None;
        }
        for (body, m) in self.world.bodies.iter_mut().zip(&*pose.bodies) {
            (body.position, body.angle) = (m.position, m.angle);
            (body.velocity, body.spin) = (m.velocity, m.spin);
            (body.still, body.awake) = (m.still, m.awake);
        }
        let grains = &mut self.world.grains;
        for (i, [p, v]) in pose.grains.iter().enumerate() {
            (grains.position[i], grains.velocity[i]) = (*p, *v);
        }
        for (i, joint) in self.world.joints.iter_mut().enumerate() {
            joint.broken = pose.broken.contains(&i);
        }
        self.world.time = pose.time;
    }

    // ---- Pulling

    pub fn pull(&mut self, grab: &Grab, stiffness: f32) {
        let [from, to] = [grab.from, grab.to].map(|p| flat::vec2(p[0], p[1]));
        if let Some(hold) = self.hold {
            match hold {
                Some(joint) => {
                    if let Some(Tie::Pull { target, .. }) =
                        self.world.joints.get_mut(joint).map(|j| &mut j.link)
                    {
                        *target = to;
                    }
                }
                None => self.world.grains.pull_to(to),
            }
            return;
        }
        let body = match self.piece_at(grab.id, from).map(|item| &item.part) {
            Some(Part::Body { body, .. }) => *body,
            Some(Part::Chain(chain)) => {
                let far = |b: &usize| (self.world.bodies[*b].position - from).length();
                let nearest = chain.bodies.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                match nearest {
                    Some(body) => *body,
                    None => return,
                }
            }
            Some(Part::Soft(soft)) => {
                let soft = *soft;
                let reach = 3.0 * self.world.grains.softs[soft].radius;
                self.world.grains.take(Some((soft, from, reach)));
                self.world.grains.pull_to(to);
                self.hold = Some(None);
                return;
            }
            _ => return,
        };
        if self.world.bodies[body].kind != flat::Kind::Dynamic {
            return;
        }
        let pull = Tie::Pull {
            at: from,
            target: to,
            spring: Spring {
                hertz: 1.5 + 6.0 * stiffness,
                damping: 0.8,
            },
            force: self.world.bodies[body].mass() * (60.0 + 1500.0 * stiffness),
        };
        if let Ok(joint) = self.world.join(JointDef::new(None, body, pull)) {
            self.hold = Some(Some(joint));
        }
    }

    pub fn release(&mut self) {
        match self.hold.take() {
            // Nobody adds joints in the meantime, so it is the last one.
            Some(Some(joint)) if joint + 1 == self.world.joints.len() => {
                self.world.joints.pop();
            }
            Some(Some(joint)) => self.world.joints[joint].broken = true,
            Some(None) => self.world.grains.take(None),
            None => {}
        }
    }

    // ---- Places

    /// Present frame of a body.
    pub fn place(&self, body: usize, origin: Vec2) -> Place {
        let frame = self.world.bodies[body].frame();
        Place {
            position: frame.apply(origin),
            rotation: frame.rotation,
        }
    }

    /// Lines through the joints of a rope, one for each piece.
    pub fn lines(&self, chain: &Chain) -> Vec<Vec<Vec2>> {
        let ends = |k: usize| {
            let frame = self.world.bodies[chain.bodies[k]].frame();
            [-chain.half, chain.half].map(|x| frame.apply(flat::vec2(x, 0.0)))
        };
        let holds = |k: usize| chain.joints[k].is_some_and(|j| !self.world.joints[j].broken);
        let mut lines: Vec<Vec<Vec2>> = Vec::new();
        for k in 0..chain.bodies.len() {
            let [a, b] = ends(k);
            match lines.last_mut() {
                Some(line) if holds(k) => {
                    if let Some(last) = line.last_mut() {
                        *last = last.lerp(a, 0.5);
                    }
                    line.push(b);
                }
                _ => lines.push(vec![a, b]),
            }
        }
        lines
    }

    /// Both ends of a joint, if it still holds.
    pub fn anchors(&self, joint: Option<usize>) -> Option<[Vec2; 2]> {
        let joint = joint.filter(|&j| !self.world.joints[j].broken)?;
        Some(self.world.anchors(joint))
    }

    /// The piece of a broken object that is at a point, or else the first one.
    pub fn piece_at(&self, id: u32, p: Vec2) -> Option<&Item> {
        let at = |item: &&Item| match item.part {
            Part::Body { body, .. } => self.world.bodies[body].contains(p),
            _ => false,
        };
        self.all(id).find(at).or_else(|| self.item(id))
    }

    /// Mass in kilograms, also of all parts of a rope or of all drops.
    pub fn mass(&self, item: &Item) -> Option<f32> {
        let world = &self.world;
        let grain = |i: usize| world.grains.mass(i).unwrap_or(0.0);
        match &item.part {
            Part::Body { body, .. } => Some(world.bodies[*body].mass()),
            Part::Chain(chain) => Some(chain.bodies.iter().map(|&b| world.bodies[b].mass()).sum()),
            Part::Soft(soft) => Some(
                world.grains.softs[*soft]
                    .nodes
                    .iter()
                    .map(|&i| grain(i))
                    .sum(),
            ),
            Part::Water { first, count } => Some((*first..first + count).map(grain).sum()),
            Part::Joint(_) => None,
        }
    }

    /// Everything that can move, as it is at this step.
    pub fn moving(&self, doc: &Document) -> Vec<Moving> {
        let deep = |v: Vec2| [v.x, v.y, 0.0];
        let mut out = Vec::new();
        for item in self.items() {
            let node = &item.node;
            let name = doc
                .node(node.id)
                .map_or_else(|| node.name.clone(), |n| n.name.clone());
            let body = |i: usize, position: Vec2| {
                let own = &self.world.bodies[i];
                let (sin, cos) = flat::sin_cos(0.5 * own.angle);
                (own.present && own.kind != flat::Kind::Static).then(|| Moving {
                    id: node.id,
                    name: name.clone(),
                    position: deep(position),
                    rotation: [cos, 0.0, 0.0, sin],
                    velocity: deep(own.velocity),
                    spin: [0.0, 0.0, own.spin],
                    awake: own.awake,
                    island: self.world.island(i),
                })
            };
            let grains = |all: &mut dyn Iterator<Item = usize>| {
                let own = &self.world.grains;
                let (mut at, mut speed, mut count) = (Vec2::ZERO, Vec2::ZERO, 0.0_f32);
                for i in all {
                    (at, speed, count) =
                        (at + own.position[i], speed + own.velocity[i], count + 1.0);
                }
                Moving {
                    id: node.id,
                    name: name.clone(),
                    position: deep(at * (1.0 / count.max(1.0))),
                    velocity: deep(speed * (1.0 / count.max(1.0))),
                    ..Moving::default()
                }
            };
            match &item.part {
                Part::Body { body: i, origin } => {
                    out.extend(body(*i, self.place(*i, *origin).position));
                }
                Part::Chain(chain) => {
                    out.extend(
                        chain
                            .bodies
                            .iter()
                            .filter_map(|&i| body(i, self.world.bodies[i].position)),
                    );
                }
                Part::Soft(soft) => {
                    let nodes = &self.world.grains.softs[*soft].nodes;
                    out.push(grains(&mut nodes.iter().copied()));
                }
                Part::Water { first, count } => out.push(grains(&mut (*first..first + count))),
                Part::Joint(_) => {}
            }
        }
        out
    }

    /// Position and angle of an object now. At the start it is the place in the document.
    /// Of a broken object it is the place of the piece with the body `picked`, or of the first one.
    pub fn placement(&self, doc: &Document, node: &Node, picked: Option<usize>) -> (Vec2, f32) {
        let start = Vec2::from(node.transform.position);
        let angle = node.transform.rotation.to_radians();
        if let Kind::Group = node.kind {
            let below = doc.family(node.id);
            let members = below.iter().skip(1).filter_map(|&id| doc.node(id));
            let solid = members.filter(|n| n.kind.is_solid() || n.is_soft());
            let moved = solid.map(|n| self.placement(doc, n, None).0 - n.transform.position.into());
            return (start + mean(moved), angle);
        }
        let meant = |item: &&Item| match item.part {
            Part::Body { body, .. } => Some(body) == picked,
            _ => false,
        };
        let item = self.all(node.id).find(meant);
        match item.or_else(|| self.item(node.id)).map(|item| &item.part) {
            Some(Part::Body { body, origin }) => (
                self.place(*body, *origin).position,
                self.world.bodies[*body].angle,
            ),
            Some(Part::Soft(soft)) => {
                let grains = &self.world.grains;
                let soft = &grains.softs[*soft];
                let now = mean(soft.nodes.iter().map(|&i| grains.position[i]));
                (start + now - mean(soft.rest.iter().copied()), angle)
            }
            Some(Part::Chain(chain)) => (
                mean(chain.bodies.iter().map(|&b| self.world.bodies[b].position)),
                0.0,
            ),
            Some(Part::Joint(joint)) => {
                let ends = self.anchors(*joint);
                let ends = ends.or_else(|| node.joint().map(|j| doc.ends(j)));
                (ends.map_or(start, |[a, b]| a.lerp(b, 0.5)), 0.0)
            }
            _ => (start, angle),
        }
    }

    /// The top object at a point.
    pub fn at(&self, doc: &Document, p: Vec2) -> Option<u32> {
        let world = &self.world;
        let find = |hit: &dyn Fn(&Item) -> bool| {
            let shown = |item: &&Item| doc.is_shown(doc.node(item.node.id).unwrap_or(&item.node));
            let mut items = self.base.items.iter().rev().filter(shown);
            items.find(|item| hit(item)).map(|item| item.node.id)
        };
        let near = |[a, b]: [Vec2; 2], reach: f32| {
            let way = b - a;
            let t = ((p - a).dot(way) / way.dot(way).max(1e-12)).clamp(0.0, 1.0);
            (a.lerp(b, t) - p).length() < reach
        };
        let joint = |item: &Item, lines: bool, reach: f32| {
            let line = item.node.joint().is_some_and(|j| j.link.is_line());
            match item.part {
                Part::Joint(j) if line == lines => {
                    self.anchors(j).is_some_and(|ends| near(ends, reach))
                }
                _ => false,
            }
        };
        let solid = |item: &Item| match &item.part {
            Part::Body { body, .. } => world.bodies[*body].contains(p),
            Part::Chain(chain) => chain.bodies.iter().any(|&b| world.bodies[b].contains(p)),
            _ => false,
        };
        let soft = |item: &Item| {
            let Part::Soft(soft) = item.part else {
                return false;
            };
            let soft = &world.grains.softs[soft];
            let at = |i: usize| world.grains.position[soft.nodes[i]];
            let inside = |t: &[usize; 3]| {
                let [a, b, c] = t.map(at);
                let left = |a: Vec2, b: Vec2| (b - a).cross(p - a) >= 0.0;
                left(a, b) && left(b, c) && left(c, a)
            };
            soft.triangles.iter().any(inside)
                || soft
                    .links
                    .iter()
                    .any(|l| near(l.map(at), soft.radius.max(0.06)))
        };
        let drops = |item: &Item| match item.part {
            Part::Water { first, count } => world.grains.position[first..first + count]
                .iter()
                .any(|q| (*q - p).length() < world.settings.water.spacing),
            _ => false,
        };
        find(&|i| joint(i, false, 0.11))
            .or_else(|| find(&solid))
            .or_else(|| find(&soft))
            .or_else(|| find(&|i| joint(i, true, 0.12)))
            .or_else(|| find(&drops))
    }

    pub fn bounds(&self, item: &Item) -> Option<Bounds> {
        let world = &self.world;
        let grains = |all: &mut dyn Iterator<Item = usize>| {
            Bounds::of(all.map(|i| world.grains.position[i]))
        };
        Some(match &item.part {
            Part::Body { body, .. } => world.bodies[*body].bounds(),
            Part::Soft(soft) => {
                let soft = &world.grains.softs[*soft];
                grains(&mut soft.nodes.iter().copied()).grow(soft.radius)
            }
            Part::Water { count: 0, .. } => return None,
            Part::Water { first, count } => {
                grains(&mut (*first..first + count)).grow(world.settings.water.spacing)
            }
            Part::Joint(joint) => Bounds::of(self.anchors(*joint)?).grow(0.1),
            Part::Chain(chain) => chain
                .bodies
                .iter()
                .fold(Bounds::EMPTY, |all, &b| all.union(world.bodies[b].bounds())),
        })
    }
}

fn mean(points: impl Iterator<Item = Vec2>) -> Vec2 {
    let (sum, count) = points.fold((Vec2::ZERO, 0.0_f32), |(sum, n), p| (sum + p, n + 1.0));
    sum * (1.0 / count.max(1.0))
}

fn kind_of(motion: Motion) -> flat::Kind {
    match motion {
        Motion::Static => flat::Kind::Static,
        Motion::Kinematic => flat::Kind::Kinematic,
        Motion::Dynamic | Motion::Soft => flat::Kind::Dynamic,
    }
}

fn body_of(node: &Node) -> BodyDef {
    let p = &node.physics;
    BodyDef {
        kind: kind_of(p.motion),
        position: node.transform.position.into(),
        angle: node.transform.rotation.to_radians(),
        velocity: p.velocity.into(),
        spin: p.spin.to_radians(),
        shapes: shape::shapes(node),
        density: p.density,
        friction: p.friction,
        backward_friction: p.directional.then_some(p.backward),
        restitution: p.bounce,
        rolling: p.rolling,
        belt: p.belt,
        gravity_scale: p.gravity,
        damping: p.damping,
        spin_damping: p.spin_damping,
        group: group_of(node),
        collides: p.collides,
    }
}

/// Bodies of one number pass through each other. The parts of a chain or a rope always do.
fn group_of(node: &Node) -> u32 {
    if node.physics.layer == 0 && node.joint().is_some() {
        0x8000_0000 | node.id
    } else {
        node.physics.layer
    }
}

fn strength(joint: &Joint) -> f32 {
    if joint.breaks > 0.0 {
        joint.breaks
    } else {
        f32::INFINITY
    }
}

fn tie(joint: &Joint, [a, b]: [Vec2; 2]) -> Tie {
    let spring = (joint.hertz > 0.0).then_some(Spring {
        hertz: joint.hertz,
        damping: joint.damping,
    });
    let length = (joint.length > 0.0).then_some(joint.length);
    match joint.link {
        Link::Hinge => Tie::Hinge {
            at: b,
            limits: joint
                .limited
                .then(|| [joint.low, joint.high.max(joint.low)].map(f32::to_radians)),
            motor: joint.motor.then(|| Motor {
                speed: joint.speed.to_radians(),
                torque: joint.torque,
            }),
            spring,
        },
        Link::Weld => Tie::Weld { at: b, spring },
        Link::Spring => Tie::Spring {
            a,
            b,
            length,
            spring: Spring {
                hertz: joint.hertz.max(0.1),
                damping: joint.damping,
            },
        },
        Link::Rod => Tie::Rod { a, b },
        Link::Cord | Link::Rope | Link::Chain | Link::Bridge => Tie::Rope { a, b, length },
    }
}

fn connect(
    world: &mut World,
    doc: &Document,
    node: &Node,
    joint: &Joint,
    parts: &HashMap<u32, Part>,
) -> Result<Part, flat::FlatError> {
    let body = |id: Option<u32>| match parts.get(&id?) {
        Some(Part::Body { body, .. }) => Some(*body),
        _ => None,
    };
    let (a, b) = (body(joint.a.id), body(joint.b.id));
    // Where the ends are now, because the bodies may have moved since the start.
    let now = |end: &End| match (end.id.and_then(|id| parts.get(&id)), end.id) {
        (Some(Part::Body { body, origin }), Some(id)) => {
            let at = Vec2::from(end.at);
            let at = doc.node(id).map_or(at, |n| n.transform.scaled(at));
            world.bodies[*body].frame().apply(*origin + at)
        }
        _ => doc.end_at(end),
    };
    let last = now(&joint.b);
    let ends = [
        if joint.link.is_line() {
            now(&joint.a)
        } else {
            last
        },
        last,
    ];
    if joint.link.has_parts() {
        return chain(world, node, joint, [a, b], ends).map(Part::Chain);
    }
    if !joint.snapped.is_empty() {
        return Ok(Part::Joint(None));
    }
    // The solver wants a body second. A joint to the world may name it first.
    let (a, b, ends) = match (a, b) {
        (a, Some(b)) => (a, b, ends),
        (Some(a), None) => (None, a, [ends[1], ends[0]]),
        (None, None) => return Err(flat::FlatError::NoBody(0)),
    };
    let def = JointDef {
        collide: joint.collide,
        strength: strength(joint),
        ..JointDef::new(a, b, tie(joint, ends))
    };
    world.join(def).map(|j| Part::Joint(Some(j)))
}

fn chain(
    world: &mut World,
    node: &Node,
    joint: &Joint,
    [a, b]: [Option<usize>; 2],
    [from, to]: [Vec2; 2],
) -> Result<Chain, flat::FlatError> {
    let count = joint.parts as usize;
    let length = joint.length.max((to - from).length()).max(1e-3);
    let points = shape::sag(from, to, length, count);
    let half = 0.5 * length / count as f32;
    let p = &node.physics;
    let thick = 0.5 * joint.thickness;
    let shape = if joint.link == Link::Bridge {
        Shape::rectangle(flat::vec2(0.94 * half, thick))
    } else {
        let end = flat::vec2(half, 0.0);
        Shape::Capsule {
            a: -end,
            b: end,
            radius: thick,
        }
    };
    let mut bodies = Vec::with_capacity(count);
    for k in 0..count {
        let way = points[k + 1] - points[k];
        bodies.push(world.add(BodyDef {
            position: points[k].lerp(points[k + 1], 0.5),
            angle: way.y.atan2(way.x),
            shapes: vec![shape.clone()],
            density: p.density,
            friction: p.friction,
            restitution: p.bounce,
            gravity_scale: p.gravity,
            damping: p.damping,
            spin_damping: p.spin_damping.max(0.2),
            group: group_of(node),
            collides: p.collides,
            ..BodyDef::default()
        })?);
    }
    let mut joints = Vec::with_capacity(count + 1);
    for k in 0..=count {
        let first = if k == 0 { a } else { Some(bodies[k - 1]) };
        let second = if k == count { b } else { Some(bodies[k]) };
        let loose = k == 0 && joint.a.loose || k == count && joint.b.loose;
        if loose || joint.snapped.contains(&(k as u32)) {
            joints.push(None);
            continue;
        }
        // A motor that wants to stand still is dry friction.
        let inner = 0 < k && k < count && joint.friction > 0.0;
        let link = Tie::Hinge {
            at: points[k],
            limits: None,
            motor: inner.then_some(Motor {
                speed: 0.0,
                torque: joint.friction,
            }),
            spring: None,
        };
        let (first, second) = match second {
            Some(second) => (first, second),
            None => (None, bodies[count - 1]),
        };
        let def = JointDef {
            strength: strength(joint),
            ..JointDef::new(first, second, link)
        };
        joints.push(Some(world.join(def)?));
    }
    let whole = joints.iter().all(Option::is_some);
    let hung = match (a, b) {
        (a, Some(b)) => Some((a, b, from, to)),
        (Some(a), None) => Some((None, a, to, from)),
        (None, None) => None,
    };
    let stay = match hung.filter(|_| whole) {
        Some((a, b, at_a, at_b)) => {
            let link = Tie::Rope {
                a: at_a,
                b: at_b,
                length: Some(length * 1.01),
            };
            Some(world.join(JointDef {
                collide: true,
                ..JointDef::new(a, b, link)
            })?)
        }
        None => None,
    };
    Ok(Chain {
        bodies,
        joints,
        stay,
        half,
    })
}
