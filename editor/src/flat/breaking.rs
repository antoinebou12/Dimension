//! Bodies that break when something hits them.
//!
//! Every point of a body goes to the nearest of a few seeds, so the pieces are the cells of a
//! Voronoi diagram. Where the seeds lie makes the difference between lumps, splinters and shards.
//!
//! The pieces exist only in the running simulation. The document keeps the whole body, so going back
//! to the start or saving the scene never sees them, until a cut needs them there.

use super::cut::piece;
use super::document::{Document, Motion, Node};
use super::matter::{Crack, chance};
use super::paint::Mesh;
use super::sim::{Item, Part, Sim, Whole};
use physics::flat::{Bounds, Geometry, Kind, Shape, Vec2, sin_cos, vec2};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;

/// Share of the speed left after a break that drives the pieces apart.
const BURST: f32 = 0.12;
/// No scene breaks into more objects than this.
const MOST: usize = 1500;

/// What one body did to another one in a step.
struct Hit {
    body: usize,
    other: usize,
    point: Vec2,
    /// Into `body`.
    normal: Vec2,
    /// In newton seconds.
    push: f32,
}

impl Sim {
    fn fragile(&mut self, doc: &Document) -> Arc<HashMap<usize, usize>> {
        if let Some(known) = &self.fragile {
            return known.clone();
        }
        let breaks: HashMap<u32, bool> = doc
            .nodes
            .iter()
            .map(|n| (n.id, n.physics.breaks && n.is_rigid()))
            .collect();
        let items = self.items().iter().enumerate();
        let found = items.filter_map(|(i, item)| match item.part {
            Part::Body { body, .. } if item.whole.is_none() => {
                breaks.get(&item.node.id)?.then_some((body, i))
            }
            _ => None,
        });
        let found: Arc<HashMap<usize, usize>> = Arc::new(found.collect());
        self.fragile = Some(found.clone());
        found
    }

    /// Breaks what was hit too hard in the last step.
    pub fn shatter(&mut self, doc: &Document) {
        let fragile = self.fragile(doc);
        if fragile.is_empty() {
            return;
        }
        let world = &self.world;
        let mut hits: Vec<Hit> = Vec::new();
        for c in world.contacts() {
            let known = [c.a, c.b].map(|b| fragile.contains_key(&b));
            let push = if known == [false; 2] { 0.0 } else { c.blow() };
            if push <= 0.0 {
                continue;
            }
            let count = c.points().len();
            let sum = (0..count).fold(Vec2::ZERO, |sum, i| sum + world.contact_at(c, i));
            let point = sum * (1.0 / count as f32);
            for (k, body, other, normal) in [(0, c.a, c.b, -c.normal), (1, c.b, c.a, c.normal)] {
                if !known[k] {
                    continue;
                }
                let same = |h: &&mut Hit| (h.body, h.other) == (body, other);
                if let Some(hit) = hits.iter_mut().find(same) {
                    hit.push += push;
                    hit.point = hit.point.lerp(point, push / hit.push);
                } else {
                    hits.push(Hit {
                        body,
                        other,
                        point,
                        normal,
                        push,
                    });
                }
            }
        }
        // The hardest hit of each body decides.
        let mut broken: Vec<(Hit, Arc<Node>, f32)> = Vec::new();
        for hit in hits {
            let id = self.items()[fragile[&hit.body]].node.id;
            let Some(node) = doc.node(id) else {
                continue;
            };
            let speed = hit.push / self.world.bodies[hit.body].mass();
            if speed <= node.physics.strength {
                continue;
            }
            match broken.iter_mut().find(|b| b.0.body == hit.body) {
                Some(b) if b.2 >= speed => {}
                Some(b) => (b.0, b.2) = (hit, speed),
                None => broken.push((hit, node.clone(), speed)),
            }
        }
        if broken.is_empty() {
            return;
        }
        let mut items = self.items().to_vec();
        let before = items.len();
        for (hit, node, speed) in broken {
            self.take_apart(&hit, &node, speed, fragile[&hit.body], &mut items, doc);
        }
        if items.len() > before {
            self.rebase(items);
            if let Some(base) = Arc::get_mut(&mut self.base) {
                base.breaks += 1;
            }
        }
    }

    fn take_apart(
        &mut self,
        hit: &Hit,
        node: &Arc<Node>,
        speed: f32,
        i: usize,
        items: &mut Vec<Item>,
        doc: &Document,
    ) {
        let (Part::Body { origin, .. }, p) = (items[i].part.clone(), &node.physics) else {
            return;
        };
        let body = &mut self.world.bodies[hit.body];
        let (geometry, frame) = (body.geometry.clone(), body.frame());
        let seed = node.id.wrapping_mul(31) ^ (self.world.time * 240.0) as u32;
        let crack = p.material.crack();
        let groups = cells(
            &geometry,
            p.pieces as usize,
            crack,
            frame.undo(hit.point),
            seed,
        );
        if groups.len() < 2 || items.len() + groups.len() > MOST {
            return;
        }
        // It gave way when its strength was used up. The rest of the push never happened.
        let undone = 1.0 - p.strength / speed;
        let back = hit.normal * (hit.push * undone);
        body.push(-back, hit.point);
        body.kind = Kind::Dynamic;
        self.world.bodies[hit.other].push(back, hit.point);
        let Ok(done) = self.world.split(hit.body, groups) else {
            return;
        };
        self.burst(&done.pieces, hit.point, BURST * undone * speed);
        let whole = Arc::new(Whole {
            node: items[i].node.clone(),
            origin,
        });
        // Sharp corners, so that the pieces still fit together when they are painted.
        let round = 0.2 * doc.render.round;
        for (k, &body) in done.pieces.iter().enumerate() {
            let own = &self.world.bodies[body].geometry;
            let center = geometry.center - origin;
            let mut node = piece(node, &own.shapes, own.center, origin, center);
            node.physics.breaks = false;
            node.physics.motion = Motion::Dynamic;
            let item = Item {
                mesh: Some(Arc::new(Mesh::new(&node, round))),
                part: Part::Body {
                    body,
                    origin: own.center,
                },
                node: Arc::new(node),
                whole: Some(whole.clone()),
            };
            if k == 0 {
                items[i] = item;
            } else {
                items.push(item);
            }
        }
    }

    /// Drives pieces away from a point, without a push on all of them together.
    fn burst(&mut self, pieces: &[usize], from: Vec2, speed: f32) {
        let bodies = &mut self.world.bodies;
        let (mut momentum, mut mass) = (Vec2::ZERO, 0.0);
        let ways: Vec<Vec2> = pieces
            .iter()
            .map(|&i| {
                let way = (bodies[i].position - from).unit() * speed;
                momentum += way * bodies[i].mass();
                mass += bodies[i].mass();
                way
            })
            .collect();
        let mean = momentum * (1.0 / f32::max(mass, 1e-9));
        for (&i, way) in pieces.iter().zip(ways) {
            bodies[i].velocity += way - mean;
        }
    }
}

/// Splits shapes into about `count` pieces around the place of a hit. Each piece is a list of shapes.
fn cells(geometry: &Geometry, count: usize, crack: Crack, hit: Vec2, seed: u32) -> Vec<Vec<Shape>> {
    let shapes = &geometry.shapes;
    let around = Bounds::of(shapes.iter().flat_map(Shape::outline));
    let size = around.max - around.min;
    // Splinters are cells of a space in which the body is short along its grain.
    let squeeze = match crack {
        Crack::Splinters if size.x >= size.y => vec2(0.2, 1.0),
        Crack::Splinters => vec2(1.0, 0.2),
        _ => vec2(1.0, 1.0),
    };
    let squeezed = |p: Vec2| vec2(p.x * squeeze.x, p.y * squeeze.y);
    let seeds: Vec<Vec2> = seeds(geometry, around, count, crack, hit, seed, squeezed)
        .into_iter()
        .map(squeezed)
        .collect();
    let least = 1.5e-3 * geometry.area;
    let wide = size * 0.1 + vec2(0.01, 0.01);
    let (low, high) = (squeezed(around.min - wide), squeezed(around.max + wide));
    let mut groups = Vec::new();
    for (i, &own) in seeds.iter().enumerate() {
        let mut cell = vec![low, vec2(high.x, low.y), high, vec2(low.x, high.y)];
        for (_, &other) in seeds.iter().enumerate().filter(|(j, _)| *j != i) {
            let (middle, way) = (own.lerp(other, 0.5), other - own);
            let beyond = |p: Vec2| (p - middle).dot(way);
            let mut kept = Vec::with_capacity(cell.len() + 1);
            for k in 0..cell.len() {
                let (p, q) = (cell[k], cell[(k + 1) % cell.len()]);
                let (a, b) = (beyond(p), beyond(q));
                if a <= 0.0 {
                    kept.push(p);
                }
                if (a <= 0.0) != (b <= 0.0) {
                    kept.push(p.lerp(q, a / (a - b)));
                }
            }
            cell = kept;
        }
        for p in &mut cell {
            *p = vec2(p.x / squeeze.x, p.y / squeeze.y);
        }
        let parts = shapes.iter().map(|shape| shape.within(&cell));
        let Ok(parts) = parts.collect::<Result<Vec<_>, _>>() else {
            continue;
        };
        let parts = parts.into_iter().flatten();
        let parts: Vec<Shape> = parts.filter(|s| s.moments().area > least).collect();
        if shapes.len() == 1 {
            groups.extend(parts.into_iter().map(|part| vec![part]));
        } else if !parts.is_empty() {
            groups.push(parts);
        }
    }
    groups
}

/// Points in the body. Close to the hit there are more of them, because that is where it is crushed.
fn seeds(
    geometry: &Geometry,
    around: Bounds,
    count: usize,
    crack: Crack,
    hit: Vec2,
    seed: u32,
    squeezed: impl Fn(Vec2) -> Vec2,
) -> Vec<Vec2> {
    let shapes = &geometry.shapes;
    let size = around.max - around.min;
    let corners = shapes.iter().flat_map(Shape::outline);
    let reach = corners.map(|p| (p - hit).length()).fold(0.0, f32::max);
    let unit = squeezed(vec2(1.0, 1.0));
    let fair = (geometry.area * unit.x * unit.y / count as f32).sqrt();
    let mut seeds: Vec<Vec2> = Vec::with_capacity(count);
    for k in 0..60 * count as u32 {
        if seeds.len() == count {
            break;
        }
        let (u, v) = (chance(seed, 2 * k), chance(seed, 2 * k + 1));
        let near = match crack {
            Crack::Shards => Some(1.7),
            Crack::Lumps if k % 2 == 0 => Some(1.2),
            _ => None,
        };
        let p = match near {
            Some(power) => {
                let (sin, cos) = sin_cos(TAU * u);
                hit + vec2(cos, sin) * (reach * v.powf(power))
            }
            None => around.min + vec2(u * size.x, v * size.y),
        };
        let share = match near {
            Some(_) => ((p - hit).length() / reach).clamp(0.2, 1.0),
            None => 0.8,
        };
        let free = |q: &Vec2| squeezed(p - *q).length() > 0.6 * share * fair;
        if shapes.iter().any(|s| s.distance(p) < 0.0) && seeds.iter().all(free) {
            seeds.push(p);
        }
    }
    seeds
}
