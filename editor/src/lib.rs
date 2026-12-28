//! Interactive standalone scene, physics, model editing, and tetrahedralization studio.
//!
//! The core types ([`scene`], [`import`], [`model_ops`], [`presets`], [`schema`], [`session`])
//! compile cleanly on native and WebAssembly targets without a window or GPU. The browser app uses
//! [`wasm`], and the optional desktop window uses [`sdl3_app`] behind the `sdl3` feature.

#![warn(missing_docs)]

pub mod import;
pub mod model_ops;
pub mod presets;
pub mod scene;
pub mod schema;
#[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
pub mod sdl3_app;
pub mod session;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
pub use model_ops::{
    BUILTIN_MODELS, MeshStats, builtin_model, mesh_stats, smooth_mesh, tet_wireframe_edges,
    tetrahedralize_mesh, transform_mesh,
};
pub use presets::{PRESET_NAMES, SAMPLE_OBJ, SAMPLE_STL, SAMPLE_URDF, SAMPLE_USDA, preset_doc};
pub use scene::{
    BodyPhysics, NodeKind, RenderSettings, SceneDoc, SceneJoint, SceneNode, SimSettings,
};
pub use schema::{STUDIO_SCHEMA_ID, studio_manifest_json};
pub use session::EditorSession;
