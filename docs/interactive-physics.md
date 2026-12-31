# Interactive physics in Dimension

The [Playground](../demos/wasm-demo/playground/index.html) shares a Rust PhysicsWorld across rigid bodies, deformable solids and liquid particles. The controls in [world-controls.js](../demos/wasm-demo/js/world-controls.js) use the existing [WASM bindings](../physics/src/wasm.rs). Studio's 2D engine and standalone hair solver are separate.

## Reuse the panel

Create the panel once with `worldControls(root, rebuild)`. When rebuilding, create a fresh world, use `panel.density` when adding liquid, and call `panel.bind(world, parts)` after creating the bodies. The options are the counts `softBodies` and `fluids`, an optional `motor` index and a `ballJoints` flag. The material sliders apply to all rigid shapes, including boundaries. The liquid selection applies to every fluid. A scene with intentionally different materials will need per-body overrides.

Call `panel.advance(dt, drag)` with elapsed seconds and an optional callback for drag input. The return value is the number of physics steps. The single-step button assumes the default 60 Hz world. The panel remembers a separate iteration budget per rigid solver and temporarily selects 2 substeps with 8 iterations for NeDO. The pool uses the original basic water model by default. Other liquids rebuild the scene because changing viscosity alone would leave particle mass unchanged. Density values come from [LIQUIDS](../physics/src/fluid/liquids.rs).

## Experiments to try now

1. Pause the wrecking ball, select soft step and PGS, and restart. Step through the initial fall. Repeat with direct joints and CG. Use the existing [solver comparison](../demos/wasm-demo/solvers/index.html) for a plot of joint error.
2. In the pile, try XPBD with 8 substeps and 1 iteration, then 1 substep and 8 iterations. The number of sweeps matches. Contact work and total time can differ. See [Small Steps in Physics Simulation](https://mmacklin.com/smallsteps.pdf).
3. Drop the same objects into basic water, honey and starch. The differences include density, grip and flow resistance. To isolate shear response in a future experiment, hold density and boundary grip constant.
4. Reverse the paddle while the balls are moving. Compare friction at 0 and 1. Enable contact markers to see where momentum transfers.

## Research priorities

Selected from the [Physics-Based Animation archive](https://www.physicsbasedanimation.com/) and related primary sources. The archive scan was partial. These are proposals, with no measured Dimension frame rates yet.

| Priority | Paper | Interactive experiment | First check |
|---|---|---|---|
| 1 | [Real-Time Collision Handling for Signed Distance Fields via Caching and Importance Sampling](https://savant117.github.io/sdf-dcd-demo/) | Drag a textured tool over a surface. Toggle cached samples and draw retained contacts. | Compare missed contacts, jitter and query time with dense sampling. Invalidate samples after topology changes. |
| 2 | [XPBI](https://arxiv.org/abs/2405.11694) | Roll a wheel through snow or sand, change yield strength, then inspect the rut. | Compare residual depth after unloading in elastic and yielding cases. Begin with a small particle block. |
| 3 | [Long Range Constraints for Rigid Body Simulations](https://matthias-research.github.io/pages/publications/LongRangeConstraintsSCA.pdf) | Attach a heavy load to a light chain. Toggle distant constraints. | Compare maximum joint gap and step cost with the existing direct and iterative solvers. |
| 4 | [Water Wave Packets](https://visualcomputing.ist.ac.at/publications/2017/WWP/) | Draw a breakwater and launch waves with adjustable wavelength. | Measure reflected wave direction and packet count. Use a separate surface model for large bodies of water. |
| 5 | [Unified Particle Physics](https://blog.mmacklin.com/flex/) and [Position Based Fluids](https://blog.mmacklin.com/position-based-fluids/) | Let a deformable net catch solids while water drains. | Measure leakage versus mesh spacing, momentum exchange and cost of neighbor queries. |

For a wear demo, keep residual bulk deformation separate from material loss. First record contact position, tangential slip and normal impulse. Compare a pressure-only map with a dissipated-work map under pure rolling and sliding. The SDF paper addresses collision detection. The wear experiment is a proposed extension.

For each prototype, replay the same inputs after warmup. Report median and p95 physics time, rendering time, scene size and hardware separately. A 60 Hz target allows 16.7 ms for the entire frame. The Playground's smoothed step time excludes drawing and cannot establish that target on its own.
