//! physics-demo — rigid bodies, jelly and water in 3D, in a window (winit) or on a canvas (WASM).
//!
//! **Controls:** drag to orbit, Ctrl+drag to pan, wheel to zoom. Keys: S ball, B box, C capsule,
//! J jelly, W water, R reset, Esc quits the native demo. The buttons also switch the solvers.
//!
//! Native: `cargo run -p physics-demo --example physics_native`.
//! Web: `just wasm-physics-demo`.

mod scene;
mod wasm_debug;

pub use scene::{Action, PhysicsScene, BODIES_TREE_WINDOW_ID, SPAWN_WINDOW_ID};

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(target_arch = "wasm32")]
pub use wasm::{get_bodies_tree, get_body_count, get_total_momentum, queue, run as run_wasm};

/// Turns detailed logging on or off. The web page also does this with `?debug=1`.
pub fn set_debug_physics(enabled: bool) {
    wasm_debug::set_debug_physics(enabled);
}

/// Returns whether detailed logging is on.
#[must_use]
pub fn get_debug_physics() -> bool {
    wasm_debug::get_debug_physics()
}

/// Opens the demo in a window.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_native() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    native::run()
}
