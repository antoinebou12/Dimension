//! Where the bodies rub on each other, and what that takes off their paint.

use super::Solid;
use super::document::{Node, Uv};
use super::shape::{Form, Uvs, blend_uv};
use super::wear::WearMap;
use crate::viewport::math::{
    Vec3, add, beside, cross, dot, inverse, length, mix, scale, sub, turn,
};
use std::sync::Arc;

/// Cells along the side of a wear map.
const SIZE: u32 = 256;
/// Archard's coefficient at a rate of 1. Real ones are a thousand times smaller.
const COEFFICIENT: f32 = 2e-2;
/// Spots that stand for the whole area between the points of a contact, per step.
const SPOTS: u32 = 5;

/// The wear of one body.
#[derive(Clone, Debug)]
pub struct Rubbing {
    pub map: WearMap,
    /// Meters that one side of the texture covers.
    pub side: f32,
}

impl Rubbing {
    pub fn new(node: &Node, form: &Form, uvs: &[Uvs]) -> Self {
        let size = node.transform.scale;
        let (mut area, mut covered) = (0.0_f32, 0.0_f32);
        for (t, uv) in uvs.iter().enumerate() {
            let [a, b, c] = form
                .surface
                .corners(t)
                .map(|p| [0, 1, 2].map(|k| p[k] * size[k]));
            area += 0.5 * length(cross(sub(b, a), sub(c, a)));
            let [u, v] = [1, 2].map(|k| [uv[k][0] - uv[0][0], uv[k][1] - uv[0][1]]);
            covered += 0.5 * (u[0] * v[1] - u[1] * v[0]).abs();
        }
        let side = (area / covered.max(1e-9)).sqrt() / node.uv.repeat;
        let side = side.clamp(0.01, 100.0);
        let p = &node.physics;
        let map = WearMap::new(SIZE, node.id, 1e-6 * p.peaks, 1e-6 * p.paint).with_side(side);
        Self { map, side }
    }
}

struct Touch {
    body: usize,
    other: usize,
    points: Vec<Vec3>,
    load: f32,
}

/// A sequence that fills the unit square evenly.
fn even(k: u64) -> [f32; 2] {
    [0.754_877_7_f64, 0.569_840_3].map(|step| ((k as f64 * step + 0.5) % 1.0) as f32)
}

impl Solid {
    pub(super) fn rub(&mut self, dt: f32) {
        let cast = self.cast.clone();
        let wears = |body: usize| {
            let (id, _) = *cast.owners.get(body)?;
            cast.doc
                .node(id)
                .filter(|n| n.physics.wear && n.kind.is_body())
        };
        if !cast.doc.nodes.iter().any(|n| n.physics.wear) {
            return;
        }
        let mut touches: Vec<Touch> = Vec::new();
        for c in self.world.contact_points() {
            let load = dot(c.force, c.normal).abs();
            for (body, other) in [(c.a, c.b), (c.b, c.a)] {
                if load <= 0.0 || wears(body).is_none() {
                    continue;
                }
                match touches
                    .iter_mut()
                    .find(|t| (t.body, t.other) == (body, other))
                {
                    Some(touch) => {
                        touch.points.push(c.point);
                        touch.load += load;
                    }
                    None => touches.push(Touch {
                        body,
                        other,
                        points: vec![c.point],
                        load,
                    }),
                }
            }
        }
        for (number, touch) in touches.iter().enumerate() {
            if let Some(node) = wears(touch.body) {
                self.rub_one(node, touch, number as u64, dt);
            }
        }
    }

    fn rub_one(&mut self, node: &Arc<Node>, touch: &Touch, number: u64, dt: f32) {
        let Some(part) = self
            .cast
            .actor(node.id)
            .and_then(|a| a.parts.first())
            .cloned()
        else {
            return;
        };
        let bodies = &self.world.state.rigid_bodies;
        let place = part.place(&bodies[touch.body]);
        let speed = |p: Vec3| {
            sub(
                bodies[touch.body].velocity_at(p),
                bodies[touch.other].velocity_at(p),
            )
        };
        let spots = spread(&touch.points, self.steps * u64::from(SPOTS) + 31 * number);
        let load = touch.load / spots.len() as f32;
        let uvs = self.store.get_mut().look(&part.form, &node.uv).uvs;
        let wear = self
            .wear
            .entry(node.id)
            .or_insert_with(|| Arc::new(Rubbing::new(node, &part.form, &uvs)));
        // The spot is as wide as the gap between neighbors, so they overlap over time.
        let wide = touch
            .points
            .iter()
            .map(|p| length(sub(*p, touch.points[0])));
        let radius = (0.2 * wide.fold(0.0, f32::max)).clamp(0.01, 0.5);
        let back = inverse(place.q);
        let p = &node.physics;
        for spot in spots {
            let way = length(speed(spot)) * dt;
            if way < 1e-6 {
                continue;
            }
            let local = turn(back, sub(spot, place.at));
            let local = [0, 1, 2].map(|k| local[k] / part.size[k]);
            let Some((t, shares)) = part.form.nearest(local, 0.1 / part.size[0].min(1.0)) else {
                continue;
            };
            let uv =
                blend_uv(uvs[t as usize], shares).map(|v| (v * node.uv.repeat).rem_euclid(1.0));
            let wear = Arc::make_mut(wear);
            let radius = radius / wear.side;
            wear.map.rub(
                uv,
                load,
                way,
                radius,
                1e9 * p.hardness,
                COEFFICIENT * p.wear_rate,
            );
        }
    }
}

/// Spots inside of the area that the points of a contact span.
fn spread(points: &[Vec3], start: u64) -> Vec<Vec3> {
    let count = points.len();
    if count < 3 {
        let ends = [points[0], points[count - 1]];
        return (0..count as u64)
            .map(|k| mix(ends[0], ends[1], even(start + k)[0]))
            .collect();
    }
    let middle = scale(
        points.iter().fold([0.0; 3], |s, p| add(s, *p)),
        1.0 / count as f32,
    );
    let normal = (2..count)
        .map(|k| cross(sub(points[k - 1], points[0]), sub(points[k], points[0])))
        .max_by(|a, b| length(*a).total_cmp(&length(*b)))
        .and_then(crate::viewport::math::unit)
        .unwrap_or([0.0, 1.0, 0.0]);
    let (u, v) = beside(normal);
    let angle = |p: &Vec3| dot(sub(*p, middle), v).atan2(dot(sub(*p, middle), u));
    let mut ring = points.to_vec();
    ring.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    (0..u64::from(SPOTS))
        .map(|k| {
            let [x, y] = even(start + k);
            let along = x * count as f32;
            let corner = along as usize % count;
            let edge = mix(ring[corner], ring[(corner + 1) % count], along.fract());
            mix(middle, edge, y.sqrt())
        })
        .collect()
}

/// How a texture must lie, so that each spot of the surface has its own place in it.
pub fn uv_for_wear(uv: &Uv) -> Uv {
    Uv {
        method: super::document::UvMethod::Charts,
        repeat: 1.0,
        ..*uv
    }
}
