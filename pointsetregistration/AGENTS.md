# pointsetregistration

The demo that lays two scans on top of each other. The method itself, ICP, is in `mathlib/src/decomposition/`. Guide: [docs/pointsetregistration.md](../docs/pointsetregistration.md).

`src/state.rs` holds both clouds and the present position, `src/wasm.rs` the bindings, `wasm-demo/` the page.

```bash
just test-pointsetregistration
just wasm-pointsetregistration
```
