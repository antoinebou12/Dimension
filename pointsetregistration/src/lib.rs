//! Point set registration: ICP demo state and WASM bindings for point cloud alignment.
//!
//! This crate provides [IcpDemoState] for iterative closest point (ICP) alignment of two 3D point
//! clouds (reference and source). On `wasm32` it also exposes JavaScript bindings used by the
//! WASM demo (set reference/source, step/run, get transform and correspondence lines).
//!
//! # Examples
//!
//! - **Native**: `cargo run -p pointsetregistration --example icp_native`
//! - **WASM**: build with `just build-pointsetregistration-wasm` and run the demo with
//!   `just wasm-pointsetregistration` (see [AGENTS.md](https://github.com/antoinebou12/Dimension/blob/main/AGENTS.md)).

pub mod state;

pub use state::IcpDemoState;

#[cfg(target_arch = "wasm32")]
mod wasm;
