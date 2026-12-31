# Dimension Studio

Build a scene, let it run, cut it, render it, and take it to Blender. The Studio runs in the browser on WebGPU or WebGL2. Everything but the page around the picture is Rust: physics, geometry, textures, renderer, path tracer and file formats.

[Open it](https://antoinebou12.github.io/Dimension/editor/)

## What it does

| | |
|---|---|
| **2D and 3D** | Two spaces with solvers, tools and scenes of their own. |
| **Objects** | Bodies, soft bodies, water, ropes, joints, lights, decals and whole models from the menu "Add". |
| **Cuts** | Partial and complete, through rigid and soft bodies, ropes and springs. |
| **Breaking** | A hard hit breaks glass, stone or anything else to pieces that collide with everything. |
| **Liquids** | Water, oil, honey, ketchup, toothpaste, starch, concrete and lava, with a real surface. |
| **Terrain** | Seven kinds of land, a brush to dig and raise, or the heights of a picture. |
| **Paths** | Draw a curve on the floor, and bodies, lamps or the camera follow it. |
| **Robots** | Cars and robots with LiDAR and cameras that draw a map with SLAM. Every sensor can be mounted, moved and changed while they drive. |
| **Timeline** | Records while it runs. Replay it, jump to any moment, and go on from there. |
| **Light** | HDR skies as presets or from a file, and lights that you can take and move. |
| **Rendering** | Several shadings for the live picture, and a path tracer for the final one: right in the viewport, or as a [program for all cores](../docs/offline-rendering.md). |
| **Textures** | 16 materials from noise, UV maps with an editor view, decals, and wear where bodies really rub. |
| **Debug view** | Contacts, islands, boxes, joints and velocities. |
| **Files** | Opens glTF, USD, URDF, OBJ, STL and `.hdr`. Writes glTF and USD with the recording as animation, OBJ, STL, CSV, PNG and [tables of entities](../docs/ecs-format.md). |

How it is built, all commands and the class for JavaScript: [docs/studio.md](../docs/studio.md).

## Offline rendering

`dimension-render` turns a saved scene into a picture or an animation on all cores, without a browser. The Studio shows the command for the open scene under "File", "Render offline…":

```bash
cargo build --release -p editor --bin dimension-render
dimension-render scene.dimension.json -o out.png --size 1920x1080 --samples 256
dimension-render scene.dimension.json -o frames/ --frames 0..240 --fps 30
```

All options and the methods behind them: [docs/offline-rendering.md](../docs/offline-rendering.md).

## MCP server

With the program `dimension-studio-mcp`, an AI assistant builds a scene, runs it, looks at it and writes it to a file. It talks over stdin and stdout and needs nothing but Rust.

1. Build it once with `just build-mcp`. The first build takes some minutes, and most clients do not wait that long.
2. Open the repository with a client that reads [`.mcp.json`](../.mcp.json), and allow the server `dimension-studio`. For any other client, `just mcp-settings` prints what to paste.
3. Ask for a scene, such as "Dig a valley, let lava run into it and show me a picture after five seconds".

| | |
|---|---|
| **Find out** | `studio_schema`, `list_scenes`, `get_scene`, `get_node` |
| **Open and change** | `new_scene`, `load_preset`, `close_scene`, `edit_scene`, `undo`, `redo`, `import_asset` |
| **Simulate** | `step_simulation`, `reset_simulation`, `inspect_physics` |
| **Take out** | `render_screenshot` (3D only), `export_scene` with a file and a link |

Try `load_preset` with `lava-valley` first. [Its calls](src/mcp/calls/lava-valley.json) show how to dig in a terrain and how to pour two liquids.

`edit_scene` takes a list of [commands of the Studio](../docs/studio.md#one-command-for-everything). They count together or not at all. How the server works: [docs/studio.md](../docs/studio.md#mcp-server).

## Scenes

The menu "File" and the start window have two lists:

- **Demo scenes** show what the Studio can do. They are Rust, in [solid/scenes.rs](src/solid/scenes.rs) and [flat/scenes.rs](src/flat/scenes.rs).
- **Scenarios** show one thing each, and a test checks that it is right: the ring comes last in the rolling race, and the pendulums meet again after 30 s. They are files in [scenarios/](scenarios/), and [scenarios.rs](src/scenarios.rs) has the list for 3D and 2D.

The calls in [src/mcp/calls/](src/mcp/calls/) build the scenarios with the tools of the MCP server. Only four have no calls: an older version of the Studio made them, and a test makes sure that they still open.

A new scenario needs `src/mcp/calls/<name>.json`, a line in `scenarios.rs` and a test in [tests/scenarios.rs](tests/scenarios.rs), which also writes the file.

### Magnetic lift

Open File > Scenarios > Magnetic lift. Press Play to see which magnet can hold its own weight. In the Physics panel, use Magnetic field to hide or show the field lines.

To try it on your own rigid body, select it and open Physics > Magnet. Choose Magnet or Iron. A magnet has a north pole and a nominal pull in newtons. Iron responds to either pole. The [Studio guide](../docs/studio.md#magnets-in-3d) describes the model and its limits.

### GPU playback

Open File > Scenarios > GPU box stack and choose Simulation > Play on GPU. For 512 bodies, open File > Demo scenes > GPU rain. Pause stops GPU playback. Choose Play on GPU again to continue, or Play to switch to the CPU.

WebGPU hardware is required. The GPU solver supports free balls and boxes, uses one friction coefficient for the scene and approximates the floor with a 1024 m square. Studio reads the poses back for the viewport and recording.

### 3D joints

Open "Ragdoll drop" or "Motor crank" in File > Scenarios and press Play. To use either assembly in your own scene, choose Ragdoll or Motor drive under Prefabs.

In Ragdoll drop, a beam catches the left shin. The eleven bodies pivot on ball joints at the neck, waist, shoulders and hips. Select a knee or elbow hinge in the group to change its angle limits.

In Motor crank, select Motor in the group. At 180 °/s the crank takes two seconds per turn. Set Speed to -180 °/s to reverse it. The 1 kg arm has its center 0.3 m from the axle, so gravity exerts about 2.94 N·m when the arm is horizontal. Try starting with Torque set to 1 N·m.

The MCP preset names are `ragdoll-drop` and `motor-crank`. The corresponding `add` kinds are `ragdoll` and `motor-drive`.

## Build and test

```bash
just wasm-editor-demo      # Build the WASM and serve the site at http://localhost:3000/editor/
just test-editor           # Whole behaviors in Rust, without a browser
just e2e-editor            # The page in a browser, with Playwright
```
