# pointsetregistration — ICP demo crate

**pointsetregistration** provides demo state and WASM bindings for iterative closest point (ICP) alignment of two 3D point clouds. The core algorithm (nearest-neighbor correspondence, SVD-based best-fit rigid, iteration) is in **mathlib** ([`mathlib::decomposition::icp`](../mathlib/src/decomposition/icp.rs)); this crate wraps it in [`IcpDemoState`] for the browser demo and native use.

## Layout

| Path | Role |
|------|------|
| `pointsetregistration/src/state.rs` | [`IcpDemoState`]: reference/source 3×N point clouds, current transform, last correspondence (A/B) for visualization. |
| `pointsetregistration/src/wasm.rs` | WASM-only: global state and `#[wasm_bindgen]` functions (setReferencePoints, setSourcePoints, stepIcp, runIcp, getTransform, etc.). |
| `pointsetregistration/tests/icp.rs` | Integration tests (run, transform, getters). |
| `pointsetregistration/benches/pointsetregistration.rs` | Criterion benches: `icp_step` and `icp_run` at 100, 1k, 5k points. |

## Usage

- **Native**: `cargo run -p pointsetregistration --example icp_native`
- **WASM**: `just build-pointsetregistration-wasm` then `just wasm-pointsetregistration` (see [AGENTS.md](../AGENTS.md)).

## API

- [`IcpDemoState::new()`], [`set_reference`](pointsetregistration::IcpDemoState::set_reference), [`set_source`](pointsetregistration::IcpDemoState::set_source), [`step`](pointsetregistration::IcpDemoState::step), [`run`](pointsetregistration::IcpDemoState::run), [`get_transform`](pointsetregistration::IcpDemoState::get_transform), [`get_transformed_source`](pointsetregistration::IcpDemoState::get_transformed_source), correspondence getters.

Point data is flat `[x,y,z, ...]`; reference and source must have the same number of points.
