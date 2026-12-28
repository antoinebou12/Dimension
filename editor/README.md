# editor

Interactive 3D scene, physics, and rendering editor built on top of Dimension's crates (`physics`, `collision`, `kinematics`, `geometry`, `parse`, and `algorithms`).

- **Primary target**: WebAssembly (`wasm-demo/`), served straight from the repo via `just website-dev` at `/editor/`.
- **Desktop target**: Optional SDL3 + wgpu app (`--features sdl3`).

## What it supports

- **Scene tree** with nested parent/child hierarchy (groups, shapes, imported robots, and USD Xforms).
- **Inspector** for color, material, transform, shape size, mass, static/dynamic toggle, friction, restitution, and velocity.
- **Physics settings**: rigid solver (`soft-step`, `xpbd`, `avbd`), soft solver (`vbd`, `xpbd`, `neural`), gravity, substeps, solver iterations, global friction, rolling friction, restitution, damping, sleeping, and 2D mode.
- **Render settings**: shading algorithm (`shaded`, `flat`, `wireframe`, `normals`, `contacts`), grid, axes, shadows, velocity arrows, sun direction, ambient light, and background tint.
- **Importers**: URDF (via `algorithms::robots::urdf`), ASCII USD (`.usda`), Wavefront OBJ (via `parse::obj`), and STL (via `parse::stl`).
- **Shareable links**: the full scene and settings serialize deterministically into a static `?scene=<base64url>` GET parameter with no database required.

## Build and run

```bash
just test-editor           # Rust unit and integration tests
just wasm-editor-demo      # Build WASM and serve at http://localhost:3000/editor/
just run-editor-sdl3       # Run desktop SDL3 app (requires SDL3 installed)
just e2e-editor            # Playwright browser tests
```

You can also pass a `.json`, `.urdf`, or `.usda` file to the desktop app:

```bash
cargo run -p editor --example editor_sdl3 --features sdl3 -- path/to/scene.usda
```
