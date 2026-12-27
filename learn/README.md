# learn

Pages that explain the algorithms of this repository, one page per algorithm: the engines **collision**, **physics**, **kinematics** and **geometry**, and the short classics of the crate [**algorithms**](../algorithms/README.md). Every picture runs the real Rust code as WebAssembly, so what you see is what the code does. The boxes on the start page of the website lead to them.

```bash
just wasm-learn-demo    # build, then open http://localhost:3000
just test-learn         # Rust tests
just e2e-learn          # the pages in a browser
```

| Group | Pages in `wasm-demo/` |
|---|---|
| Collision | `bvh`, `kdop`, `sat`, `gjk` (with EPA), `contacts`, `sdf` |
| Physics | `playground`, `solvers` (soft step, XPBD, AVBD), `iterations`, `soft` (VBD, XPBD, NeDO), `soft-cutting`, `nedo`, `fluid` |
| Kinematics | `ik`, with one address per method: `ik/#fabrik`, `#fabrik-sqp`, `#ccd`, `#jacobian`, `#halley`, `#hessian` |
| Meshes | `smoothing`, `remesh`, `voxels`, `marching-cubes`, `tetrahedra`, `winding`, `csg`, `cutting`, `partial-cutting`, `exact-cutting`, `topology`, `geodesics` |
| Classics | One page for each algorithm of the crate `algorithms`. [Its README](../algorithms/README.md#what-is-inside) lists them by topic. |

## How it is built

- `src/` holds only what the engines do not offer: traces of a query (`broadphase.rs`), distance fields (`field.rs`), a soft beam and its steps under a microscope (`soft.rs`), water neighbors (`fluid.rs`), a duck and measures of its triangles (`mesh.rs`), winding numbers along rays and through a slice (`winding.rs`), heat and exact cuts on meshes (`surfaces.rs`), shapes with holes (`topology.rs`) and error measures (`stats.rs`). It re-exports the JavaScript classes of the engines.
- `src/topics/` has one file for each topic of the crate `algorithms`. The functions are thin: they check the input and hand flat arrays over. No algorithm lives there.
- `wasm-demo/<name>/index.html` is the text of one page. Each `<div data-demo="name">` loads `js/demos/name.js` when it scrolls into view.
- The look, the dark mode and the bar on top come from `mathlib/demo/wasm-demo/demo.css`, `theme.js` and `nav.js`, like on all demo pages. `style.css` adds what only these pages need.
- A demo exports `mount(root, wasm)` and returns `{ frame(dt), redraw() }`. `js/view.js` draws in 2D and 3D, `js/chart.js` draws charts, and `js/ui.js` has the controls.

There is no bundler and no dependency. The pages expect the folder `mathlib` next to `learn`, as on the website. `node e2e/serve.mjs site 3000` serves it that way straight from the source folders.

## Adding an algorithm

1. Export what the picture needs, as flat arrays: from the engine itself, in `src/` if only the page needs it, or in `src/topics/` for the crate `algorithms`.
2. Copy a page folder, write the text, and add a module to `js/demos/`.
3. Add a box to `website/index.html`. For its picture, add the page to `e2e/pictures.mjs` and run `just website-pictures`.
4. Add the demo to `e2e/tests/learn.spec.ts`, or to the file of its topic in `e2e/tests/topics/`. `tests/architecture.rs` fails if a page has no box, or if a demo, link or solver is missing.
