//! Desktop SDL3 entry point for the Dimension editor.
//!
//! Run with:
//! `cargo run -p editor --example editor_sdl3 --features sdl3`
//! or pass a scene file:
//! `cargo run -p editor --example editor_sdl3 --features sdl3 -- scene.usda`

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let file = std::env::args().nth(1).map(PathBuf::from);
    editor::sdl3_app::run_sdl3_editor(file.as_deref())
}
