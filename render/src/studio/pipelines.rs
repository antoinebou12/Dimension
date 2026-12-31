//! Pipelines. Those of the scene exist once per number of samples.

use wgpu::{BlendState, ColorWrites, CompareFunction, Face, PrimitiveTopology, TextureFormat};

use super::batches::{Caster, InstanceData};
use super::gpu::{Gpu, DEPTH, HDR, PICTURE};
use super::shaders::Modules;
use super::types::{MeshVertex, OverlayVertex, Particle};

/// Covered part of a pixel, and the part of it that skips the tone map.
pub(super) const COVERAGE: TextureFormat = TextureFormat::Rg8Unorm;
/// Share of the surrounding light that arrives.
pub(super) const OPEN: TextureFormat = TextureFormat::R8Unorm;

const MESH_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Float32x4];
const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4,
    9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4, 13 => Float32x2
];
const BALL_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x4];
const LINE_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x3, 3 => Float32x4];
const FLAT_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];

fn layout_of<T>(
    attributes: &[wgpu::VertexAttribute],
    step_mode: wgpu::VertexStepMode,
    count: usize,
) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: (size_of::<T>() * count) as u64,
        step_mode,
        attributes,
    }
}

pub(super) struct Layouts {
    pub view: wgpu::BindGroupLayout,
    pub scene: wgpu::BindGroupLayout,
    pub maps: wgpu::BindGroupLayout,
    pub overlay: wgpu::BindGroupLayout,
    pub volume: wgpu::BindGroupLayout,
}

impl Layouts {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::{SamplerBindingType, ShaderStages, TextureSampleType, TextureViewDimension};
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let color = TextureSampleType::Float { filterable: true };
        let flat = texture(color, TextureViewDimension::D2);
        let filtering = wgpu::BindingType::Sampler(SamplerBindingType::Filtering);
        let layout = |label, types: &[wgpu::BindingType]| {
            let entries: Vec<_> = types
                .iter()
                .zip(0..)
                .map(|(ty, binding)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: if *ty == uniform {
                        ShaderStages::VERTEX_FRAGMENT
                    } else {
                        ShaderStages::FRAGMENT
                    },
                    ty: *ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        Self {
            view: layout("view", &[uniform]),
            scene: layout(
                "scene",
                &[
                    uniform,
                    uniform,
                    texture(TextureSampleType::Depth, TextureViewDimension::D2),
                    wgpu::BindingType::Sampler(SamplerBindingType::Comparison),
                    texture(color, TextureViewDimension::Cube),
                    flat,
                    flat,
                    filtering,
                    filtering,
                    flat,
                    flat,
                    flat,
                    flat,
                    flat,
                ],
            ),
            maps: layout("maps", &[flat, flat, flat, filtering]),
            overlay: layout("overlay", &[uniform, uniform, flat, filtering]),
            volume: layout(
                "volume",
                &[uniform, texture(color, TextureViewDimension::D3), filtering],
            ),
        }
    }
}

struct Recipe<'a> {
    name: &'a str,
    module: &'a wgpu::ShaderModule,
    vertex: &'a str,
    fragment: Option<&'a str>,
    layout: Option<&'a wgpu::PipelineLayout>,
    buffers: &'a [wgpu::VertexBufferLayout<'a>],
    targets: &'a [(TextureFormat, Option<BlendState>, ColorWrites)],
    /// How a point must compare with the depth so far, and whether it replaces it.
    depth: Option<(CompareFunction, bool)>,
    slope_bias: f32,
    cull: Option<Face>,
    topology: PrimitiveTopology,
    samples: u32,
    soft_edges: bool,
}

impl<'a> Recipe<'a> {
    fn new(name: &'a str, module: &'a wgpu::ShaderModule, vertex: &'a str) -> Self {
        Self {
            name,
            module,
            vertex,
            fragment: None,
            layout: None,
            buffers: &[],
            targets: &[],
            depth: None,
            slope_bias: 0.0,
            cull: None,
            topology: PrimitiveTopology::TriangleList,
            samples: 1,
            soft_edges: false,
        }
    }

    fn build(&self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let targets: Vec<_> = self
            .targets
            .iter()
            .map(|&(format, blend, write_mask)| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask,
                })
            })
            .collect();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.name),
            layout: self.layout,
            vertex: wgpu::VertexState {
                module: self.module,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: self.buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: self.topology,
                cull_mode: self.cull,
                ..Default::default()
            },
            depth_stencil: self.depth.map(|(depth_compare, depth_write_enabled)| {
                wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled,
                    depth_compare,
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 0,
                        slope_scale: self.slope_bias,
                        clamp: 0.0,
                    },
                }
            }),
            multisample: wgpu::MultisampleState {
                count: self.samples,
                mask: !0,
                alpha_to_coverage_enabled: self.soft_edges && self.samples > 1,
            },
            fragment: self.fragment.map(|entry| wgpu::FragmentState {
                module: self.module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// A pass over the whole picture. The layout of its group comes from the shader.
pub(super) fn screen_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    format: TextureFormat,
    blend: Option<BlendState>,
) -> wgpu::RenderPipeline {
    Recipe {
        fragment: Some(entry),
        targets: &[(format, blend, ColorWrites::ALL)],
        ..Recipe::new(entry, module, "vs_screen")
    }
    .build(device)
}

fn layout_with(device: &wgpu::Device, groups: &[&wgpu::BindGroupLayout]) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: groups,
        immediate_size: 0,
    })
}

/// Depth of the lamps, and the normals and distances for occlusion. One sample per pixel.
pub(super) struct ShapePipelines {
    pub shadow_mesh: wgpu::RenderPipeline,
    pub shadow_ball: wgpu::RenderPipeline,
    pub geometry_mesh: wgpu::RenderPipeline,
    pub geometry_ball: wgpu::RenderPipeline,
}

impl ShapePipelines {
    pub fn new(gpu: &Gpu, modules: &Modules, layouts: &Layouts) -> Self {
        let device = &gpu.device;
        let layout = layout_with(device, &[&layouts.view]);
        let mesh = [
            layout_of::<MeshVertex>(&MESH_ATTRIBUTES, wgpu::VertexStepMode::Vertex, 1),
            layout_of::<InstanceData>(&INSTANCE_ATTRIBUTES, wgpu::VertexStepMode::Instance, 1),
        ];
        let ball = [layout_of::<Particle>(
            &BALL_ATTRIBUTES,
            wgpu::VertexStepMode::Instance,
            1,
        )];
        let caster = [
            layout_of::<MeshVertex>(&MESH_ATTRIBUTES[..1], wgpu::VertexStepMode::Vertex, 1),
            layout_of::<Caster>(&INSTANCE_ATTRIBUTES[..3], wgpu::VertexStepMode::Instance, 1),
        ];
        let module = &modules.shape;
        let depth = Some((CompareFunction::GreaterEqual, true));
        let geometry = [(HDR, None, ColorWrites::ALL)];
        Self {
            shadow_mesh: Recipe {
                layout: Some(&layout),
                buffers: &caster,
                depth,
                slope_bias: -1.5,
                ..Recipe::new("shadow of a mesh", module, "vs_shadow")
            }
            .build(device),
            shadow_ball: Recipe {
                fragment: Some("fs_ball_depth"),
                layout: Some(&layout),
                buffers: &ball,
                depth,
                ..Recipe::new("shadow of a ball", module, "vs_ball")
            }
            .build(device),
            geometry_mesh: Recipe {
                fragment: Some("fs_geometry"),
                layout: Some(&layout),
                buffers: &mesh,
                targets: &geometry,
                depth,
                ..Recipe::new("geometry of a mesh", module, "vs_mesh")
            }
            .build(device),
            geometry_ball: Recipe {
                fragment: Some("fs_ball_geometry"),
                layout: Some(&layout),
                buffers: &ball,
                targets: &geometry,
                depth,
                ..Recipe::new("geometry of a ball", module, "vs_ball")
            }
            .build(device),
        }
    }
}

/// Everything that is drawn with several samples per pixel.
pub(super) struct ScenePipelines {
    pub mesh: wgpu::RenderPipeline,
    pub decal: wgpu::RenderPipeline,
    pub glass_back: wgpu::RenderPipeline,
    pub glass_front: wgpu::RenderPipeline,
    pub background: wgpu::RenderPipeline,
    pub mask_whole: wgpu::RenderPipeline,
    pub mask_seen: wgpu::RenderPipeline,
    pub wire: wgpu::RenderPipeline,
    pub grid: wgpu::RenderPipeline,
    pub line: wgpu::RenderPipeline,
    pub line_on_top: wgpu::RenderPipeline,
    pub flat_on_top: wgpu::RenderPipeline,
    pub outline: wgpu::RenderPipeline,
}

impl ScenePipelines {
    pub fn new(gpu: &Gpu, modules: &Modules, layouts: &Layouts, samples: u32) -> Self {
        let device = &gpu.device;
        let mesh = [
            layout_of::<MeshVertex>(&MESH_ATTRIBUTES, wgpu::VertexStepMode::Vertex, 1),
            layout_of::<InstanceData>(&INSTANCE_ATTRIBUTES, wgpu::VertexStepMode::Instance, 1),
        ];
        let line = [layout_of::<OverlayVertex>(
            &LINE_ATTRIBUTES,
            wgpu::VertexStepMode::Instance,
            2,
        )];
        let flat = [layout_of::<OverlayVertex>(
            &FLAT_ATTRIBUTES,
            wgpu::VertexStepMode::Vertex,
            1,
        )];
        let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let solid = [
            (HDR, None, ColorWrites::ALL),
            (COVERAGE, None, ColorWrites::ALL),
        ];
        let clear = [
            (HDR, over, ColorWrites::ALL),
            (COVERAGE, over, ColorWrites::ALL),
        ];
        let near = CompareFunction::GreaterEqual;

        let scene_layout = layout_with(device, &[&layouts.scene]);
        let mesh_layout = layout_with(device, &[&layouts.scene, &layouts.maps]);
        let scene = |name, vertex, fragment| Recipe {
            fragment: Some(fragment),
            layout: Some(&scene_layout),
            targets: &solid,
            depth: Some((near, true)),
            samples,
            ..Recipe::new(name, &modules.scene, vertex)
        };
        let surface = |name| Recipe {
            layout: Some(&mesh_layout),
            buffers: &mesh,
            ..scene(name, "vs_mesh", "fs_mesh")
        };
        let glass = |name, cull| Recipe {
            targets: &clear,
            depth: Some((near, false)),
            cull: Some(cull),
            ..surface(name)
        };

        let shape_layout = layout_with(device, &[&layouts.view]);
        let mask = |name, vertex, compare, channel| {
            Recipe {
                fragment: Some("fs_mask"),
                layout: Some(&shape_layout),
                buffers: &mesh,
                targets: &[(PICTURE, None, channel)],
                depth: Some((compare, false)),
                samples,
                ..Recipe::new(name, &modules.shape, vertex)
            }
            .build(device)
        };

        let drawn_over = [(PICTURE, over, ColorWrites::ALL)];
        let overlay_layout = layout_with(device, &[&layouts.overlay]);
        let overlay = |name, vertex, fragment, buffers, compare| {
            Recipe {
                fragment: Some(fragment),
                layout: Some(&overlay_layout),
                buffers,
                targets: &drawn_over,
                depth: Some((compare, false)),
                samples,
                ..Recipe::new(name, &modules.overlay, vertex)
            }
            .build(device)
        };

        Self {
            mesh: surface("mesh").build(device),
            decal: Recipe {
                targets: &clear,
                depth: Some((near, false)),
                slope_bias: 1.0,
                ..surface("decal")
            }
            .build(device),
            glass_back: glass("glass, back", Face::Front).build(device),
            glass_front: glass("glass, front", Face::Back).build(device),
            background: Recipe {
                depth: Some((near, false)),
                ..scene("background", "vs_screen", "fs_background")
            }
            .build(device),
            mask_whole: mask(
                "whole silhouette",
                "vs_depth",
                CompareFunction::Always,
                ColorWrites::RED,
            ),
            mask_seen: mask("seen silhouette", "vs_wire", near, ColorWrites::GREEN),
            wire: Recipe {
                fragment: Some("fs_wire"),
                layout: Some(&shape_layout),
                buffers: &mesh,
                targets: &drawn_over,
                depth: Some((near, false)),
                topology: PrimitiveTopology::LineList,
                samples,
                ..Recipe::new("wireframe", &modules.shape, "vs_edge")
            }
            .build(device),
            grid: overlay("grid", "vs_grid", "fs_grid", &[], near),
            line: overlay("line", "vs_line", "fs_line", &line, near),
            line_on_top: overlay(
                "line on top",
                "vs_line",
                "fs_line",
                &line,
                CompareFunction::Always,
            ),
            flat_on_top: overlay(
                "flat on top",
                "vs_flat",
                "fs_flat",
                &flat,
                CompareFunction::Always,
            ),
            outline: overlay(
                "outline",
                "vs_screen",
                "fs_outline",
                &[],
                CompareFunction::Always,
            ),
        }
    }
}

/// Balls as pictures. They have a large shader of their own, so scenes without balls do not make it.
pub(super) struct BallPipelines {
    pub solid: wgpu::RenderPipeline,
    pub clear: wgpu::RenderPipeline,
}

impl BallPipelines {
    pub fn new(gpu: &Gpu, modules: &Modules, layouts: &Layouts, samples: u32) -> Self {
        let device = &gpu.device;
        let layout = layout_with(device, &[&layouts.scene]);
        let buffers = [layout_of::<Particle>(
            &BALL_ATTRIBUTES,
            wgpu::VertexStepMode::Instance,
            1,
        )];
        let build = |name, blend, solid| {
            Recipe {
                fragment: Some("fs_ball"),
                layout: Some(&layout),
                buffers: &buffers,
                targets: &[
                    (HDR, blend, ColorWrites::ALL),
                    (COVERAGE, blend, ColorWrites::ALL),
                ],
                depth: Some((CompareFunction::GreaterEqual, solid)),
                samples,
                soft_edges: solid,
                ..Recipe::new(name, &modules.scene, "vs_ball")
            }
            .build(device)
        };
        let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Self {
            solid: build("ball", None, true),
            clear: build("clear ball", over, false),
        }
    }
}

/// The surface of liquids: first maps of it, then light on it.
pub(super) struct FluidPipelines {
    pub front: wgpu::RenderPipeline,
    pub inside: wgpu::RenderPipeline,
    pub across: wgpu::RenderPipeline,
    pub down: wgpu::RenderPipeline,
    pub light: wgpu::RenderPipeline,
    pub samples: u32,
}

impl FluidPipelines {
    pub fn new(gpu: &Gpu, modules: &Modules, layouts: &Layouts, samples: u32) -> Self {
        let device = &gpu.device;
        let buffers = [layout_of::<Particle>(
            &BALL_ATTRIBUTES,
            wgpu::VertexStepMode::Instance,
            1,
        )];
        let ball_layout = layout_with(device, &[&layouts.view]);
        let ball = |name, fragment| Recipe {
            fragment: Some(fragment),
            layout: Some(&ball_layout),
            buffers: &buffers,
            ..Recipe::new(name, &modules.fluid, "vs_ball")
        };
        let sum = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let sum = BlendState {
            color: sum,
            alpha: sum,
        };
        let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let smooth = |entry| screen_pipeline(device, &modules.fluid, entry, HDR, None);
        Self {
            front: Recipe {
                targets: &[(HDR, None, ColorWrites::ALL)],
                depth: Some((CompareFunction::GreaterEqual, true)),
                ..ball("front of a liquid", "fs_fluid_front")
            }
            .build(device),
            inside: Recipe {
                targets: &[(HDR, Some(sum), ColorWrites::ALL)],
                ..ball("inside of a liquid", "fs_fluid_inside")
            }
            .build(device),
            across: smooth("fs_fluid_across"),
            down: smooth("fs_fluid_down"),
            light: Recipe {
                fragment: Some("fs_fluid"),
                layout: Some(&layout_with(device, &[&layouts.scene, &layouts.maps])),
                targets: &[
                    (HDR, over, ColorWrites::ALL),
                    (COVERAGE, over, ColorWrites::ALL),
                ],
                depth: Some((CompareFunction::GreaterEqual, true)),
                samples,
                ..Recipe::new("liquid", &modules.fluid_light, "vs_screen")
            }
            .build(device),
            samples,
        }
    }
}

/// Clouds and fog. The far sides of the box are drawn, so that the eye may be inside of it.
pub(super) fn volume_pipeline(
    gpu: &Gpu,
    modules: &Modules,
    layouts: &Layouts,
    samples: u32,
) -> wgpu::RenderPipeline {
    let over = Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    Recipe {
        fragment: Some("fs_volume"),
        layout: Some(&layout_with(
            &gpu.device,
            &[&layouts.scene, &layouts.volume],
        )),
        targets: &[
            (HDR, over, ColorWrites::ALL),
            (COVERAGE, over, ColorWrites::ALL),
        ],
        depth: Some((CompareFunction::Always, false)),
        cull: Some(Face::Front),
        samples,
        ..Recipe::new("volume", &modules.volume, "vs_volume")
    }
    .build(&gpu.device)
}
