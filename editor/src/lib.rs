//! Interactive scene, physics, and rendering editor for Dimension.
//!
//! The core types ([`scene`], [`import`], [`presets`], [`session`]) compile cleanly on native and
//! WebAssembly targets without a window or GPU. The browser UI uses [`wasm`], and the optional
//! desktop window uses [`sdl3_app`] behind the `sdl3` feature.

#![warn(missing_docs)]

pub mod graph_tool;
pub mod import;
pub mod presets;
pub mod scene;
#[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
pub mod sdl3_app;
pub mod session;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use graph_tool::{GraphResult, solve_graph};
pub use import::{ImportReport, import_obj, import_stl, import_urdf, import_usda};
pub use presets::{PRESET_NAMES, SAMPLE_URDF, SAMPLE_USDA, preset_doc};
pub use scene::{
    BodyPhysics, GraphEdge, GraphVertex, NodeKind, RenderSettings, SceneDoc, SceneGraph,
    SceneJoint, SceneNode, SimSettings,
};
pub use session::EditorSession;
