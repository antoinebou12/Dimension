# mathlib — Architecture and usage

**mathlib** is a Rust linear algebra crate in the Dimension repo. It provides dense and sparse matrices, vectors, SVD decomposition, and 3D math helpers under the `mathlib` namespace.

The short version is [mathlib/AGENTS.md](../mathlib/AGENTS.md), the map of the whole repository [AGENTS.md](../AGENTS.md). Domain taxonomy: [docs/domains.md](domains.md). Unified WASM website (build/serve, GitHub Pages): [docs/website.md](website.md).

## Domain organization

The codebase is organized by **domain**: linear (solvers, decompositions, simplex), structure (storage, matrix, sparse), vector, ml (clustering, svm, distance), optimisation (argmin, genetic), graph, tree, cg (camera, math3d, quaternion, trig, easing), noise, transforms, colormap, stats, tensor (Cube). Cross-cutting: runtime (cpu, gpu), wasm. Tests, benches, and examples follow the same domains (e.g. `tests/linear/`, `tests/ml/`, `benches/linear/`, `examples/cg/`). See [domains.md](domains.md) for the full table and paths.

## Documentation standards

Public API documentation follows the Rust skill doc-* rules (e.g. doc-all-public, doc-examples-section, doc-errors-section). See [mathlib/AGENTS.md](../mathlib/AGENTS.md#documentation).

## Overview

- **Namespace:** All public API is under the `mathlib` crate (e.g. `mathlib::Matrix`, `mathlib::Vector`).
- **Purpose:** Dense/sparse matrices, vectors, block views (SubMatrix), N-dimensional cubes (Cube), SVD and other decompositions (Cholesky, LU, Schur, QZ), 3D types (Vector3f, Matrix3f, Matrix4f) with inverses and rotation, camera/projection (cg: look-at, perspective, orthographic, MVP), clustering (dbscan, kmeans), distance metrics (euclidean, cosine, manhattan, etc.), PCA, particle swarm optimization (pso), quaternions (Quat4f), dual quaternions (DualQuat4f) for rigid transforms, trig (degrees/radians, sin/cos/atan2), and optional lane/SIMD utilities.

## Architecture

### Storage

- **Column vs row:** `Storage` enum (`Storage::Column`, `Storage::Row`); constants `COLUMN_STORAGE`, `ROW_STORAGE`.
- **Layout:** Column-major: index `(i, j)` → `j * rows + i`; row-major: `i * cols + j`.

### Matrix multiplication and storage

- **Matrix × matrix:** Entry (AB)_{i,j} = row_i(A)·col_j(B). So column j of AB = A × (column j of B); each column of the product is a matrix–vector product.
- **Matrix × vector:** y = A×v is the linear combination of columns of A: y = v_1·(col_1 of A) + v_2·(col_2 of A) + … . Equivalently, y_i = row i of A · v.
- **Wasm / JS:** mathlib and `WasmMatrix` use column-major storage. `fromArray(rows, cols, data)` expects a flat array in column-major order: `[col_0, col_1, …]`, i.e. index (i, j) → `data[j * rows + i]`.

### Fixed vs dynamic size

- **Fixed:** `DenseStorage<T, const N: usize>` with `[T; N]` (when used via matrix types).
- **Dynamic:** `DenseStorageDynamic<T>` with `Vec<T>`; matrix/vector dimensions can be set at runtime (`with_dimensions`, `resize`).

## Main types

| Type | Role |
|------|------|
| `DenseStorage`, `DenseStorageDynamic`, `DenseStorageTrait` | Dense buffer (fixed size array or `Vec`); trait unifies both. |
| `MatrixBase<T>` | Holds storage and dimensions (rows, cols); `with_dimensions_fill` for Zeros/Ones/None. |
| `Matrix<T>` | Column- or row-major matrix; indexing, `transpose`, `set_identity`, `block()` → `SubMatrix`. |
| `Vector<T>` | Column vector (rows×1); `dot`, `norm`, `resize`. |
| `SubMatrix` | Non-owning view into a matrix block `(i, j, rows, cols)`; get/set, `transpose()` → new Matrix, assign, `AddAssign`, `Into<Matrix>`. |
| `SparseMatrixCRS`, `SparseMatrixBase` | CRS sparse format; triplets, `(i,j)` access, sparse × vector, `set_identity`. |
| `Svd` | Holds U, V, sigma (vector); `decompose()`, `u()`, `v()`, `sigma()`. Source: `decomposition`. |
| `SvdEcon` | Economical SVD: U (m×k), V (n×k), sigma (k) with k = min(m, n); `svd_econ(a)`. |
| `Cholesky` | Cholesky factor L (A = L L^T); `Cholesky::new(a)`, `solve(b)`, `chol(a)`. |
| `Lu` | LU with pivoting; `Lu::new(a)`, `lu.solve(b)`. `linear::elimination` returns its steps, tells no answer from many, and has `condition_number`. `linear::chol_steps`, `linear::householder`, `linear::damped` and `decomposition::svd_steps` do the same for the other decompositions. |
| `solve` | Solve Ax = b for general square A; `solve(a, b)`. |
| Simplex | Linear programming (standard form): `simplex_solve(c, A, b)` → `SimplexResult` (solution vector, objective, status); `SimplexError`, `SimplexStatus`. |
| `Schur` | Real Schur A = Q T Q^T; `schur(a)` (API; full impl planned). |
| `Qz` | Generalised Schur (A, B) → (AA, BB, Q, Z); `qz(a, b)` (API; full impl planned). |
| `Vector3f`, `Matrix3f`, `Matrix4f` | Type aliases and raw array API in `math3d`: `matrix4f_inverse`, `matrix4_mul_vector3`, `make_rotation`, `vector3_cross`, `rotation_matrix_to_euler_xyz`; raw `[f32; 9]` / `[f32; 3]` / `[f32; 4]`: `mat3_det`, `mat3_inverse`, `mat3_mul`, `quat_rotate_vec`, `vec3_cross`, `generalized_inverse_mass`, etc. |
| `Cube` | N-dimensional tensor; see `mathlib::cube`. |
| `SparseCube`, `Quadruplet`, `SparseCubeBase` | Sparse 3rd-order tensor in COO format; `from_quadruplets`, `to_dense`, `nnz`. |
| Clustering | `dbscan`, `kmeans`; `DbscanResult`, `KmeansResult`, `NOISE` (noise label). |
| Distance | `euclidean`, `squared_euclidean`, `cosine_similarity`, `cosine_distance`, `manhattan`, `minkowski`, `chebyshev`; row variants `*_rows` (e.g. `euclidean_rows`). |
| Graph (pathfinding) | `Graph`, `Weight`, `dijkstra`, `astar`, `dstar_lite`, `DStarLite`; `DijkstraResult`, `AStarResult`, `DStarLiteResult`. D* Lite repairs its last search after `update_edge` and `move_start`; `with_heuristic` makes it look towards the start. Sequential by default; with `parallel` feature, Dijkstra and A* share the neighbors between threads. Dense adjacency matrix: `Graph::to_adjacency_matrix()` and `Graph::from_adjacency_matrix()` for bidirectional conversion with `Matrix<f64>`. |
| Graph (coloring) | `greedy_vertex_coloring`, `dsatur_coloring`, `is_bipartite`; treats graph as undirected. |
| Graph (tree) | `tree::bfs`, `tree::dfs_preorder`, `tree::dfs_postorder`, `tree::dfs_preorder_forest`, `tree::dfs_postorder_forest`, `BfsResult`; `Tree<T>`, `Node<T>`; BFS/DFS with undirected semantics. `Tree::from_bfs_spanning_tree` builds a tree from a graph. |
| Graph (matrix) | `graph::matrix`: adjacency/Laplacian as sparse matrices. `adjacency_triplets`, `adjacency_crs`, `adjacency_ccs`, `laplacian_triplets`, `laplacian_crs` for [`Graph`]; `tree_adjacency_triplets`, `tree_adjacency_crs` for [`Tree`]. Built CRS/CCS work with existing wgpu SpMV and SIMD when features are enabled. Visualization (data only): use `edges_vec()`, `num_nodes()`, and adjacency triplets for edge list and matrix export. |
| Camera/projection (cg) | `look_at_lh`, `look_at_rh`, `new_perspective`, `new_orthographic`, `model_view_projection`, `transform_point`, `Perspective3`, etc. `frustum` clips polygons to the view, maps between the world and the cube of the projection, and turns a perspective smoothly into an orthographic view (`between_lenses`). |
| `Quat4f` | Quaternion (4D); `from_euler_angles`, `to_euler_angles`, `from_rotation_matrix3`; see `mathlib::quaternion`. |
| `DualQuat4f` | Dual quaternion for rigid transforms (rotation + translation). Eight f32 components (real + dual quaternion). Build with `from_rotation_and_translation`, `from_matrix4`; compose with `*`; `transform_point`, `to_matrix4`, `batch_transform_points` (parallel when feature enabled). WASM: `WasmDualQuat`. See `mathlib::dual_quaternion`. |
| easing | `linear`, `lerp`, `ease_in_sine`, `ease_out_cubic`, `ease_in_out_cubic`, etc., `hermite`, `bspline`; `Quat4f::slerp` for spherical interpolation. Parameter `t` in [0, 1]. |
| curve (3D) | `math::curve::linear_curve`, `bezier_curve`, `hermite_curve`, `bspline_curve`; parameter `t` in [0, 1], return `[f32; 3]`. Used by render for line/curve primitives. |
| RBF interpolation | `rbf_kernel`, `rbf_kernel_eased`, `rbf_kernel_normalized`, `rbf_kernel_batch`; `RbfVariant`, `RbfEasing`. Gaussian kernel from squared distance, optional easing for falloff shape; used by `svm_rbf`. With `simd` feature, batch uses SIMD backend. |
| trig | `sin`, `cos`, `sin_scalar`, `cos_scalar`, `tan`, `atan2`, `degrees`, `radians`, hyperbolic variants. |
| noise | `wave_2d`, `wave_2d_params` (sinusoidal), `perlin_2d` (2D Perlin), `fbm_2d` (fractional Brownian motion over a 2D noise), `HeightMap` (heights as triangles with normals, light and lines of equal height). Steps: `perlin_2d_steps`, `fbm_2d_parts`, `octaves`. |
| Monte Carlo | `estimate_pi`, `integrate_1d`; π by unit circle in [-1,1]², 1D definite integral by uniform sampling. `MonteCarlo` integrates over a box with any number of sides and knows its error, `integrate_grid` is the same with a grid. Deterministic RNG (no extra dependency). |
| colormap | `Rgb`, `Rgba`, `Hsv`; conversions `rgba_to_rgb`, `rgb_to_rgba`, `rgb_to_hsv`, `hsv_to_rgb`, `rgb_to_hex`, `hex_to_rgb`, `rgba_to_hex`, `hex_to_rgba`; palettes `height_to_rgb`, `height_to_rgba` (elevation), `height_to_land` (water to snow); presets `scalar_to_rgb_viridis`, `scalar_to_rgb_magma`, `scalar_to_rgb_inferno`, `scalar_to_rgb_plasma`, `scalar_to_rgb_preset` (t in [0,1]). |
| `Pca`, `pca` | Principal component analysis (source: `decomposition`); see `mathlib::pca`. |
| ICP | Iterative Closest Point (source: `decomposition::icp`): `nearest_neighbor`, `best_fit_rigid`, `icp_run`, `icp_step`, `transform_points3`. Point sets as 3×N matrices (points as columns). |
| `pso`, `PsoResult`, `PsoOptions` | Particle swarm optimization (source: `aargmin`); see `mathlib::pso`. |
| Matrix product | `linear::product::multiply` in the loop orders of `LoopOrder` (by entry, by row, by column, blocked). `*` for matrices uses the blocked order. |
| Memory access | `structure::access`: `walk` (order in which a loop reads memory), `CacheModel` and `product_misses` (how many cache lines are fetched). A model that explains the order, not a prediction of time. |
| Test matrices | `structure::patterns`: `plate` (heat in a plate), `scattered` (random places), as triplets. |
| Root finding | `rootfinding`: `bisection`, `secant`, `newton_1d`, `brent`; `*_steps` reports each step; `brackets` finds pieces with a change of sign. |
| Integration | `quadrature`: `trapezoidal`, `trapezoidal_samples` (measured points), `simpson`, `gauss_legendre`, `adaptive_simpson` (with a tolerance). |
| Derivatives | `differentiation`: `diff_forward`, `diff_backward`, `diff_central`, `diff_richardson`, `diff2_central`, `fitted_slopes` (noisy measurements). |
| Differential equations | `ode`: `euler`, `heun`, `rk4` with a fixed step, `dormand_prince` with a tolerance, `implicit_euler` and `bdf2` for stiff problems. |
| Interpolation | `interpolation`: `linear`, `Spline` (natural cubic; value, slope, integral), `Polynomial`. |
| Summation | `summation`: `naive_sum`, `kahan_sum`, `KahanSum`. `precision`: gaps between neighboring `f32` and `f64` numbers, and examples where they matter. |
| `Formula` | Parses a formula such as `x^2 - 2` and gives its value and its slope; `Formula::parse`, `Formula::parse_with` for several variables. |
| `models` | Small real problems for the numerical methods: `Orbit`, `Shot`, `Pump`, `Cable`, `Sprint`, `Cooling`, `HaresAndLynxes`, `Pendulum`, `Epidemic`. |
| Transforms | FFT, DCT, Haar wavelets, convolution, spectral windows (`hann`, `hamming`, `blackman`). Pure Rust, wasm-compatible. |
| Lane/SIMD | `LaneCount`, `SimdLane`, `as_f64x4_chunks`, `as_f32x4_chunks` (optional; requires `simd` feature). f32/f64 SIMD for dot, add, sub, scalar_mul, squared_diff_sum, matvec_col_major. The registers are in `mathlib::cpu::x4` (`f32x4`, `f64x4`) and need no feature: SSE2, WebAssembly SIMD or plain arrays, with the same results. |
| **GPU (wgpu)** | Feature `gpu`. WGSL compute: matmul (tiled), matvec, dot, norm, add, sub, scale, axpy, abs, sqrt, div, SpMV (CRS/CCS). `init_blocking` (native) / `init_async` (wasm). `try_matmul_f32`, `try_matvec_f32`, `try_dot_f32`, `try_norm_f32`, `try_add_f32`, `try_scale_f32`, `try_axpy_f32`, `try_spmv_f32`. [`AutoExecutor`](crate::executor::AutoExecutor) and [`ExecutorThresholds`](crate::executor::ExecutorThresholds) for CPU/GPU selection by size. See [`mathlib::gpu`](crate::gpu) and `cargo bench --features gpu --bench gpu`. |
| **math3d_raw** | Raw array 3D math for physics and low-level use: `[f32; 9]` row-major matrices, `[f32; 3]` vectors, `[f32; 4]` quaternions. `mat3_det`, `mat3_inverse`, `quat_rotate_vec`, `vec3_cross`, `generalized_inverse_mass`, `generalized_inverse_mass_bilinear`, etc. Used by the Dimension **physics** crate for constraint solves. See [`mathlib::math3d_raw`](crate::math3d_raw). |

`sparse_formats` also has CCS, CDS (diagonals), BCRS (blocks of 2 × 2), JDS (rows sorted by length) and SKS (skyline). Triplets at the same place: CDS, BCRS, JDS and SKS add them up to one entry. CRS and CCS keep both, products add them up, but `get` returns only the first one. CCS SpMV uses GPU when available (via `try_spmv_ccs_f32`).

### Direct vs iterative solvers

[`Cholesky`], [`Lu`], and [`solve`] operate on **dense** matrices only. Converting a sparse A to dense and factoring it can produce dense L and U (fill-in), which is not suitable for large sparse systems. For **large sparse symmetric positive definite** systems, use the iterative conjugate gradient method ([`solve_cg_sparse`](crate::argmin::solve_cg_sparse) for [`SparseMatrixCRS`], or [`solve_cg`](crate::argmin::solve_cg) for dense A), which uses only matrix-vector products and avoids fill-in.

### Prelude

Use `mathlib::prelude::*` for common types and functions: `Matrix`, `Vector`, `Cube`, `Storage`, `solve`, `Cholesky`, `Lu`, `Svd`, `SvdEcon`, `Pca`, `DualQuat4f`, and core 3D types (e.g. `Matrix3f`, `Matrix4f`, `Vector3f`, `make_rotation`, `matrix4f_inverse`, `transform_point`). See rustdoc for the full list.

## Operators

Standard Rust traits are implemented in `mathlib::operators`:

- **Add / Sub:** Matrix–matrix, vector–vector, scalar–matrix, scalar–vector.
- **Mul:** Matrix–matrix, matrix–vector, vector–vector (dot), scalar–matrix, scalar–vector.

Use `use mathlib::*` or import the types and rely on `+`, `-`, `*` with references as needed.

## Usage examples

### Matrix and vector

```rust
use mathlib::{Matrix, Storage, Vector};

let mut a = Matrix::<f64>::with_storage(2, 2, Storage::Column);
a.set_identity();
a.set(0, 1, 3.0);

let v = Vector::from_slice(&[1.0, 2.0]);
let w = &a * &v;
assert_eq!(w.as_slice(), [7.0, 2.0]);
let n = w.norm();

// From a slice: column by column, or row by row with Storage::Row
let b = Matrix::from_vec(&[1.0, 0.0, 3.0, 1.0], 2, 2, Storage::Column);
assert_eq!(b.as_slice(), a.as_slice());
```

### 3D

```rust
use mathlib::{from_euler_angles, matrix4_mul_vector3, matrix4f_inverse, new_translation, vector3};

// Rotate first (angles in radians), then translate
let m = &new_translation(&vector3(1.0, 2.0, 3.0)) * &from_euler_angles(0.1, 0.2, 0.3);

let p = vector3(1.0, 0.0, 0.0);
let moved = matrix4_mul_vector3(&m, &p);

// matrix4f_inverse is for rotation + translation only, without scale
let back = matrix4_mul_vector3(&matrix4f_inverse(&m), &moved);
assert!((&back - &p).norm() < 1e-6);
```

### SVD (see `mathlib::Svd`)

```rust
use mathlib::{Matrix, Storage, Svd};

let a = Matrix::from_vec(&[3.0, 0.0, 0.0, 2.0], 2, 2, Storage::Column);
let mut svd = Svd::new(&a);
svd.decompose();
let (u, sigma, v) = (svd.u(), svd.sigma(), svd.v()); // a = u * diag(sigma) * v^T
assert!((sigma.get(0) - 3.0).abs() < 1e-12);
```

### Clustering (see `mathlib::clustering`)

```rust
use mathlib::{dbscan, kmeans, Matrix, Storage, NOISE};

// Rows are points, columns are coordinates
let points = [
    0.0, 0.0,
    0.0, 1.0,
    1.0, 0.0,
    10.0, 10.0,
    10.0, 11.0,
    11.0, 10.0,
    20.0, 0.0, // far from all others
];
let data = Matrix::from_vec(&points, 7, 2, Storage::Row);

// K-means: every point joins one of the 2 clusters
let result = kmeans(&data, 2, None); // max_iters None = 300
assert_eq!(result.labels(), [0, 0, 0, 1, 1, 1, 1]);
let centers = result.centroids(); // one row per cluster

// DBSCAN: finds the number of clusters itself, and leaves outliers out
let result = dbscan(&data, 1.5, 3); // eps, min_pts
assert_eq!(result.labels(), [0, 0, 0, 1, 1, 1, NOISE]);
```

### Distance (see `mathlib::distance`)

```rust
use mathlib::{cosine_similarity, euclidean, euclidean_rows, Matrix, Storage, Vector};

let a = Vector::from_slice(&[3.0, 0.0, 0.0]);
let b = Vector::from_slice(&[0.0, 4.0, 0.0]);
assert_eq!(euclidean(&a, &b), 5.0);
assert_eq!(cosine_similarity(&a, &b), 0.0);

// Between row i and row j of a matrix
let m = Matrix::from_vec(&[3.0, 0.0, 0.0, 0.0, 4.0, 0.0], 2, 3, Storage::Row);
assert_eq!(euclidean_rows(&m, 0, 1), 5.0);
```

### Graph pathfinding (see `mathlib::graph`)

```rust
use mathlib::{astar, dijkstra, DStarLite, Graph};

// A directed graph with weights: 0 → 1 → 2 is shorter than 0 → 2
let mut g = Graph::new(3);
g.add_edge(0, 1, 1.0);
g.add_edge(1, 2, 2.0);
g.add_edge(0, 2, 5.0);

// Dijkstra: shortest paths from one node to all others
let res = dijkstra(&g, 0);
assert_eq!(res.dist, [0.0, 1.0, 3.0]);
assert_eq!(res.prev, [None, Some(0), Some(1)]);

// A*: shortest path from start to goal. The heuristic must not overestimate; 0 is always safe
let res = astar(&g, 0, 2, |node, goal| 0.0);
assert_eq!((res.path, res.dist), (vec![0, 1, 2], 3.0));

// D* Lite: repair the plan after an edge has changed, instead of searching again
let mut dl = DStarLite::new(&mut g, 0, 2);
assert_eq!(dl.replan().path, [0, 1, 2]);
dl.update_edge(0, 1, 10.0);
assert_eq!(dl.replan().path, [0, 2]);
```

With the `parallel` feature, `dijkstra` and `astar` share the neighbors between threads.

### PSO (see `mathlib::pso`)

```rust
use mathlib::{pso, PsoOptions};

// Minimize sphere: sum of squares
let cost = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
let low = vec![-5.0, -5.0, -5.0];
let high = vec![5.0, 5.0, 5.0];
let result = pso((low, high), 40, cost, 100, Some(PsoOptions::default()));
assert!(result.best_cost < 1e-3);
println!("{:?} after {} iterations", result.best_position, result.iterations);
```

With the `parallel` feature, cost evaluation over particles is parallelized; slice math (add/sub/scalar_mul) uses SIMD when the `simd` feature is enabled.

### Easing (see `mathlib::easing`)

```rust
use mathlib::easing::{bspline, ease_in_out_cubic, hermite, lerp};
use mathlib::{vector3, Quat4f};

// Scalar easing: t in [0, 1], smooth start and end
assert_eq!(ease_in_out_cubic(0.25), 0.0625);

// Linear interpolation between values
assert_eq!(lerp(0.0, 100.0, 0.5), 50.0);

// Hermite: p0, p1, tangent at 0, tangent at 1, t. Zero tangents give a smooth step
assert_eq!(hermite(0.0, 1.0, 0.0, 0.0, 0.25), 0.15625);

// B-spline: 4 control points, t in [0, 1]
let pt = bspline(&[0.0, 1.0, 2.0, 3.0], 0.5);

// Quaternion slerp (spherical interpolation): halfway through a quarter turn
let axis = vector3(0.0, 1.0, 0.0);
let q0 = Quat4f::from_axis_angle(&axis, 0.0);
let q1 = Quat4f::from_axis_angle(&axis, std::f32::consts::FRAC_PI_2);
let q_mid = q0.slerp(&q1, 0.5);
```

Run `cargo run -p mathlib --example easing` for a sample output.

### Genetic (CMA-ES) — see `mathlib::genetic`

```rust,ignore
use mathlib::CmaEsBuilder;

// Minimize sphere: Σ xᵢ²
let sphere = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
let mean = vec![1.0; 6]; // where to start, one value per dimension
let mut opt = CmaEsBuilder::new(6, mean, 0.3).max_generations(150).seed(42).build();
let result = opt.optimize(sphere);
assert!(result.fitness < 1e-3);
println!("{:?} after {} generations", result.solution, result.generations);
```

Requires the `genetic` feature. Run with `cargo run -p mathlib -F genetic --example cmaes`.

### Transforms (see `mathlib::transforms`)

```rust
use mathlib::{apply_window, conv_1d, conv_1d_same, dct2_forward, dct2_inverse, hann};
use mathlib::{dwt_haar_forward, dwt_haar_inverse, fft_forward_real, fft_inverse};

let signal: Vec<f64> = (0..256).map(|i| (i as f64 * 0.1).sin()).collect();

// FFT: the length must be a power of 2. The inverse returns complex numbers
let spectrum = fft_forward_real(&signal)?;
let restored: Vec<f64> = fft_inverse(&spectrum)?.iter().map(|c| c.re).collect();
assert!((restored[10] - signal[10]).abs() < 1e-12);

// DCT-II
let coeffs = dct2_forward(&signal)?;
let restored = dct2_inverse(&coeffs)?;

// Haar wavelets (even length)
let coeffs = dwt_haar_forward(&signal);
let restored = dwt_haar_inverse(&coeffs);

// Convolution; conv_2d does the same for matrices
let kernel = [0.25, 0.5, 0.25];
assert_eq!(conv_1d(&signal, &kernel).len(), 258);
assert_eq!(conv_1d_same(&signal, &kernel).len(), 256);

// Windows reduce leakage before an FFT; also hamming(n), blackman(n) and tukey(n, alpha)
let mut windowed = vec![0.0; 256];
apply_window(&signal, &hann(256), &mut windowed);
let spectrum = fft_forward_real(&windowed)?;
# Ok::<(), mathlib::TransformsError>(())
```

To compress or denoise, transform, drop the small numbers with `keep_largest` or `drop_small_details`, and transform back. `noise_limit` guesses the limit from the finest wavelet details. `fft_trace`, `fourier_arrows`, `winding` and `haar_steps` show the transforms step by step.

All transforms are pure Rust with no external dependencies. Compatible with wasm32. Convolution uses parallel iteration when the `parallel` feature is enabled (native only).

## Logging

The library prints nothing by itself. A program that wants to follow along sets a listener:

```rust
mathlib::events::listen(|event| eprintln!("{event}"));
```

See `mathlib::events` for the levels.

## Features and WASM

- **Native:** Use `parallel`, `simd`, or `full` (parallel + simd) for faster CPU backends. The `parallel` feature uses `mathlib::cpu::threads` and is not available on target `wasm32`.
- **Wasm:** Build with `--features wasm` or `--features "wasm simd"` only. Combining `wasm` with `parallel` will fail at build time (build script error). The `wasm` module is split into submodules (`matrix`, `vector`, `decomposition`, `camera`, `clustering`, `distance`, `svm`, `simplex`, `graph`, `argmin`, `noise`, `transforms`); see `mathlib::wasm`. Exports include: matrices/vectors, SVD, PCA, Cholesky, LU, camera, K-means, DBSCAN, distance, SVM, simplex, graph (Dijkstra, A*, D* Lite, coloring, BFS/DFS), PSO (`psoMinimize` with JS cost callback), line search (`lineSearchBacktracking`), noise (`wave2d`, `wave2dParams`, `perlin2d`, `fbm2dPerlin`), and transforms (FFT, DCT, wavelets, convolution, windows). Optional **GPU** (`--features "wasm gpu"`): WebGPU init for f32 matmul, matvec, dot, norm, add, sub, scale, mul, axpy, abs, sqrt, div, sparse SpMV; exposes `initGpuAsync` and `gpuAvailable` in the demo. See `examples/gpu/gpu_large_matrix.rs`. From repo root: `just build-wasm`, `just check-wasm`, `just test-wasm`, `just build-wasm-simd`. See [docs/wasm.md](wasm.md) and [AGENTS.md](../AGENTS.md) for the full feature table.

### WASM and browser demo

A browser demo in [mathlib/demo/wasm-demo/](../mathlib/demo/wasm-demo/) showcases vectors, matrix multiply (with optional GPU backend when built with `wasm gpu`), K-means, PCA, SVM, distance metrics, Cholesky, SVD, simplex LP, camera matrices, DBSCAN, LU solve, graph pathfinding (Dijkstra, A*, D* Lite), line search, PSO, and noise. The demo is built in CI and deployed to **GitHub Pages** on push to `main`/`master`; enable **Settings → Pages → GitHub Actions** to get a live URL. **Build** (from repo root): `just wasm-build` — builds with wasm-pack and copies `pkg/` into `wasm-demo/pkg/`. For GPU support use `just wasm-build-gpu`. **Serve**: from repo root run `just wasm-serve`, then open http://localhost:3000/mathlib/. For full instructions and Windows copy notes, see [mathlib/demo/wasm-demo/README.md](../mathlib/demo/wasm-demo/README.md) and [wasm.md](wasm.md).

## Performance notes

- **Column-major** is the default; use it for consistency with column-wise operations and benchmarks.
- **Benchmarks** live in `mathlib/benches/` (e.g. matrix–vector product, matrix addition). Run from the crate root: `cd mathlib && cargo bench`. For GPU vs CPU comparison and **threshold guidance** (matmul, matvec, dot, norm, add, scale, mul, axpy, abs, sqrt, div, spmv): `cargo bench --features gpu --bench gpu`; see [mathlib/benches/gpu_bench.rs](../mathlib/benches/gpu_bench.rs) for sizes and how to tune `ExecutorThresholds`. In the wasm demo, small sizes favor CPU; for crossover guidance see [wasm.md](wasm.md) and the gpu bench.
- See Rustdoc (`cargo doc --open` in `mathlib/`) for full API details.
