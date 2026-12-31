<h1 align="center">Dimension</h1>

<p align="center">
  Algorithms for math, physics, graphics, networks, language and more, written in Rust.<br>
  Each one has a live demo that shows how it works.
</p>

<p align="center">
  <a href="https://antoinebou12.github.io/Dimension/"><img alt="Live demos" src="https://img.shields.io/badge/demos-live-0d6efd"></a>
  <a href="https://github.com/antoinebou12/Dimension/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/antoinebou12/Dimension/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/antoinebou12/Dimension/actions/workflows/pages.yml"><img alt="GitHub Pages" src="https://github.com/antoinebou12/Dimension/actions/workflows/pages.yml/badge.svg?branch=main"></a>
  <a href="https://www.rust-lang.org/"><img alt="Rust 1.93 or newer" src="https://img.shields.io/badge/rust-1.93%2B-dea584?logo=rust"></a>
  <a href="docs/wasm.md"><img alt="Runs as WebAssembly" src="https://img.shields.io/badge/runs_as-WebAssembly-654ff0?logo=webassembly&logoColor=white"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-green"></a>
</p>

<p align="center">
  <strong><a href="https://antoinebou12.github.io/Dimension/">Open the demos: antoinebou12.github.io/Dimension</a></strong>
</p>

<p align="center">
  <a href="https://antoinebou12.github.io/Dimension/">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/images/home-dark.webp">
      <img alt="The start page of the website: a search, a button for each topic, and one box per demo" src="docs/images/home-light.webp" width="820">
    </picture>
  </a>
</p>

## Goals

- **Show how algorithms work.** Every core algorithm gets its own page with a short text and a picture you can touch: drag things, go through it step by step, and read the numbers.
- **Show the real thing.** The demos are not animations made for the page. They run the Rust code of this repository, compiled to WebAssembly.
- **Compare methods fairly.** Where there are several ways to solve a problem, they are all here behind one interface: three solvers for rigid bodies, three for soft bodies, and six for robot arms.
- **Build on one base.** Collision, physics, meshes and 3D graphics share one math library, `mathlib`, and use no other math or physics library. The classics in `algorithms` need no library at all.
- **Run anywhere.** The same code runs as a native program, in the browser and from Python.

## What it looks like

Each picture opens its demo. There are more than 200 on the [website](https://antoinebou12.github.io/Dimension/).

<table>
  <tr>
    <td align="center" width="33%"><a href="https://antoinebou12.github.io/Dimension/demos/playground/"><img alt="Crates, a ball and a block of jelly in a pool of water" src="website/pictures/playground.webp"></a><br><strong>Physics playground</strong><br>Water, jelly and crates in one world</td>
    <td align="center" width="33%"><a href="https://antoinebou12.github.io/Dimension/demos/solvers/"><img alt="Three towers with a heavy box on top, one per solver" src="website/pictures/solvers.webp"></a><br><strong>Rigid solvers</strong><br>Soft step, XPBD and AVBD</td>
    <td align="center" width="33%"><a href="https://antoinebou12.github.io/Dimension/demos/soft/"><img alt="Three bending beams, one per solver" src="website/pictures/soft.webp"></a><br><strong>Soft bodies</strong><br>VBD, XPBD and a neural optimizer</td>
  </tr>
  <tr>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/cutting/"><img alt="A duck cut into pieces that lie on the floor" src="website/pictures/cutting.webp"></a><br><strong>Cutting</strong><br>Slice a duck, and the pieces fall</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/csg/"><img alt="A cube with a ball taken out of its corner" src="website/pictures/csg.webp"></a><br><strong>Cut and join</strong><br>Union, intersection, difference</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/tetrahedra/"><img alt="A duck filled with tetrahedra, cut open" src="website/pictures/tetrahedra.webp"></a><br><strong>Tetrahedra</strong><br>Fill a shape with solids</td>
  </tr>
  <tr>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/gjk/"><img alt="Two convex shapes that overlap" src="website/pictures/gjk.webp"></a><br><strong>GJK and EPA</strong><br>Distance and depth</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/bvh/"><img alt="Many small boxes grouped into larger ones" src="website/pictures/bvh.webp"></a><br><strong>Boxes in a tree</strong><br>BVH: skip most of the tests</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/sdf/"><img alt="A box and a ball that melt into one shape" src="website/pictures/sdf.webp"></a><br><strong>Distance fields</strong><br>SDF and sphere tracing</td>
  </tr>
  <tr>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/demos/ik/#fabrik"><img alt="An arm that reaches for a target" src="website/pictures/ik-fabrik.webp"></a><br><strong>Robot arms</strong><br>FABRIK, CCD, Jacobian and more</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/mathlib/graph/#sec-grid-pathfinding"><img alt="A path through a grid with costs" src="website/pictures/graph.webp"></a><br><strong>Path on a grid</strong><br>A* around walls</td>
    <td align="center"><a href="https://antoinebou12.github.io/Dimension/mathlib/ml/#sec-svm"><img alt="A line that separates blue points from orange points" src="website/pictures/ml-svm.webp"></a><br><strong>SVM</strong><br>The widest gap between groups</td>
  </tr>
</table>

A page explains one idea at a time. On the left, a ray counts its way out of a ring to tell whether a point is inside. On the right, six methods move the same arm, and the chart shows how fast each one gets there.

<p align="center">
  <a href="https://antoinebou12.github.io/Dimension/demos/winding/"><img alt="The page about winding numbers, at crossing 1 of 3" src="docs/images/winding.webp" width="49%"></a>
  <a href="https://antoinebou12.github.io/Dimension/demos/ik/#fabrik-sqp"><img alt="The page about inverse kinematics, with a chart of the distance to the target for six methods" src="docs/images/ik.webp" width="49%"></a>
</p>

## What is inside

Each folder is a Rust crate. All of them except `demos` work without the website.

| Crate | What it does | Demos | Guide |
|---|---|---|---|
| **mathlib** | Dense and sparse matrices, LU, Cholesky, QR and SVD, 3D math, graphs, clustering, optimization, FFT, noise | [Matrices](https://antoinebou12.github.io/Dimension/#matrices), [solving](https://antoinebou12.github.io/Dimension/#solving), [graphs](https://antoinebou12.github.io/Dimension/#graphs), [machine learning](https://antoinebou12.github.io/Dimension/#learning), [optimization](https://antoinebou12.github.io/Dimension/#optimization), [numerical](https://antoinebou12.github.io/Dimension/#numerical), [signals](https://antoinebou12.github.io/Dimension/#signals) | [DOCS.md](docs/DOCS.md) |
| **algorithms** | Short classics without dependencies: rendering, JPEG, cloth and fluids, fields and waves, data structures, compression, packets, SHA-256, Raft, a small GPT, circuits | [Rendering](https://antoinebou12.github.io/Dimension/#rendering), [images](https://antoinebou12.github.io/Dimension/#images), [fields](https://antoinebou12.github.io/Dimension/#fields), [data structures](https://antoinebou12.github.io/Dimension/#structures), [networks](https://antoinebou12.github.io/Dimension/#networks), [language](https://antoinebou12.github.io/Dimension/#language), [statistics](https://antoinebou12.github.io/Dimension/#statistic), [circuits](https://antoinebou12.github.io/Dimension/#circuits) | [README](algorithms/README.md) |
| **collision** | Bounding volumes, BVH, ray tests, contacts with SAT and GJK/EPA, distance fields | [Collision](https://antoinebou12.github.io/Dimension/#collision) | [collision.md](docs/collision.md) |
| **physics** | Rigid bodies, soft bodies, water and particles that push each other | [Physics](https://antoinebou12.github.io/Dimension/#physics) | [physics.md](docs/physics.md) |
| **kinematics** | Joints, arms and six methods for inverse kinematics | [Kinematics](https://antoinebou12.github.io/Dimension/#kinematics) | [README](kinematics/README.md) |
| **geometry** | Smoothing, remeshing, voxels, marching cubes, tetrahedra, cutting and joining | [Meshes](https://antoinebou12.github.io/Dimension/#meshes) | [geometry.md](docs/geometry.md) |
| **render** | 2D and 3D graphics with wgpu, native and in the browser | [3D](https://antoinebou12.github.io/Dimension/#scenes) | [render.md](docs/render.md) |
| **pointsetregistration** | Aligns two point clouds with ICP | [ICP](https://antoinebou12.github.io/Dimension/pointsetregistration/) | [pointsetregistration.md](docs/pointsetregistration.md) |
| **parse** | Reads OBJ, glTF, PLY, BVH, JSON, XML, images, archives and more | | [parse.md](docs/parse.md) |
| **neural** | Embeddings for text, images, graphs and point clouds | [Similar texts](https://antoinebou12.github.io/Dimension/mathlib/recommendation/) | [neural.md](docs/neural.md) |
| **network** | gRPC, HTTP and WebSocket for multiplayer | | [network.md](docs/network.md) |
| **python** | The module `dimension`: these algorithms, called from Python | | [README](python/README.md) |
| **demos** | The pages that explain the algorithms | [All demos](https://antoinebou12.github.io/Dimension/) | [README](demos/README.md) |
| **exchange** | Writes and reads whole scenes: glTF, USD, OBJ, STL and tables of entities (ECS) | [ECS](https://antoinebou12.github.io/Dimension/demos/ecs/) | [ecs-format.md](docs/ecs-format.md) |
| **editor** | Dimension Studio: build, simulate, cut, render and export 2D and 3D scenes in the browser | [Studio](https://antoinebou12.github.io/Dimension/editor/) | [studio.md](docs/studio.md) |

## Use it in your project

The crates are at version 0.1 and not on crates.io, and the interface can still change. Point Cargo to this repository, and name the crates you need:

```toml
[dependencies]
mathlib = { git = "https://github.com/antoinebou12/Dimension" }
physics = { git = "https://github.com/antoinebou12/Dimension" }
geometry = { git = "https://github.com/antoinebou12/Dimension" }
```

Cargo keeps the commit it found in `Cargo.lock`, and `cargo update` moves to the newest one. To choose a commit yourself, add `rev = "..."` to each line.

> [!WARNING]
> `cargo add mathlib` gives you a different project that has the same name on crates.io.

Solve a system of equations:

```rust
use mathlib::prelude::*;

// 2x + y = 3 and x + 3y = 5
let a = Matrix::from_vec(&[2.0, 1.0, 1.0, 3.0], 2, 2, Storage::Row);
let b = Vector::from_slice(&[3.0, 5.0]);
let x = solve(&a, &b)?; // [0.8, 1.4]
```

Drop a ball:

```rust
use physics::PhysicsWorld;

let mut world = PhysicsWorld::new();
world.add_ground(0.0);
let ball = world.add_sphere([0.0, 3.0, 0.0], 0.5, 1.0); // position, radius, mass
for _ in 0..300 {
    world.advance(1.0 / 60.0);
}
println!("{:?}", world.state.rigid_bodies[ball].x); // at rest, 0.5 above the ground
```

Drill a hole through a block:

```rust
use geometry::{TriMesh, csg_difference, remesh_isotropic};

let block = TriMesh::cuboid([1.0, 0.5, 1.0]);
let part = csg_difference(&block, &TriMesh::cylinder(0.4, 2.0, 64))?;
let part = remesh_isotropic(&part, 0.1, 6)?; // make the triangles even
```

Compress some text, with nothing but the standard library behind it:

```rust
use algorithms::structures::compression::{huffman, lz77};

let text = "to be or not to be, that is the question. ".repeat(10);
let small = huffman::encode(&lz77::encode(text.as_bytes()));
```

Or use the same code from Python. `just build-python` builds the module, and [its README](python/README.md) says what it can do:

```python
from dimension import language, linear

linear.solve([[2, 1], [1, 3]], [3, 5])   # [0.8, 1.4]
language.edit_distance("kitten", "sitting")   # 3
```

Many crates have optional features such as `simd`, `parallel` (native only), `gpu` and `wasm`. See [mathlib/AGENTS.md](mathlib/AGENTS.md#features).

## Build and run

You need [Rust](https://rustup.rs) 1.93 or newer.

```bash
git clone https://github.com/antoinebou12/Dimension
cd Dimension
cargo test -p mathlib                               # or another crate
cargo run -p physics-demo --example physics_native  # a 3D window
```

To run the website on your computer, you also need [just](https://github.com/casey/just), [Node.js](https://nodejs.org) and the WebAssembly tools:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack wasm-bindgen-cli
just website-build    # all demos
just website-serve    # open http://localhost:3000
```

`just --list` shows all other commands. [docs/website.md](docs/website.md) explains how the website is made and how to add a demo.

## Documentation

- [docs/DOCS.md](docs/DOCS.md): how mathlib is built and how to use it
- [docs/dev-tools.md](docs/dev-tools.md): setup, checks and coverage
- [AGENTS.md](AGENTS.md): the map of the repository. Every folder has one with its key files, rules and commands, for people and for AI assistants.
- [The MCP server](editor/README.md#mcp-server): let an AI assistant build and run scenes in Dimension Studio
- [CHANGELOG.md](CHANGELOG.md): what changed
- Full API: `cargo doc -p mathlib --open`, or the name of another crate

## Contributing

Ideas, bug reports and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md). Please report security problems as described in [SECURITY.md](SECURITY.md), not in a public issue.

## License

[MIT](LICENSE). The weights of the neural optimizer in `physics/assets/tiny-nedo/` come from [tinyNeDO](https://github.com/wrong-nebula/tinyNeDO) and are under Apache-2.0.
