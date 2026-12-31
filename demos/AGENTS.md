# demos

The pages that explain the algorithms. How they are built, and the steps for a new one: [README.md](README.md#adding-an-algorithm).

| Path | Role |
|---|---|
| `src/`, `src/topics/` | Bindings only. What is useful without a page belongs into the engine or into `algorithms`. |
| `wasm-demo/<page>/index.html` | The text of a page. `data-demo="name"` loads `js/demos/name.js`. |
| `wasm-demo/js/` | `view.js` draws in 2D and 3D, `chart.js` charts, `ui.js` controls, `ground.js` landscapes |
| `tests/architecture.rs` | Does everything fit together? Boxes, pictures, links, layers, guides. Runs in seconds. |

- The picture runs the real Rust code. Never write the algorithm again in JavaScript.
- A page explains one idea in short sentences: what one sees, how it works, where it comes from.
- Look at every new page in light and dark, and as narrow as a phone.
- Numbers in the text have to be measured.

```bash
just wasm-demos          # build, then http://localhost:3000
just test-demos
just e2e-demos
```
