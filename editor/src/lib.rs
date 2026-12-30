//! Interactive standalone scene, physics, model editing, and tetrahedralization studio.
//!
//! The core types ([`scene`], [`import`], [`model_ops`], [`presets`], [`schema`], [`textures`],
//! [`offline_render`], [`png_encode`], [`session`]) compile cleanly on native and WebAssembly targets without a
//! window or GPU. The browser app uses [`wasm`], and the optional desktop window uses [`sdl3_app`]
//! behind the `sdl3` feature.

#![warn(missing_docs)]

pub mod import;
pub mod mcp;
pub mod model_ops;
pub mod offline_render;
pub mod png_encode;
pub mod presets;
pub mod scene;
pub mod schema;
#[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
pub mod sdl3_app;
pub mod session;
pub mod textures;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
pub use mcp::{StudioMcpServer, base64_standard, base64_url_nopad};
pub use model_ops::{
    BUILTIN_MODELS, MeshStats, builtin_model, mesh_stats, smooth_mesh, tet_wireframe_edges,
    tetrahedralize_mesh, transform_mesh, voxel_csg_count, voxel_csg_mesh,
};
pub use offline_render::render_offline_rgba;
pub use png_encode::encode_png_rgba;
pub use presets::{PRESET_NAMES, SAMPLE_OBJ, SAMPLE_STL, SAMPLE_URDF, SAMPLE_USDA, preset_doc};
pub use scene::{
    BodyPhysics, NodeKind, RenderSettings, RobotControl, SceneDoc, SceneJoint, SceneNode,
    SimSettings,
};
pub use schema::{STUDIO_SCHEMA_ID, studio_manifest_json};
pub use session::EditorSession;
pub use textures::{
    PROCEDURAL_TEXTURES, procedural_albedo_rgba, procedural_bump_rgba, sample_procedural_pattern,
};
