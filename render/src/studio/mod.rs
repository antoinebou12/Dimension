//! Renderer of Dimension Studio: physically based light from HDR skies, on WebGPU and WebGL2 with
//! the same shaders.

mod batches;
mod connect;
mod draw;
mod environment;
mod gpu;
mod lens;
pub(crate) mod math;
mod meshes;
mod passes;
mod pipelines;
mod readback;
mod renderer;
mod shaders;
mod shadows;
mod targets;
mod textures;
mod timer;
mod types;
mod uniforms;
mod volumes;

pub use gpu::PICTURE;
pub use lens::Lens;
pub use readback::{Picture, Reading};
pub use renderer::StudioRenderer;
pub use shaders::shader_modules;
pub use types::*;
