# Changelog

All notable changes to mathlib will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Dimension Studio

- The Studio is new. Its picture comes from a renderer in Rust that runs on WebGPU and on WebGL2, and the page can switch between them. 2D and 3D are two spaces with solvers, documents and scenes of their own.
- Rigid and soft bodies can be cut partly or completely, in both spaces.
- Bodies can break when something hits them hard enough, and the pieces collide with everything.
- Drawing in 2D (key E): by hand, by points, curves with handles, boxes and ellipses. Any outline becomes a body, also with holes, and its points can be moved later.
- Steel, wood, ice, rubber, glass, stone, foam and paper in 2D set how a body moves, breaks and looks, for many bodies at once. Five new 2D scenes show them.
- Paths: curves that are drawn by clicks or by hand. Bodies, groups, lights and cameras follow them with an even speed.
- Robots: cars and robots that drive along paths or explore, with LiDAR and depth cameras to mount on them or on a robot arm, and SLAM that draws a map from what they measure. A small map shows it next to the true way.
- The live picture has shadows from the strongest lamp of the sky, and glass that bends what is behind it.
- The skies are new: air that scatters light, clouds that the sun lights, a sun, a moon and stars, a studio and a hall. The background gets sharp within some seconds.
- An object can have another shading than the scene. New shadings: Gooch, hatching, watercolor, halftone, X-ray and blueprint, and pixel art for the whole picture.
- Scenarios have a list of their own next to the demo scenes, in the menu, in the search and in the start window. Ten are new, five in 3D and five in 2D, and a test checks what each one shows.
- Clouds and fog as objects, more primitives and noises, letters as solids, and decals that lie on several objects.
- Liquids have a surface that bends and colors the light, instead of balls. There are eight kinds, from water to lava, and debug views for speed, crowding, thickness and heat.
- Terrain: seven kinds of land, a brush, and heights from a picture. Bodies and liquids collide with it.
- The path tracer can draw the viewport itself (key 7), and one choice sets its quality. Up to eight workers share the picture, and a new view starts at once.
- A timeline records the simulation, replays it, and goes on from any moment.
- A physics panel stays open next to the running simulation: solvers, gravity, steps, contacts, three levels of quality, and what the debug view shows. Every setting acts at the next step.
- The page goes back to where you came from, and the scene of each space is there again at the next visit.
- The recording has a switch and a limit of memory. Hiding, locking or renaming something leaves it alone.
- A live picture of what the camera sees, flying through the scene, groups, and a window with all shortcuts at `editor/#shortcuts`.
- The program `dimension-render` renders scenes and recordings on all cores: PNG, HDR, OpenEXR and animated PNG, with depth, normals, colors and object numbers. It goes on where it stopped. See [docs/offline-rendering.md](docs/offline-rendering.md).
- The path tracer has photon mapping for light behind glass, blur of moving bodies, glass that gets darker with its thickness, shadows of point lamps, and it can stop early where the picture is good enough.
- Export of the scene with its recording as glTF, USD or tables of entities. Import of glTF, USD, URDF, OBJ, STL and HDR skies.
- **BREAKING**: the MCP server has 16 new tools in place of the 19 old ones. It speaks four revisions of the protocol, up to 2026-07-28, and keeps several scenes open. See [docs/studio.md](docs/studio.md#mcp-server).
- **BREAKING**: scene files have the version 3. Files of the version 2 still open.
- **BREAKING**: the desktop window with SDL3 (`editor_sdl3`) is gone.
- `editor` and `exchange` need no outside library for their data any more. `parse::json` reads and writes JSON, with `#[derive(ToJson, FromJson)]` from the new crate `parse/derive`.
- `physics::fluid` solves thick and non-Newtonian liquids, with heat. `collision::HeightField` is a new shape. Both have a page that explains them.
- The folder `.skill` holds the only skills, and each folder has an `AGENTS.md` that says where things are.
- New crate `exchange`, new modules `physics::flat` (2D rigid bodies), `geometry::{uv, decal, path, shatter}`, `algorithms::rendering::{sky, mesh_tracing, tone}` and `algorithms::mechanics::micro_wear`, each with a page that explains it.
- `physics` solves ball joints, hinges and welds together as one sparse system, `RigidBilateralSolver::Direct`. It is the default now, so a heavy ball does not stretch a light chain. `Pgs` is the earlier way, and the Studio has the choice in its world settings.
- Ropes and chains of the 2D space can have friction between their parts, so that they do not rattle.

### Fixed

- `physics`: a hanging sheet gained energy and flew apart, in the scene of the water after 21 s. The two sides of a sheet are solved together now.
- Sheets have an air drag, so they swing out and come to rest, and glide when they fall flat. Any soft object can have one.
- `physics`: a body that a step cannot compute goes back to where it was, instead of stopping the whole scene. The debug tab of the Studio names it.
- `collision`: `Manifold` keeps the points that overlap before those that only come near. Solids with many corners, such as the pieces of something broken, rocked and sank on the floor for ever.
- `algorithms`: `RigidBody::advance` keeps the energy of a body that turns fast, and overlapping parts in `fracture::crash` move apart without getting faster. Shards come to rest now.
- `physics`: a body that water or a load pressed against a wall or the floor seemed to move, although it was held, and so it never fell asleep. Contacts and joints now answer once more after the last push of the particles.
- `physics`: a body without mass that moves went through bodies that were asleep. It now wakes and pushes them.
- `mathlib` did not compile with the feature `serde`, because `Vector` could not be saved. It is a list of numbers now.
- `SparseMatrixBCRS`, `SparseMatrixJDS` and `SparseMatrixSKS` lost all entries and gave zeros. `SparseMatrixCDS` counted zeros as entries, kept only the last of several triplets at the same place, and gave wrong results or panicked for matrices that are not square. `SparseMatrixCDS::set` now adds a missing diagonal instead of dropping the number.
- `simplex_solve` found the largest value of the objective, although it promises the smallest. Programs that worked around this by turning the signs of `c` around must turn them back.
- `simplex_solve` returned a point with negative numbers for programs without a solution. It now returns `SimplexError::Infeasible`. Rows with their own slack variable start with it, so a program with several best corners can return another one of them.
- `lbfgsb` tested its steps outside of the box and moved them back afterwards, so it could stop at a wrong place when a bound was active. It now searches along the path inside of the box.
- `Perspective3::inverse_matrix` used an inverse that only fits rigid matrices, so `unproject_point` and `screen_to_view_ray` were wrong.
- `CsgCut` and `csg_union`, `csg_intersection`, `csg_difference` could return a mesh with a hole if faces almost lay in one plane. They now try another direction, and return an error if none gives a closed mesh.
- `render`: the panels had no text, because the font file held a web page with an error message. Measuring the time of the graphics card crashed after a few frames, and the features `sdl3` and `material` did not compile together.
- `render`: the studio renderer stopped when the number of points grew to exactly the size of their buffer.
- With the feature `simd`, adding, subtracting and scaling lists checked every single index, and was slower than the plain loop. It is now up to 3 times as fast.
- `svm` and `svm_rbf` stopped before the best solution, and could put points on the wrong side that a line separates easily. The check of the class -1 was wrong. Both now share one solver, and a test proves its results with the duality gap. If the training stops at `max_iters`, the bias now belongs to the last weights.
- `gpu`: the product of two matrices on the graphics card was wrong if the result was not square. Whole blocks of rows or columns stayed 0.
- `gpu`: `init_blocking` and `init_async` returned `false` if another thread had started the card at the same moment, although it was ready.
- `gpu`: starting the card from several threads at the same moment could hang forever. Now one thread starts it, and the others wait.
- `DStarLite` searched the whole graph again after each change. It now repairs the last search, as the algorithm is meant to do. After `update_edge`, `Graph::in_neighbors` still had the old weight, and now has the new one. If several ways are equally short, it can return another one of them.
- `greedy_vertex_coloring` and `is_bipartite` only followed edges in their direction, so two nodes with an edge between them could get the same color. They now look both ways, as `dsatur_coloring` does.

### Changed

- Water and soft bodies take about half the time, and the solids of a break less than half: neighbors in water come from a grid and every pair is used once, the tree of soft contacts follows the bodies and is seldom built again, and both solvers use `mathlib::cpu::x4`. Forces in soft bodies are the same to the last bit.
- `collision::Polyhedron::cut` splits a solid by a plane without building a new hull, and contacts between polyhedra find the closest point without GJK.
- `mathlib::cpu::x4` no longer needs the feature `simd`. It also divides, takes roots, and has cross products.
- **BREAKING**: `mathlib` and `parse` need no outside library for their algorithms any more. `parse` reads all its formats with its own code, and `mathlib` has its own SIMD, threads, random numbers and messages:
  - `mathlib::events::listen` replaces a `tracing` subscriber
  - `sample_standard_normal` takes a `monte_carlo::XorShift64`, and seeded runs of CMA-ES give other numbers than before
  - `parse::vrm::VrmData` holds `JsonValue` instead of `serde_json::Value`
  - `parse` returns an error for lossless JPEG, and for ZIP files that are packed with anything else than deflate
- **BREAKING**: `render` has its own text, saving and screenshots, and no longer uses `wgpu_text`, `ab_glyph`, `serde`, `bincode`, `bytemuck` and `image`:
  - The feature `serde` is gone. `world_to_bytes` and `world_from_bytes` are always there and read and write the same bytes as before, and `world_to_bytes` cannot fail any more
  - `Engine::snap_image` returns a `parse::image::ImageData`, which has `to_png`
- **BREAKING**: `render` draws with the new `render::studio::StudioRenderer`: light and reflections from a 360° photo behind the scene, shadows, metal, glass and clear coat, stones with depth, dark corners, glow, exposure and tone curves
  - `Engine::set_sky`, `set_place`, `settings`, `lights` and `ground` replace `scene_lighting`
  - `Material` describes a surface instead of matcaps. The features `material` and `screenshot` are gone, and `load_static_material` and `load_blendable_material` with them
  - `Engine::headless` and `snap_image` replace `Framebuffer`, `render_frame_to` and `read_pixels_async`. `GpuRenderer`, `ShaderConfig` and `poll_device` are gone
  - `Engine::draw_polyline` takes no width. `GizmoMesh` has only one kind of triangles
- The demos of `render`, `physics`, `kinematics` and `geometry` have no panels inside of the picture any more. The web pages have bars with icons in HTML, and the windows have keys
  - **BREAKING**: `render` has `press_key`, `add_shape` and `FrameClock` instead of `build_scene_panel`, `build_material_panel`, `build_stats_panel`, `apply_scene_action` and `SceneAction`
- **BREAKING**: `physics::CutVertex` has `parts`, up to four old vertices with their shares, instead of `ends` and `share`, because the end of a partial cut can lie inside of a tetrahedron.

#### Parallel Execution Backend
- The feature `parallel` needs no library any more. The own module `mathlib::cpu::threads` shares work between the cores with `map`, `for_each`, `sum` and `join`, and `collision` and `kinematics` use it too
  - `map`, `for_each` and `sum` start alone and ask other threads for help only after 20 microseconds, so small inputs no longer pay for threads
  - A panic in one part reaches the caller, and calls inside of calls cannot block each other
  - `sum` rounds the same way on every computer
  - Used by graph algorithms (Dijkstra, A*, BFS, DFS), clustering (K-means, DBSCAN), optimization (PSO, CMA-ES), covariance, convolution, dual quaternions, the collision tree and batches of inverse kinematics
  - Still not available on `wasm32`, which has no threads

### Added

#### Bigger worlds in `collision` and `physics`
- `collision::shape_cast` and `sweep`: how far a shape can move, also while it turns, before it touches something. `sweep_steps` returns each safe jump
- `collision::TriangleMesh`, `Cylinder` and `TaperedCapsule`, and `patch_contact` for the contact of any two convex shapes
- `physics::Joint`: one joint for welds, hinges, sliders, balls, cones, shoulders, wheels, paths and springs, with limits, bumpers, motors, servos, friction and strength. Also ropes, pulleys, gears and racks
- `physics::Group`: bodies of several shapes. Groups that choose who collides, and sensors
- `PhysicsWorld::events`, and rays, casts, sweeps and overlaps with a `Filter`, also for soft bodies
- `physics::Character` and `BodyCharacter`, `Vehicle` (cars, tanks, motorcycles), `Ragdoll` with `SkeletonMap`, and `Water` that carries bodies
- `physics::Hair`: strands that keep their stiffness and length exactly, share their speed through a grid, and lead thousands of drawn hairs
- `physics::gpu`: rigid bodies and water for a graphics card, as shaders and plans without a graphics library
- `algorithms::mechanics::sweep_prune`: pairs that may touch, from sorted ends of intervals
- `algorithms::simulation::balloon`: gas in a skin of rubber, and two balloons with a tube
- Pages for sweeps, sweep and prune, motors, characters, vehicles, ragdolls, buoyancy, events, hair, a balloon, and rigid bodies and water on the graphics card

#### Algorithms from scratch

- New simulations of burning wood in 2D and 3D, wildfire, lightning and clouds with rain. Each has an interactive page.
- Compare covector transport with ordinary smoke advection and try three elastic sculpting brushes.
- New crate `algorithms` without any dependency: rendering and shaders, images, shapes, sound, mechanics, simulation (springs, cloth, ropes, rods, shells, metal, joints, skinning, fluids, snow and sand), fields, statistics, optimization, robots, learning from reward, slopes of programs, clustering, data structures, graphs, language, networks, distributed systems and circuits. Each algorithm has a page on the website.
- `algorithms::graphs`: shortest ways in any direction with Zeta* and with nested ellipses, jump point search, contraction hierarchies, RRT* in an ellipse, spanning trees, largest flow and smallest cut, strong components, plans for tasks, and groups in networks
- `algorithms::robots::{chain, workspace, manipulability, redundancy, parallel}`: forward kinematics in two ways, what an arm can reach, ellipsoids and damping, arms with seven joints, and a plate on six legs. `kinematics::Follower` compares methods for inverse kinematics on a moving target
- `algorithms::rendering::lettering`: letters made of pen strokes, and an atlas with distances that keeps them sharp at every size
- `algorithms::structures::compression::deflate`: the packing of PNG and ZIP files, in both directions
- `parse::image::ImageData::to_png`
- `parse::image::parse_jpeg_with_range`: a photo with real brightness from two JPEG files
- `algorithms::rendering::sky` and `tone`: skies from Radiance `.hdr` files or from a program, their light as spherical harmonics, their sun, and curves from light to screen
- `render`: the shapes `Torus`, `RoundedCube`, `Vase` and `Pawn`, round shapes with smooth light, and an example that writes a picture without a window
- The 3D pages show the scene in real places (hills, Venice, a photo studio) or in your own `.hdr` file, with exposure, tone curves and Phong highlights
- The 3D pages can show corners and directions of the shapes, the limits of the joints, and targets that move on their own
- `render::backend::bytes`: views of numbers as bytes for the graphics card, without a library
- `algorithms::shapes::delaunay::above_bowl`: the volume between a triangle and the bowl z = x² + y² below it, which is smallest for Delaunay triangles
- `DStarLite::with_heuristic`, `move_start` and `looked_at`, `Replanner` for a graph that somebody else owns, and `Graph::set_weight`
- `monte_carlo::MonteCarlo`: integrals over a box with any number of sides, with their error, and `integrate_grid` to compare
- `noise::HeightMap`: triangles, normals, light and lines of equal height for a table of heights, and `colormap::height_to_land`
- `gpu::add_trip`: how long the way to the graphics card, the work there and the way back take
- Steps for pictures, from the same code as the normal functions: `dijkstra_steps`, `bfs_steps`, `dfs_steps`, `greedy_coloring_steps`, `dsatur_coloring_steps`, `dbscan_steps`, `svm_steps`, `perlin_2d_steps`, `fbm_2d_parts`, `linear::tiled` and `cpu::rounds`
- New Python module `dimension` with the functions of `algorithms` and `mathlib` (`just build-python`)
- `physics::SoftBody::self_collision`: soft bodies that do not pass through themselves
- `geometry::geodesic`: heat on a mesh, distances along it and shortest paths, with a sparse Cholesky factorization
- `geometry::reconstruct` and `geometry::scan`: a closed surface from the points of a scan (Poisson), and a scanner to make such points
- `geometry::exact`: boolean operations on meshes with whole numbers, without any rounding between the cuts
- `geometry::convex`: a solid with dents and holes as a few convex pieces, so that things can fall into a mug (approximate convex decomposition)
- `geometry::topology`: holes, borders and sides of a mesh, the shortest loops around its holes, curvature by missing angles, and rubber bands on a surface
- `algorithms::simulation::shallow_water`: water that flows over uneven ground, with dry land, dams that break, rivers that jump and lakes that stay calm
- `algorithms::simulation::{sph, iisph, dfsph}`: water from particles that keeps its density. IISPH solves for the pressures of all particles together, and DFSPH also makes the flow free of divergence. Both manage steps about six times as long as plain SPH
- `algorithms::mechanics::muscle`: muscles that move a skeleton, with an arm that lifts weights, the split of the work between its six muscles, and a soft muscle that bulges
- `algorithms::structures::quadtree`: boxes that move, with searches in a box, the nearest item and all pairs that touch
- `algorithms::simulation::mud` and `mud_map`: soil from dry sand to slurry, with a limit for its stress and a viscosity, for layers, maps of heights and material points
- `algorithms::simulation::wind_tunnel`: air around any shape in 2D, with its drag, its lift and how often vortices leave
- `algorithms::mechanics::muscle::pennate` and `fatigue`: slanted fibers, and how long a muscle can hold
- `algorithms::mechanics::journal`: a shaft that turns in a film of oil
- `algorithms::mechanics::fracture::modes` and `patterns`: the field around the tip of a crack, the energy of Griffith, and cracks in glass, wood and bricks
- `algorithms::mechanics::dem_3d`: grains in 3D with friction in every direction and resistance against rolling, with a heap, an hourglass and a shaken box
- `physics::PhysicsWorld::cut_soft_body_with` and `TetMesh::split_by_blade`: cuts that end inside of a soft body. The body opens but stays in one piece, and the two sides of the cut collide

#### GPU (optional `gpu` feature)
- Matrix-vector multiply (A × v), element-wise add/sub for matrices and vectors
- `try_matvec_f32`, `try_add_f32`, `try_sub_f32` in `mathlib::gpu`
- Transparent GPU routing in `Matrix * Vector`, `A + B`, `A - B`
- Large-matrix example: `examples/gpu/gpu_large_matrix.rs`
- GPU benchmarks: matvec, add; matmul sizes 2048, 4096
- WASM demo: large matrix subsection with size selector; vector dot/norm display
- Additional GPU kernels: scale (s * A, s * v), element-wise mul, div, axpy, abs, sqrt
- Sparse SpMV: `try_spmv_f32`; transparent in `SparseMatrixCRS<f32> * Vector<f32>`
- `try_squared_norm_f32` wrapper
- Unit tests and benchmarks for all new GPU ops

#### Examples reorganization
- Examples grouped by domain: `linear/`, `ml/`, `wasm/`, `gpu/`, `optimization/`, `math/`, `graph/`, `transforms/`, `viz/`

#### Core Types
- `Matrix<T>` — Dense matrix with column-major or row-major storage
- `Vector<T>` — Column vector with dot product, norm, resize
- `Cube<T>` — N-dimensional tensor
- `SubMatrix` — Non-owning block view into a matrix
- `Storage` enum (`Column`, `Row`) for storage layout selection

#### Sparse Matrices
- `SparseMatrixCRS` — Compressed Row Storage format
- `SparseMatrixCCS` — Compressed Column Storage format
- `SparseMatrixCDS` — Compressed Diagonal Storage format
- `SparseMatrixBCRS` — Block Compressed Row Storage format
- `SparseMatrixJDS` — Jagged Diagonal Storage format
- `SparseMatrixSKS` — Skyline Storage format

#### Decompositions
- `Svd`, `SvdEcon` — Singular Value Decomposition (Golub-Reinsch)
- `Cholesky` — Cholesky decomposition (A = L L^T)
- `Lu` — LU decomposition with partial pivoting
- `Schur` — Real Schur decomposition
- `Qz` — Generalized Schur (QZ) decomposition
- `Pca` — Principal Component Analysis via SVD
- `linear::chol_steps`, `linear::householder`, `linear::damped`, `decomposition::svd_steps` — Cholesky, QR with mirrors, damped least squares and SVD step by step, tested against the real ones
- `linear::elimination`, `linear::combination` — Each step of elimination, LU, the dot product and matrix × vector; systems with no or many answers; `condition_number`

#### Linear Solvers
- `solve(A, b)` — General linear solve for square systems
- `Cholesky::solve(b)` — Solve via Cholesky factor
- `Lu::solve(b)` — Solve via LU factors
- `det(A)` — Determinant via LU decomposition

#### 3D Math
- Type aliases: `Vector3f`, `Vector4f`, `Matrix3f`, `Matrix4f`
- `Point3` — 3D point type (distinct from vectors)
- `Quat4f` — Quaternion with slerp interpolation
- `make_rotation` — 3×3 rotation from Euler angles
- `matrix4f_inverse`, `matrix3f_inverse` — Matrix inversion
- `matrix4_mul_vector3`, `transform_vector` — Transformations

#### Camera and Projection
- `look_at_rh`, `look_at_lh` — View matrix construction
- `new_perspective`, `new_orthographic` — Projection matrices
- `new_translation`, `new_scaling`, `new_rotation_wrt_point`
- `model_view_projection` — Combined MVP matrix
- `screen_to_view_ray` — Unproject screen coordinates
- `transform_point` — Apply transformation to point
- `frustum` — What a camera sees: `is_in_view`, `clip_to_view`, `project_point`, `cube_to_world`, `between_lenses` from perspective to orthographic, `squeeze_matrix`, `distance_at`, `depth_step`

#### Transforms
- `dwt_db4_multilevel_forward`, `dwt_db4_multilevel_inverse` — Daubechies wavelets with several levels
- `keep_largest`, `drop_small_details`, `noise_limit` — Compression and denoising
- `fft_trace`, `fourier_arrows`, `arrow_chain`, `winding`, `haar_steps`, `dct2_products` — The transforms step by step

#### Clustering
- `kmeans` — K-means clustering
- `dbscan` — DBSCAN density-based clustering

#### Distance Metrics
- `euclidean`, `squared_euclidean` — Euclidean distance
- `manhattan` — L1 distance
- `cosine_similarity`, `cosine_distance` — Cosine metrics
- `minkowski` — Minkowski distance with arbitrary p
- `chebyshev` — L-infinity distance
- Row variants (`*_rows`) for matrix row comparisons

#### Graph Algorithms
- `Graph` — Directed weighted graph (adjacency list)
- `dijkstra` — Single-source shortest paths
- `astar` — A* pathfinding with heuristic
- `dstar_lite`, `DStarLite` — D* Lite for dynamic replanning
- `UnionFind`, `DisjointSet` — Union-find data structures
- `connected_components`, `connected_components_undirected`
- `articulation_points`, `bridges` — Graph analysis
- `greedy_vertex_coloring`, `is_bipartite`

#### Optimization
- `pso` — Particle Swarm Optimization
- `gradient_descent` — Gradient descent with line search
- `nonlinear_cg` — Nonlinear conjugate gradient
- `gauss_newton` — Gauss-Newton for nonlinear least squares
- Line search variants: `armijo`, `wolfe`, `backtracking`
- `CmaEs` — CMA-ES evolution strategy (requires `genetic` feature)

#### Support Vector Machines
- `svm` — Linear SVM binary classification
- `svm_rbf` — SVM with RBF kernel

#### Interpolation and Easing
- `lerp`, `linear` — Linear interpolation
- `hermite`, `bspline` — Spline interpolation
- `ease_in_*`, `ease_out_*`, `ease_in_out_*` — 30+ easing functions
- `Quat4f::slerp` — Spherical linear interpolation

#### Trigonometry
- `sin`, `cos`, `tan`, `atan2` — Trig functions
- `degrees`, `radians` — Angle conversion
- Hyperbolic variants: `sinh`, `cosh`, `tanh`, etc.

#### Procedural Generation
- `perlin_2d` — 2D Perlin noise
- `fbm_2d` — Fractional Brownian motion
- `wave_2d`, `wave_2d_params` — Sinusoidal waves

#### Color
- `Rgb`, `Rgba`, `Hsv` — Color types
- `rgb_to_hex`, `hex_to_rgb`, etc. — Format conversions
- `rgb_to_hsv`, `hsv_to_rgb` — Color space conversions
- `height_to_rgb`, `height_to_rgba` — Elevation palettes

#### WebAssembly
- `WasmMatrix`, `WasmVector` — Matrix/vector bindings for JS
- `WasmMatrix32` — f32 matrix for 3D graphics
- `WasmSvd` — SVD result accessors
- `WasmCg` — Camera/projection helpers
- `WasmPca` — PCA for dimensionality reduction
- `WasmKmeans` — K-means clustering
- `WasmCholesky` — Cholesky decomposition
- `WasmDistance` — Distance metric functions

#### Features
- `serde` — Serialization support for key types
- `parallel` — Work on all cores (non-WASM)
- `simd` — SIMD acceleration
- `wasm` — WebAssembly bindings
- `genetic` — CMA-ES optimizer
- `full` — Shorthand for `parallel` + `simd`

[Unreleased]: https://github.com/anthropics/dimension/compare/v0.1.0...HEAD
