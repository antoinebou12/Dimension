//! How a liquid looks: particles for the renderer, or one mesh for everything else.

use super::Solid;
use super::build::Place;
use super::document::{Kind, Material};
use super::draw::{matrix, tint};
use super::look;
use super::shape::{Key, Surface};
use crate::space::{Drawing, Item};
use crate::viewport::math::{Vec3, length, sub};
use geometry::isosurface;
use render::studio::{MeshData, Particle};
use std::collections::HashMap;
use std::sync::Arc;

/// Radius of a particle in the picture, in spacings. The renderer expects this overlap.
const RADIUS: f32 = 0.75;
/// Speeds in m/s from which on foam begins, and at which everything is foam.
const FOAMS: [f32; 2] = [1.6, 5.0];

/// What one meter of the liquid lets through.
fn clearness(material: &Material) -> Vec3 {
    let deep = 1.4 * material.opacity.clamp(0.02, 1.0);
    material
        .color
        .linear()
        .map(|v| v.clamp(0.004, 0.98).powf(deep))
}

/// The surface around particles with this distance to each other, as a closed mesh without texture
/// coordinates. Every corner of a grid asks how far the mean of the particles near it is: Y. Zhu and
/// R. Bridson, *Animating Sand as a Fluid*, 2005.
pub fn surface(points: &[Vec3], spacing: f32) -> MeshData {
    if points.is_empty() || !(spacing > 0.0) {
        return MeshData::default();
    }
    let reach = 2.0 * spacing;
    let cell_of = |p: Vec3| p.map(|v| (v / reach).floor() as i32);
    let mut near: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points.iter().filter(|p| p.iter().all(|v| v.is_finite())) {
        near.entry(cell_of(*p)).or_default().push(*p);
        for k in 0..3 {
            low[k] = low[k].min(p[k] - reach);
            high[k] = high[k].max(p[k] + reach);
        }
    }
    // Drops that flew far away must not make the grid endless.
    let mut step = 0.5 * spacing;
    let cells = |step: f32| [0, 1, 2].map(|k| ((high[k] - low[k]) / step).ceil().max(1.0) as usize);
    while cells(step).iter().product::<usize>() > 6_000_000 {
        step *= 1.25;
    }
    let field = |p: Vec3| {
        let home = cell_of(p);
        let (mut sum, mut weight) = ([0.0_f32; 3], 0.0_f32);
        for z in home[2] - 1..=home[2] + 1 {
            for y in home[1] - 1..=home[1] + 1 {
                for x in home[0] - 1..=home[0] + 1 {
                    for q in near.get(&[x, y, z]).into_iter().flatten() {
                        let d = sub(*q, p);
                        let part =
                            1.0 - (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) / (reach * reach);
                        if part > 0.0 {
                            let share = part * part * part;
                            (0..3).for_each(|k| sum[k] += share * q[k]);
                            weight += share;
                        }
                    }
                }
            }
        }
        if weight <= 0.0 {
            return reach;
        }
        length(sub(p, sum.map(|v| v / weight))) - 0.6 * spacing
    };
    let mesh = isosurface(&collision::Aabb::new(low, high), cells(step), field);
    let surface = Surface {
        points: mesh.positions,
        triangles: mesh.indices,
        ..Surface::default()
    };
    let normals = look::normals(&surface, 180.0);
    let uvs = vec![[[0.0; 2]; 3]; surface.triangles.len()];
    look::assemble(&surface.points, &surface.triangles, &uvs, &normals, |_| {
        false
    })
}

impl Solid {
    /// The particles of a liquid. Their color is what the liquid lets through, and the foam on it.
    pub(super) fn draw_liquid(&self, material: &Material, fluid: usize, out: &mut Drawing) {
        let state = &self.world.state;
        let fluid = &state.fluids[fluid];
        let radius = RADIUS * fluid.spacing;
        let particles = state.particles[fluid.range()].iter();
        if self.doc.render.water == "balls" {
            let [r, g, b] = material.color.linear();
            out.particles.extend(particles.map(|p| Particle {
                center: p.x,
                radius: 0.55 * fluid.spacing,
                color: [r, g, b, material.opacity],
            }));
            return;
        }
        let [r, g, b] = clearness(material);
        let foam = self.doc.render.foam.clamp(0.0, 1.0);
        out.fluid.extend(particles.map(|p| {
            let part = ((length(p.v) - FOAMS[0]) / (FOAMS[1] - FOAMS[0])).clamp(0.0, 1.0);
            Particle {
                center: p.x,
                radius,
                color: [r, g, b, foam * part * (2.0 - part)],
            }
        }));
    }

    /// Everything that [`Solid::draw_all`] draws, with a mesh for each liquid.
    pub(super) fn draw_still(&self, out: &mut Drawing) {
        self.draw_all(&[], out);
        out.fluid.clear();
        out.particles.clear();
        let scene = self.scene();
        for node in &scene.nodes {
            let node = self.doc.node(node.id).unwrap_or(node);
            let actor = self.cast.actor(node.id);
            let (Kind::Water { spacing, .. }, Some(actor)) = (&node.kind, actor) else {
                continue;
            };
            if !scene.is_shown(node) {
                continue;
            }
            let points = self.points_of(actor);
            let mut key = Key::new();
            key.text("liquid");
            points.iter().flatten().for_each(|v| key.number(*v));
            out.items.push(Item {
                id: node.id,
                key: key.done(),
                mesh: Arc::new(surface(&points, *spacing)),
                transform: matrix(&Place::HOME, [1.0; 3]),
                material: render::studio::Material {
                    base_color: {
                        let [r, g, b] = clearness(&node.material);
                        [r, g, b, 0.08]
                    },
                    roughness: 0.02,
                    refraction: 1.33,
                    ..render::studio::Material::default()
                },
                base_map: None,
                normal_map: None,
                orm_map: None,
                tint: tint(node.id),
                casts_shadow: false,
                decal: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::surface;

    /// A block of water turns into one closed body with about its volume.
    #[test]
    fn particles_become_a_closed_surface() {
        let spacing = 0.1_f32;
        let place = |i: usize| (i as f32 + 0.5) * spacing;
        let points: Vec<_> = (0..512)
            .map(|i| [place(i % 8), place(i / 8 % 8), place(i / 64)])
            .collect();
        let mesh = surface(&points, spacing);
        let corner = |i: u32| mesh.vertices[i as usize].position;
        let mut volume = 0.0;
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(corner);
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0;
        }
        let whole = 0.8_f32.powi(3);
        assert!((volume / whole - 1.0).abs() < 0.2, "{volume} for {whole}");
    }
}
