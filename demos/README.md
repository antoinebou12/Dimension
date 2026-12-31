# demos

Pages that explain the algorithms of this repository, one page per algorithm: the engines **collision**, **physics**, **kinematics** and **geometry**, and the short classics of the crate [**algorithms**](../algorithms/README.md). Every picture runs the real Rust code as WebAssembly, so what you see is what the code does. The boxes on the start page of the website lead to them.

```bash
just wasm-demos    # build, then open http://localhost:3000
just test-demos         # Rust tests
just e2e-demos          # the pages in a browser
```

| Group | Pages in `wasm-demo/` |
|---|---|
| Collision | `sweeps`, `sweep-prune`, `bvh`, `kdop`, `sat`, `gjk` (with EPA), `contacts`, `sdf` |
| Physics | `motors`, `character`, `vehicle`, `ragdoll`, `buoyancy`, `events`, `hair`, `gpu-rigid`, `gpu-fluid`, `playground`, `solvers` (soft step, XPBD, AVBD), `iterations`, `soft` (VBD, XPBD, NeDO), `soft-cutting`, `nedo`, `fluid` |
| Kinematics | `ik`, with one address per method: `ik/#fabrik`, `#fabrik-sqp`, `#ccd`, `#jacobian`, `#halley`, `#hessian`; `ik-compare` with two methods in the address, as in `ik-compare/#ccd,jacobian`; `forward-kinematics`, `workspace`, `manipulability`, `redundancy`, `parallel-robot` |
| Meshes | `smoothing`, `remesh`, `voxels`, `marching-cubes`, `sdf-modeling`, `mesh-generation`, `surface-reconstruction`, `tetrahedra`, `winding`, `csg`, `cutting`, `partial-cutting`, `convex-pieces`, `exact-cutting`, `topology`, `geodesics`, `paths` |
| Classics | One page for each algorithm of the crate `algorithms`. [Its README](../algorithms/README.md#what-is-inside) lists them by topic. |

## How it is built

- `src/` holds only bindings and the scenes of the pages. Everything that is useful without a web page lives in the crate it belongs to: models and measures of meshes in `geometry`, traces of a search and a ray march in `collision`, error measures in `physics`, and random maps, samples and small machines in `algorithms`. There is one file for each kind of page: `broadphase.rs`, `field.rs`, `soft.rs`, `fluid.rs`, `mesh.rs`, `winding.rs`, `surfaces.rs`, `topology.rs` and `stats.rs`. It re-exports the JavaScript classes of the engines.
- `src/topics/` has one file for each topic of the crate `algorithms`. The functions are thin: they check the input and hand flat arrays over. No algorithm lives there.
- `wasm-demo/<name>/index.html` is the text of one page. Each `<div data-demo="name">` loads `js/demos/name.js` when it scrolls into view.
- The look, the dark mode and the bar on top come from `mathlib/demo/wasm-demo/demo.css`, `theme.js` and `nav.js`, like on all demo pages. `style.css` adds what only these pages need.
- A demo exports `mount(root, wasm)` and returns `{ frame(dt), redraw() }`. `js/view.js` draws in 2D and 3D, `js/chart.js` draws charts, and `js/ui.js` has the controls. `js/ground.js` is for functions of two numbers: a map that can be tilted into a landscape. A line at `[x, y, 0]` follows the ground by itself, so a demo draws both with the same code.

There is no bundler and no dependency. The pages expect the folder `mathlib` next to `demos`, as on the website. `node e2e/serve.mjs site 3000` serves it that way straight from the source folders.

## Adding an algorithm

1. Export what the picture needs, as flat arrays: from the engine itself, in `src/` if only the page needs it, or in `src/topics/` for the crate `algorithms`. If a program without a web page could use it too, write it in the engine or in `algorithms`, with a test, and only call it here.
2. Copy a page folder, write the text, and add a module to `js/demos/`.
3. Add a box to `website/index.html`. For its picture, add the page to `e2e/pictures.mjs` and run `just website-pictures`.
4. Add the demo to `e2e/tests/demos.spec.ts`, or to the file of its topic in `e2e/tests/topics/`. `tests/architecture.rs` fails if a page has no box, or if a demo, link or solver is missing.
