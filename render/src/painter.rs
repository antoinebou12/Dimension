//! Turns a world into a picture: one instance per entity, and overlays for what is on top.

use std::collections::HashMap;

use mathlib::cg::{matrix4f_identity, matrix4f_to_array};
use mathlib::math3d::Matrix4f;

use crate::backend::math_prep::world_matrix;
use crate::backend::{Camera, Projection};
use crate::engine::Ground;
use crate::error::RenderError;
use crate::gizmo::{gizmo_mesh, GizmoMesh, GizmoMode, GIZMO_DEFAULT_SIZE};
use crate::grid::GridCubeDescriptor;
use crate::material::{Maps, Material, MaterialRegistry};
use crate::scene::{EntityId, Primitive, Primitive3D, World};
use crate::shapes::{plate_mesh, shape_mesh};
use crate::slice_plane::SlicePlane;
use crate::studio::math::{add, cross, dot, length, scale, sub, transform, unit_or, Mat4, Vec3};
use crate::studio::{
    self, Eye, Frame, FrameReport, Instance, Lens, Light, MeshId, OverlayVertex, Particle, Shading,
    StudioRenderer, TextureId, ViewSettings, PICTURE,
};
use crate::ui::UiLayer;
use crate::view_mode::ViewMode;

/// Number of everything that is not an entity.
const NOBODY: u32 = u32::MAX;

/// What one picture shows.
pub(crate) struct Stage<'a> {
    pub world: &'a World,
    pub camera: &'a Camera,
    pub materials: &'a MaterialRegistry,
    pub settings: ViewSettings,
    pub lights: &'a [Light],
    pub view_mode: ViewMode,
    pub selected: Option<EntityId>,
    /// Handles around the selected entity.
    pub handles: Option<GizmoMode>,
    pub ground: Option<&'a Ground>,
    pub slice_plane: Option<&'a SlicePlane>,
    pub grid: Option<&'a GridCubeDescriptor>,
    /// Place, linear color and size in pixels.
    pub points: &'a [(Vec3, [f32; 4], f32)],
    pub polylines: &'a [(Vec<Vec3>, [f32; 4])],
}

struct Shape {
    mesh: MeshId,
    /// Each corner once, to show the corners.
    corners: Vec<Vec3>,
    used: bool,
}

/// Uploaded meshes and textures, and the lists of the last picture to use their memory again.
#[derive(Default)]
pub(crate) struct Painter {
    shapes: HashMap<Primitive, Shape>,
    /// By the address of the function that makes them.
    maps: HashMap<usize, [TextureId; 3]>,
    plate: Option<(f32, MeshId)>,
    instances: Vec<Instance>,
    particles: Vec<Particle>,
    lines: Vec<OverlayVertex>,
    triangles: Vec<OverlayVertex>,
}

impl Painter {
    pub fn paint(
        &mut self,
        renderer: &mut StudioRenderer,
        stage: &Stage<'_>,
        ui: Option<&mut UiLayer>,
    ) -> Result<FrameReport, RenderError> {
        self.instances.clear();
        self.particles.clear();
        self.lines.clear();
        self.triangles.clear();
        let [width, height] = [stage.camera.width, stage.camera.height];
        let eye = eye_of(stage.camera);
        let lens = Lens::new(&eye, width, height);

        self.add_entities(renderer, stage, &lens);
        self.add_overlays(renderer, stage, &lens);

        let mut settings = stage.settings;
        match stage.view_mode {
            ViewMode::Solid | ViewMode::VertexPoints => {}
            ViewMode::Wireframe => settings.wireframe = true,
            ViewMode::ColorMap => settings.shading = Shading::Depth,
            ViewMode::Normals => settings.shading = Shading::Normals,
            ViewMode::Phong => settings.shading = Shading::Phong,
        }
        let selected = stage.selected.map(number);
        let frame = Frame {
            eye,
            settings,
            instances: &self.instances,
            lights: stage.lights,
            particles: &self.particles,
            fluid: &[],
            volumes: &[],
            lines: &self.lines,
            lines_on_top: &[],
            triangles_on_top: &self.triangles,
            selected: selected.as_slice(),
        };
        let report = match ui {
            None => renderer.draw(&frame),
            Some(ui) => {
                ui.prepare_render(renderer.device(), renderer.queue());
                renderer.draw_under(&frame, |encoder, picture| cover(encoder, picture, ui))
            }
        };
        // Curves that move are new shapes in each picture.
        self.shapes.retain(|shape, entry| {
            let keep = entry.used || !shape.is_line_list();
            if !keep {
                renderer.remove_mesh(entry.mesh);
            }
            entry.used = false;
            keep
        });
        report
    }

    fn add_entities(&mut self, renderer: &mut StudioRenderer, stage: &Stage<'_>, lens: &Lens) {
        let world = stage.world;
        let tree = world.tree();
        let mut matrices: Vec<Matrix4f> = vec![matrix4f_identity(); tree.num_nodes()];
        for id in world.entities_dfs() {
            let parent = world.parent(id).map(|parent| matrices[parent.0].clone());
            let matrix = world_matrix(tree, id.0, &parent.unwrap_or_else(matrix4f_identity));
            matrices[id.0] = matrix;
            let Some(node) = world.get(id).filter(|node| node.active) else {
                continue;
            };
            let Some(primitive) = node.primitive else {
                continue;
            };
            let columns = columns(&matrices[id.0]);
            let shape = shape(&mut self.shapes, renderer, &primitive);
            let mesh = shape.mesh;
            if stage.view_mode == ViewMode::VertexPoints {
                self.particles.extend(shape.corners.iter().map(|corner| {
                    let center = place(&columns, *corner);
                    Particle {
                        center,
                        radius: 2.0 * lens.pixel_size(center),
                        color: node.color,
                    }
                }));
                continue;
            }
            let named = node.material.as_ref();
            let material = named.and_then(|name| stage.materials.get(name));
            let mut material = self.surface(renderer, material.copied(), node.color);
            let drawing = matches!(primitive, Primitive::TwoD(_)) || primitive.is_line_list();
            if drawing && named.is_none() {
                // Drawings have the same color from all sides.
                let [r, g, b, _] = material.base_color;
                material.emissive = [r, g, b];
                material.base_color = [0.0, 0.0, 0.0, material.base_color[3]];
                material.roughness = 1.0;
                material.clearcoat = 0.0;
            }
            self.instances.push(Instance {
                casts_shadow: material.base_color[3] > 0.5,
                id: number(id),
                mesh,
                transform: columns,
                material,
                tint: [0.8; 3],
                decal: false,
            });
        }
        if let Some((id, mode)) = stage.selected.zip(stage.handles) {
            if let Some(matrix) = matrices.get(id.0) {
                add_handles(&mut self.triangles, mode, &columns(matrix), lens);
            }
        }
    }

    fn add_overlays(&mut self, renderer: &mut StudioRenderer, stage: &Stage<'_>, lens: &Lens) {
        let nobody = |mesh, transform, material| Instance {
            id: NOBODY,
            mesh,
            transform,
            material,
            tint: [0.5; 3],
            casts_shadow: false,
            decal: false,
        };
        if let Some(ground) = stage.ground {
            let mesh = match self.plate {
                Some((radius, mesh)) if radius == ground.radius => mesh,
                old => {
                    if let Some((_, mesh)) = old {
                        renderer.remove_mesh(mesh);
                    }
                    renderer.add_mesh(&plate_mesh(ground.radius))
                }
            };
            self.plate = Some((ground.radius, mesh));
            let material = stage.materials.get(&ground.material).copied();
            let material = self.surface(renderer, material, ground.color);
            let at = shifted([0.0, ground.height, 0.0], 1.0);
            self.instances.push(nobody(mesh, at, material));
        }
        if let Some(plane) = stage.slice_plane {
            let quad = Primitive::ThreeD(Primitive3D::Quad);
            let mesh = shape(&mut self.shapes, renderer, &quad).mesh;
            let [r, g, b] = plane.color;
            let checkerboard = stage.materials.get("Checkerboard").copied();
            let mut material = self.surface(renderer, checkerboard, [r, g, b, plane.transparency]);
            let size = 10.0 * plane.length_scale;
            material.uv_scale = [2.0; 2];
            let mut at = columns(&plane.object_matrix);
            for axis in &mut at[..2] {
                *axis = axis.map(|v| v * size);
            }
            self.instances.push(nobody(mesh, at, material));
        }
        if let Some(grid) = stage.grid {
            let cube = Primitive::ThreeD(Primitive3D::Cube);
            let mesh = shape(&mut self.shapes, renderer, &cube).mesh;
            let size = grid.spacing.map(|v| v * grid.cube_size_factor);
            for center in grid.centers() {
                let mut at = shifted(center, 1.0);
                for (k, column) in at[..3].iter_mut().enumerate() {
                    column[k] = size[k];
                }
                let share = |k: usize| center[k] / (grid.spacing[k] * grid.resolution[k] as f32);
                let color = [share(0), share(1), share(2), 1.0];
                let material = self.surface(renderer, None, color);
                self.instances.push(nobody(mesh, at, material));
            }
        }
        self.particles
            .extend(stage.points.iter().map(|&(center, color, size)| Particle {
                center,
                radius: 0.5 * size * lens.pixel_size(center),
                color,
            }));
        for (points, color) in stage.polylines {
            let color = to_srgb(*color);
            self.lines.extend(points.windows(2).flat_map(|ends| {
                [ends[0], ends[1]].map(|position| OverlayVertex { position, color })
            }));
        }
    }

    fn surface(
        &mut self,
        renderer: &mut StudioRenderer,
        material: Option<Material>,
        color: [f32; 4],
    ) -> studio::Material {
        let material = material.unwrap_or_default();
        let maps = material.maps.map(|make| {
            let maps = self.maps.entry(make as usize);
            *maps.or_insert_with(|| upload(renderer, &make()))
        });
        let [r, g, b, alpha] = color;
        let [r, g, b] = if material.tinted { [r, g, b] } else { [1.0; 3] };
        studio::Material {
            base_color: [r, g, b, alpha * material.opacity],
            metallic: material.metallic,
            roughness: material.roughness,
            clearcoat: material.clearcoat,
            base_map: maps.map(|m| m[0]),
            normal_map: maps.map(|m| m[1]),
            orm_map: maps.map(|m| m[2]),
            relief: material.relief,
            ..studio::Material::default()
        }
    }
}

fn number(id: EntityId) -> u32 {
    id.0 as u32
}

fn shape<'a>(
    shapes: &'a mut HashMap<Primitive, Shape>,
    renderer: &mut StudioRenderer,
    primitive: &Primitive,
) -> &'a Shape {
    let shape = shapes.entry(*primitive).or_insert_with(|| {
        let mesh = shape_mesh(primitive);
        let mut corners: Vec<Vec3> = mesh.vertices.iter().map(|v| v.position).collect();
        corners.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        corners.dedup();
        Shape {
            mesh: renderer.add_mesh(&mesh),
            corners,
            used: true,
        }
    });
    shape.used = true;
    shape
}

fn upload(renderer: &mut StudioRenderer, maps: &Maps) -> [TextureId; 3] {
    [
        (&maps.color, true),
        (&maps.normal, false),
        (&maps.orm, false),
    ]
    .map(|(pixels, srgb)| renderer.add_texture(maps.size, maps.size, pixels, srgb))
}

/// The unused UI helper paints over the finished picture.
fn cover(encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView, ui: &UiLayer) {
    debug_assert_eq!(PICTURE, wgpu::TextureFormat::Rgba8Unorm);
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ui"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: picture,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    ui.encode_into_pass(&mut pass);
}

fn eye_of(camera: &Camera) -> Eye {
    let (yaw_sine, yaw_cosine) = camera.orbit_yaw.sin_cos();
    let (sine, cosine) = camera.orbit_pitch.sin_cos();
    let back = [cosine * yaw_sine, sine, cosine * yaw_cosine];
    let (height, orthographic, near, far) = match camera.projection {
        Projection::Perspective { fov_y_rad } => (fov_y_rad, false, 0.1, 100.0),
        // The shorter side shows two units.
        Projection::Orthographic => {
            let height = 2.0 * (camera.height / camera.width.max(1.0)).max(1.0);
            (height, true, camera.near, camera.far)
        }
    };
    Eye {
        position: add(camera.orbit_target, scale(back, camera.orbit_distance)),
        target: camera.orbit_target,
        up: [0.0, 1.0, 0.0],
        height,
        orthographic,
        near,
        far,
    }
}

fn columns(matrix: &Matrix4f) -> Mat4 {
    let all = matrix4f_to_array(matrix);
    std::array::from_fn(|column| std::array::from_fn(|row| all[4 * column + row]))
}

fn shifted([x, y, z]: Vec3, size: f32) -> Mat4 {
    [
        [size, 0.0, 0.0, 0.0],
        [0.0, size, 0.0, 0.0],
        [0.0, 0.0, size, 0.0],
        [x, y, z, 1.0],
    ]
}

fn place(matrix: &Mat4, [x, y, z]: Vec3) -> Vec3 {
    let [x, y, z, _] = transform(matrix, [x, y, z, 1.0]);
    [x, y, z]
}

fn to_srgb([r, g, b, a]: [f32; 4]) -> [f32; 4] {
    let [r, g, b] = [r, g, b].map(|v| v.max(0.0).powf(1.0 / 2.2));
    [r, g, b, a]
}

/// Handles without light would look flat, so sides that face away get darker. The far half of a
/// ring is faint.
fn add_handles(triangles: &mut Vec<OverlayVertex>, mode: GizmoMode, matrix: &Mat4, lens: &Lens) {
    let GizmoMesh { vertices, indices } = gizmo_mesh(mode, GIZMO_DEFAULT_SIZE);
    let middle = place(matrix, [0.0; 3]);
    let to_eye = lens.eye_direction(middle);
    let size = length(sub(place(matrix, [GIZMO_DEFAULT_SIZE, 0.0, 0.0]), middle));
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
            let corner = &vertices[i as usize];
            (place(matrix, corner.position), corner.color)
        });
        let normal = unit_or(cross(sub(b.0, a.0), sub(c.0, a.0)), to_eye);
        let facing = dot(normal, to_eye).abs();
        for (position, [r, g, b, _]) in [a, b, c] {
            let depth = dot(sub(position, middle), to_eye) / size.max(1e-6);
            let behind = mode == GizmoMode::Rotate && depth < -0.05;
            let light = 0.55 + 0.45 * facing;
            let color = [r, g, b].map(|v| light * (0.2 + 0.75 * v));
            triangles.push(OverlayVertex {
                position,
                color: [
                    color[0],
                    color[1],
                    color[2],
                    if behind { 0.2 } else { 0.95 },
                ],
            });
        }
    }
}
