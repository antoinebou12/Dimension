# kinematics

Forward and inverse kinematics for articulated structures, built on [mathlib](../mathlib).

## Features

- **Joint types** (in `src/joints/`): fixed, revolute, prismatic, spherical
- **Armature**: Tree of joints with forward kinematics, pack/unpack state
- **IK solvers**: six methods behind one interface, `IkMethod`: FABRIK, FABRIK + SQP, CCD, Jacobian, Halley, Hessian
- **Follower**: an arm that follows a moving target, with the iterations, the largest turn and the jolt of each step, to compare the methods
- **Joint limits**, for revolute joints also with only one side
- **WASM bindings**: `wasm-pack build --target web --features wasm`; `WasmArmature` for chains, IK, and `WasmFollower`
- **Optional SIMD/parallel**: `--features simd`, `--features parallel` (parallel not on wasm32)

## Quick start

```rust
use kinematics::{Armature, JointData, JointVariant};
use kinematics::joints::RevoluteJoint;
use mathlib::cg::vector3;

let root = JointData::new(JointVariant::Revolute(RevoluteJoint::new(
    vector3(0.0, 0.0, 0.0),
    (0.0, 1.0, 0.0),
    0.0,
)));
let mut arm = Armature::new(root);
arm.add_child(0, 1, JointData::new(JointVariant::Revolute(RevoluteJoint::new(
    vector3(1.0, 0.0, 0.0),
    (0.0, 1.0, 0.0),
    0.0,
))));
arm.update_kinematics();
let ee = arm.end_effector_position(1);
```

Move the tip to a target with any method:

```rust
use kinematics::{Armature, IkMethod, JointData, JointVariant, Revolute2dJoint};
use mathlib::cg::vector3;

let hinge = |x| JointData::new(JointVariant::Revolute2d(Revolute2dJoint::at(x, 0.0, 0.3)));
let mut arm = Armature::new(hinge(0.0));
arm.add_child(0, 1, hinge(1.0));
arm.add_child(1, 2, hinge(1.0));

let left = IkMethod::Fabrik.solve(&mut arm, 2, vector3(0.5, 1.2, 0.0), 60);
assert!(left < 0.01); // distance to the target
// or IkMethod::from_name("ccd"), or loop over IkMethod::ALL
// IkMethod::solve_to also takes a tolerance and counts the iterations
```

## Build, test, bench

```bash
cd kinematics
cargo build
cargo test
cargo bench
cargo run --example forward_kinematics
cargo run --example jacobian_ik
```

## WASM

Build for WebAssembly:

```bash
cd kinematics
wasm-pack build --target web --features wasm
```

Use from JavaScript:

```js
import init, { WasmArmature } from './pkg/kinematics.js';

await init();
const arm = new WasmArmature(4, 1.0);  // 4 links, length 1
arm.updateKinematics();
const pos = arm.getEndEffectorPosition(3);  // Float32Array [x, y, z]
const left = arm.solve("fabrik", 3, 2.5, 0, 0.5, 30);  // method, tip, target, max iterations
WasmArmature.methods();                      // names of all methods
```

`traceFabrik` and `traceCcd` return every step of a solve. The page `demos/wasm-demo/ik/` draws them: `just wasm-demos`.

## IK solver comparison

| Solver      | Goal        | Chain types | WASM   | When to use |
|------------|-------------|-------------|--------|-------------|
| **FabrikIk** | Position    | Revolute, spherical (any) | Yes | Position-only; simple API; few iterations. |
| **FabrikSqpIk** | Position   | Any         | Yes    | FABRIK for the start, then least squares that respects joint limits. |
| **CcdIk**     | Position    | Any         | Yes    | One joint at a time; hard to break, but curls the last joints. |
| **JacobianIk** | Position  | Any         | Yes    | Position-only; SVD pseudoinverse + line search. |
| **HessianIk** | Position    | Any         | Yes    | Position-only; exact Hessian Newton (Erleben & Andrews, MIG 2017). |
| **HalleyIk**   | 6D pose   | Serial      | Yes    | Position + orientation; best with good initial guess (QuIK-style). |

References: Aristidou & Lasenby, "FABRIK: A fast, iterative solver for the Inverse Kinematics problem," *Graphical Models* 73(5), 2011; K. Erleben & S. Andrews, "Inverse Kinematics Problems with Exact Hessian Matrices," MiG 2017; S. Lloyd et al., "Fast and Robust Inverse Kinematics of Serial Robots Using Halley's Method," IEEE T-RO 2022 (QuIK). Related work: Goal Directed Dynamics (Todorov) addresses physics-layer goal-directed control (cost over accelerations); this crate provides kinematic IK only.

## References

- [IK Guide](https://theorangeduck.com/page/simple-two-joint)
- Rodolphe Vaillant, CCD-based IK
