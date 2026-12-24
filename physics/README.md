# physics

Real-time physics in one world: rigid bodies, soft bodies, water and particles that push each other. Solvers can be switched while the simulation runs: soft step, XPBD and AVBD for rigid bodies; VBD, XPBD and a tiny neural optimizer for soft bodies.

```rust
use physics::PhysicsWorld;

let mut world = PhysicsWorld::new();
world.add_ground(0.0);
let ball = world.add_sphere([0.0, 3.0, 0.0], 0.5, 1.0);
world.advance(1.0 / 60.0);
```

Build with `just build-physics`, test with `just test-physics`, and watch it with `just run-physics-demo`. See [docs/physics.md](../docs/physics.md), and the pages that explain each algorithm with `just wasm-learn-demo`.

The neural optimizer uses weights from [tinyNeDO](https://github.com/wrong-nebula/tinyNeDO) under Apache-2.0. The license is in `assets/tiny-nedo/`.
