//! Bodies that break when something hits them.
//!
//! The pieces exist only in the running simulation. The document keeps the whole object, so going
//! back to the start or saving the scene never sees them, until a change needs them there.

use super::Solid;
use super::cut::Surgery;
use super::document::{Document, Kind, Motion, Node};
use super::route::leader;
use super::tools::shards;
use crate::viewport::math::{Vec3, add, dot, length, scale, sub, unit};
use algorithms::mechanics::fracture::fracture_criterion;
use std::sync::Arc;

/// Share of the speed left after a break that drives the pieces apart.
const BURST: f32 = 0.12;
/// No scene breaks into more objects than this.
const MOST: usize = 2000;

/// What one body did to another one in a step.
struct Hit {
    body: usize,
    other: usize,
    point: Vec3,
    normal: Vec3,
    /// On `body`, in N s.
    push: Vec3,
    weight: f32,
}

impl Solid {
    /// Breaks what was hit too hard in the last step.
    pub(super) fn shatter(&mut self) {
        let cast = Arc::clone(&self.cast);
        let fragile = |body: usize| {
            let (id, _) = *cast.owners.get(body)?;
            let node = cast.doc.node(id)?;
            (node.physics.breaks && node.kind.is_body() && !node.is_soft()).then_some(node)
        };
        if !cast.doc.nodes.iter().any(|n| n.physics.breaks) {
            return;
        }
        let mut hits: Vec<Hit> = Vec::new();
        for c in self.world.contact_points() {
            for (body, other, side) in [(c.a, c.b, 1.0), (c.b, c.a, -1.0)] {
                let weight = dot(c.impulse, c.normal).abs();
                if weight <= 0.0 || fragile(body).is_none() {
                    continue;
                }
                let push = scale(c.impulse, side);
                let same = |h: &&mut Hit| (h.body, h.other) == (body, other);
                if let Some(hit) = hits.iter_mut().find(same) {
                    hit.weight += weight;
                    hit.push = add(hit.push, push);
                    let share = weight / hit.weight;
                    hit.point = add(hit.point, scale(sub(c.point, hit.point), share));
                } else {
                    hits.push(Hit {
                        body,
                        other,
                        point: c.point,
                        normal: c.normal,
                        push,
                        weight,
                    });
                }
            }
        }
        // The hardest hit of each body decides.
        let mut broken: Vec<(Arc<Node>, Hit, f32)> = Vec::new();
        for hit in hits {
            let Some(node) = fragile(hit.body) else {
                continue;
            };
            let mass = cast.actor(node.id).map_or(1.0, |a| a.mass).max(1e-6);
            let along = dot(hit.push, hit.normal);
            let sideways = length(sub(hit.push, scale(hit.normal, along)));
            let speeds = [along.abs() / mass, sideways / mass].map(f64::from);
            let strength = f64::from(node.physics.strength);
            let stress = fracture_criterion(speeds[0], speeds[1], strength);
            if !stress.will_fracture {
                continue;
            }
            let speed = stress.von_mises as f32;
            match broken.iter_mut().find(|b| b.0.id == node.id) {
                Some(b) if b.2 >= speed => {}
                Some(b) => (b.1, b.2) = (hit, speed),
                None => broken.push((Arc::clone(node), hit, speed)),
            }
        }
        if !broken.is_empty() {
            self.take_apart(&cast.doc, &broken);
        }
    }

    fn take_apart(&mut self, doc: &Document, broken: &[(Arc<Node>, Hit, f32)]) {
        let mut work = Surgery::new(doc);
        work.all_new = true;
        let mut bursts = Vec::new();
        for (node, hit, speed) in broken {
            let Some(place) = self.place(node.id) else {
                continue;
            };
            let seed = node.id ^ (self.steps as u32).wrapping_mul(0x9e37_79b9);
            let local = place.back().apply(hit.point);
            let pieces = self
                .solid_of(node)
                .and_then(|surface| shards(surface, node.physics.pieces, seed, Some(local)));
            let Ok(pieces) = pieces else {
                continue;
            };
            if work.doc.nodes.len() + pieces.len() > MOST {
                continue;
            }
            let first = work.ids.len();
            if work.replace(node.id, pieces).is_err() {
                continue;
            }
            // It gave way when its strength was used up. The rest of the push never happened.
            let undone = 1.0 - (node.physics.strength / speed).clamp(0.0, 1.0);
            let back = scale(hit.push, undone);
            let bodies = &mut self.world.state.rigid_bodies;
            bodies[hit.body].apply_impulse(scale(back, -1.0), hit.point);
            bodies[hit.other].apply_impulse(back, hit.point);
            for id in &work.ids[first..] {
                let led = leader(&work.doc, *id).is_some();
                if let Some(piece) = work.doc.node_mut(*id) {
                    if led {
                        piece.parent = None;
                    }
                    let p = &mut piece.physics;
                    p.motion = Motion::Dynamic;
                    (p.breaks, p.asleep) = (false, false);
                }
            }
            bursts.push((
                work.ids[first..].to_vec(),
                hit.point,
                BURST * undone * speed,
            ));
        }
        if work.ids.is_empty() {
            return;
        }
        self.breaks += 1;
        self.replace_world(work.doc, self.breaks, &work.carry);
        for (ids, from, speed) in bursts {
            self.burst(&ids, from, speed);
        }
    }

    /// Drives pieces away from a point, without a push on all of them together.
    fn burst(&mut self, ids: &[u32], from: Vec3, speed: f32) {
        let parts = ids.iter().filter_map(|id| self.cast.actor(*id));
        let parts: Vec<usize> = parts.flat_map(|a| &a.parts).map(|p| p.body).collect();
        let bodies = &mut self.world.state.rigid_bodies;
        let (mut momentum, mut mass) = ([0.0; 3], 0.0);
        let mut ways = Vec::with_capacity(parts.len());
        for part in &parts {
            let body = &bodies[*part];
            let way = scale(unit(sub(body.x, from)).unwrap_or([0.0, 1.0, 0.0]), speed);
            let weight = 1.0 / body.inv_mass.max(1e-9);
            momentum = add(momentum, scale(way, weight));
            mass += weight;
            ways.push(way);
        }
        let mean = scale(momentum, 1.0 / f32::max(mass, 1e-9));
        for (part, way) in parts.into_iter().zip(ways) {
            bodies[part].v = add(bodies[part].v, sub(way, mean));
        }
    }

    /// The document that the simulation goes on with: the present one, with pieces in place of what
    /// has broken.
    pub(super) fn with_pieces(&self) -> Document {
        let mut doc = self.doc.clone();
        if self.cast.broken == 0 {
            return doc;
        }
        doc.nodes.clone_from(&self.cast.doc.nodes);
        for node in &mut doc.nodes {
            if let Some(now) = self.doc.node(node.id) {
                *node = Arc::new(in_place_of(node, now));
            }
        }
        doc
    }

    /// Makes the pieces objects of the document, because a change needs them there.
    pub(super) fn keep_pieces(&mut self) {
        if self.cast.broken != 0 {
            self.doc = self.with_pieces();
            self.structure += 1;
            let cast = Arc::make_mut(&mut self.cast);
            (cast.structure, cast.broken) = (self.structure, 0);
            cast.doc = self.doc.clone();
        }
    }

    /// Another number each time that other objects are shown.
    pub(super) fn objects_shown(&self) -> u64 {
        (self.cast.structure << 32) | self.cast.broken
    }
}

/// An object as it is `now` in the document, which hangs on the same things as `before`.
fn in_place_of(before: &Node, now: &Node) -> Node {
    let mut node = now.clone();
    node.parent = before.parent;
    if let (
        Kind::Joint { a, b, .. },
        Kind::Joint {
            a: old_a, b: old_b, ..
        },
    ) = (&mut node.kind, &before.kind)
    {
        (*a, *b) = (*old_a, *old_b);
    }
    node
}
