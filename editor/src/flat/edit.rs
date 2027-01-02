//! Changes of the document. The running simulation takes over what it can, and starts again only for
//! the rest.

use super::Flat;
use super::cut::cut;
use super::document::{Document, End, Joint, Kind, Link, Node, Transform};
use super::fields::{find, pair, pointer};
use super::kit;
use super::matter::Matter;
use super::shape;
use super::sim::{Item, Part, Sim};
use crate::command::Command;
use parse::json::{FromJson, ToJson, Value, json};
use physics::flat::{Blade, Bounds, Vec2, sin_cos, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const FAR: f32 = 1e5;

/// What a changed property means for the running simulation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Nothing,
    Repaint,
    Tune,
    Restart,
    /// Like `Tune`, and the body gets the speed of the document at once.
    Push,
}

fn effect(path: &str) -> Effect {
    let (part, name) = path.split_once('.').unwrap_or((path, ""));
    match (part, name) {
        ("render", "round") | ("material", "pattern") => Effect::Repaint,
        ("physics", "strength" | "pieces") => Effect::Nothing,
        ("render" | "debug" | "material" | "visible" | "locked", _) => Effect::Nothing,
        ("water", "spacing" | "density") => Effect::Restart,
        ("world" | "water", _) => Effect::Tune,
        ("physics", "velocity" | "spin") => Effect::Push,
        ("soft", "spacing" | "pinned") => Effect::Restart,
        ("joint", "length" | "parts" | "thickness") => Effect::Restart,
        ("physics" | "soft" | "joint", _) => Effect::Tune,
        _ => Effect::Restart,
    }
}

fn text(path: &str, value: &Value) -> Result<String, String> {
    match value.as_str().map(str::trim) {
        Some(name) if !name.is_empty() && name.len() <= 200 => Ok(name.into()),
        _ => Err(format!("{path}: {value} is not a name")),
    }
}

impl Flat {
    fn apply(&mut self, effect: Effect, id: Option<u32>) {
        match effect {
            Effect::Nothing => {}
            Effect::Repaint => {
                self.with_sim(|sim, doc| sim.repaint(doc, |n| id.is_none_or(|id| n.id == id)));
            }
            Effect::Tune if self.gathers.is_some() => self.gathers = Some(true),
            Effect::Tune => self.with_sim(|sim, doc| sim.tune(doc)),
            Effect::Push => self.with_sim(|sim, doc| {
                sim.tune(doc);
                if let Some(node) = id.and_then(|id| doc.node(id)) {
                    sim.push(node);
                }
            }),
            Effect::Restart => self.restart(),
        }
    }

    pub(super) fn set_scene(&mut self, path: &str, value: &Value) -> Result<(), String> {
        if path == "name" {
            self.document.name = text(path, value)?;
            return Ok(());
        }
        if path == "description" {
            let own = value
                .as_str()
                .ok_or_else(|| format!("{path}: {value} is not a text"))?;
            self.document.description = own.into();
            return Ok(());
        }
        let prop =
            find(path, false).ok_or_else(|| format!("{path}: 2D scenes have no such property"))?;
        let value = prop.read(value)?;
        // Without the nodes, because they may be large.
        let nodes = std::mem::take(&mut self.document.nodes);
        let changed = replaced(&self.document, path, value);
        self.document.nodes = nodes;
        let mut changed: Document = changed?;
        changed.nodes.clone_from(&self.document.nodes);
        if path == "water.spacing" {
            changed.check_water()?;
        }
        self.document = changed;
        self.apply(effect(path), None);
        Ok(())
    }

    pub(super) fn set_node(&mut self, id: u32, path: &str, value: &Value) -> Result<(), String> {
        let old = self.document.get(id)?.clone();
        match path {
            "name" => {
                self.document.get_mut(id)?.name = text(path, value)?;
                return Ok(());
            }
            "transform.position" | "transform.rotation" | "transform.scale" => {
                return self.set_transform(&old, path, value);
            }
            "physics.mass" => {
                let mass = find(path, true).ok_or("no mass")?.read(value)?;
                let area: f32 = shape::shapes(&old).iter().map(|s| s.moments().area).sum();
                if !old.is_rigid() || area <= 0.0 {
                    return Err(format!("{path}: {} has no mass of its own", old.name));
                }
                let density = mass.as_f64().unwrap_or(0.0) as f32 / area;
                self.document.get_mut(id)?.physics.density = density.clamp(1e-3, 1e8);
                self.apply(Effect::Tune, Some(id));
                return Ok(());
            }
            "physics.material" if old.kind.is_solid() => {
                let value = find(path, true).ok_or("no material")?.read(value)?;
                let matter = Matter::from_json(value).map_err(|e| format!("{path}: {e}"))?;
                matter.give(self.document.get_mut(id)?);
                self.apply(Effect::Repaint, Some(id));
                let soft = old.is_soft();
                self.apply(if soft { Effect::Restart } else { Effect::Tune }, Some(id));
                return Ok(());
            }
            _ => {}
        }
        let missing = || format!("{path}: {} has no such property", old.name);
        let prop = find(path, true).ok_or_else(missing)?;
        let mut new: Node = replaced(&*old, path, prop.read(value)?)?;
        if path == "shape.size" {
            super::profile::resize(&mut new);
        }
        shape::check(&new)?;
        if path == "physics.motion" && new.is_soft() {
            let holds = |n: &&Arc<Node>| {
                n.joint()
                    .is_some_and(|j| j.ends().iter().any(|end| end.id == Some(id)))
            };
            if let Some(joint) = self.document.nodes.iter().find(holds) {
                return Err(format!(
                    "{path}: {} holds it, and joints need a rigid body",
                    joint.name
                ));
            }
        }
        let was_soft = old.is_soft();
        let effect = match path {
            // Triangles take the place of one body, or the other way round.
            "physics.motion" if was_soft || new.is_soft() => Effect::Restart,
            "physics.density" | "physics.velocity" | "physics.spin" if was_soft => Effect::Restart,
            _ => effect(path),
        };
        *self.document.get_mut(id)? = new;
        self.apply(effect, Some(id));
        Ok(())
    }

    fn set_transform(&mut self, old: &Node, path: &str, value: &Value) -> Result<(), String> {
        let id = old.id;
        let mut new = old.transform;
        match path {
            "transform.position" => new.position = pair(path, value, -FAR, FAR)?,
            "transform.scale" => {
                let both = value.as_f64().map(|v| json!([v, v]));
                new.scale = pair(path, both.as_ref().unwrap_or(value), 0.001, 1000.0)?;
            }
            _ => {
                let angle = value.as_f64().or_else(|| value[2].as_f64());
                let angle = angle.filter(|v| v.is_finite() && v.abs() < 1e6);
                new.rotation = angle
                    .ok_or_else(|| format!("{path}: {value} is not an angle in degrees"))?
                    as f32;
            }
        }
        if let Some(joint) = old.joint() {
            // The turn and the size of a joint follow from what it holds.
            if path == "transform.position" {
                let [a, b] = self.document.ends(joint);
                self.move_joint(id, Vec2::from(new.position) - a.lerp(b, 0.5));
                self.restart();
            }
            return Ok(());
        }
        if path == "transform.scale" {
            shape::check(&Node {
                transform: new,
                ..old.clone()
            })?;
        }
        self.document.get_mut(id)?.transform = new;
        if path != "transform.scale" {
            self.carry(id, old.transform, new);
        }
        self.restart();
        Ok(())
    }

    /// Moves what hangs below an object with it.
    fn carry(&mut self, id: u32, from: Transform, to: Transform) {
        let (old, new) = (from.place(), to.place());
        let turn = to.rotation - from.rotation;
        for child in self.document.family(id).into_iter().skip(1) {
            let Some(node) = self.document.node_mut(child) else {
                continue;
            };
            if let Some(joint) = node.joint_mut() {
                for end in joint.ends_mut().into_iter().filter(|end| end.id.is_none()) {
                    end.at = new.apply(old.undo(end.at.into())).into();
                }
            } else {
                let place = &mut node.transform;
                place.position = new.apply(old.undo(place.position.into())).into();
                place.rotation += turn;
            }
        }
    }

    fn move_joint(&mut self, id: u32, by: Vec2) {
        let Some(joint) = self.document.node(id).and_then(|n| n.joint()).cloned() else {
            return;
        };
        let moved = joint.ends().map(|end| {
            let to = self.document.end_at(end) + by;
            let local = match end.id.and_then(|id| self.document.node(id)) {
                Some(node) => node.transform.undo(to),
                None => to,
            };
            End {
                at: local.into(),
                ..*end
            }
        });
        if let Some(joint) = self.document.node_mut(id).and_then(Node::joint_mut) {
            [joint.a, joint.b] = moved;
        }
    }

    // ---- Adding

    pub(super) fn add_kind(
        &mut self,
        kind: &str,
        at: Option<[f32; 3]>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String> {
        let at = at.map(|p| vec2(p[0], p[1]));
        if at.is_some_and(|p| !p.is_finite() || p.length() > FAR) {
            return Err("at: the place is too far away".into());
        }
        if at.is_some() && link_of(kind).is_some() {
            self.keep_pieces();
        }
        let nodes = match at.and_then(|p| self.attached(kind, p)) {
            Some(node) => vec![node],
            None => {
                let kit = kit::object(kind, self.document.nodes.len()).ok_or_else(|| {
                    let all: Vec<&str> = kit::labels().map(|i| i.id).collect();
                    format!("kind: \"{kind}\" is not one of {}", all.join(", "))
                })?;
                let at = at.unwrap_or_else(|| self.free_place(&kit.doc));
                let mut nodes: Vec<Node> = kit
                    .doc
                    .nodes
                    .into_iter()
                    .map(Arc::unwrap_or_clone)
                    .collect();
                shift(&mut nodes, at);
                nodes
            }
        };
        let first = self.document.nodes.len();
        let numbers = self.adopt(nodes);
        let mut roots: Vec<u32> = self.document.nodes[first..]
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| n.id)
            .collect();
        // What was asked for comes first, such as the spring before its ball.
        roots.sort_by_key(|&id| self.document.node(id).is_none_or(|n| n.joint().is_none()));
        if let (Some(name), Some(&id)) = (name, roots.first()) {
            self.document.get_mut(id)?.name = text("name", &json!(name))?;
        }
        self.join_running(first, numbers.len())?;
        Ok(roots)
    }

    /// Gives new nodes free numbers and names. Returns the new number of each old one.
    fn adopt(&mut self, nodes: Vec<Node>) -> HashMap<u32, u32> {
        let free = self.document.next_id()..;
        let numbers: HashMap<u32, u32> = nodes.iter().map(|n| n.id).zip(free).collect();
        for mut node in nodes {
            node.id = numbers[&node.id];
            node.parent = node.parent.map(|p| *numbers.get(&p).unwrap_or(&p));
            node.name = self.document.free_name(&node.name);
            if let Some(joint) = node.joint_mut() {
                for end in joint.ends_mut() {
                    end.id = end.id.map(|id| *numbers.get(&id).unwrap_or(&id));
                }
            }
            self.document.nodes.push(Arc::new(node));
        }
        numbers
    }

    /// Puts the nodes from `first` on into the running simulation.
    pub(super) fn join_running(&mut self, first: usize, count: usize) -> Result<(), String> {
        let new = self.document.nodes[first..first + count].to_vec();
        for node in &new {
            shape::check(node).map_err(|e| format!("{}: {e}", node.name))?;
        }
        self.document.check_water()?;
        let doc = &self.document;
        if let Some(sim) = self.sim.get_mut() {
            return sim.insert(doc, &new, None);
        }
        // A new simulation has them already.
        let sim = Sim::new(doc, self.old.as_ref())?;
        self.sim = sim.into();
        Ok(())
    }

    /// A joint that holds what is at a point.
    fn attached(&self, kind: &str, p: Vec2) -> Option<Node> {
        let link = link_of(kind)?;
        let sim = self.sim();
        let mut under = sim.items().iter().rev().filter_map(|item| match item.part {
            Part::Body { body, .. } if sim.world.bodies[body].contains(p) => Some(item.node.id),
            _ => None,
        });
        let top = under.next()?;
        let label = kit::labels().find(|i| i.id == kind)?.label;
        let world = End {
            id: None,
            at: p.into(),
            loose: false,
        };
        let hold = |id: u32| End {
            id: Some(id),
            at: self.local(id, p).into(),
            loose: false,
        };
        let mut joint = Joint {
            link,
            b: hold(top),
            a: world,
            ..Joint::default()
        };
        if link.is_line() {
            joint.a.at[1] += 2.0;
        } else if let Some(below) = under.next() {
            joint.a = hold(below);
        }
        joint.motor = kind == "motor";
        if link == Link::Spring {
            (joint.hertz, joint.damping) = (1.2, 0.1);
        }
        // With the number of a body, `adopt` would tie the joint to itself.
        let new = self.document.next_id();
        let mut node = Node::new(new, label, Kind::Joint(joint)).painted("#c9d3ea");
        node.physics.density = 700.0;
        Some(node)
    }

    /// A point of the present world in the frame of an object.
    pub(super) fn local(&self, id: u32, p: Vec2) -> Vec2 {
        let Some(node) = self.document.node(id) else {
            return p;
        };
        match self.sim().item(id).map(|i| &i.part) {
            Some(Part::Body { body, origin }) => {
                let local = self.sim().place(*body, *origin).undo(p);
                let [x, y] = node.transform.scale;
                vec2(local.x / x, local.y / y)
            }
            _ => node.transform.undo(p),
        }
    }

    /// The lowest free place near the middle.
    fn free_place(&self, new: &Document) -> Vec2 {
        let around = |node: &Node| {
            let own = shape::extent(node);
            let place = node.transform.place();
            let [a, b] = [own.min, own.max];
            Bounds::of([a, vec2(b.x, a.y), b, vec2(a.x, b.y)].map(|p| place.apply(p)))
        };
        let solid = |n: &&Arc<Node>| n.joint().is_none() && !matches!(n.kind, Kind::Group);
        let size = new
            .nodes
            .iter()
            .filter(solid)
            .fold(Bounds::EMPTY, |b, n| b.union(around(n)));
        if size.min.x > size.max.x {
            return Vec2::ZERO;
        }
        let sim = self.sim();
        let all: Vec<Bounds> = sim
            .items()
            .iter()
            .filter(|i| !matches!(i.part, Part::Joint(_) | Part::Water { .. }))
            .filter_map(|i| sim.bounds(i))
            .collect();
        let floor = |x: f32| {
            let hit =
                |b: &&Bounds| b.min.x < size.max.x + x + 0.05 && b.max.x > size.min.x + x - 0.05;
            let top = all
                .iter()
                .filter(hit)
                .map(|b| b.max.y)
                .fold(f32::NEG_INFINITY, f32::max);
            if top.is_finite() { top } else { 0.0 }
        };
        let step = 0.5 * (size.max.x - size.min.x).max(0.6);
        let near = |k: i32| if k % 2 == 0 { -(k / 2) } else { k / 2 + 1 } as f32 * step;
        let places = (0..12).map(|k| {
            let x = near(k);
            // Height counts as much as distance from the middle.
            (floor(x) + 0.35 * x.abs(), x)
        });
        let best = places
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, x)| x);
        vec2(best, floor(best) + 0.01)
    }

    // ---- Commands

    pub(super) fn run(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String> {
        let chosen = |ids: &Option<Vec<u32>>| -> Result<Vec<u32>, String> {
            let ids = ids.clone().unwrap_or_else(|| selection.to_vec());
            if ids.is_empty() {
                Err("Nothing is selected".into())
            } else {
                Ok(ids)
            }
        };
        match command {
            Command::Sculpt { .. } | Command::SetProfile { .. } => {
                self.change_profile(command, selection, false)
            }
            Command::MixPreset { name, offset } => self.mix_preset(name, *offset),
            Command::Duplicate { ids } => self.duplicate(&chosen(ids)?),
            Command::Delete { ids } => self.delete(&chosen(ids)?),
            Command::Rename { id, name } => {
                self.set_node(*id, "name", &json!(name))?;
                Ok(Value::Null)
            }
            Command::Reparent { id, ids, parent } => {
                if let Some(parent) = parent {
                    self.document.get(*parent)?;
                }
                for id in chosen(&id.map(|id| vec![id]).or(ids.clone()))? {
                    if parent.is_some_and(|parent| self.document.family(id).contains(&parent)) {
                        return Err("An object cannot hang below itself".into());
                    }
                    self.document.get_mut(id)?.parent = *parent;
                }
                Ok(Value::Null)
            }
            Command::Show { id, value } => {
                self.document.get_mut(*id)?.visible = *value;
                Ok(Value::Null)
            }
            Command::Lock { id, value } => {
                self.document.get_mut(*id)?.locked = *value;
                Ok(Value::Null)
            }
            Command::Cut {
                from,
                to,
                depth,
                kerf,
                ids,
                ..
            } => {
                let (Some(from), Some(to)) = (from, to) else {
                    return Err("cut: 2D needs the points `from` and `to`".into());
                };
                let depth = depth.unwrap_or(1.0);
                if !(depth > 0.0 && depth <= 1.0) {
                    return Err(format!("depth: {depth} is not between 0 and 1"));
                }
                let kerf = kerf.unwrap_or(0.0);
                if !(0.0..=1.0).contains(&kerf) {
                    return Err(format!("kerf: {kerf} is not between 0 and 1"));
                }
                let blade = Blade {
                    from: (*from).into(),
                    to: (*to).into(),
                    depth,
                    kerf,
                };
                self.sim();
                let sim = self.sim.get_mut().ok_or("no simulation")?;
                cut(&mut self.document, sim, &blade, ids.as_deref()).map(|report| report.json())
            }
            Command::Joint {
                a,
                b,
                kind,
                anchor,
                limits,
                ..
            } => self.connect(*a, *b, kind, *anchor, *limits),
            Command::Draw { .. } => self.drawn(command, selection),
            Command::Fracture { id, pieces, seed } => {
                let id = id
                    .or(selection.first().copied())
                    .ok_or("Nothing is selected")?;
                self.fracture(id, *pieces, *seed)
            }
            other => {
                let name = other.to_json();
                Err(format!("The 2D space has no command {}", name["type"]))
            }
        }
    }

    fn mix_preset(&mut self, name: &str, [x, y, _]: [f32; 3]) -> Result<Value, String> {
        let by = vec2(x, y);
        if !by.is_finite() || by.length() > FAR {
            return Err(format!("offset: [{x}, {y}] must be within {FAR} m"));
        }
        let scene = super::scene(name).ok_or_else(|| format!("Unknown 2D preset '{name}'"))?;
        let mut nodes: Vec<_> = scene.nodes.into_iter().map(Arc::unwrap_or_clone).collect();
        shift(&mut nodes, by);
        let first = self.document.nodes.len();
        let numbers = self.adopt(nodes);
        self.document.check()?;
        self.join_running(first, numbers.len())?;
        let ids: Vec<_> = self.document.nodes[first..]
            .iter()
            .filter(|n| n.parent.is_none())
            .map(|n| n.id)
            .collect();
        Ok(json!({ "ids": ids }))
    }

    fn duplicate(&mut self, ids: &[u32]) -> Result<Value, String> {
        let mut all: Vec<u32> = Vec::new();
        for &id in ids {
            self.document.get(id)?;
            for member in self.document.family(id) {
                if !all.contains(&member) {
                    all.push(member);
                }
            }
        }
        let mut size = Bounds::EMPTY;
        let mut nodes = Vec::with_capacity(all.len());
        for &id in &all {
            let mut node = Node::clone(&**self.document.get(id)?);
            if let Some(item) = self.sim().item(id) {
                size = size.union(self.sim().bounds(item).unwrap_or(Bounds::EMPTY));
                // A copy of a body starts where the body is now.
                if let (Part::Body { body, origin }, None) = (&item.part, &item.whole) {
                    let (body, origin) = (*body, *origin);
                    let place = self.sim().place(body, origin);
                    node.transform.position = place.position.into();
                    node.transform.rotation = self.sim().world.bodies[body].angle.to_degrees();
                }
            }
            nodes.push(node);
        }
        let width = (size.max.x - size.min.x).clamp(0.2, 20.0);
        shift(&mut nodes, vec2(width + 0.1, 0.0));
        let roots: Vec<u32> = nodes
            .iter()
            .filter(|n| n.parent.is_none_or(|p| !all.contains(&p)))
            .map(|n| n.id)
            .collect();
        let first = self.document.nodes.len();
        let count = nodes.len();
        let numbers = self.adopt(nodes);
        self.join_running(first, count)?;
        let ids: Vec<u32> = roots.iter().map(|id| numbers[id]).collect();
        Ok(json!({ "ids": ids }))
    }

    fn delete(&mut self, ids: &[u32]) -> Result<Value, String> {
        let mut gone: Vec<u32> = Vec::new();
        for &id in ids {
            self.document.get(id)?;
            gone.extend(self.document.family(id));
        }
        // Joints go with the bodies that they hold.
        for node in &self.document.nodes {
            let held = |j: &Joint| {
                j.ends()
                    .iter()
                    .any(|e| e.id.is_some_and(|id| gone.contains(&id)))
            };
            if node.joint().is_some_and(held) && !gone.contains(&node.id) {
                gone.push(node.id);
            }
        }
        self.document.nodes.retain(|n| !gone.contains(&n.id));
        self.sim();
        if !self.sim.get_mut().is_some_and(|sim| sim.remove(&gone)) {
            self.restart();
        }
        Ok(Value::Null)
    }

    fn connect(
        &mut self,
        a: u32,
        b: u32,
        kind: &str,
        anchor: Option<[f32; 3]>,
        limits: Option<[f32; 2]>,
    ) -> Result<Value, String> {
        let link = match kind {
            "ball" | "hinge" | "motor" => Link::Hinge,
            "fixed" | "weld" => Link::Weld,
            "distance" | "rod" => Link::Rod,
            "spring" => Link::Spring,
            "cord" => Link::Cord,
            _ => {
                return Err(format!(
                    "kind: \"{kind}\" is not one of hinge, motor, fixed, distance, spring, cord"
                ));
            }
        };
        if a == b {
            return Err("A joint needs two different bodies".into());
        }
        self.keep_pieces();
        let mut boxes = [Bounds::EMPTY; 2];
        for (id, own) in [a, b].into_iter().zip(&mut boxes) {
            let node = self.document.get(id)?;
            if !node.is_rigid() {
                return Err(format!("{} is not a rigid body", node.name));
            }
            if let Some(item) = self.sim().item(id) {
                *own = self.sim().bounds(item).unwrap_or(Bounds::EMPTY);
            }
        }
        let middle = |b: &Bounds| b.min.lerp(b.max, 0.5);
        let point = match anchor {
            Some(p) => vec2(p[0], p[1]),
            // Where both boxes overlap, or in the gap between them.
            None => boxes[0]
                .min
                .max(boxes[1].min)
                .lerp(boxes[0].max.min(boxes[1].max), 0.5),
        };
        if !point.is_finite() {
            return Err("anchor: it is not a point".into());
        }
        let hold = |id: u32, p: Vec2| End {
            id: Some(id),
            at: self.local(id, p).into(),
            loose: false,
        };
        let ends = if link.is_line() {
            [hold(a, middle(&boxes[0])), hold(b, middle(&boxes[1]))]
        } else {
            [hold(a, point), hold(b, point)]
        };
        let mut joint = Joint {
            link,
            a: ends[0],
            b: ends[1],
            ..Joint::default()
        };
        joint.motor = kind == "motor";
        if link == Link::Spring {
            (joint.hertz, joint.damping) = (1.2, 0.1);
        }
        if let Some([low, high]) = limits {
            if !(low <= high && low.is_finite() && high.is_finite()) {
                return Err(format!("limits: {low} is above {high}"));
            }
            (joint.limited, joint.low, joint.high) = (true, low, high);
        }
        let label = Kind::Joint(joint.clone()).names()[0];
        let mut name = label.to_owned();
        name[..1].make_ascii_uppercase();
        let new = self.document.next_id();
        let mut node = Node::new(new, name, Kind::Joint(joint)).painted("#c9d3ea");
        node.physics.density = 700.0;
        let first = self.document.nodes.len();
        self.adopt(vec![node]);
        self.join_running(first, 1)?;
        Ok(json!({ "ids": [new] }))
    }

    /// Cuts the largest piece again and again.
    fn fracture(&mut self, id: u32, pieces: u32, seed: u32) -> Result<Value, String> {
        if !(2..=64).contains(&pieces) {
            return Err(format!("pieces: {pieces} is not between 2 and 64"));
        }
        let node = self.document.get(id)?;
        if !node.is_rigid() {
            return Err(format!("{} is not a rigid body", node.name));
        }
        let mut all = vec![id];
        let mut random = seed.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
        let mut next = || {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            random as f32 / u32::MAX as f32
        };
        self.sim();
        for _ in 0..4 * pieces {
            if all.len() >= pieces as usize {
                break;
            }
            let sim = self.sim.get_mut().ok_or("no simulation")?;
            let body = |id: u32| match sim.item(id).map(|i| &i.part) {
                Some(Part::Body { body, .. }) => Some(&sim.world.bodies[*body]),
                _ => None,
            };
            let area = |id: &u32| body(*id).map_or(0.0, |b| b.geometry.area);
            let Some(&largest) = all.iter().max_by(|a, b| area(a).total_cmp(&area(b))) else {
                break;
            };
            let Some(own) = body(largest) else {
                break;
            };
            let (sin, cos) = sin_cos(std::f32::consts::TAU * next());
            let reach = own.geometry.reach;
            let way = vec2(cos, sin) * (2.5 * reach);
            let center = own.position + way.left() * (0.2 * (next() - 0.5));
            let blade = Blade::through(center - way, center + way);
            let report = cut(&mut self.document, sim, &blade, Some(&[largest]))?;
            all.extend(report.pieces.iter().filter(|id| **id != largest));
        }
        let message = format!("{} pieces", all.len());
        Ok(json!({ "ids": all, "pieces": all.len(), "message": message }))
    }

    /// The document as it was at the frame that is shown, so that the simulation can go on from it.
    /// Colors and coefficients stay as they are now.
    pub(super) fn follow(&mut self) {
        let base = self.sim().base.clone();
        // A broken body was whole before, and is so again after a reset.
        let node_of = |item: &'_ Item| match &item.whole {
            Some(whole) => whole.node.clone(),
            None => item.node.clone(),
        };
        let items: HashMap<u32, Arc<Node>> = base
            .items
            .iter()
            .map(|item| (item.node.id, node_of(item)))
            .collect();
        let mut nodes = Vec::with_capacity(base.items.len());
        for node in &self.document.nodes {
            match items.get(&node.id) {
                None if matches!(node.kind, Kind::Group) => nodes.push(node.clone()),
                // It came later.
                None => {}
                Some(then) => nodes.push(merged(then, node)),
            }
        }
        let mut known: HashSet<u32> = self.document.nodes.iter().map(|n| n.id).collect();
        for item in &base.items {
            if known.insert(item.node.id) {
                nodes.push(node_of(item));
            }
        }
        self.document.nodes = nodes;
    }
}

/// The joint that a kind of the catalog adds to what is at a point.
fn link_of(kind: &str) -> Option<Link> {
    Some(match kind {
        "hinge" | "motor" => Link::Hinge,
        "weld" => Link::Weld,
        "spring" => Link::Spring,
        "rod" => Link::Rod,
        "cord" => Link::Cord,
        "rope" => Link::Rope,
        "chain" => Link::Chain,
        _ => return None,
    })
}

fn merged(then: &Arc<Node>, now: &Arc<Node>) -> Arc<Node> {
    let same = match (then.joint(), now.joint()) {
        (Some(a), Some(b)) => (a.a, a.b, &a.snapped) == (b.a, b.b, &b.snapped),
        _ => then.cuts == now.cuts && then.kind == now.kind,
    };
    if same {
        return now.clone();
    }
    let mut node = Node::clone(now);
    match (then.joint(), node.joint_mut()) {
        (Some(old), Some(own)) => {
            (own.a, own.b) = (old.a, old.b);
            own.snapped.clone_from(&old.snapped);
        }
        _ => {
            node.kind = then.kind.clone();
            node.transform = then.transform;
            node.cuts = then.cuts;
            node.material.extent = then.material.extent;
            node.material.middle = then.material.middle;
            node.physics.velocity = then.physics.velocity;
        }
    }
    Arc::new(node)
}

/// Moves new nodes, and the ends of their joints that hold the world.
fn shift(nodes: &mut [Node], by: Vec2) {
    for node in nodes {
        if let Some(joint) = node.joint_mut() {
            for end in joint.ends_mut().into_iter().filter(|end| end.id.is_none()) {
                end.at = (Vec2::from(end.at) + by).into();
            }
        } else {
            let place = &mut node.transform.position;
            *place = (Vec2::from(*place) + by).into();
        }
    }
}

/// A copy with another value at a path.
fn replaced<T>(old: &T, path: &str, value: Value) -> Result<T, String>
where
    T: ToJson + FromJson,
{
    let mut json = old.to_json();
    let missing = || format!("{path}: this object has no such property");
    *json.pointer_mut(&pointer(path)).ok_or_else(missing)? = value;
    T::from_json(json).map_err(|e| format!("{path}: {e}"))
}

impl Flat {
    pub(crate) fn dab_profile(
        &mut self,
        command: &Command,
        selection: &[u32],
    ) -> Result<Value, String> {
        self.change_profile(command, selection, true)
    }

    fn change_profile(
        &mut self,
        command: &Command,
        selection: &[u32],
        sampled: bool,
    ) -> Result<Value, String> {
        let id = match command {
            Command::Sculpt { id, .. } | Command::SetProfile { id, .. } => *id,
            _ => return Err("Expected a Hills edit".into()),
        };
        let id = match (id, selection) {
            (Some(id), _) => id,
            (None, [id]) => *id,
            _ => return Err("Select one fixed Hills object".into()),
        };
        let old = self.document.get(id)?;
        if old.locked
            || old.physics.motion != super::document::Motion::Static
            || !matches!(old.kind, Kind::Hills { .. })
        {
            return Err("Select one unlocked, fixed Hills object".into());
        }
        let mut candidate = old.as_ref().clone();
        let clamped = super::profile::change(&mut candidate, command, sampled)?;
        let changed = candidate != **old;
        if changed {
            let index = self.document.nodes.iter().position(|n| n.id == id).unwrap();
            self.install_profile(index, Arc::new(candidate))?;
        }
        Ok(json!({"id":id,"changed":changed,"clamped":clamped}))
    }

    fn install_profile(&mut self, index: usize, node: Arc<Node>) -> Result<(), String> {
        self.sim();
        self.sim
            .get_mut()
            .unwrap()
            .replace_hills(&node, self.document.render.round)?;
        self.document.nodes[index] = node;
        Ok(())
    }

    pub(crate) fn restore_profile(&mut self, doc: &Document) -> Result<(), String> {
        let mut expected = self.document.clone();
        let mut changed = None;
        for (i, (old, new)) in self.document.nodes.iter().zip(&doc.nodes).enumerate() {
            if old == new {
                continue;
            }
            if changed.is_some() {
                return Err("Only one Hills profile can be restored at a time".into());
            }
            let (
                Kind::Hills { offsets, .. },
                Kind::Hills {
                    offsets: target, ..
                },
            ) = (&mut Arc::make_mut(&mut expected.nodes[i]).kind, &new.kind)
            else {
                return Err("Expected a Hills profile".into());
            };
            offsets.clone_from(target);
            changed = Some(i);
        }
        if expected != *doc {
            return Err("Only Hills offsets may change during profile restore".into());
        }
        if let Some(i) = changed {
            self.install_profile(i, doc.nodes[i].clone())?
        }
        Ok(())
    }
}
