# render-demo

2D/3D render demo: shapes on stones in a real place, with gizmo and picking.

## Controls

- **Left drag**: Orbit camera
- **Scroll**: Zoom
- **Click**: Select a shape

The web page has a bar with icons for everything else. The window has keys:

| Key | Action |
|---|---|
| 1 to 9 | Add a cube, ball, cylinder, cone, capsule, tetrahedron, line, Bézier curve or Hermite curve |
| G, R, S | Move, turn or resize with the handles |
| X, M | Remove the selected shape, give it the next material |
| T, C, U, N | Add a ring, rounded cube, vase or pawn |
| V, P, H | Next way to draw, next place, reset the view |

## Run native (winit)

```bash
just run-render
# or
cargo run -p render-demo --example render_native
```

## Run curves demo (native)

```bash
cargo run -p render-demo --example curves_native
```

## Run 2D AABB collision demo (native)

Two circles (one on a Lissajous path, one fixed), AABB outlines, merge/expand, intersection (red/green) and inclusion (blue/magenta) colors. Orthographic camera.

```bash
just run-render-aabb2d
# or
cargo run -p render-demo --example aabb2d_native
```

## Run WASM (browser)

```bash
just wasm-render-build
just wasm-render-serve
```

Then open http://localhost:3000/render/ in a browser that supports WebGPU. Other scenes: `/render/#allshapes`, `/render/#curves` and `/render/#aabb2d`.

To stop the server: press Ctrl+C. Alternatively, run `just demo-render-bg` to serve in the background (after building), then `just demo-render-stop` to stop it.

## Performance / Troubleshooting

- Use a modern browser with WebGPU enabled (Chrome, Edge, or Firefox with `dom.webgpu.enabled`) for best frame rate; software or limited WebGPU can cause slow FPS.
- For potentially better FPS on CPU-bound work (math, culling), build the render WASM demo with SIMD: `just wasm-render-build-simd`, then `just wasm-render-serve`, and open the same URL.

## E2E tests (Playwright)

From repo root:

```bash
just e2e
```
