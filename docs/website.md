# Unified website (WASM demos)

The Dimension **unified website** is a single static site with all WASM demos. The start page (`/`) has one panel per topic (collision, physics, fields and waves, robot arms, meshes, graphs, data structures, networks, machine learning, language, optimization, matrices, equations, numerical methods, statistics, signals, images, rendering, 3D, circuits and machines) and one box per demo. The buttons on top show one topic alone, for example `/#physics`.

Every demo has its own address:

| Address | Demos |
|---|---|
| `/demos/<name>/` | All algorithms with a page of their own, such as `/demos/bvh/` or `/demos/jpeg/` ([demos/README.md](../demos/README.md)) |
| `/learn/<name>/` | The old addresses of the same pages. The build puts a copy of `website/moved.html` at each one, which leads to the new address. `/demos/wind-suction/` leads to `/demos/wind/` in the same way |
| `/mathlib/<page>/#sec-<name>` | Math. A page like `/mathlib/ml/` holds several demos; with a section in the address (`#sec-pca`) it shows only that one (`single.js`) |
| `/render/`, `/render/#allshapes`, `#curves`, `#aabb2d` | 3D scenes |
| `/physics/`, `/kinematics/`, `/geometry/`, `/pointsetregistration/` | One 3D demo each |
| `/editor/` | The scene editor ([editor/README.md](../editor/README.md)) |

Every demo has a bar on top (`mathlib/nav.js`): back to all demos, a menu with the boxes of each topic, a search (or press `/`), the previous and the next demo, and dark colors. It reads all of that from the start page, so there is only one list. Icons are lines in `nav.js`; a topic uses the one with the name of its section.

All pages share the look of `mathlib/demo.css`; the algorithm pages and 3D demos add `demos/style.css`. 3D pages start with `demos/js/view3d.js`, which connects the controls: `<button data-call="spawn_sphere">` calls the WASM function of that name.

## Build

From **repo root**:

| Command | Description |
|---------|-------------|
| `just website-build` | Build all WASM demos and populate `website/` (mathlib with its GPU part, demos, render, kinematics, physics, geometry, pointsetregistration, editor). |
| `just website-build-simd` | Same as website-build, but render and kinematics demos built with SIMD (can improve frame rate). |

Each build populates the `website/` directory with the built demos. No separate copy step is needed.

## Serve (local)

From **repo root**:

```bash
just website-serve
```

This runs a static server (e.g. `npx serve`) from `website/`, typically on **port 3000**. Open <http://localhost:3000/>.

While you edit pages, use `just website-dev` instead. It serves the same addresses straight from the source folders, so a reload shows your change. Only a changed Rust file needs a new build, for example `just build-demos-wasm`.

## Start page

`website/index.html` is written by hand. To add a demo:

1. Give it a page with its own address, or a `<section class="section" id="sec-…">` on a mathlib page. Load `mathlib/theme.js` and `mathlib/nav.js` in its head. Its link "← All demos" leads to `index.html#<topic>`; the bar takes its place.
2. Add a box to its topic in `website/index.html`.
3. Add it to the table in `e2e/pictures.mjs` and run `just website-pictures`, which takes the pictures in `website/pictures/` from the running demos.

`cargo test -p demos --test architecture` fails if a demo has no box, a box has no picture, or a link leads nowhere.

## Docker

From **repo root**:

```bash
just website-docker-build   # Build image (builds WASM inside container)
just website-docker-run    # Run container (http://localhost:8080)
```

Requires Docker. The image builds all WASM in the container and serves the static site with nginx.

## Publishing (GitHub Pages)

The same `website/` tree is deployed to **GitHub Pages** on push to `main`/`master`. Enable **Settings → Pages → Build and deployment → GitHub Actions**. The workflow builds the full site with `just website-build` and uploads the `website/` directory as the Pages artifact. The live site is available at your repository's GitHub Pages URL (e.g. `https://<owner>.github.io/<repo>/`). See [.github/workflows/pages.yml](../.github/workflows/pages.yml).

For **project** Pages (URL contains `/<repo>/`), the site is served under that path. If you need a base path (e.g. `/<repo>/`) for assets and links, the workflow or a post-build step can be extended to set it; the default workflow assumes the artifact is served at the site root.

## Text embeddings

The demo "Similar texts" (`/mathlib/recommendation/`) shows text embeddings reduced to 3D with PCA. The old addresses `/neural/` and `/neural/embedding/` lead there. To make its data again, run the neural example `precompute_demo_embeddings` (precompute feature) and write the output to `mathlib/demo/wasm-demo/recommendation/data.json`. See [neural.md](neural.md).
