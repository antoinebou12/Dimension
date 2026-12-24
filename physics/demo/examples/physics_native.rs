//! Native demo: rigid bodies, jelly and water in a window.
//!
//! Drag to orbit, Ctrl+drag to pan, scroll to zoom. Keys: S, B, C, J, W drop things, R resets.

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    physics_demo::run_native()
}
