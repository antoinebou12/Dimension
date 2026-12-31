//! Renders scenes of Dimension Studio as pictures and animations (`dimension-render`).
//!
//! `dimension-render --help` and `docs/offline-rendering.md` explain it.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    editor::offline::program::main()
}

/// A browser has no processes, but `cargo build --target wasm32-unknown-unknown` builds this too.
#[cfg(target_arch = "wasm32")]
fn main() {}
