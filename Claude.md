---
description:
alwaysApply: true
---

# Dimension — Project context for Claude and other AI assistants

**Dimension** is the repository for **mathlib**, a Rust linear algebra library, plus **render**, **collision**, **physics**, **geometry**, and other crates. **mathlib** provides dense and sparse matrices, vectors, SVD and other decompositions, 3D math, clustering, distance metrics, PCA, simplex (LP), camera/projection helpers, graph pathfinding (Dijkstra, A*, D* Lite, vertex coloring, tree BFS/DFS), and optional WASM/SIMD/parallel support. **geometry** provides mesh processing: half-edge, voxelization, tetrahedralization, CSG, remeshing, smoothing (see [docs/geometry.md](docs/geometry.md)).

## Layout

| Path | Role |
|------|------|
| `mathlib/src/` | Crate source; public API in `lib.rs`. |
| `mathlib/tests/` | Integration tests. |
| `mathlib/benches/` | Criterion benchmarks. |
| `mathlib/examples/` | Example binaries. |
| `render/src/` | Render crate: platform, scene, backend, engine. |
| `render/examples/` | WASM and native demos. |
| `render/benches/` | SIMD vs scalar matrix prep. |
| `render/tests/` | Native and WASM tests. |
| `algorithms/src/` | Classic algorithms without dependencies, one short file each. |
| `demos/` | The pages that explain them: bindings in `src/`, pages in `wasm-demo/`. |
| `python/` | The Python module `dimension`. |

## Commands (from repo root)

```bash
cd mathlib && cargo build
cd mathlib && cargo test
cd mathlib && cargo doc --open
```

Optional: use [just](https://github.com/casey/just) from the repo root — e.g. `just build`, `just test`, `just bench` (see [justfile](justfile)). For WASM: `just build-wasm`, `just test-wasm` (no `parallel` on `wasm32`).

Algorithms and their pages: `just test-algorithms`, `just test-demos`, `just e2e-demos`. Python module: `just build-python`, `just test-python`.

Render crate: `just build-render`, `just run-render`, `just build-render-wasm`, `just test-render`, `just bench-render`.

## Conventions

- Follow [CONTRIBUTING.md](CONTRIBUTING.md): run `cargo fmt`, `cargo clippy`, and `cargo test` inside `mathlib/` before submitting changes.
- For complex edits, use sequential thinking; refer to [AGENTS.md](AGENTS.md#workflow-for-complex-tasks) workflow.
- A new algorithm needs a page that explains it, see [demos/README.md](demos/README.md#adding-an-algorithm).
- Add or update tests when changing behavior; update docs (e.g. [docs/DOCS.md](docs/DOCS.md) or doc comments) when changing public APIs.
- Solvers and decompositions return `Result`; indexing may panic in debug if out of bounds.

## Tools

- Use the **Rust skill** for Rust and documentation work (style, doc-*, api-*, err-*).
- Use **Context7 MCP** for up-to-date dependency docs (e.g. Rust crates).

## Where to read

| Doc | Use when |
|-----|----------|
| **[docs/DOCS.md](docs/DOCS.md)** | Architecture, main types, operators, usage examples. |
| **[AGENTS.md](AGENTS.md)** | Full module map, features, error types, where to add code (preferred for larger edits). |
| **Rustdoc** | Full API: `cd mathlib && cargo doc --open`. |

## Key files

| File / dir | Role |
|------------|------|
| `mathlib/src/lib.rs` | Crate root; re-exports and `prelude`. |
| `mathlib/src/structure/` | Storage (dense/sparse), `MatrixBase`, `SubMatrix`, sparse formats. |
| `mathlib/src/matrix.rs` | `Matrix<T>`; indexing, transpose, block views. |
| `mathlib/src/vector.rs` | `Vector<T>`; dot, norm, resize. |
| `mathlib/src/operators.rs` | `Add`, `Sub`, `Mul` for matrices and vectors. |
| `mathlib/src/linear/solve.rs` | General linear solve; `Cholesky`, `Lu` in `chol.rs`, `lu.rs`. |
| `mathlib/src/decomposition/` | SVD, `svd_econ`, PCA. |
| `mathlib/src/simplex/` | Linear programming: `simplex_solve`, `SimplexResult`, `SimplexError`. |
| `mathlib/src/wasm/` | WASM bindings (feature `wasm`); matrices, vectors, SVD, camera, etc. |
| `geometry/src/` | Mesh processing: TriMesh, half-edge, voxel, tet, CSG, remesh, smooth. See [docs/geometry.md](docs/geometry.md). |

## Features (summary)

- `default` — no optional deps.
- `parallel` — par-iter with chili backend (not on `wasm32`). Uses heartbeat scheduling for better performance with many short-lived tasks.
- `simd` — SIMD via `wide` (works on wasm); used by distance, operators, PSO.
- `wasm` — WebAssembly build; exposes `mathlib::wasm`.
- `genetic` — CMA-ES (adds `rand`, `rand_distr`).

**geometry** crate: `just build-geometry`, `just test-geometry`, `just run-geometry-demo`. See [docs/geometry.md](docs/geometry.md) and [AGENTS.md](AGENTS.md) for the full feature table and error types.
