# Studio playground plan

Each experiment should reuse the Rust engine and expose the same controls through Studio and WASM. Keep the browser responsible for input and presentation. Add no libraries.

## First experiments

| Order | Scene | Check before moving on |
|---|---|---|
| 1 | Magnetic lift, motor, ragdoll and GPU rain | Measure the load that releases, rotation in both directions and joint drift. Compare GPU playback with the CPU and test reset. |
| 2 | Hill car in 2D and excavation in 3D | Dig under a moving body. Check contact loss, landing on the edited surface, uninterrupted playback, undo and a CSV round trip. |
| 3 | Local fields in both scenes | Measure velocity after one impulse. A probe must leave velocity unchanged. Check that bodies beyond the radius stay still. |
| 4 | Flooded mill | Couple the edited bed to water. Track displaced water and sediment across a cut before adding a wheel or gears. |
| 5 | Stone workshop and suction seal | Store wear in surface coordinates. Measure leakage across a scratch and repeat after polishing and reloading the scene. |
| 6 | Bent mast and breakwater | Measure residual bending after unloading. Then vary notch depth, grain direction and temperature and compare the breaking load. |

Record frame times and simulation time with recording on and off. Keep the same camera, scene and input path for each comparison. Publish the hardware and any missed frame budget with the measurements.

## Later experiments

Start locomotion with a passive walker on a slope, then add a powered hopper. Compare a controller on dry ground and mud before introducing learned policies or a repair robot with interchangeable tools.

For a living pier, couple moisture and wind to growth and decay. For a foam cove, start with boat wakes and buoyancy. Check wave speed and displaced volume before adding bubbles, foam or impact sounds.
