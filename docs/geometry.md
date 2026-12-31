# geometry — Mesh processing for Dimension

**geometry** works on triangle meshes: smoothing, remeshing, voxels, marching cubes, tetrahedra, and union, intersection and difference of solid shapes. It uses **mathlib** for sparse matrices and **collision** for boxes and bounding volume hierarchies.

Each algorithm has a page that shows it step by step, running this crate in the browser:

| Page | Functions |
|---|---|
| [Smoothing](../demos/wasm-demo/smoothing/index.html) | `smooth_uniform`, `smooth_cotangent`, `smooth_implicit` |
| [Even triangles](../demos/wasm-demo/remesh/index.html) | `remesh_isotropic`, `Remesher` |
| [Voxels](../demos/wasm-demo/voxels/index.html) | `voxelize_mesh`, `flood_fill` |
| [Marching cubes](../demos/wasm-demo/marching-cubes/index.html) | `isosurface`, `marching_cubes` |
| [Surface from points](../demos/wasm-demo/surface-reconstruction/index.html) | `reconstruct_surface`, `reconstruct`: `PointCloud`, `poisson_field`, `plane_field`; `scan_mesh` |
| [Tetrahedra](../demos/wasm-demo/tetrahedra/index.html) | `TetMesh` |
| [Winding numbers](../demos/wasm-demo/winding/index.html) | `InsideTest`: `winding`, `crossings`, `contains`, `average_winding` |
| [Cut and join](../demos/wasm-demo/csg/index.html) | `csg_union`, `csg_intersection`, `csg_difference`, `CsgCut` |
| [Cutting](../demos/wasm-demo/cutting/index.html) | `split_by_plane`, `loose_parts` |
| [Convex pieces](../demos/wasm-demo/convex-pieces/index.html) | `convex_pieces`, `convex`: `ConvexDecomposition` |
| [Topology](../demos/wasm-demo/topology/index.html) | `topology`: `Topology`, `TreeCotree`, `angle_defects`, `tighten` |
| [Heat and geodesics](../demos/wasm-demo/geodesics/index.html) | `geodesic`: `HeatFlow`, `HeatMethod`, `SurfacePaths`, `SparseCholesky` |
| [Exact cutting](../demos/wasm-demo/exact-cutting/index.html) | `exact`: `exact_boolean`, `ExactSolid`, `ExactGrid`, `Plane`, `Int256` |
| [Breaking](../demos/wasm-demo/fracture/index.html) | `break_points`, `shatter` |
| [Paths](../demos/wasm-demo/paths/index.html) | `path`: `Route`, `Curve`, `thin` |
| [UV mapping](../demos/wasm-demo/uv-mapping/index.html) | `uv`: `project`, `unwrap`, `flatten_chart`, `UvMap` |
| [Decals and wear](../demos/wasm-demo/decal-wear/index.html) | `decal`: `project_decal`, `DecalSurface`, `Projector` |

They are the topic "Meshes" on the start page of the website. Run `just website-dev` and open <http://localhost:3000/#meshes>. The short version is [geometry/AGENTS.md](../geometry/AGENTS.md).

## Usage

```rust
use geometry::{csg_difference, remesh_isotropic, smooth_implicit, TetMesh, TriMesh};

// Drill a hole, make the triangles even, round the edges a little.
let block = TriMesh::cuboid([1.0, 0.5, 1.0]);
let part = csg_difference(&block, &TriMesh::cylinder(0.4, 2.0, 64))?;
let mut part = remesh_isotropic(&part, 0.1, 6)?;
smooth_implicit(&mut part, 1.0, 1)?;
assert!(part.is_closed());

// Fill it with tetrahedra for a soft body.
let (positions, solid) = TetMesh::tetrahedralize_surface(&part, [24, 12, 24], 0.0)?;
```

In JavaScript (feature `wasm`), a mesh is an object and every operation returns a new one:

```js
const drilled = TriMesh.cuboid([1, 0.5, 1]).subtract(TriMesh.cylinder(0.4, 2, 64));
const even = drilled.remesh(0.1, 6).smooth("implicit", 1, 1);
draw(even.positions, even.indices); // Float32Array, Uint32Array
```

## Algorithms

**Smoothing** (`smooth.rs`). All three pull each vertex toward an average of its neighbors, and shrink a closed shape a little. Vertices on a border stay where they are.

| Function | Weights | Step |
|---|---|---|
| `smooth_uniform` | All the same, so vertices also slide along the surface | Explicit, up to 1 |
| `smooth_cotangent` | Cotangents of the opposite angles, so flat areas stay as they are | Explicit, up to 2/3 for triangles of any shape |
| `smooth_implicit` | The same | Backward Euler with conjugate gradients, any size |

**Remeshing** (`remesh.rs`) follows Botsch and Kobbelt (2004): split edges longer than 4/3 of the target, collapse those shorter than 4/5, flip edges toward six neighbors, relax along the surface and project back onto the original. Each round splits an edge only once, so that the other passes can repair thin triangles before they multiply. Borders and edges sharper than 45° stay.

**Voxels** (`voxel.rs`). `voxelize_mesh` marks every voxel that a triangle touches, with an exact test of 13 separating axes. `flood_fill` then makes everything solid that cannot be reached from the border of the grid, and `flood_steps` tells when the flood gets to each voxel.

**Marching cubes** (`voxel.rs`). `isosurface` takes a function that is negative inside, for example one from `collision::sdf`. `marching_cubes` takes voxels. The 256 cases are worked out at the first use, side by side, so neighbors always agree and the surface is closed.

**Surface from points** (`reconstruct.rs`, `scan.rs`). `reconstruct_surface` turns the points of a scan into a closed mesh. `PointCloud` fits a plane to the neighbors of each point and turns all normals to the same side with a tree from neighbor to neighbor (Hoppe et al., 1992). `poisson_field` then finds the function whose slopes fit these normals best (Kazhdan et al., 2006), on a regular grid with multigrid, and marching cubes puts triangles on it. It closes holes. `plane_field` is the older way, and leaves them open. A detail that is smaller than a cell of the grid gets lost. `scan_mesh` makes test points as a scanner would, with noise along the ray, and `distances_to_mesh` measures the result.

**Tetrahedra** (`tet.rs`). `tetrahedralize_surface` cuts a grid of cubes into six tetrahedra each and keeps those whose middle is inside. `radius_ratio` and `min_dihedral_angle` measure their quality, and `inner_ball` and `outer_ball` are the balls behind the first one.

**Winding numbers** (`inside.rs`). `InsideTest` answers whether a point is inside a mesh. `winding` sends a ray along +X and adds 1 for every face it leaves through and -1 for every face it enters through; `crossings` lists them, `ordered_crossings` from near to far, and `stretches` gives the number along a whole line. The result is 0 outside and 1 inside. Where parts of a mesh overlap it is higher, and below 0 inside of a part that is turned inside out. `contains` counts everything except 0 as inside. All of this needs a closed mesh. `average_winding` is the generalized winding number of Jacobson et al. (2013): it adds up the solid angles of all triangles, so it also works next to a hole, where it is a fraction, but it visits every triangle.

**Union, intersection, difference** (`csg.rs`). `CsgCut` cuts both meshes along the lines where they cross, and one test per part tells whether it is inside of the other mesh. Each operation picks other parts. Both meshes must be closed, otherwise the result is `GeometryError::NonManifold`. To avoid faces in the same plane, the second mesh is moved by a millionth of the size during the cut, so results are exact to about 1/100 000 of the size.

All decisions about where the meshes cross are exact: the corners are put on a grid of whole numbers with 38 bits, and close calls use 128-bit integers. New corners have to be rounded, which can fold very thin triangles over. So each result is cleaned: corners closer than 1/100 000 of the size are joined, and triangles thinner than that are opened again if they lie on their back. At the end the cut checks itself. If the surface does not change from inside to outside along every line, it tries another direction, and after three of them it returns `GeometryError::DegenerateMesh`. It never returns a mesh with a hole. In 48 000 random cuts with up to 40 in a row, one ended with that error.

**Cutting** (`split.rs`). `split_by_plane` cuts with a box that has one side on the plane, and returns the part in front of the plane and the part behind it. A side without triangles means that the plane missed. `loose_parts` divides a mesh into the parts that do not touch each other. A cavity stays with the solid around it. For pieces that fall, give each part to `RigidBody::from_mesh` or, if the body already moves, to `RigidBody::piece`; see [physics.md](physics.md).

**Convex pieces** (`convex.rs`). `convex_pieces` takes a closed mesh apart into convex pieces that cover it together, in the way of V-HACD (Mamou, 2016). `ConvexSettings` has the largest number of pieces, and the air that each one may catch as a share of the hull around the whole solid. Voxels tell where air is. The piece with the most air is cut along the layer of voxels where the two new hulls are smallest together, up to twice the largest number of pieces. Then the pairs whose common hull adds the least are joined. If the pieces after the first cuts were better than that, they come back. The hulls come from the triangles and not from the voxels, so a convex solid stays as it is, and boxes that were put together come apart again, exactly if they meet between two layers of voxels. A dent that is narrower than a voxel can be missed. `ConvexDecomposition` does the same one step at a time.

For a body that things can fall into, give the corners of all pieces, relative to the center of mass, to `physics::Compound::from_corners`.

**Breaking** (`shatter.rs`). `break_points` spreads points inside of a mesh, closer together near a hit. `shatter` gives each point its Voronoi cell: the part of the mesh that is closer to it than to all others. The cells fill the mesh exactly, so no volume is lost. Each `Cell` also has the planes that cut it.

**Paths** (`path.rs`). `Route` is a curve through or near a few points, open or closed, measured along its length. `at` and `direction` take a distance in meters, so what moves along it has an even speed. `nearest` finds the closest place on it. `thin` keeps the few points of a line drawn by hand that matter (Douglas and Peucker, 1973).

**Texture coordinates** (`uv.rs`). `project` throws a picture onto a mesh along a direction, from six sides, or around a cylinder or a sphere. `unwrap` cuts the mesh into charts, flattens each with a least squares conformal map (Lévy et al., 2002) and packs them into the unit square. Triangles never overlap there, and the picture is never mirrored. Row 0 of a picture is its top, as in glTF. `UvMap::split` doubles the vertices along the seams for a graphics card, `seams` lists the cut edges, and `stretch` measures how much angles and areas change.

**Decals** (`decal.rs`). `project_decal` cuts the triangles inside of a box by its six sides and gives the pieces texture coordinates. They lie exactly on the surface, so draw them with a depth bias. For many decals on one mesh, keep a `DecalSurface` with its tree of boxes.

**Topology** (`topology.rs`). `Topology::of` counts vertices, edges, triangles, parts and borders, and tells whether the surface has two sides. From these numbers follow `euler_characteristic` and `genus`, the number of holes. It is a quick check after an operation: a union must not leave small tunnels. `TreeCotree` finds two loops per hole that cannot shrink to a point, as short as possible through a start vertex (Erickson and Whittlesey, 2005). `angle_defects` measures the curvature at each vertex, whose sum only depends on the topology. `tighten` pulls a closed line tight on the zero surface of a function.

```rust
use geometry::{topology::Topology, TriMesh};

let ring = Topology::of(&TriMesh::torus(1.0, 0.4, 40, 20))?;
assert_eq!((ring.euler_characteristic(), ring.genus(), ring.borders), (0, 1, 0));
```

**Heat and geodesics** (`geodesic.rs`, `geodesic/`). `HeatFlow` lets heat spread over a mesh. Each step solves `(M + t S) u = heat before`, with the area of each vertex in `M` and the cotangent weights in `S`, so it is stable for every step size and loses no heat. `HeatMethod` computes distances along the surface with the heat method of Crane, Weischedel and Wardetzky (2013): a short time of heat, its direction in each triangle, and one Poisson equation. `SurfacePaths` finds the shortest way between two points. It starts with Dijkstra along the edges, unfolds the triangles around it into the plane and pulls the path tight there.

Both equations of `HeatMethod` have the same matrix for every start, so `SparseCholesky` factors them once, in an order from `nested_dissection`. On a mesh with 6144 vertices this takes 64 ms, and then 4 ms for each new start. Conjugate gradients need 16 to 30 ms per start, so they are only better for a single question to a large mesh.

**Exact cutting** (`exact.rs`, `exact/`). The same three operations as `CsgCut`, without rounding between them. `ExactGrid` puts the corners of the input on whole numbers with 26 bits and a sign. From there on, a face is a plane with other planes at its sides, and a corner is the place where three planes cross. Every decision is the sign of a sum that fits into 256 bits; the table at `Plane` shows why, and `bits_needed` computes it for other grids. A cut never makes a new plane, so the numbers do not grow in a long chain. Faces in the same plane need no special treatment. `ExactSolid::combine` keeps the result exact, and only `to_mesh` rounds. The method follows the ideas of EMBER (Trettner, Nehring-Wirxel and Kobbelt, 2022).

Use `CsgCut` for a single cut of shapes in general position, where it is about twice as fast (20 480 triangles against as many: 77 ms and 148 ms) and the result is off by about a millionth of the size. Use `ExactSolid` for long chains, for faces in the same plane, and where the result has to be right. The faces of an exact solid are divided more and more and are not joined again.

## Layout

| Path | Role |
|------|------|
| `geometry/src/mesh.rs` | `TriMesh`: positions, indices, normals; volume, area, bounds, open edges; conversion from parse and to render |
| `geometry/src/shapes.rs` | Box, ball, ring, cylinder, box with a grid, twisted band and trefoil knot |
| `geometry/src/models.rs` | Sample models from distance fields: a duck, and a mug that becomes a ring |
| `geometry/src/quality.rs` | `edge_lengths`, `smallest_angles`, `with_noise`, `HalfEdgeMesh::roughness` |
| `geometry/src/half_edge.rs` | `HalfEdgeMesh`: neighbors, `edge_flip`, `edge_split`, `edge_collapse`, `boundary_loops` |
| `geometry/src/inside.rs` | `InsideTest`, `Crossing`, `Stretch` |
| `geometry/src/{smooth,remesh,voxel,tet,csg,split}.rs` | The algorithms above |
| `geometry/src/{shatter,path,uv,decal}.rs` | Breaking, paths, texture coordinates, decals |
| `geometry/src/convex.rs` | `convex_pieces`, `ConvexSettings`, `ConvexPiece`, `ConvexDecomposition` |
| `geometry/src/reconstruct.rs` | `reconstruct_surface`, `PointCloud`, `GridField`, `poisson_field`, `plane_field` |
| `geometry/src/scan.rs` | `scan_mesh`, `MeshTree`, `distances_to_mesh` |
| `geometry/src/topology.rs` | `Topology`, `TreeCotree`, `angle_defects`, `tighten` |
| `geometry/src/geodesic.rs`, `geometry/src/geodesic/` | `SurfacePoint`, `HeatFlow`, `HeatMethod`; `SparseCholesky` and `nested_dissection`; `SurfacePaths` |
| `geometry/src/exact.rs`, `geometry/src/exact/` | `ExactGrid`, `ExactSolid`, `exact_boolean`; `Int256`; `Plane` and `Point`; cutting; triangles |
| `geometry/src/error.rs` | `GeometryError` |
| `geometry/src/wasm.rs` | JavaScript classes (feature `wasm`) |

## Features

| Feature | Purpose |
|---------|---------|
| `default` | No optional deps |
| `simd` | SIMD in mathlib and collision |
| `parallel` | Threads in mathlib (not on `wasm32`) |
| `wasm` | JavaScript classes (wasm-bindgen) |
| `parse` | Conversion from `parse::mesh::Mesh` to `TriMesh` |

## Error type

`GeometryError`: `EmptyInput`, `InvalidParameter`, `NonManifold`, `DegenerateMesh`, `InvalidTopology`, `VoxelGridTooLarge`, `TetQualityFailed`.

## Tests and build

- **Tests**: `cargo test -p geometry` and, for the JavaScript classes, `cargo test -p geometry --features wasm --test wasm`; for loaded models, `cargo test -p geometry --features parse --test parse`. They check properties and not stored results: surfaces are closed, volumes add up, flat areas stay flat.
- **Benchmarks**: `cargo bench -p geometry`
- **Examples**: `cargo run -p geometry --example csg_demo` (also `remesh_demo` and `voxelize`)
- **3D demo**: `geometry/demo/`, three shapes with the render engine: `just run-geometry-demo` or `just build-geometry-demo-wasm`

From the repo root there are also `just build-geometry`, `just test-geometry`, `just bench-geometry` and `just build-geometry-wasm`.
