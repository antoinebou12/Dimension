# physics

Rigid bodies, soft bodies, liquids and particles in one world. User guide: [docs/physics.md](../docs/physics.md).

## Layout

| Path | Role |
|------|------|
| `src/world.rs` | `PhysicsWorld`, the entry point: add, step, advance, raycast |
| `src/pipeline.rs` | Broad and narrow phase; persistent contacts for warm starting |
| `src/state.rs` | `PhysicsConfig`, `PhysicsState`, `SolverKind`, `SoftSolverKind` |
| `src/solver.rs` | Step loop: substeps, order of the solvers, coupling |
| `src/rigid_solver.rs` | Soft step (impulses) |
| `src/position_solver.rs` | XPBD and AVBD for rigid bodies |
| `src/particle_solver.rs` | Particles against bodies and each other |
| `src/vbd.rs`, `src/neohookean.rs`, `src/nedo.rs`, `src/soft_step.rs` | Soft-body solvers, and a step-by-step runner for all three |
| `src/fluid.rs` | Position Based Fluids |
| `src/fluid/thick.rs` | Thick liquids: honey, ketchup, starch, and lava that gets stiff while it cools |
| `src/fluid/liquids.rs` | `LIQUIDS`: the numbers of water, oil, honey and so on. A new liquid is one entry. |
| `src/flat/` | The 2D world of the Studio, with a solver of its own |
| `src/sleep.rs`, `src/islands.rs` | Islands and sleeping |
| `src/schur_cg.rs` | Conjugate gradient for ball joints |
| `src/soft_cut.rs` | Cuts soft bodies along a plane: `TetMesh::split_by_plane`, `PhysicsWorld::cut_soft_body` |
| `src/soft_contact.rs` | Contacts between soft bodies: vertices of one against triangles of the other, or of the same body with `self_collision` |
| `src/shapes.rs`, `src/skin.rs` | Bodies of several shapes; triangles of every shape for drawing and for water |
| `src/joint.rs`, `src/path.rs` | One `Joint` type for all kinds: each of the six axes is free, held, limited or driven |
| `src/query.rs`, `src/events.rs` | Rays, casts, sweeps, overlaps; lists of what a step changed |
| `src/character.rs`, `src/vehicle.rs`, `src/ragdoll.rs` | Built on joints and queries, without code of their own in the solvers |
| `src/buoyancy.rs` | Pressure and drag of water on the wet triangles of a body |
| `src/hair.rs` | Strands, solved exactly one by one, outside of the world |
| `src/gpu/` | WGSL shaders, and the buffers and passes around them as plain Rust. No graphics library: `tests/gpu.rs` checks the plans without a card |
| `src/wasm.rs` | JavaScript class `PhysicsWorld` (feature `wasm`) |
| `assets/tiny-nedo/` | Network weights with license |
| `tests/solids.rs` | Bodies from meshes, cutting them, and piles of the pieces |
| `tests/soft_cut.rs` | Cutting soft bodies with all three soft solvers |
| `tests/self_collision.rs` | Soft bodies that feel themselves |
| `tests/terrain.rs` | Bodies and liquids on height fields |
| `tests/joints.rs`, `tests/world_queries.rs` | Joints and motors; shapes, sensors, events and queries |
| `tests/figures.rs`, `tests/vehicles.rs`, `tests/hair.rs` | Characters and ragdolls; vehicles; hair |
| `tests/stability.rs` | Every scene with all three rigid solvers. Run it after any solver change. |
| `demo/` | physics-demo crate (winit + WASM); `Action` is the only way input reaches the scene |

## Rules

- The engine is deterministic: same input, same result. The explainer page relies on it.
- Half-extents, meters, kilograms, seconds. Quaternions are `[w, x, y, z]`; 3×3 matrices are row-major here, but `collision::Obb` stores its rotation column by column.
- Changing or adding a solver also means: a case in `SolverKind::ALL` or `SoftSolverKind::ALL`, a description in `demos/wasm-demo/solvers/` or `soft/`, and a visualizer in `demos/wasm-demo/js/demos/`. `demos/tests/architecture.rs` checks that the page names every solver.
- Then run `cargo test -p physics -p demos`, `cargo fmt` and `cargo clippy`.
