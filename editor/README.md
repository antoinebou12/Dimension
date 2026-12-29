# editor (Dimension Studio)

Interactive 2D/3D scene, physics, and rendering studio built on top of Dimension's crates (`physics`, `collision`, `kinematics`, `geometry`, `parse`, and `algorithms`) with **zero extra external dependencies**.

- **Primary target**: WebAssembly (`wasm-demo/`), served straight from the repo via `just website-dev` at `/editor/`.
- **Desktop target**: Optional SDL3 + wgpu app (`--features sdl3`).
- **MCP server**: Zero-dependency stdio JSON-RPC 2.0 binary (`dimension-studio-mcp`) for AI-driven scene authoring, physics auditing, Mist PNG screenshots, and export.

## What it supports

- **Modern desktop-app UI/UX**: `File / Edit / View / Scene / Help` menu bar, inline SVG Scene Tree icons, vibrant indigo/teal/amber/violet theme, light & dark modes, and responsive 375px mobile layout.
- **Switchable WebGPU + WebGL2 viewport**: uses WebGPU when available (with `depth24plus` depth buffer) and falls back cleanly to WebGL2 with Rust-generated procedural albedo and Sobel bump normal maps (`none`, `noise`, `checker`, `wood`, `brick`, `grid`).
- **True 2D & 3D scenes**: distinct XY-plane 2D solver mode with the **Drag 2D** live spring constraint, plus full 3D rigid/soft/fluid presets.
- **Solvers & overlays**: six rigid solvers (`soft-step`, `pbd`, `xpbd`, `avbd`, `cg`, `cr`), soft solvers (`vbd`, `xpbd`, `neural`), soft self-collision toggle, directional asymmetric friction (`mu_forward`, `mu_backward`), built-in **Contact Clusters** (`algorithms::mechanics::manifolds::cluster_contacts`), and **Union-Find Simulation Islands**.
- **Robotics, characters, and CSG**: stiff PD / analytical 2-link IK URDF robot arm with editable 3D waypoint path (`Path` tool), muscle-driven **Stick Figure**, fast 16x16x16 **Voxel CSG** booleans with smoothing and one-click **Convert to Soft Tet**.
- **Lights, Cameras, and Offline Mist Render**: placeable scene lights and switchable cameras feeding a pure-Rust raytracer (`offline_render.rs`) with soft shadows, glossy reflections, bump perturbation, exponential atmospheric mist, and zero-dependency PNG export.
- **Importers & shareable links**: URDF, ASCII USD (`.usda`), Wavefront OBJ, binary/ASCII STL, and static `?scene=<base64url>` share links with no database required.

## MCP Server (`dimension-studio-mcp`)

Build and run the stdio MCP server (protocol version `2024-11-05`):

```bash
cargo build -p editor --bin dimension-studio-mcp
```

Example MCP client config:

```json
{
  "mcpServers": {
    "dimension-studio": {
      "command": "cargo",
      "args": ["run", "--quiet", "-p", "editor", "--bin", "dimension-studio-mcp"]
    }
  }
}
```

### Tools (19) & Resources (3)

- **Resources**: `studio://schema`, `studio://scene`, `studio://stats`
- **Scene & assets**: `studio_schema`, `load_preset`, `new_scene`, `get_scene`, `add_node`, `update_node`, `delete_node`, `duplicate_node`, `add_builtin_model`, `mesh_edit`, `import_asset`
- **Physics & robotics**: `set_physics`, `set_robot_path`, `step_simulation`, `reset_simulation`, `inspect_physics`
- **Rendering & export**: `set_render`, `render_screenshot` (returns PNG MCP `image` block + optional file save), `export_scene` (writes `.dimension.json` + `?scene=` share URL)

## Showcase Scenarios (`editor/scenarios/`)

Generated and audited end-to-end through `dimension-studio-mcp`:

- `asymmetric-friction-race.dimension.json` (2D opposing ratchet sliders, draggable stack, pendulum)
- `stiff-urdf-pick-place.dimension.json` (stiff PD URDF arm tracing a 5-point 3D waypoint arc)
- `voxel-csg-soft-drop.dimension.json` (carved voxel CSG boolean converted to deformable FEM soft tet)
- `muscle-runner-gallery.dimension.json` (muscle-driven stick figure with studio lighting and pillars)

## Build and run

```bash
just test-editor           # Rust unit, MCP stdio, and showcase scenario tests
just wasm-editor-demo      # Build WASM and serve at http://localhost:3000/editor/
just run-editor-sdl3       # Run desktop SDL3 app (requires SDL3 installed)
just e2e-editor            # Playwright browser tests
```
