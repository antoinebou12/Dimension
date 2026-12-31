# Dimension: where things are

A Rust workspace for mathematics, geometry, physics and pictures, with web pages that explain each algorithm and a 3D editor, Dimension Studio. The code here is its own library: before you add a dependency, look for what is already there.

This page is the map. Each folder has an `AGENTS.md` of its own with its key files, rules and commands. Read that one before you change something in the folder.

## The folders

| Folder | What is in it |
|---|---|
| [algorithms](algorithms/AGENTS.md) | Classic algorithms without any dependency, one short file each: rendering, images, sound, robots, networks and more |
| [mathlib](mathlib/AGENTS.md) | Linear algebra, 3D math, graphs, clustering, noise, SIMD, GPU compute |
| [parse](parse/AGENTS.md) | Reads files: JSON, glTF, OBJ, PLY, STL, images, archives |
| [collision](collision/AGENTS.md) | Shapes, rays, contacts, BVH, distance fields, height fields |
| [geometry](geometry/AGENTS.md) | Meshes: booleans, cuts, remeshing, voxels, texture coordinates, the surface of a liquid |
| [physics](physics/AGENTS.md) | Rigid and soft bodies, liquids, sand and particles in one world |
| [kinematics](kinematics/AGENTS.md) | Joints, robot arms, inverse kinematics |
| [render](render/AGENTS.md) | Pictures with WebGPU and WebGL2, and the renderer of the Studio |
| [exchange](exchange/AGENTS.md) | Writes and reads scenes: glTF, USD, OBJ, STL, PNG, tables of entities |
| [editor](editor/AGENTS.md) | Dimension Studio and its MCP server |
| [demos](demos/AGENTS.md) | The pages that explain the algorithms |
| [website](website/AGENTS.md) | The start page with one box per demo |
| [e2e](e2e/AGENTS.md) | Tests of all pages in a real browser |
| [python](python/AGENTS.md) | The Python module `dimension` |
| [network](network/AGENTS.md) | gRPC, HTTP and WebSocket for shared worlds |
| [neural](neural/AGENTS.md) | Vectors from text, images, point clouds and graphs |
| [pointsetregistration](pointsetregistration/AGENTS.md) | Lays two scans on top of each other (ICP) |
| [docs](docs/AGENTS.md) | Longer texts about the crates |

## Where does it go?

| You want to | Start in |
|---|---|
| Add an algorithm that needs nothing else | `algorithms/src/<topic>/`, then its page: [demos/README.md](demos/README.md#adding-an-algorithm) |
| Add a shape that things can collide with | `collision/src/`, then `physics/src/body.rs` |
| Change how bodies or liquids behave | `physics/src/`, see [its guide](physics/AGENTS.md) |
| Change how the Studio looks | `editor/wasm-demo/` for the page, `render/src/studio/` for the picture |
| Give an object of the Studio a new property | `editor/src/solid/props.rs` for 3D, `editor/src/flat/fields.rs` for 2D. The page and the MCP server show it by themselves. |
| Add a scene to the Studio | `editor/src/solid/scenes.rs` or `editor/src/flat/scenes.rs` |
| Let an AI assistant build scenes | [the MCP server](editor/README.md#mcp-server) |
| Read or write another file format | `parse/src/` for a format, `exchange/src/` for whole scenes |

## Find your way in the code

The first line of every file says what it does. This prints a table of contents that is never out of date:

```bash
git grep -h -m1 '^//! ' physics/src         # without -h: with the file names
```

From a name in JavaScript to its Rust code: `git grep traceBoxQuery demos/src`. Bindings keep the name with `js_name`. The attributes `data-demo` of a page name the modules in `demos/wasm-demo/js/demos/` that it loads.

## Rules for all folders

- **No new libraries.** Write it, or use what is here: `parse::json` for JSON, `mathlib::cpu::x4` for SIMD, `algorithms::statistic::Pcg32` for random numbers.
- **Libraries only use lower ones**: algorithms and mathlib, then parse and collision, then geometry and physics, then render, then editor and demos. A test checks it.
- **Every algorithm gets a page** that shows how it works, and a box on the website.
- **Few tests, but ones that matter**: whole behaviors with a value that comes from theory, not one test per function.
- **Few comments.** They say why, not what.
- **The interface is HTML and JavaScript**, everything behind it is Rust. Prefer icons with a label for screen readers to long texts.
- Functions that can fail return `Result` with a message that names the value and the allowed range.

## Commands

Everything runs from the root of the repository. [`just`](https://github.com/casey/just) is a short way to write it, and `just --list` shows all recipes.

```bash
cargo test -p physics                                    # one crate
cargo test -p demos --test architecture                  # do the parts still fit together? Takes seconds.
cargo clippy -p physics --all-targets --no-deps -- -D warnings
cargo fmt --all -- --check
just website-dev                                         # all pages at http://localhost:3000
just wasm-editor-demo                                    # the Studio
just build-mcp                                           # its MCP server
```

Before a pull request: the tests of the crates that you changed, of `demos`, then clippy and fmt. [.github/workflows/ci.yml](.github/workflows/ci.yml) has all that runs there.

## Skills

[.skill/](.skill/) is the only folder for skills: [dimension-repo](.skill/dimension-repo/SKILL.md) for this repository, with the recipe for scenes through the MCP server, and `rust-skills` for good Rust. The second one is a submodule: `git submodule update --init .skill/rust-skills`.
