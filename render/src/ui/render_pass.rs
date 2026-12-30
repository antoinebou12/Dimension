//! UI render pass: pipeline with alpha blending and screen-space ortho.
//!
//! Panels, controls and letters are quads in one mesh. The letters come from a texture with the
//! distances to the path of a pen, see [`algorithms::rendering::lettering`].

use std::ops::Range;

use crate::backend::bytes::cast_slice;
use crate::backend::{ShaderConfig, Vertex};
use crate::error::RenderError;
use crate::ui::layout::Rect;
use crate::ui::mesh::Mesh;
use crate::ui::{Theme, Window};
use algorithms::rendering::lettering::Atlas;
use mathlib::cg::matrix4f_to_array;
use mathlib::math3d::Matrix4f;
use wgpu::util::DeviceExt;

/// Pixels of the letter texture for one unit of the letters.
const LETTER_DETAIL: f64 = 5.0;

/// Screen-space orthographic matrix: pixel (0,0) top-left, (width, height) bottom-right -> NDC.
fn ui_ortho_matrix(width: f32, height: f32) -> Matrix4f {
    mathlib::cg::new_orthographic(0.0, width, height, 0.0, -1.0, 1.0)
}

/// UI pipeline and buffers; builds mesh from windows + theme and draws with alpha blend.
/// Vertex/index buffers are reused when the mesh fits; new buffers are created only when the mesh grows.
pub struct UiRenderPass {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,
    index_count: u32,
    /// Capacity of the current vertex buffer (vertex count); 0 when no buffer.
    vertex_capacity: u32,
    /// Capacity of the current index buffer (index count); 0 when no buffer.
    index_capacity: u32,
    /// Places of the letters in the texture.
    letters: Atlas,
    /// Areas on the screen with their part of the mesh (set each frame in update_mesh).
    parts: Vec<(Rect, Range<u32>)>,
    /// Viewport size; a scissor must not reach outside.
    viewport_width: u32,
    viewport_height: u32,
}

impl UiRenderPass {
    /// Create the UI pipeline and buffers. Call `resize` and `update_mesh` before first draw.
    ///
    /// # Errors
    /// Returns error if pipeline creation fails.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: f32,
        height: f32,
        shader_config: Option<&ShaderConfig>,
    ) -> Result<Self, RenderError> {
        let shader = if shader_config.and_then(|c| c.ui_wgsl.as_ref()).is_some() {
            let wgsl = shader_config.unwrap().ui_wgsl();
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ui_shader"),
                source: wgpu::ShaderSource::Wgsl(wgsl.into()),
            })
        } else {
            device.create_shader_module(wgpu::include_wgsl!("../../shaders/ui.wgsl"))
        };

        let ortho = ui_ortho_matrix(width, height);
        let ortho_arr = matrix4f_to_array(&ortho);

        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI uniform buffer"),
            contents: cast_slice(&ortho_arr),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let letters = Atlas::new(LETTER_DETAIL);
        let letter_texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("UI letters"),
                size: wgpu::Extent3d {
                    width: letters.columns as u32,
                    height: letters.rows as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &letters.distances,
        );
        let letter_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("UI letter sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("UI bind group layout"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let resources = [
            uniform_buffer.as_entire_binding(),
            wgpu::BindingResource::TextureView(&letter_texture.create_view(&Default::default())),
            wgpu::BindingResource::Sampler(&letter_sampler),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("UI bind group"),
            layout: &layout,
            entries: &entries,
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("UI pipeline layout"),
            bind_group_layouts: &[&layout],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("UI pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Ok(Self {
            pipeline,
            uniform_buffer,
            bind_group,
            vertex_buffer: None,
            index_buffer: None,
            index_count: 0,
            vertex_capacity: 0,
            index_capacity: 0,
            letters,
            parts: Vec::new(),
            viewport_width: width as u32,
            viewport_height: height as u32,
        })
    }

    /// Update ortho matrix for new viewport size.
    pub fn resize(&mut self, queue: &wgpu::Queue, width: f32, height: f32) {
        self.viewport_width = width as u32;
        self.viewport_height = height as u32;
        let ortho = ui_ortho_matrix(width, height);
        let ortho_arr = matrix4f_to_array(&ortho);
        queue.write_buffer(&self.uniform_buffer, 0, cast_slice(&ortho_arr));
    }

    /// Upload UI mesh from windows and theme; call before draw.
    /// Reuses existing vertex/index buffers when the new mesh fits; creates new buffers only when the mesh grows.
    pub fn update_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        windows: &[Window],
        theme: &Theme,
        viewport_width: f32,
    ) {
        let mesh = Mesh::new(windows, theme, &self.letters, viewport_width);
        let vertex_count = mesh.vertices.len() as u32;
        self.index_count = mesh.indices.len() as u32;
        self.parts = mesh.parts;

        if self.index_count == 0 {
            self.vertex_buffer = None;
            self.index_buffer = None;
            self.vertex_capacity = 0;
            self.index_capacity = 0;
        } else {
            let fits =
                vertex_count <= self.vertex_capacity && self.index_count <= self.index_capacity;

            if fits {
                if let (Some(ref vb), Some(ref ib)) = (&self.vertex_buffer, &self.index_buffer) {
                    queue.write_buffer(vb, 0, cast_slice(&mesh.vertices));
                    queue.write_buffer(ib, 0, cast_slice(&mesh.indices));
                }
            } else {
                self.vertex_buffer = Some(device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("UI vertex buffer"),
                        contents: cast_slice(&mesh.vertices),
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    },
                ));
                self.index_buffer = Some(device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("UI index buffer"),
                        contents: cast_slice(&mesh.indices),
                        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                    },
                ));
                self.vertex_capacity = vertex_count;
                self.index_capacity = self.index_count;
            }
        }
    }

    /// Encode UI draw into the given render pass. Call after `update_mesh` in the same frame.
    pub fn draw<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        let (Some(vertices), Some(indices)) = (&self.vertex_buffer, &self.index_buffer) else {
            return;
        };
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.set_vertex_buffer(0, vertices.slice(..));
        render_pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        for (area, part) in &self.parts {
            // Negative numbers become 0.
            let [left, top] = [area.x as u32, area.y as u32];
            let right = (area.right().ceil() as u32).min(self.viewport_width);
            let bottom = (area.bottom().ceil() as u32).min(self.viewport_height);
            if left < right && top < bottom {
                render_pass.set_scissor_rect(left, top, right - left, bottom - top);
                render_pass.draw_indexed(part.clone(), 0, 0..1);
            }
        }
        render_pass.set_scissor_rect(0, 0, self.viewport_width, self.viewport_height);
    }
}
