//! Sorts instances into lists that take few draw calls.

use std::collections::HashMap;

use crate::pod;

use super::lens::Lens;
use super::math::{add, cross, dot, sub, Bounds, Frustum, Vec3};
use super::meshes::Mesh;
use super::textures::{maps_of, Maps};
use super::types::{Instance, MeshId, Particle, Shading};
use super::uniforms::{has_border, shows_data};

/// An instance as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(super) struct InstanceData {
    rows: [[f32; 4]; 3],
    base: [f32; 4],
    surface: [f32; 4],
    emissive: [f32; 4],
    uv_scale: [f32; 4],
    tint: [f32; 4],
    relief: [f32; 3],
}
pod!(InstanceData: rows, base, surface, emissive, uv_scale, tint, relief);

impl InstanceData {
    fn new(instance: &Instance, place: &Placed) -> Self {
        let m = &instance.transform;
        let material = &instance.material;
        let column = |i: usize| -> Vec3 { [m[i][0], m[i][1], m[i][2]] };
        let mirrored = dot(cross(column(0), column(1)), column(2)) < 0.0;
        let flags = u32::from(mirrored) + 2 * u32::from(instance.decal);
        let bend = if bends(instance, place.shading) {
            let index = (100.0 * (material.refraction - 1.0)).clamp(0.0, 255.0) as u32;
            let millimeters = (1000.0 * place.thickness).clamp(0.0, 16383.0) as u32;
            4 * index + 1024 * millimeters
        } else {
            0
        };
        let [er, eg, eb] = material.emissive;
        let [tr, tg, tb] = instance.tint;
        Self {
            rows: rows_of(m),
            base: material.base_color,
            surface: [
                material.metallic,
                material.roughness,
                material.clearcoat,
                material.clearcoat_roughness,
            ],
            emissive: [er, eg, eb, material.normal_strength],
            uv_scale: [
                material.uv_scale[0],
                material.uv_scale[1],
                place.wire,
                NUDGE * (place.index % RANKS) as f32,
            ],
            // 24 bits, the most that a float keeps.
            tint: [tr, tg, tb, (flags + bend) as f32],
            relief: [
                material.relief,
                place.shading as u32 as f32 + if material.fades > 0.0 { 32.0 } else { 0.0 },
                if is_deep(instance, place.shading) {
                    material.clear
                } else {
                    0.0
                },
            ],
        }
    }
}

/// The upper rows of the transform, all that a shadow needs.
pub(super) type Caster = [[f32; 4]; 3];

fn rows_of(m: &[[f32; 4]; 4]) -> Caster {
    std::array::from_fn(|row| std::array::from_fn(|k| m[k][row]))
}

/// Instances with the same mesh and maps, one after the other in the buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Batch {
    pub mesh: MeshId,
    pub maps: Maps,
    /// Its color depends on the way through it.
    pub deep: bool,
    pub first: u32,
    pub count: u32,
}

/// What one picture draws. Kept between pictures to reuse its memory.
#[derive(Default)]
pub(super) struct Plan {
    pub data: Vec<InstanceData>,
    pub solid: Vec<Batch>,
    pub decals: Vec<Batch>,
    /// From far to near.
    pub glass: Vec<Batch>,
    pub selected: Vec<Batch>,
    /// Some glass in the picture bends the light.
    pub bends: bool,
    /// The way through some glass counts.
    pub deep: bool,
    /// One list per tile of the shadow atlas, and what is in them.
    pub casters: [Vec<Batch>; 4],
    pub cast: Vec<Caster>,
    /// Around all meshes.
    pub scene: Bounds,
    /// Around the meshes that throw shadows.
    pub shadow: Bounds,
    /// Something in the picture shows light, and not only data.
    pub lit: bool,
    /// Something in the picture has borders.
    pub borders: bool,
    /// Distance from which on an endless floor fades, or 0.
    pub fades: f32,
    placed: Vec<Placed>,
}

#[derive(Clone, Copy)]
struct Placed {
    index: usize,
    center: Vec3,
    radius: f32,
    distance: f32,
    visible: bool,
    /// Opacity of the wireframe.
    wire: f32,
    /// Smallest side of the box around the mesh, in meters.
    thickness: f32,
    shading: Shading,
}

type Key = (u32, [u32; 3], bool);

/// Later instances lie this share of their distance nearer to the eye than the one before. Without
/// that, faces at the same place would show through each other in patches that change with the view.
const NUDGE: f32 = 3e-5;
const RANKS: usize = 16;

fn mesh_and_maps(instance: &Instance, shading: Shading) -> Key {
    let maps = maps_of(&instance.material).map(|id| id.map_or(0, |id| id.0));
    (instance.mesh.0, maps, is_deep(instance, shading))
}

fn mesh_only(instance: &Instance, _: Shading) -> Key {
    (instance.mesh.0, [0; 3], false)
}

impl Plan {
    /// Finds out where everything is. Instances whose mesh does not exist are left out.
    /// `shading` is for the ones without their own.
    pub fn place(
        &mut self,
        instances: &[Instance],
        meshes: &HashMap<MeshId, Mesh>,
        lens: &Lens,
        shading: Shading,
    ) {
        self.data.clear();
        self.cast.clear();
        self.placed.clear();
        self.scene = Bounds::EMPTY;
        self.shadow = Bounds::EMPTY;
        self.lit = !shows_data(shading);
        self.borders = has_border(shading);
        self.fades = 0.0;
        let frustum = Frustum::new(&lens.view_projection);
        for (index, instance) in instances.iter().enumerate() {
            let Some(mesh) = meshes.get(&instance.mesh) else {
                continue;
            };
            let bounds = mesh.bounds.transformed(&instance.transform);
            let (center, radius) = (bounds.center(), bounds.radius());
            if mesh.index_count == 0 || !radius.is_finite() {
                continue;
            }
            let fades = instance.material.fades;
            if fades > 0.0 {
                self.fades = self.fades.max(fades);
            } else {
                self.scene = self.scene.with(bounds);
            }
            if throws_shadow(instance) {
                self.shadow = self.shadow.with(bounds);
            }
            let shading = instance.material.shading.unwrap_or(shading);
            let visible = frustum.sees(center, radius);
            self.lit |= visible && !shows_data(shading);
            self.borders |= visible && has_border(shading);
            let sides: Vec3 = std::array::from_fn(|k| {
                let column = instance.transform[k];
                let length = dot3(column).sqrt();
                (mesh.bounds.max[k] - mesh.bounds.min[k]) * length
            });
            let edge = mesh.edge * radius / mesh.bounds.radius().max(1e-9);
            self.placed.push(Placed {
                index,
                center,
                radius,
                distance: dot(sub(center, lens.position), lens.forward),
                visible,
                wire: (edge / lens.pixel_size(center) / 14.0).clamp(0.1, 0.7),
                thickness: sides[0].min(sides[1]).min(sides[2]),
                shading,
            });
        }
    }

    pub fn sort(&mut self, instances: &[Instance], selected: &[u32]) {
        self.solid = self.collect(instances, mesh_and_maps, true, |i, p| {
            p.visible && !i.decal && !is_clear(i, p.shading)
        });
        self.decals = self.collect(instances, mesh_and_maps, false, |i, p| p.visible && i.decal);
        self.selected = self.collect(instances, mesh_only, true, |i, p| {
            p.visible && selected.contains(&i.id)
        });
        self.placed
            .sort_by(|a, b| b.distance.total_cmp(&a.distance));
        self.glass = self.collect(instances, mesh_and_maps, false, |i, p| {
            p.visible && !i.decal && is_clear(i, p.shading)
        });
        let mut seen = self.placed.iter().filter(|p| p.visible);
        self.bends = seen.any(|p| bends(&instances[p.index], p.shading));
        self.deep = self.glass.iter().any(|batch| batch.deep);
    }

    /// Everything that throws a shadow of more than half a texel into one tile of the atlas. The
    /// order does not depend on the eye, so that little changes between two pictures.
    pub fn sort_casters(&mut self, instances: &[Instance], tile: usize, lamp: &Lens) {
        let frustum = Frustum::new(&lamp.view_projection);
        let mut order: Vec<(u32, usize)> = (self.placed.iter())
            .filter(|p| {
                frustum.sees(p.center, p.radius)
                    && 4.0 * p.radius > lamp.pixel_size(p.center)
                    && throws_shadow(&instances[p.index])
            })
            .map(|p| (instances[p.index].mesh.0, p.index))
            .collect();
        order.sort_unstable();
        self.casters[tile].clear();
        for group in order.chunk_by(|a, b| a.0 == b.0) {
            self.casters[tile].push(Batch {
                mesh: MeshId(group[0].0),
                maps: Maps::default(),
                deep: false,
                first: self.cast.len() as u32,
                count: group.len() as u32,
            });
            let rows = group.iter().map(|(_, i)| rows_of(&instances[*i].transform));
            self.cast.extend(rows);
        }
    }

    fn collect(
        &mut self,
        instances: &[Instance],
        key: fn(&Instance, Shading) -> Key,
        any_order: bool,
        wanted: impl Fn(&Instance, &Placed) -> bool,
    ) -> Vec<Batch> {
        let mut order: Vec<(&Instance, &Placed)> = self
            .placed
            .iter()
            .map(|p| (&instances[p.index], p))
            .filter(|(instance, p)| wanted(instance, p))
            .collect();
        if any_order {
            order.sort_by_key(|(instance, p)| key(instance, p.shading));
        }
        let mut batches = Vec::new();
        for group in order.chunk_by(|a, b| key(a.0, a.1.shading) == key(b.0, b.1.shading)) {
            batches.push(Batch {
                mesh: group[0].0.mesh,
                maps: maps_of(&group[0].0.material),
                deep: is_deep(group[0].0, group[0].1.shading),
                first: self.data.len() as u32,
                count: group.len() as u32,
            });
            self.data.extend(
                group
                    .iter()
                    .map(|(instance, p)| InstanceData::new(instance, p)),
            );
        }
        batches
    }
}

/// Drawings of glass are not clear, and an X-ray always is.
fn is_clear(instance: &Instance, shading: Shading) -> bool {
    match shading {
        Shading::XRay => true,
        _ if has_paint(shading) => false,
        _ => instance.material.base_color[3] < 0.999,
    }
}

fn has_paint(shading: Shading) -> bool {
    shows_data(shading) || (has_border(shading) && shading != Shading::Toon)
}

fn bends(instance: &Instance, shading: Shading) -> bool {
    shading != Shading::XRay
        && is_clear(instance, shading)
        && !instance.decal
        && instance.material.refraction > 1.005
}

fn is_deep(instance: &Instance, shading: Shading) -> bool {
    bends(instance, shading) && instance.material.clear > 0.0
}

fn dot3(column: [f32; 4]) -> f32 {
    let [x, y, z, _] = column;
    dot([x, y, z], [x, y, z])
}

fn throws_shadow(instance: &Instance) -> bool {
    instance.casts_shadow && !instance.decal && instance.material.base_color[3] >= 0.5
}

/// Box around all balls.
pub(super) fn ball_bounds(balls: &[Particle]) -> Bounds {
    balls.iter().fold(Bounds::EMPTY, |bounds, ball| {
        bounds.with(Bounds {
            min: sub(ball.center, [ball.radius; 3]),
            max: add(ball.center, [ball.radius; 3]),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_box_keeps_its_middle() {
        let bounds = Bounds {
            min: [-1.0, -2.0, -3.0],
            max: [1.0, 2.0, 3.0],
        };
        // A quarter turn around z, and a move along x.
        let m = [
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [5.0, 0.0, 0.0, 1.0],
        ];
        let turned = bounds.transformed(&m);
        assert_eq!(turned.min, [3.0, -1.0, -3.0]);
        assert_eq!(turned.max, [7.0, 1.0, 3.0]);
    }
}
