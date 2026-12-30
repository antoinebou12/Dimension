//! WASM demo: rigid bodies, jelly and water.
//!
//! Build with: cargo build -p physics-demo --target wasm32-unknown-unknown --example physics_wasm
//! Then use wasm-bindgen-cli to generate pkg and serve wasm-demo/.

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("Build for wasm32: just build-physics-demo-wasm");
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn main_js() -> Result<(), JsValue> {
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
    }));
    physics_demo::run_wasm().map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Return the bodies tree as a newline-separated string for the HTML tree panel. Updated each frame.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn get_bodies_tree() -> String {
    physics_demo::get_bodies_tree()
}

/// Return total momentum magnitude as a string.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn get_total_momentum() -> String {
    physics_demo::get_total_momentum()
}

/// Enable or disable verbose debug logging. Use `?debug=1` in URL to auto-enable.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn set_debug_physics(enabled: bool) {
    physics_demo::set_debug_physics(enabled);
}

/// Return whether debug logging is enabled.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn get_debug_physics() -> bool {
    physics_demo::get_debug_physics()
}

macro_rules! action {
    ($($(#[$doc:meta])* $name:ident => $action:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen]
        pub fn $name() {
            physics_demo::queue(physics_demo::Action::$action);
        }
    )*};
}

action! {
    /// Drops a ball in the next frame.
    spawn_sphere => Sphere,
    /// Drops a box in the next frame.
    spawn_box_body => Box,
    /// Drops a capsule in the next frame.
    spawn_capsule => Capsule,
    /// Drops a soft cube in the next frame.
    spawn_jelly => Jelly,
    /// Drops a block of water in the next frame.
    pour_water => Water,
    /// Starts the scene again. The chosen solvers stay.
    reset_scene => Reset,
}

/// Chooses the rigid-body solver: "soft-step", "xpbd" or "avbd".
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn set_solver(name: &str) -> Result<(), JsValue> {
    let kind = physics::SolverKind::from_name(name)
        .ok_or_else(|| JsError::new(&format!("there is no rigid solver \"{name}\"")))?;
    physics_demo::queue(physics_demo::Action::Solver(kind));
    Ok(())
}

/// Chooses the soft-body solver: "vbd", "xpbd" or "neural".
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn set_soft_solver(name: &str) -> Result<(), JsValue> {
    let kind = physics::SoftSolverKind::from_name(name)
        .ok_or_else(|| JsError::new(&format!("there is no soft solver \"{name}\"")))?;
    physics_demo::queue(physics_demo::Action::SoftSolver(kind));
    Ok(())
}

/// Return current body count (rigid + soft, excluding ground) for HTML display.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn get_body_count() -> u32 {
    physics_demo::get_body_count()
}
