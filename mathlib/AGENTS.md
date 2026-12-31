# mathlib

Linear algebra and mathematics for all other crates. It depends on nothing else here. Usage with examples: [docs/DOCS.md](../docs/DOCS.md).

## Layout

`src/`, `tests/`, `benches/` and `examples/` follow the same domains. [docs/domains.md](../docs/domains.md) has the paths of each.

| Domain | Where in `src/` | What for |
|---|---|---|
| linear | `structure/`, `matrix.rs`, `vector.rs`, `operators.rs`, `linear/`, `decomposition/`, `simplex/` | Dense and sparse matrices, LU, Cholesky, QR, SVD, PCA, ICP, linear programs |
| ml | `clustering/`, `svm/`, `distance/` | K-means, DBSCAN, support vectors, distances |
| optimisation | `argmin/`, `genetic/` | Gradient descent, conjugate gradient, particle swarm, CMA-ES |
| graph, tree | `graph/`, `graph/tree/` | Dijkstra, A*, D* Lite, coloring, trees |
| cg | `math/` | Cameras, 3D matrices, quaternions, easing, radial basis functions |
| noise, transforms, colormap | folders of that name | Perlin noise and height maps, FFT, wavelets, colors |
| numerical | `ode.rs`, `quadrature.rs`, `rootfinding.rs`, `summation.rs`, `stats.rs`, `monte_carlo.rs` | Numerical methods |
| runtime | `cpu/`, `gpu/`, `executor.rs` | SIMD (`cpu::x4`), threads (`cpu::threads`), WebGPU, and the choice between them |

## Know this first

- Matrices are stored column by column: element `(i, j)` is at `j * rows + i`. `Storage::Row` changes it.
- `f64` is the usual number. The 3D types use `f32`, as graphics cards do.
- `solve`, decompositions and the simplex method return `Result` with an error type of their own. Indexing may panic.
- Quaternions are `[w, x, y, z]`, angles are radians.
- The library prints nothing. It logs through the macros of `events`.
- PCA subtracts the mean of each column before the SVD, and `Lu` swaps rows (partial pivoting). `Cholesky` needs a symmetric positive definite matrix.

```rust
use mathlib::{Matrix, Storage, Vector, solve};

let mut a = Matrix::<f64>::with_storage(2, 2, Storage::Column);
a.set(0, 0, 2.0);
a.set(1, 1, 4.0);
let x = solve(&a, &Vector::from_slice(&[2.0, 2.0]))?;
```

## Features

| Feature | Purpose |
|---|---|
| `simd` | Four or eight numbers at once, also in WebAssembly |
| `parallel` | Shares work between the cores. Not on `wasm32`: the build stops with a message. |
| `full` | `simd` and `parallel` |
| `gpu` | WebGPU compute for `f32`: products, sums, sparse products. Falls back to the CPU. |
| `genetic` | CMA-ES |
| `serde` | Some types can be written and read |
| `wasm` | The bindings in `src/wasm/` |

## Documentation

Public items have a doc comment. `# Errors`, `# Panics` and `# Safety` say what can go wrong, examples use `?`, and types are linked with `` [`Matrix`] ``. The skill `rust-skills` has these rules as `doc-*`.

## Commands

```bash
just test            # also: test-parallel, test-simd, test-full
just bench           # Criterion; `cargo bench -- linear` runs one domain
just test-wasm
```
