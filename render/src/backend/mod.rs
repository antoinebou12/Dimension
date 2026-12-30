//! Camera, shapes without normals, and world matrices.

pub mod bytes;
mod camera;
pub mod math_prep;
mod mesh;
mod vertex;

pub use camera::{Camera, Camera3d, Projection};
pub use mesh::primitive_mesh;
pub use vertex::Vertex;
