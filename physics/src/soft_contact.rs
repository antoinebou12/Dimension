//! Contacts between soft bodies: a vertex of one against a triangle on the surface of another.
//! The two sides of a cut that ends inside of a body touch each other in the same way.
//!
//! The triangle gives the contact its direction. Balls around the vertices would not do here: two
//! faces full of balls lock into each other like gears, and the sides of a fresh cut would be
//! pushed apart by the size of the balls.

use std::collections::{HashMap, HashSet};

use collision::{Aabb, BvhTree};

use crate::math_util::{V3, cross, dot, len, scale, sub};
use crate::state::PhysicsState;

/// A vertex this many times its radius below a triangle is still pushed back out.
pub(crate) const DEPTH: f32 = 1.0;
/// How far outside of a triangle a vertex still counts as above it, as a share of its height.
/// Without it, rounding could lose a vertex between two triangles.
const RIM: f32 = 1e-3;

/// A vertex of one soft body that may touch a surface triangle of another one during this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SoftContact {
    /// Index into `PhysicsState::particles`.
    pub vertex: usize,
    /// Corners of the triangle, counterclockwise from outside, as indices of particles.
    pub triangle: [usize; 3],
}

/// Surface of a soft body. It only changes when the body is cut.
#[derive(Clone, Debug, Default)]
struct Surface {
    tets: Vec<[usize; 4]>,
    triangles: Vec<[usize; 3]>,
    vertices: Vec<usize>,
    /// The side of a wound that each triangle belongs to. Sides 2 w and 2 w + 1 face each other.
    sides: Vec<Option<usize>>,
    /// Vertices that belong to one side of a wound, with this side, sorted.
    on_sides: Vec<(usize, usize)>,
}

impl Surface {
    fn new(body: &crate::softbody::SoftBody) -> Self {
        let triangles = body.mesh.surface();
        let mut vertices: Vec<usize> = triangles.iter().flatten().copied().collect();
        vertices.sort_unstable();
        vertices.dedup();

        let mut side_of = HashMap::new();
        let mut on_sides = Vec::new();
        let all = body.wounds.iter().flat_map(|wound| &wound.sides);
        for (side, faces) in all.enumerate() {
            side_of.extend(faces.iter().map(|face| (*face, side)));
            on_sides.extend(faces.iter().flatten().map(|&v| (v, side)));
        }
        on_sides.sort_unstable();
        on_sides.dedup();
        // Where a cut ends, a vertex belongs to both sides and cannot pass through either.
        let ends: HashSet<(usize, usize)> = on_sides
            .windows(2)
            .filter(|pair| pair[0].0 == pair[1].0 && pair[0].1 ^ 1 == pair[1].1)
            .flatten()
            .copied()
            .collect();
        on_sides.retain(|own| !ends.contains(own));
        let side = |triangle: &[usize; 3]| {
            let mut key = *triangle;
            key.sort_unstable();
            side_of.get(&key).copied()
        };
        Self {
            tets: body.mesh.tets.clone(),
            sides: triangles.iter().map(side).collect(),
            triangles,
            vertices,
            on_sides,
        }
    }

    /// Whether a vertex and a triangle are on opposite sides of the same wound.
    fn face_each_other(&self, vertex: usize, triangle: usize) -> bool {
        let across = |side: usize| self.on_sides.binary_search(&(vertex, side ^ 1)).is_ok();
        self.sides[triangle].is_some_and(across)
    }
}

/// Finds contacts between soft bodies and remembers their surfaces.
#[derive(Clone, Debug, Default)]
pub(crate) struct SoftContactFinder {
    surfaces: Vec<Surface>,
}

impl SoftContactFinder {
    /// Replaces `contacts` by everything that may touch within `dt`, sorted by vertex.
    ///
    /// Vertices without a radius do not collide, as everywhere else.
    pub fn update(&mut self, state: &PhysicsState, contacts: &mut Vec<SoftContact>, dt: f32) {
        contacts.clear();
        if state.soft_bodies.len() < 2 && state.soft_bodies.iter().all(|b| b.wounds.is_empty()) {
            return;
        }
        self.surfaces
            .resize_with(state.soft_bodies.len(), Surface::default);
        for (surface, body) in self.surfaces.iter_mut().zip(&state.soft_bodies) {
            if surface.tets != body.mesh.tets {
                *surface = Surface::new(body);
            }
        }

        let particles = &state.particles;
        let extra = len(state.config.gravity) * dt * dt;
        let travel = |i: usize| len(particles[i].v) * dt;
        let collides = |i: usize| particles[i].radius > 0.0;
        let bodies = || self.surfaces.iter().zip(&state.soft_bodies).enumerate();
        let mut triangles = Vec::new();
        let mut boxes = Vec::new();
        for (owner, (surface, body)) in bodies() {
            for (number, local) in surface.triangles.iter().enumerate() {
                let triangle = local.map(|v| body.global_index(v));
                if !triangle.iter().all(|&i| collides(i)) {
                    continue;
                }
                let mut bounds = Aabb::new([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                for i in triangle {
                    let grow = extra + travel(i) + DEPTH * particles[i].radius;
                    for (k, c) in particles[i].x.into_iter().enumerate() {
                        bounds.min[k] = bounds.min[k].min(c - grow);
                        bounds.max[k] = bounds.max[k].max(c + grow);
                    }
                }
                boxes.push((triangles.len(), bounds));
                triangles.push((owner, number, triangle));
            }
        }
        if boxes.is_empty() {
            return;
        }
        let tree = BvhTree::build(&boxes);
        for (owner, (surface, body)) in bodies() {
            for &local in &surface.vertices {
                let vertex = body.global_index(local);
                if !collides(vertex) {
                    continue;
                }
                let (x, r) = (particles[vertex].x, travel(vertex));
                let bounds = Aabb::new(x.map(|c| c - r), x.map(|c| c + r));
                tree.for_each_overlap(&bounds, |i: usize| {
                    let (other, number, triangle) = triangles[i];
                    if other == owner && !surface.face_each_other(local, number) {
                        return;
                    }
                    let all = [vertex, triangle[0], triangle[1], triangle[2]];
                    if all.iter().all(|&i| particles[i].is_kinematic()) {
                        return;
                    }
                    // Most triangles nearby face elsewhere or are too far below.
                    let reach = extra + r + triangle.map(travel).into_iter().fold(0.0, f32::max);
                    let deepest = -DEPTH * particles[vertex].radius - reach;
                    if near(x, triangle.map(|k| particles[k].x), reach, deepest) {
                        contacts.push(SoftContact { vertex, triangle });
                    }
                });
            }
        }
        contacts.sort_unstable();
    }
}

/// Where a point is above or below a triangle.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Above {
    /// Weight of each corner at the point right below. They add up to 1.
    pub shares: V3,
    /// Unit normal of the triangle.
    pub normal: V3,
    /// Distance from the triangle, negative behind it.
    pub height: f32,
}

/// Whether `p` is above or below a triangle that is larger by `reach` on all sides.
fn near(p: V3, [a, b, c]: [V3; 3], reach: f32, deepest: f32) -> bool {
    let up = cross(sub(b, a), sub(c, a));
    let size = len(up);
    if !(deepest * size..reach * size).contains(&dot(sub(p, a), up)) {
        return false;
    }
    [(a, b), (b, c), (c, a)].into_iter().all(|(from, to)| {
        let edge = sub(to, from);
        // Distance from the line of the edge, times the lengths of `edge` and `up`.
        dot(cross(edge, sub(p, from)), up) >= -(reach + RIM * len(edge)) * len(edge) * size
    })
}

/// Looks straight down from `p` onto a triangle. `None` if the point there is outside of it.
pub(crate) fn above(p: V3, [a, b, c]: [V3; 3]) -> Option<Above> {
    let up = cross(sub(b, a), sub(c, a));
    let size = len(up);
    if size < 1e-12 {
        return None;
    }
    let normal = scale(up, 1.0 / size);
    let share = |from: V3, to: V3| dot(cross(sub(to, from), sub(p, from)), normal) / size;
    let (u, v) = (share(b, c), share(c, a));
    let shares = [u, v, 1.0 - u - v];
    shares.iter().all(|s| *s >= -RIM).then(|| Above {
        shares,
        normal,
        height: dot(sub(p, a), normal),
    })
}

#[cfg(test)]
mod tests {
    use super::above;

    #[test]
    fn a_point_above_a_triangle_has_shares_and_a_height() {
        let triangle = [[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [2.0, 0.0, 0.0]];
        let place = above([0.5, 0.3, 1.0], triangle).unwrap();
        assert!((place.height - 0.3).abs() < 1e-6);
        for (share, expected) in place.shares.into_iter().zip([0.25, 0.5, 0.25]) {
            assert!((share - expected).abs() < 1e-6, "{:?}", place.shares);
        }
        assert!(above([0.5, -0.3, 1.0], triangle).unwrap().height < 0.0);
        assert!(above([1.5, 0.1, 1.5], triangle).is_none());
        assert!(above([0.0; 3], [[1.0; 3]; 3]).is_none());
    }
}
