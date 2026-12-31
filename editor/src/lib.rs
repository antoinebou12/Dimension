//! Dimension Studio: build 2D and 3D scenes, simulate them, look at them and take them out as files.
//!
//! [`Studio`] is the whole program without a page. It takes [`command`]s, so menus, undo, tests and
//! the MCP server all do the same things. See `docs/studio.md`.

pub mod clock;
pub mod command;
pub mod desk;
pub mod export;
pub mod flat;
pub mod mcp;
pub mod offline;
pub mod outline;
pub mod scenarios;
pub mod screen;
pub mod solid;
pub mod space;
pub mod studio;
pub mod texture;
pub mod timeline;
pub mod viewport;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

pub use mcp::McpServer;
pub use studio::Studio;
