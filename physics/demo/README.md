# physics-demo

Rigid bodies, jelly and water in a basin, drawn with the **render** crate. Runs in a window (winit) and in the browser (WASM and WebGPU).

- **Native**: `just run-physics-demo`
- **Web**: `just wasm-physics-demo`, then open <http://localhost:3000/physics/>

## Controls

| Input | Action |
|---|---|
| Drag, Ctrl + drag, wheel | Orbit, pan, zoom |
| S, B, C (native) | Drop a ball, box or capsule |
| J, W (native) | Drop jelly, pour water |
| 1, 2, 3 (native) | Rigid bodies: soft step, XPBD, AVBD |
| 4, 5, 6 (native) | Soft bodies: VBD, XPBD, NeDO |
| R, Esc (native) | Start again, quit |

The web page has buttons for the same things. The scene holds up to 64 loose bodies, 4 jellies and 3 blocks of water.

To see what the solvers do, run `just wasm-demos` and open a box of the group *Rigid bodies* or *Soft & unified*.
