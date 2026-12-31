//! Sorts instances into lists that take few draw calls.

use std::collections::HashMap;

use crate::pod;

use super::lens::Lens;
use super::math::{add, cross, dot, sub, Bounds, Frustum, Vec3};
use super::meshes::Mesh;
use super::textures::{maps_of, Maps};
use super::types::{Instance, MeshId, Particle};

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
    relief: [f32; 2],
}
pod!(InstanceData: rows, base, surface, emissive, uv_scale, tint, relief);

impl InstanceData {
    fn new(instance: &Instance, place: &Placed) -> Self {
        let m = &instance.transform;
        let material = &instance.material;
        let column = |i: usize| -> Vec3 { [m[i][0], m[i][1], m[i][2]] };
        let mirrored = dot(cross(column(0), column(1)), column(2)) < 0.0;
        let flags = u32::from(mirrored) + 2 * u32::from(instance.decal);
        let bend = if bends(instance) {
            let index = (100.0 * (material.refraction - 1.0)).clamp(0.0, 255.0) as u32;
            let millimeters = (1000.0 * place.thickness).clamp(0.0, 16383.0) as u32;
            4 * index + 1024 * millimeters
        } else {
            0
        };
        let [er, eg, eb] = material.emissive;
        let [tr, tg, tb] = instance.tint;
        Self {
            rows: std::array::from_fn(|row| std::array::from_fn(|k| m[k][row])),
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
                if is_deep(instance) {
                    material.clear
                } else {
                    0.0
                },
            ],
        }
    }
}

/// Instances with the same mesh and maps, one after the other in the buffer.
#[derive(Clone, Copy, Debug)]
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
    /// One list per tile of the shadow atlas.
    pub casters: [Vec<Batch>; 4],
    /// Around all meshes.
    pub scene: Bounds,
    /// Around the meshes that throw shadows.
    pub shadow: Bounds,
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
}

type Key = (u32, [u32; 3], bool);

/// Later instances lie this share of their distance nearer to the eye than the one before. Without
/// that, faces at the same place would show through each other in patches that change with the view.
const NUDGE: f32 = 3e-5;
const RANKS: usize = 16;

fn mesh_and_maps(instance: &Instance) -> Key {
    let maps = maps_of(&instance.material).map(|id| id.map_or(0, |id| id.0));
    (instance.mesh.0, maps, is_deep(instance))
}

fn mesh_only(instance: &Instance) -> Key {
    (instance.mesh.0, [0; 3], false)
}

impl Plan {
    /// Finds out where everything is. Instances whose mesh does not exist are left out.
    pub fn place(&mut self, instances: &[Instance], meshes: &HashMap<MeshId, Mesh>, lens: &Lens) {
        self.data.clear();
        self.placed.clear();
        self.scene = Bounds::EMPTY;
        self.shadow = Bounds::EMPTY;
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
            self.scene = self.scene.with(bounds);
            if throws_shadow(instance) {
                self.shadow = self.shadow.with(bounds);
            }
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
                visible: frustum.sees(center, radius),
                wire: (edge / lens.pixel_size(center) / 14.0).clamp(0.1, 0.7),
                thickness: sides[0].min(sides[1]).min(sides[2]),
            });
        }
    }

    pub fn sort(&mut self, instances: &[Instance], selected: &[u32]) {
        self.solid = self.collect(instances, mesh_and_maps, true, |i, p| {
            p.visible && !i.decal && !is_clear(i)
        });
        self.decals = self.collect(instances, mesh_and_maps, false, |i, p| p.visible && i.decal);
        self.selected = self.collect(instances, mesh_only, true, |i, p| {
            p.visible && selected.contains(&i.id)
        });
        self.placed
            .sort_by(|a, b| b.distance.total_cmp(&a.distance));
        self.glass = self.collect(instances, mesh_and_maps, false, |i, p| {
            p.visible && !i.decal && is_clear(i)
        });
        let seen = self.placed.iter().filter(|p| p.visible);
        self.bends = seen.map(|p| &instances[p.index]).any(bends);
        self.deep = self.glass.iter().any(|batch| batch.deep);
    }

    /// Everything that throws a shadow into one tile of the atlas.
    pub fn sort_casters(&mut self, instances: &[Instance], tile: usize, lamp: &Frustum) {
        self.casters[tile] = self.collect(instances, mesh_only, true, |i, p| {
            throws_shadow(i) && lamp.sees(p.center, p.radius)
        });
    }

    fn collect(
        &mut self,
        instances: &[Instance],
        key: fn(&Instance) -> Key,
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
            order.sort_by_key(|(instance, _)| key(instance));
        }
        let mut batches = Vec::new();
        for group in order.chunk_by(|a, b| key(a.0) == key(b.0)) {
            batches.push(Batch {
                mesh: group[0].0.mesh,
                maps: maps_of(&group[0].0.material),
                deep: is_deep(group[0].0),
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

fn is_clear(instance: &Instance) -> bool {
    instance.material.base_color[3] < 0.999
}

fn bends(instance: &Instance) -> bool {
    is_clear(instance) && !instance.decal && instance.material.refraction > 1.005
}

fn is_deep(instance: &Instance) -> bool {
    bends(instance) && instance.material.clear > 0.0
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
