//! Browser WebAssembly demo bindings for the interactive pages under `demos/wasm-demo`.
//!
//! For reusable pure-Rust implementations without WebAssembly or browser dependencies, use the
//! `algorithms` crate directly (plus `collision`, `physics`, `kinematics`, and `geometry`).
//! This crate re-exports the JavaScript classes of [`collision`], [`physics`], [`kinematics`] and
//! [`geometry`], binds the functions of [`algorithms`] by topic, and adds what only a visualizer
//! needs: the order in which a query visits a tree, slices through a distance field, or a
//! soft-body step that runs one iteration at a time.
//! Everything calls the real library code, so a page cannot show something the library does not do.
//!
//! Build it with `just build-demos-wasm`; the pages are in `demos/wasm-demo`.

pub mod breaking;
pub mod broadphase;
pub mod field;
pub mod fluid;
pub mod mesh;
pub mod paths;
pub mod soft;
pub mod stats;
pub mod surfaces;
pub mod terrain;
pub mod topics;
pub mod topology;
pub mod winding;

pub use collision::wasm::{Bvh, Dop, Shape};
pub use geometry::wasm::{MeshCut, Tetrahedra, Voxels, WasmRemesher, WasmTriMesh};
pub use kinematics::wasm::{WasmArmature, WasmFollower};
pub use physics::wasm::PhysicsWorld;

use wasm_bindgen::JsError;

/// Reads a vector from JavaScript.
fn vector(what: &str, v: &[f32]) -> Result<[f32; 3], JsError> {
    match <[f32; 3]>::try_from(v) {
        Ok(v) if v.iter().all(|c| c.is_finite()) => Ok(v),
        _ => Err(JsError::new(&format!(
            "{what} must be an array of three finite numbers, got {v:?}"
        ))),
    }
}
