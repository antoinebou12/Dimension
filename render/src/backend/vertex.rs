//! Vertex format for GPU rendering.

use crate::pod;
use wgpu::VertexAttribute;
use wgpu::VertexFormat;
use wgpu::VertexStepMode;

/// Vertex for colored primitives. Position (vec3), UV (vec2), color (vec4).
/// For UI quads, rect_min/rect_max and corner_radius enable rounded-rect rendering; use 0 radius otherwise.
/// A UI quad with a letter has its place in the letter texture as `uv`, and half of the pen's width and
/// the pixels per unit in `rect_min`. Solid UI quads have a negative `uv`.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Vertex {
    /// Position (x, y, z); use z=0 for 2D.
    pub position: [f32; 3],
    /// UV coordinates.
    pub uv: [f32; 2],
    /// RGBA color.
    pub color: [f32; 4],
    /// Quad min corner (for rounded rect); use (0, 0) when not rounding.
    pub rect_min: [f32; 2],
    /// Quad max corner (for rounded rect); use (0, 0) when not rounding.
    pub rect_max: [f32; 2],
    /// Corner radius in pixels (0 = sharp corners).
    pub corner_radius: f32,
}
pod!(Vertex: position, uv, color, rect_min, rect_max, corner_radius);

const VERTEX_OFFSET_0: u64 = 0;
const VERTEX_OFFSET_1: u64 = std::mem::size_of::<[f32; 3]>() as u64;
const VERTEX_OFFSET_2: u64 = VERTEX_OFFSET_1 + std::mem::size_of::<[f32; 2]>() as u64;
const VERTEX_OFFSET_3: u64 = VERTEX_OFFSET_2 + std::mem::size_of::<[f32; 4]>() as u64;
const VERTEX_OFFSET_4: u64 = VERTEX_OFFSET_3 + std::mem::size_of::<[f32; 2]>() as u64;
const VERTEX_OFFSET_5: u64 = VERTEX_OFFSET_4 + std::mem::size_of::<[f32; 2]>() as u64;

static VERTEX_ATTRIBUTES: [VertexAttribute; 6] = [
    VertexAttribute {
        offset: VERTEX_OFFSET_0,
        shader_location: 0,
        format: VertexFormat::Float32x3,
    },
    VertexAttribute {
        offset: VERTEX_OFFSET_1,
        shader_location: 1,
        format: VertexFormat::Float32x2,
    },
    VertexAttribute {
        offset: VERTEX_OFFSET_2,
        shader_location: 2,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: VERTEX_OFFSET_3,
        shader_location: 3,
        format: VertexFormat::Float32x2,
    },
    VertexAttribute {
        offset: VERTEX_OFFSET_4,
        shader_location: 4,
        format: VertexFormat::Float32x2,
    },
    VertexAttribute {
        offset: VERTEX_OFFSET_5,
        shader_location: 5,
        format: VertexFormat::Float32,
    },
];

impl Vertex {
    /// Vertex buffer layout for wgpu.
    #[must_use]
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        }
    }
}
