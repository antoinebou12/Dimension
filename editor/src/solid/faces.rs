//! Single triangles of an object, on its texture map and in the world.

use super::Solid;
use super::draw::{ray_face, soft_surface};
use super::shape::Uvs;
use crate::space::Face;
use crate::viewport::math::Vec3;
use collision::ray_triangle;
use std::sync::Arc;

impl Solid {
    /// Texture coordinates of each triangle, and how often the texture repeats.
    pub(super) fn map_of(&self, id: u32) -> Option<(Arc<Vec<Uvs>>, f32)> {
        let node = self.scene().node(id)?;
        let soft = self.cast.actor(id).and_then(|a| a.soft.as_ref());
        let uvs = match soft {
            Some(soft) => soft.uvs.clone(),
            None => {
                let form = self.form_of(node)?;
                self.store.borrow_mut().look(&form, &node.uv).uvs
            }
        };
        Some((uvs, node.uv.repeat))
    }

    pub(super) fn find_on_map(&self, id: u32, at: [f32; 2]) -> Vec<u32> {
        let Some((uvs, repeat)) = self.map_of(id) else {
            return Vec::new();
        };
        let p = at.map(|v| v / repeat);
        let all = (0u32..).zip(uvs.iter());
        all.filter(|(_, uv)| holds(**uv, p))
            .map(|(t, _)| t)
            .collect()
    }

    pub(super) fn find_under(&self, id: u32, origin: Vec3, direction: Vec3) -> Option<u32> {
        let actor = self.cast.actor(id)?;
        if let Some(soft) = &actor.soft {
            let (points, _) = soft_surface(self.points_of(actor), soft);
            let faces = soft.triangles.iter().enumerate();
            let hits = faces.filter_map(|(t, corners)| {
                let [a, b, c] = corners.map(|i| points[i as usize]);
                Some((ray_triangle(&origin, &direction, &a, &b, &c)?, t as u32))
            });
            return hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|hit| hit.1);
        }
        let part = actor.parts.first()?;
        let place = part.place(&self.world.state.rigid_bodies[part.body]);
        ray_face(&part.form, part.size, &place, origin, direction).map(|hit| hit.1)
    }

    pub(super) fn face_of(&self, id: u32, number: u32) -> Option<Face> {
        let (uvs, repeat) = self.map_of(id)?;
        let number = number as usize;
        let map = uvs.get(number)?.map(|p| p.map(|v| v * repeat));
        let actor = self.cast.actor(id)?;
        let world = if let Some(soft) = &actor.soft {
            let (points, _) = soft_surface(self.points_of(actor), soft);
            soft.triangles.get(number)?.map(|i| points[i as usize])
        } else {
            let part = actor.parts.first()?;
            let surface = &part.form.surface;
            let place = part.place(&self.world.state.rigid_bodies[part.body]);
            surface.triangles.get(number)?.map(|i| {
                let p = surface.points[i as usize];
                place.apply([0, 1, 2].map(|k| p[k] * part.size[k]))
            })
        };
        Some(Face { map, world })
    }
}

/// Whether a point lies in a triangle of the plane, whichever way that turns.
fn holds([a, b, c]: Uvs, p: [f32; 2]) -> bool {
    let side =
        |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let sides = [side(a, b), side(b, c), side(c, a)];
    let area: f32 = sides.iter().sum();
    area != 0.0 && sides.iter().all(|s| s * area >= 0.0)
}
