//! Cuts in the running simulation that also change the document, so that a reset starts with the
//! cut bodies.

use super::document::{Document, Kind, Node};
use super::paint::Mesh;
use super::shape::{self, net_of};
use super::sim::{Chain, Item, Part, Sim};
use crate::outline::Knot;
use parse::json::{Value, json};
use physics::flat::{Blade, BodyCut, Shape, Targets, Vec2, turning, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What a cut did, in numbers of objects.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub complete: u32,
    pub partial: u32,
    pub soft: u32,
    /// Ropes, chains and bridges.
    pub joints: u32,
    pub springs: u32,
    /// Pieces of everything that fell apart.
    pub pieces: Vec<u32>,
}

impl Report {
    pub fn is_empty(&self) -> bool {
        self.complete + self.partial + self.soft + self.joints + self.springs == 0
    }

    pub fn json(&self) -> Value {
        let many = |count: u32, one: &str, more: &str| match count {
            0 => None,
            1 => Some(format!("1 {one}")),
            _ => Some(format!("{count} {more}")),
        };
        let parts: Vec<String> = [
            many(self.complete, "body in pieces", "bodies in pieces"),
            many(self.partial, "slit", "slits"),
            many(self.soft, "soft body", "soft bodies"),
            many(self.joints, "rope", "ropes"),
            many(self.springs, "spring", "springs"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let message = if self.is_empty() {
            "The line touches nothing that can be cut".to_owned()
        } else {
            format!("Cut: {}", parts.join(", "))
        };
        let mut out = json!({
            "complete": self.complete, "partial": self.partial, "soft": self.soft,
            "joints": self.joints, "springs": self.springs, "pieces": self.pieces.len(),
            "message": message,
        });
        if !self.pieces.is_empty() {
            out["ids"] = json!(self.pieces);
        }
        out
    }
}

/// A piece, by the number of its body.
struct Moved {
    id: u32,
    /// The object that it was a part of, with its scale.
    was: u32,
    scale: [f32; 2],
    /// From its own origin to the one of that object.
    shift: Vec2,
    /// Whether it has the number of that object now.
    first: bool,
}

/// Gives the pieces of bodies nodes and items of their own.
struct Surgery {
    items: Vec<Item>,
    added: Vec<Item>,
    moved: HashMap<usize, Moved>,
    ids: Vec<u32>,
}

impl Surgery {
    fn new(items: &[Item]) -> Self {
        Self {
            items: items.to_vec(),
            added: Vec::new(),
            moved: HashMap::new(),
            ids: Vec::new(),
        }
    }

    /// Replaces the item `i` by its pieces.
    fn body(&mut self, doc: &mut Document, sim: &Sim, i: usize, one: &BodyCut, center: Vec2) {
        let Part::Body { origin, .. } = self.items[i].part else {
            return;
        };
        let id = self.items[i].node.id;
        let old = doc.node(id).unwrap_or(&self.items[i].node).clone();
        for (k, &body) in one.pieces.iter().enumerate() {
            let geometry = &sim.world.bodies[body].geometry;
            let mut node = piece(&old, &geometry.shapes, geometry.center, origin, center);
            if k > 0 {
                node.id = doc.next_id();
                node.name = doc.free_name(&old.name);
            }
            let node = Arc::new(node);
            let item = Item {
                mesh: Some(Arc::new(Mesh::new(&node, doc.render.round))),
                part: Part::Body {
                    body,
                    origin: geometry.center,
                },
                node: node.clone(),
                whole: None,
            };
            let moved = Moved {
                id: node.id,
                was: id,
                scale: old.transform.scale,
                shift: origin - geometry.center,
                first: k == 0,
            };
            self.moved.insert(body, moved);
            if one.pieces.len() > 1 {
                self.ids.push(node.id);
            }
            put(doc, node, k > 0);
            if k == 0 {
                self.items[i] = item;
            } else {
                self.added.push(item);
            }
        }
    }

    fn finish(mut self, doc: &mut Document, sim: &mut Sim, before: &[Item]) -> Vec<u32> {
        move_ends(doc, sim, before, &self.moved);
        self.items.append(&mut self.added);
        // The other nodes of the scene may have changed too, such as the ends of joints.
        for item in &mut self.items {
            if let Some(node) = doc.node(item.node.id)
                && item.mesh.is_none()
            {
                item.node = node.clone();
            }
        }
        sim.rebase(self.items);
        self.ids
    }
}

/// Makes the pieces of broken bodies objects of the document, because a change needs them there.
pub fn keep_pieces(doc: &mut Document, sim: &mut Sim) {
    let base = sim.base.clone();
    if base.items.iter().all(|item| item.whole.is_none()) {
        return;
    }
    let mut work = Surgery::new(&base.items);
    let mut known = HashSet::new();
    for item in &mut work.items {
        let (Some(whole), &Part::Body { body, origin }) = (item.whole.take(), &item.part) else {
            continue;
        };
        let was = item.node.id;
        let first = known.insert(was);
        let mut node = Node::clone(&item.node);
        if let Some(now) = doc.node(was) {
            node.name.clone_from(&now.name);
            (node.material.color, node.material.opacity) =
                (now.material.color, now.material.opacity);
        }
        if !first {
            node.id = doc.next_id();
            node.name = doc.free_name(&node.name);
        }
        let moved = Moved {
            id: node.id,
            was,
            scale: whole.node.transform.scale,
            shift: whole.origin - origin,
            first,
        };
        work.moved.insert(body, moved);
        item.node = Arc::new(node);
        put(doc, item.node.clone(), !first);
    }
    work.finish(doc, sim, &base.items);
}

/// Takes everything inside of an outline out of bodies. `hole` is the same outline as it was drawn,
/// and `border` its corners, both in the world.
pub fn cut_out(
    doc: &mut Document,
    sim: &mut Sim,
    hole: &[Knot],
    border: &[Vec2],
    ids: Option<&[u32]>,
) -> Result<(usize, Vec<u32>), String> {
    sim.release();
    let kept = (doc.clone(), sim.base.clone());
    keep_pieces(doc, sim);
    let base = sim.base.clone();
    let mut owner: HashMap<usize, usize> = HashMap::new();
    for (i, item) in base.items.iter().enumerate() {
        let live = doc.node(item.node.id).unwrap_or(&item.node);
        let wanted = match ids {
            Some(ids) => ids.contains(&live.id),
            None => !live.locked && doc.is_shown(live) && live.group() != "environment",
        };
        if let (Part::Body { body, .. }, true) = (&item.part, wanted) {
            owner.insert(*body, i);
        }
    }
    let mut targets: Vec<usize> = owner.keys().copied().collect();
    targets.sort_unstable();
    let failed = |e| format!("draw: {e}");
    let before = |body: usize| (*base.world.bodies[body].geometry).clone();
    let done = sim.world.cut_out(border, &targets).map_err(failed)?;
    if done.is_empty() {
        (*doc, sim.base) = kept;
        return Ok((0, Vec::new()));
    }
    let mut work = Surgery::new(&base.items);
    for one in &done.bodies {
        let (i, old) = (owner[&one.body], before(one.body));
        let Part::Body { origin, .. } = base.items[i].part else {
            continue;
        };
        let new = &sim.world.bodies[one.body].geometry;
        let node = doc.node(base.items[i].node.id).cloned();
        // A hole inside leaves the points of the outline alone, so they can still be moved.
        let inside = one.pieces.len() == 1
            && matches!((&old.shapes[..], &new.shapes[..]), ([a], [b])
                if b.rings().len() == a.rings().len() + 1 && b.outline() == a.outline());
        let mut rings = match &node {
            Some(node) if inside => shape::knots(&node.kind),
            _ => Vec::new(),
        };
        if let (Some(node), false) = (node, rings.is_empty()) {
            let place = sim.place(one.body, origin);
            let [x, y] = node.transform.scale;
            let local = |p: Vec2| {
                let p = place.undo(p);
                vec2(p.x / x, p.y / y)
            };
            let mut holes = rings.split_off(1);
            holes.push(hole.iter().map(|k| k.map(local)).collect());
            let mut node = Node::clone(&node);
            node.kind = Kind::Polygon {
                outlines: rings,
                holes,
            };
            node.cuts += 1;
            let node = Arc::new(node);
            work.items[i].mesh = Some(Arc::new(Mesh::new(&node, doc.render.round)));
            work.items[i].node = node.clone();
            put(doc, node, false);
            continue;
        }
        work.body(doc, sim, i, one, old.center - origin);
    }
    let count = done.bodies.len();
    Ok((count, work.finish(doc, sim, &base.items)))
}

pub fn cut(
    doc: &mut Document,
    sim: &mut Sim,
    blade: &Blade,
    ids: Option<&[u32]>,
) -> Result<Report, String> {
    sim.release();
    let kept = (doc.clone(), sim.base.clone());
    keep_pieces(doc, sim);
    let base = sim.base.clone();
    let wanted = |node: &Node| match ids {
        Some(ids) => ids.contains(&node.id),
        None => !node.locked && doc.is_shown(node) && node.group() != "environment",
    };
    let mut targets = Targets::default();
    let mut owner: HashMap<usize, usize> = HashMap::new();
    let mut soft_owner: HashMap<usize, usize> = HashMap::new();
    let mut line_owner: HashMap<usize, usize> = HashMap::new();
    let mut chains = Vec::new();
    for (i, item) in base.items.iter().enumerate() {
        match &item.part {
            Part::Body { body, .. } => {
                owner.insert(*body, i);
            }
            Part::Soft(soft) => {
                soft_owner.insert(*soft, i);
            }
            Part::Joint(Some(joint)) => {
                line_owner.insert(*joint, i);
            }
            _ => {}
        }
        let live = doc.node(item.node.id).unwrap_or(&item.node);
        if !wanted(live) {
            continue;
        }
        match &item.part {
            Part::Body { body, .. } => targets.bodies.push(*body),
            Part::Soft(soft) => targets.softs.push(*soft),
            Part::Joint(Some(joint)) => targets.joints.push(*joint),
            Part::Chain(chain) => chains.push((i, chain)),
            Part::Joint(None) | Part::Water { .. } => {}
        }
    }

    let mut report = Report::default();
    // Ropes before the bodies move to their pieces, because both ends are still where they were.
    for (i, chain) in chains {
        let snapped = snap(sim, chain, blade);
        if snapped.is_empty() {
            continue;
        }
        report.joints += 1;
        if let Some(joint) = doc
            .node_mut(base.items[i].node.id)
            .and_then(Node::joint_mut)
        {
            joint.snapped.extend(snapped);
        }
    }
    let done = sim
        .world
        .cut(blade, Some(&targets))
        .map_err(|e| format!("cut: {e}"))?;
    for joint in &done.joints {
        report.springs += 1;
        let id = base.items[line_owner[joint]].node.id;
        if let Some(joint) = doc.node_mut(id).and_then(Node::joint_mut) {
            joint.snapped.push(0);
        }
    }
    if report.is_empty() && done.is_empty() {
        (*doc, sim.base) = kept;
        return Ok(report);
    }

    let mut work = Surgery::new(&base.items);
    for one in &done.bodies {
        let i = owner[&one.body];
        let Part::Body { origin, .. } = base.items[i].part else {
            continue;
        };
        if one.pieces.len() > 1 {
            report.complete += 1;
        } else {
            report.partial += 1;
        }
        let old_center = base.world.bodies[one.body].geometry.center - origin;
        work.body(doc, sim, i, one, old_center);
    }
    for one in &done.softs {
        report.soft += 1;
        let i = soft_owner[&one.soft];
        let id = work.items[i].node.id;
        let old = doc.node(id).unwrap_or(&work.items[i].node).clone();
        for (k, &soft) in one.pieces.iter().enumerate() {
            let mut node = soft_piece(sim, &old, soft);
            if k > 0 {
                node.id = doc.next_id();
                node.name = doc.free_name(&old.name);
            }
            let node = Arc::new(node);
            if one.pieces.len() > 1 {
                work.ids.push(node.id);
            }
            let item = Item {
                node: node.clone(),
                part: Part::Soft(soft),
                mesh: None,
                whole: None,
            };
            put(doc, node, k > 0);
            if k == 0 {
                work.items[i] = item;
            } else {
                work.added.push(item);
            }
        }
    }
    report.pieces = work.finish(doc, sim, &base.items);
    Ok(report)
}

/// Replaces a node, or puts a new one right behind the others of its kind.
fn put(doc: &mut Document, node: Arc<Node>, new: bool) {
    match doc.nodes.iter_mut().find(|n| n.id == node.id) {
        Some(own) if !new => *own = node,
        _ => doc.nodes.push(node),
    }
}

/// The node of a piece. Shapes and `center` are in the frame of the body, in which the old object
/// had its origin at `origin`.
pub fn piece(old: &Node, shapes: &[Shape], center: Vec2, origin: Vec2, old_center: Vec2) -> Node {
    let mut node = old.clone();
    let (mut outlines, mut holes) = (Vec::new(), Vec::new());
    for shape in shapes {
        let points = |ring: Vec<Vec2>| ring.iter().map(|&p| Knot::from(p - center)).collect();
        let mut rings = shape.rings().into_iter().map(points);
        outlines.extend(rings.next());
        holes.extend(rings);
    }
    let place = old.transform.place();
    let way = center - origin;
    if old.material.extent == [0.0; 2] {
        let around = super::shape::extent(old);
        node.material.extent = ((around.max - around.min) * 0.5).into();
        node.material.middle = (around.min.lerp(around.max, 0.5) - way).into();
    } else {
        let [sx, sy] = old.transform.scale;
        let ([ex, ey], [mx, my]) = (old.material.extent, old.material.middle);
        node.material.extent = [ex * sx, ey * sy];
        node.material.middle = (vec2(mx * sx, my * sy) - way).into();
    }
    // The start keeps the momentum too.
    let turn = turning(
        old.physics.spin.to_radians(),
        place.rotation.apply(way - old_center),
    );
    node.physics.velocity = (Vec2::from(old.physics.velocity) + turn).into();
    node.kind = Kind::Polygon { outlines, holes };
    node.transform.position = place.apply(way).into();
    node.transform.scale = [1.0; 2];
    node.cuts += 1;
    node
}

fn soft_piece(sim: &Sim, old: &Node, soft: usize) -> Node {
    let grains = &sim.world.grains;
    let body = &grains.softs[soft];
    let place = old.transform.place();
    let points: Vec<Vec2> = body.rest.iter().map(|&p| place.undo(p)).collect();
    let held = |i: &usize| grains.mass(body.nodes[*i]).is_none();
    let pinned = (0..points.len()).filter(held).collect();
    let (net, middle) = net_of(&points, body, pinned);
    let mut node = old.clone();
    node.kind = Kind::Jelly { net: Arc::new(net) };
    node.transform.position = place.apply(middle).into();
    node.transform.scale = [1.0; 2];
    node.cuts += 1;
    node
}

/// Ends of joints go with the piece that holds them.
fn move_ends(doc: &mut Document, sim: &Sim, items: &[Item], moved: &HashMap<usize, Moved>) {
    for item in items {
        let numbers = match &item.part {
            Part::Joint(joint) => [*joint; 2],
            Part::Chain(chain) => [chain.joints[0], chain.joints[chain.joints.len() - 1]],
            _ => continue,
        };
        let Some(joint) = doc.node_mut(item.node.id).and_then(Node::joint_mut) else {
            continue;
        };
        for (end, number) in joint.ends_mut().into_iter().zip(numbers) {
            let Some(id) = end.id else {
                continue;
            };
            let tied = number.map(|j| &sim.world.joints[j]);
            let held = tied.into_iter().flat_map(|j| j.a.into_iter().chain([j.b]));
            let piece = held.filter_map(|b| moved.get(&b)).find(|m| m.was == id);
            // A joint that was cut before has no body any more, and stays with the first piece.
            if let Some(piece) = piece.or_else(|| moved.values().find(|m| m.was == id && m.first)) {
                let ([x, y], [a, b]) = (end.at, piece.scale);
                (end.id, end.at) = (Some(piece.id), (vec2(x * a, y * b) + piece.shift).into());
            }
        }
    }
}

/// Breaks the joints of a rope next to the places where the blade crosses it.
fn snap(sim: &mut Sim, chain: &Chain, blade: &Blade) -> Vec<u32> {
    let way = blade.to - blade.from;
    let mut found = Vec::new();
    for (k, &body) in chain.bodies.iter().enumerate() {
        let frame = sim.world.bodies[body].frame();
        let [a, b] = [-chain.half, chain.half].map(|x| frame.apply(vec2(x, 0.0)));
        let along = b - a;
        let area = way.cross(along);
        if area.abs() < 1e-12 {
            continue;
        }
        let (t, s) = (
            (a - blade.from).cross(along) / area,
            (a - blade.from).cross(way) / area,
        );
        if !(0.0..=1.0).contains(&t) || !(0.0..=1.0).contains(&s) {
            continue;
        }
        let (near, far) = if s < 0.5 { (k, k + 1) } else { (k + 1, k) };
        let holds = |sim: &Sim, k: usize| chain.joints[k].filter(|&j| !sim.world.joints[j].broken);
        // Inner joints first, so that the ends stay where they are tied.
        let order = if near == 0 || near == chain.bodies.len() {
            [far, near]
        } else {
            [near, far]
        };
        if let Some((k, joint)) = order.into_iter().find_map(|k| Some((k, holds(sim, k)?))) {
            sim.world.joints[joint].broken = true;
            found.push(k as u32);
        }
        sim.world.bodies[body].wake();
    }
    if let (false, Some(stay)) = (found.is_empty(), chain.stay) {
        sim.world.joints[stay].broken = true;
    }
    found
}
