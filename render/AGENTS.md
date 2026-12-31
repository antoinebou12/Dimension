# render

Pictures on the graphics card, with WebGPU and WebGL2 through `wgpu`. Guide: [docs/render.md](../docs/render.md).

There are two parts:

| Part | What it is |
|---|---|
| `src/studio/`, `shaders/studio/` | The renderer: light from a 360° photo, shadows, relief textures, glass, water. Dimension Studio uses it directly. |
| `src/engine.rs`, `src/scene/`, `src/painter.rs` | A small engine around it with a tree of entities, a camera and keys, for the 3D demos |

- One WGSL source serves both backends. For WebGL2 that means: no compute shaders, at most 16 vertex attributes, and no texture filter or `switch` inside the loop over the lights.
- Depth is reversed: 1 is near, 0 is far. That is what keeps far surfaces from flickering.
- `types.rs` is the contract: what a frame, a light and a material are. `batches.rs` decides what is drawn together, `passes.rs` in which order.
- The path tracer is not here. It runs on the processor, in `algorithms/src/rendering/mesh_tracing/`.

```bash
just test-render         # tests/studio.rs draws with the graphics card of your computer
cargo run -p render --example picture -- solids venice picture.png
just run-render          # a window
```

GitHub runs none of these tests, since its computers have no graphics card. Run them yourself after a change.
