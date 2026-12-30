//! Cuts in the running simulation that also change the document, so that a reset starts with the
//! cut bodies.

use super::document::{Document, Kind, Node};
use super::paint::Mesh;
use super::shape::net_of;
use super::sim::{Chain, Item, Part, Sim};
use parse::json::{Value, json};
use physics::flat::{Blade, Shape, Targets, Vec2, turning, vec2};
use std::collections::HashMap;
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
    /// The body that it was a part of.
    from: usize,
    origin: Vec2,
}

pub fn cut(
    doc: &mut Document,
    sim: &mut Sim,
    blade: &Blade,
    ids: Option<&[u32]>,
) -> Result<Report, String> {
    sim.release();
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
        return Ok(report);
    }

    let mut items = base.items.clone();
    let mut added: Vec<Item> = Vec::new();
    let mut moved: HashMap<usize, Moved> = HashMap::new();
    for one in &done.bodies {
        let i = owner[&one.body];
        let Part::Body { origin, .. } = items[i].part else {
            continue;
        };
        let id = items[i].node.id;
        let old = doc.node(id).unwrap_or(&items[i].node).clone();
        if one.pieces.len() > 1 {
            report.complete += 1;
        } else {
            report.partial += 1;
        }
        let old_center = base.world.bodies[one.body].geometry.center - origin;
        for (k, &body) in one.pieces.iter().enumerate() {
            let geometry = sim.world.bodies[body].geometry.clone();
            let mut node = piece(&old, &geometry.shapes, geometry.center, origin, old_center);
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
            };
            let origin = geometry.center;
            moved.insert(
                body,
                Moved {
                    id: node.id,
                    from: one.body,
                    origin,
                },
            );
            if one.pieces.len() > 1 {
                report.pieces.push(node.id);
            }
            put(doc, node, k > 0);
            if k == 0 {
                items[i] = item;
            } else {
                added.push(item);
            }
        }
    }
    for one in &done.softs {
        report.soft += 1;
        let i = soft_owner[&one.soft];
        let id = items[i].node.id;
        let old = doc.node(id).unwrap_or(&items[i].node).clone();
        for (k, &soft) in one.pieces.iter().enumerate() {
            let mut node = soft_piece(sim, &old, soft);
            if k > 0 {
                node.id = doc.next_id();
                node.name = doc.free_name(&old.name);
            }
            let node = Arc::new(node);
            if one.pieces.len() > 1 {
                report.pieces.push(node.id);
            }
            let item = Item {
                node: node.clone(),
                part: Part::Soft(soft),
                mesh: None,
            };
            put(doc, node, k > 0);
            if k == 0 {
                items[i] = item;
            } else {
                added.push(item);
            }
        }
    }
    move_ends(doc, sim, &base.items, &moved);
    items.extend(added);
    // The other nodes of the scene may have changed too, such as the ends of joints.
    for item in &mut items {
        if let Some(node) = doc.node(item.node.id)
            && item.mesh.is_none()
        {
            item.node = node.clone();
        }
    }
    sim.rebase(items);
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
fn piece(old: &Node, shapes: &[Shape], center: Vec2, origin: Vec2, old_center: Vec2) -> Node {
    let mut node = old.clone();
    let outlines = shapes
        .iter()
        .map(|shape| {
            shape
                .outline()
                .iter()
                .map(|&p| (p - center).into())
                .collect()
        })
        .collect();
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
    node.kind = Kind::Polygon { outlines };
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
    let bodies: HashMap<u32, (usize, Vec2, &Arc<Node>)> = items
        .iter()
        .filter_map(|item| match item.part {
            Part::Body { body, origin } => Some((item.node.id, (body, origin, &item.node))),
            _ => None,
        })
        .collect();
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
            let Some((body, origin, node)) = end.id.and_then(|id| bodies.get(&id)) else {
                continue;
            };
            let tied = number.map(|j| &sim.world.joints[j]);
            let held = tied.into_iter().flat_map(|j| j.a.into_iter().chain([j.b]));
            let piece = held.filter_map(|b| moved.get(&b)).find(|m| m.from == *body);
            // A joint that was cut before has no body any more, and stays with the first piece.
            if let Some(piece) = piece.or_else(|| moved.get(body)) {
                let at = *origin + node.transform.scaled(end.at.into());
                (end.id, end.at) = (Some(piece.id), (at - piece.origin).into());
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
