# physics — rigid bodies, soft bodies, water and particles

The **physics** crate simulates several kinds of matter in one world, and all of them push each other: boxes float, jelly dents, water flows around both. It uses **collision** to find contacts and **mathlib** for math.

To see how each algorithm works, run `just wasm-demos` and pick a box on <http://localhost:3000>. The source of these pages is in [demos/](../demos/README.md).

## Quick start

```rust
use physics::{PhysicsWorld, SolverKind};

let mut world = PhysicsWorld::new();
world.add_container([0.0, 1.0, 0.0], [2.0, 1.0, 1.0]);
world.add_fluid_box([-1.0, 0.6, 0.0], [10, 10, 10], 0.1, 1000.0);
let crate_box = world.add_box([1.0, 2.0, 0.0], [0.25; 3], 30.0);
world.state.config = world.state.config.clone().with_solver(SolverKind::Avbd);

world.advance(1.0 / 60.0); // once per frame; takes fixed steps inside
println!("{:?}", world.state.rigid_bodies[crate_box].x);
```

`PhysicsWorld` finds contacts, wakes and sleeps bodies, and steps everything. A body or particle whose place is no number after a step goes back to where it was, at rest, and `rescued()` names it. To manage constraints yourself, use `XpbdIntegrator` with a `PhysicsState`.

## Bodies from meshes, and cutting them

`PhysicsWorld::add_mesh` takes any closed mesh. Mass, center and inertia are those of the real shape. For collisions the body is the convex hull of its vertices with at most 48 corners, so nothing falls through the hole of a ring. `RigidBody::piece` makes a body out of a part of another one. The part keeps the motion it had, so momentum and energy stay the same:

```rust,ignore
let sides = geometry::split_by_plane(&mesh, normal, offset)?; // in the frame of the body
let body = &world.state.rigid_bodies[i];
let pieces = sides.map(|m| body.piece(&m.positions, &m.indices, density));
```

A piece without a volume is `None`. If a side has more than one part, pass it through `geometry::loose_parts` first. In JavaScript, call `addPiece` for all parts but one, and then `becomePiece` for the last. The page [Cutting](../demos/wasm-demo/cutting/index.html) does exactly this.

## Cutting soft bodies

```rust
use physics::PhysicsWorld;

let mut world = PhysicsWorld::new();
let jelly = world.add_soft_box([0.0, 1.0, 0.0], [4, 4, 4], 0.25, 800.0, 6e4, 0.35);
world.state.soft_bodies[jelly].damping = 10.0; // wobbles fade within a few tenths of a second
let pieces = world.cut_soft_body(jelly, [1.0, 0.2, 0.0], 0.1)?;
assert_eq!(pieces.len(), 2);
# Ok::<(), physics::SoftCutError>(())
```

The plane goes through the tetrahedra, and each connected part becomes a soft body with the same volume, mass, speed and stress as before. The largest one keeps its index. Vertices close to the plane count as lying on it, so no splinters appear, and crumbs that are too small to collide with anything are not cut off. Particles get new numbers: ask again for `particle_offset` (`softRange` and `softSurface` in JavaScript), and make particle constraints on the body only after the last cut. `SoftBody::cut_faces` lists the triangles that cuts have made, so you can draw the inside in another color. The page [Cutting jelly](../demos/wasm-demo/soft-cutting/index.html) shows every step.

A cut can also end inside of the body. Then the body stays in one piece and opens:

```rust
use physics::{Blade, PhysicsWorld};

let mut world = PhysicsWorld::new();
let jelly = world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 800.0, 6e4, 0.35);
// Upright, and only down to y = 0.1. Each `until` ends the blade in one more direction.
let blade = Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0, -1.0, 0.0], -0.1);
assert_eq!(world.cut_soft_body_with(jelly, &blade)?, [jelly]);
assert_eq!(world.state.soft_bodies[jelly].wounds.len(), 1);
# Ok::<(), physics::SoftCutError>(())
```

`TetMesh::split_by_blade` splits the edges under the blade and marks the faces there as open. Around each vertex, the tetrahedra that can still reach each other without crossing an open face share one copy of the vertex. At the end of the cut there is always a way around, so the vertex there stays one. The two sides of a [`Wound`](../physics/src/soft_cut.rs) collide with each other, but the rest of a soft body only collides with itself if you ask for it, see below. In JavaScript, this is `cutSoftBodyWith(index, normal, offset, ends)`, and `holdSoftBody` holds the vertices behind a plane like a clamp. The page [Partial cuts](../demos/wasm-demo/partial-cutting/index.html) shows how it works.

## Soft bodies that feel themselves

```rust
use physics::PhysicsWorld;

let mut world = PhysicsWorld::new();
let strip = world.add_soft_box([0.0, 1.0, 0.0], [12, 2, 3], 0.1, 800.0, 6e4, 0.35);
world.state.soft_bodies[strip].self_collision = true;
```

Without `self_collision`, a soft body only collides with others, and its own ends pass through each other. With it, the vertices of its surface are also tested against its own triangles, except for triangles that contain the vertex, and for places that were already close when the body was at rest. It is off by default because it costs time. In JavaScript, it is `setSoftSelfCollision(body, true)`. The page [Self-collision](../demos/wasm-demo/self-collision/index.html) shows the same idea for ropes, bodies with joints, cloth and soft bodies.

`damping` of a soft body calms the vibrations inside it, and `drag` is the air that its surface pushes aside. A sheet needs the second one to stop swinging, because it hardly changes its shape. Around 0.3 per second, a curtain of one meter rests after some 10 s.

## Solvers

Rigid bodies, `PhysicsConfig::solver`. `with_solver` also sets substeps and iterations that suit the method.

| `SolverKind` | Works on | Good at | Weak at | Substeps × iterations |
|---|---|---|---|---|
| `SoftStep` (default) | velocities (sequential impulses with soft constraints) | piles, swinging, speed | heavy on light bodies sink in a little | 4 × 2 |
| `Xpbd` | positions | simplicity | long chains, heavy loads, loses energy | 10 × 2 |
| `Avbd` | one body at a time (augmented vertex block descent) | heavy on light bodies | loses energy when things swing; a tower twice as high needs four times the iterations | 2 × 24 |

Ball joints, hinges and welds, `PhysicsConfig::rigid_bilateral_solver`:

| `RigidBilateralSolver` | Method |
|---|---|
| `Direct` (default) | All joints are one system, solved with sparse Cholesky factors. A heavy load does not stretch a light chain, with any of the three solvers above. Light links under a strong pull get a little more inertia, so that they do not shake. |
| `Pgs` | One joint after the other. Cheaper for hundreds of joints in a dense net, and `Direct` falls back to it there. |
| `ConjugateGradient` | Ball joints together, only with `SoftStep`. |

The page [All joints at once](../demos/wasm-demo/joint-system/index.html) explains it.

Soft bodies, `PhysicsConfig::soft_solver`:

| `SoftSolverKind` | Method |
|---|---|
| `Vbd` (default) | Vertex block descent: exact 3 × 3 solve per vertex, and one 6 × 6 solve for two vertices that hold each other more than everything around them, such as the two sides of a sheet. |
| `Xpbd` | Shape and volume rule per tetrahedron. Its residual stops falling early. |
| `Neural` | tinyNeDO, a network with 11,238 parameters that proposes the step from the exact forces. A step that raises the energy is replaced by a VBD sweep, and on uneven meshes, as cuts make them, one sweep follows every step. **Experimental:** much slower than VBD on a CPU. Use 8 or more iterations. |

Fluids use Position Based Fluids (`Fluid`). `solver_iterations` is also the number of density iterations.

`SoftStep` (the type in `physics::soft_step`) runs one implicit step of a soft body iteration by iteration and reports its residual. The explainer page and the tests use it to compare solvers.

## Modules

| Module | Contents |
|---|---|
| `world` | `PhysicsWorld`: add bodies, joints and fluids; `step`, `advance`, `raycast`; `joint_error` and `deepest_overlap` tell how well the last step worked |
| `pipeline` | Broad phase (`BvhTree`), narrow phase (`collide`), contact ids for warm starting |
| `state` | `PhysicsState`, `PhysicsConfig`, `SolverKind`, `SoftSolverKind` |
| `body`, `body_constraint` | `RigidBody`, `CollisionShape`; ball joint, hinge, motor, spring, contact |
| `solver` | Step loop that calls the rigid, soft, fluid and particle solvers |
| `soft_step`, `vbd`, `neohookean`, `nedo` | Soft-body solvers and their material |
| `soft_cut`, `soft_contact` | Cutting soft bodies, and contacts between them and with themselves |
| `fluid` | Density solver, kernels, viscosity, neighbors of a particle |
| `tet` | `TetMesh` of a soft body: rest shape, outside, `vertices_inside` for a body that goes through itself |
| `constraint`, `contact`, `rigid` | Particle constraints: distance, pin, plane, contact, shape matching |
| `wasm` | `PhysicsWorld` for JavaScript (feature `wasm`) |

## In the browser

Feature `wasm` exports a `PhysicsWorld` class with the same functions in camel case, and flat typed arrays for drawing: `transforms()`, `shapes()`, `particles()`, `contacts()`. The [demos](../demos/README.md) module bundles it with collision and kinematics:

```js
import init, { PhysicsWorld } from "./pkg/demos.js";
await init();
const world = new PhysicsWorld();
world.addGround(0);
world.addBox([0, 3, 0], [0.5, 0.5, 0.5], 1);
world.solver = "avbd";
```

## Demo

`physics/demo` shows rigid bodies, jelly and water with the **render** crate, native and on the web. All input becomes an `Action`, so keys, canvas buttons and the web toolbar behave the same.

## Build and test

```bash
just build-physics
just test-physics
just bench-physics
just run-physics-demo     # window
just wasm-physics-demo    # browser with WebGPU
```

`tests/stability.rs` runs each scene with all three rigid solvers: stacks, pyramids, a 100:1 mass ratio, joints, motors, sleep. Features: `simd`, `parallel` (native only), `serde`, `wasm`.

## Changes from the earlier PBD engine

- `use_avbd` is now `solver: SolverKind`.
- `RevoluteConstraint` leaves the hinge free to turn. Use `add_weld` for a fixed connection.
- The `predicted_*` fields of bodies and particles are gone; solvers keep that state themselves.
- `RigidBilateralSolver::Direct` solves all rigid joints at once and is the default. `Pgs` is the earlier way.

## References

- [Solver2D](https://box2d.org/posts/2024/02/solver2d/) (soft step) and [Small Steps in Physics Simulation](https://mmacklin.com/smallsteps.pdf) (substeps)
- [XPBD](https://matthias-research.github.io/pages/publications/XPBD.pdf)
- [Vertex Block Descent](https://graphics.cs.utah.edu/research/projects/vbd/) and [Augmented Vertex Block Descent](https://graphics.cs.utah.edu/research/projects/avbd/)
- [Position Based Fluids](https://mmacklin.com/pbf_sig_preprint.pdf)
- [tinyNeDO](https://github.com/wrong-nebula/tinyNeDO) (Apache-2.0; see `physics/assets/tiny-nedo/`)
