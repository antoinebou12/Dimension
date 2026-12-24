# physics — rigid bodies, soft bodies, water and particles

The **physics** crate simulates several kinds of matter in one world, and all of them push each other: boxes float, jelly dents, water flows around both. It uses **collision** to find contacts and **mathlib** for math.

To see how each algorithm works, run `just wasm-learn-demo` and pick a box on <http://localhost:3000>. The source of these pages is in [learn/](../learn/README.md).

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

`PhysicsWorld` finds contacts, wakes and sleeps bodies, and steps everything. To manage constraints yourself, use `XpbdIntegrator` with a `PhysicsState`.

## Solvers

Rigid bodies, `PhysicsConfig::solver`. `with_solver` also sets substeps and iterations that suit the method.

| `SolverKind` | Works on | Good at | Weak at | Substeps × iterations |
|---|---|---|---|---|
| `SoftStep` (default) | velocities (sequential impulses with soft constraints) | piles, swinging, speed | heavy on light bodies sink in a little | 4 × 2 |
| `Xpbd` | positions | simplicity | long chains, heavy loads, loses energy | 10 × 2 |
| `Avbd` | one body at a time (augmented vertex block descent) | heavy on light bodies | loses energy when things swing | 2 × 12 |

Soft bodies, `PhysicsConfig::soft_solver`:

| `SoftSolverKind` | Method |
|---|---|
| `Vbd` (default) | Vertex block descent: exact 3 × 3 solve per vertex. |
| `Xpbd` | Shape and volume rule per tetrahedron. Its residual stops falling early. |
| `Neural` | tinyNeDO, a network with 11,238 parameters that proposes the step from the exact forces. A step that raises the energy is replaced by a VBD sweep. **Experimental:** much slower than VBD on a CPU. Use 8 or more iterations. |

Fluids use Position Based Fluids (`Fluid`). `solver_iterations` is also the number of density iterations.

`SoftStep` (the type in `physics::soft_step`) runs one implicit step of a soft body iteration by iteration and reports its residual. The explainer page and the tests use it to compare solvers.

## Modules

| Module | Contents |
|---|---|
| `world` | `PhysicsWorld`: add bodies, joints and fluids; `step`, `advance`, `raycast` |
| `pipeline` | Broad phase (`BvhTree`), narrow phase (`collide`), contact ids for warm starting |
| `state` | `PhysicsState`, `PhysicsConfig`, `SolverKind`, `SoftSolverKind` |
| `body`, `body_constraint` | `RigidBody`, `CollisionShape`; ball joint, hinge, motor, spring, contact |
| `solver` | Step loop that calls the rigid, soft, fluid and particle solvers |
| `soft_step`, `vbd`, `neohookean`, `nedo` | Soft-body solvers and their material |
| `fluid` | Density solver, kernels, viscosity |
| `constraint`, `contact`, `rigid` | Particle constraints: distance, pin, plane, contact, shape matching |
| `wasm` | `PhysicsWorld` for JavaScript (feature `wasm`) |

## In the browser

Feature `wasm` exports a `PhysicsWorld` class with the same functions in camel case, and flat typed arrays for drawing: `transforms()`, `shapes()`, `particles()`, `contacts()`. The [learn](../learn/README.md) module bundles it with collision and kinematics:

```js
import init, { PhysicsWorld } from "./pkg/learn.js";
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
- `RigidBilateralSolver::ConjugateGradient` applies to ball joints with `SoftStep`.

## References

- [Solver2D](https://box2d.org/posts/2024/02/solver2d/) (soft step) and [Small Steps in Physics Simulation](https://mmacklin.com/smallsteps.pdf) (substeps)
- [XPBD](https://matthias-research.github.io/pages/publications/XPBD.pdf)
- [Vertex Block Descent](https://graphics.cs.utah.edu/research/projects/vbd/) and [Augmented Vertex Block Descent](https://graphics.cs.utah.edu/research/projects/avbd/)
- [Position Based Fluids](https://mmacklin.com/pbf_sig_preprint.pdf)
- [tinyNeDO](https://github.com/wrong-nebula/tinyNeDO) (Apache-2.0; see `physics/assets/tiny-nedo/`)
