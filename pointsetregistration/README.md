# pointsetregistration

Point set registration demo: ICP (iterative closest point) state and WASM bindings for aligning two 3D point clouds.

## Build and run

```bash
# From repo root
cd pointsetregistration

# Native
cargo build
cargo test
cargo bench

# Native example
cargo run --example icp_native

# WASM build (from repo root)
just build-pointsetregistration-wasm
just wasm-pointsetregistration   # serve and open demo
```

To run the demo on the **unified website** (`just website-serve`), run `just website-build` first so that `website/pointsetregistration/pkg/` is populated; otherwise the page will show "WASM module not found".

## Examples

- **icp_native** — Run ICP on synthetic point clouds (reference + translated source), print final error and transform. `cargo run -p pointsetregistration --example icp_native`
- **pointsetregistration_wasm** — WASM entry point for the browser demo (set reference/source, step/run, get transform and correspondence lines).

## Layout

- `src/state.rs` — [`IcpDemoState`]: reference/source clouds, transform, correspondence; used on all targets.
- `src/wasm.rs` — WASM-only bindings (global state, JS-callable functions).
- `tests/icp.rs` — Integration tests.
- `benches/pointsetregistration.rs` — Criterion benchmarks (step and run at 100, 1k, 5k points).

ICP algorithms live in **mathlib** (`mathlib::decomposition::icp`); this crate provides the demo state and WASM surface.
