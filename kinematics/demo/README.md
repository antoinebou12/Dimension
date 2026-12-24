# kinematics-demo

3D demo of kinematics: two chains with the **same arm configuration** (MixedArm) and **different IK solvers** (Chain A: FABRIK, Chain B: Jacobian) for side-by-side comparison. Forward kinematics and FABRIK/Jacobian/CCD/Halley IK. You can switch arm presets (Spherical, Revolute, MixedArm, SphericalSnake, **PrismaticReach**, **MixedComplex**) per chain. Prismatic presets use prismatic joints and work best with Jacobian or FABRIK (CCD skips prismatic). The IK target is moved via view-plane projection (right-drag) and scroll for depth. **Random target (both)** sets one random target within reach and applies it to both chains so both solve to the same point. **Auto random (off/on)** toggles a rhythm mode that periodically updates the shared target every 2.5 s. The demo renders joint spheres, link segments, and IK target cubes. Visualization sequence: input (mouse/gizmo/UI) → target → step_ik → sync_armature_to_world → render.

## Controls

- **Left drag**: Orbit camera
- **Ctrl+left drag**: Pan camera
- **Right drag**: Set IK target (view-plane projection; moves target in the screen plane)
- **Scroll**: Zoom; while right-dragging: move IK target in/out along view direction (depth)

## UI panels

- **Armature**: Tree of nodes with joint type and current angle (rad) for revolute joints. Spherical joints show type only. Optional limits shown as `[min, max]` when set.
- **Chain A / B**: Labels show both chains’ solvers (e.g. "Chain A: FABRIK | Chain B: Jacobian"). Buttons to set the active chain for solver/EE controls.
- **Arm**: Preset selector (Spherical, Revolute, Mixed, Snake, Prismatic, Mixed+). Prismatic presets work best with Jacobian or FABRIK. Switching rebuilds that chain.
- **End effector**: Solver selector and EE node buttons. **Random target (both)** sets one random target and applies it to both chains. **Auto random** toggles periodic random target every 2.5 s. **Set target to EE** uses the active chain’s end-effector position. Readouts show EE and target position.

## Run native (winit)

```bash
just run-kinematics-demo
# or
cargo run --example kinematics_native
```

## Run WASM (browser)

```bash
just build-kinematics-demo-wasm
just wasm-kinematics-demo
```

Then open http://localhost:3000/kinematics/ in a browser that supports WebGPU. The page has its own controls for the arm, its solver and its joints. Under *Joints and your own skeleton* you can load a BVH file (feature `bvh`, on by default): each joint becomes a ball joint, so all solvers can move the skeleton. After changing the kinematics crate, rebuild the demo WASM (`just build-kinematics-demo-wasm`) and refresh the page to see solver updates.

## E2E tests (Playwright)

From repo root, run the kinematics-demo e2e tests:

```bash
just e2e-kinematics
```

Or run all WASM e2e tests: `just e2e`. See [e2e/README.md](../../e2e/README.md).
