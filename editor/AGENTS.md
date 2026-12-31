# editor: Dimension Studio

Build 2D and 3D scenes, simulate them, look at them, take them out as files. [docs/studio.md](../docs/studio.md) has the parts, all commands and the class for JavaScript. [README.md](README.md) is for people who use it.

## How it hangs together

```
page (wasm-demo/js) ─┐
MCP server (mcp/) ───┼─► Studio::run(command) ─► Desk ─► Solid (3D) or Flat (2D) ─► physics, render
tests ───────────────┘
```

| Path in `src/` | Role |
|---|---|
| `command.rs` | Everything that one can ask for. A menu, a key, a test and an AI assistant use the same commands. |
| `studio.rs`, `desk.rs`, `timeline.rs` | The two desks; selection, undo and recording around a space |
| `space.rs` | The trait `Space`: what 2D and 3D have in common. They share no solver. |
| `solid/` | 3D. `props.rs` fields, `catalog.rs` what can be added, `build.rs` bodies for the physics, `draw.rs` the picture, `scenes.rs` demo scenes, `land.rs` terrain, `liquid.rs` liquids, `vehicle.rs`, `sensors.rs`, `mapping.rs` and `crew.rs` robots with LiDAR and SLAM |
| `flat/` | 2D, with the same split. `matter.rs` materials, `drawn.rs` and `matter_scenes.rs` bodies of any outline, `breaking.rs` how they fall apart |
| `scenarios.rs` | The list of the scenarios of both spaces, apart from the demo scenes. See [README.md](README.md#scenes). |
| `viewport/` | Camera, picking, handles, brush. It changes nothing by itself. |
| `offline.rs`, `offline/` | The path tracer: the scene as bytes for a worker, its settings, and the program `dimension-render` for all cores, see [docs/offline-rendering.md](../docs/offline-rendering.md) |
| `mcp.rs`, `mcp/` | The MCP server: `tools.rs` has the table of all tools |

The page is plain JavaScript without a bundler: `wasm-demo/js/commands.js` has the menus and keys, `icons.js` all icons, `inspector.js` builds its fields from what Rust says.

## Rules

- A new property is one entry in `props.rs` or `fields.rs`. The page, the MCP server and the scene file take it from there. Give it a range and a unit.
- A new command goes into `command.rs`, `docs/studio.md` and, for assistants, into `COMMANDS` in `mcp/tools.rs`.
- Old scene files have to open: new fields get a default, and `tests/scenarios.rs` opens files of every version.
- Elements that a test needs have a `data-testid`.

## Commands

```bash
just test-editor         # whole behaviors, without a browser
just wasm-editor-demo    # build the page and open http://localhost:3000/editor/
just e2e-editor          # the page in a browser
just build-mcp           # the MCP server, see README.md
just render --preset materials -o out.png    # a picture without a browser
DIMENSION_WRITE_SCENARIOS=1 cargo test -p editor --test scenarios the_calls_build    # after a change in src/mcp/calls/
```
