# Dimension Studio

A 2D and 3D editor for simulations that runs in the browser. Physics, geometry, rendering, textures and file formats are Rust. The page around it is plain HTML, CSS and JavaScript without a framework, and it only draws what Rust describes.

## Parts

| Part | Role |
|---|---|
| `editor/` | Documents, commands, undo, timeline, the inspector as data, WASM bindings. |
| `editor/src/solid/` | The 3D space: bodies, soft bodies, fluids, lights, decals, cuts. |
| `editor/src/solid/vehicle.rs`, `sensors.rs`, `mapping.rs`, `crew.rs` | Cars and robots, LiDAR and depth cameras, and SLAM from `algorithms::robots::slam`. |
| `editor/src/flat/` | The 2D space, with documents, tools and a solver of its own. |
| `editor/src/studio.rs` | `Studio`: a desk per space, the screen and the path tracer. `wasm.rs` wraps it for the page. |
| `editor/src/desk.rs`, `timeline.rs` | Undo, selection, tools and clock around a space, and the recording. The same for 2D and 3D. |
| `editor/src/viewport/` | Camera, picking, handles, cut line. Turns the pointer into commands. |
| `editor/src/screen.rs`, `offline.rs`, `export.rs` | From a space to the graphics card, to the path tracer and into files. |
| `editor/src/offline/` | The program `dimension-render`, see [offline-rendering.md](offline-rendering.md). |
| `render/src/studio/` | The renderer. The same WGSL runs on WebGPU and on WebGL2. |
| `physics/src/flat/` | 2D rigid bodies with their own contacts and solver. |
| `physics/src/inspect.rs` | Contacts, islands and boxes of the 3D world, for the debug view. |
| `geometry/src/uv.rs`, `decal.rs` | UV unwrapping, and projection of decals. |
| `algorithms/src/rendering/sky.rs` | HDR skies: air that scatters light, clouds, rooms, `.hdr` files, upscaling, spherical harmonics, sampling. |
| `algorithms/src/rendering/mesh_tracing.rs` | Path tracer for triangles, with photon mapping, for offline pictures. |
| `algorithms/src/mechanics/micro_wear.rs` | Wear at the peaks that really touch. |
| `exchange/` | glTF, USD, OBJ, STL, PNG and the ECS format. Knows nothing of the editor. |
| `editor/src/mcp/` | MCP server: an AI assistant builds scenes with the same commands. |
| `editor/wasm-demo/` | The page. |

## One command for everything

Menus, keys, undo, tests and the MCP server all call `run` with one JSON object. It returns JSON, or fails with a message for people. Every command that changes the document can be undone, except where noted.

| `type` | Fields | Effect |
|---|---|---|
| `new_scene` | `space?` | Empty scene with a floor, a sun and a sky. |
| `load_preset` | `name`, `space?` | A demo scene or a scenario from the catalog. Its space becomes active. Some names exist in both spaces: `space` chooses, or else the active one comes first. |
| `mix_preset` | `name`, `offset: [x, y, z]` | Appends a preset or scenario of the active space to the current scene, shifted by `offset` metres, and selects its roots. The current world settings stay. Links inside the copy point inside the copy. Returns `{ids}`. 2D ignores `z`. |
| `load` | `json` | A scene file (`v2` or `v3`). |
| `space` | `space: "3d" \| "2d"` | Changes the active space. Both keep their document. Not undone. |
| `undo`, `redo` | | |
| `select` | `ids`, `mode?: "replace" \| "add" \| "toggle"` | Not undone. |
| `select_all` | | Not undone. |
| `add` | `kind`, `at?`, `name?`, `set?: {path: value}` | Adds something from the catalog, resting on the point `at`, and selects it. `set` changes its properties in the same step. It still rests there with another size, and if one property is wrong, nothing is added. A LiDAR, a camera or SLAM goes onto the selected vehicle or robot arm. Returns `{ids}`. |
| `batch` | `commands: [...]`, `label?` | Runs a list as one step of undo. If one fails, none of them stays, the message names its number, and a running simulation goes on. Returns the list of results. |
| `duplicate`, `delete` | `ids?` | The selection, if `ids` is missing. |
| `rename` | `id`, `name` | |
| `reparent` | `id` or `ids`, `parent: id \| null` | Everything stays where it is. Fails if it would make a loop. |
| `group`, `ungroup` | `ids?` | Puts objects into a new group, or takes groups apart. Returns `{ids}` of the group, or of what it held. |
| `show`, `lock` | `id`, `value` | |
| `set` | `path`, `value`, `id?` | Changes one property of an object, or of the scene if `id` is missing. Paths that start with `tool.` are options of the tools, without undo. Dragging one slider is one step of undo. |
| `set_all` | `path`, `value`, `ids?` | Changes one property of several objects, or of the selection, as far as they have it. Returns `{changed}`. |
| `draw` | `points`, `holes?`, `smooth?`, `material?`, `name?`, `id?`, `cut?` | 2D: makes a body of an outline in the world, see [Drawing](#drawing-in-2d). With `id`, that body gets the outline. With `cut`, the outline goes out of `id`, or out of what it touches. Returns `{ids}`, or `{cut, pieces, message}`. |
| `cut` | 3D: `origin`, `normal`, `into?`, `depth?`, `until?`, `kerf?`, `ids?`. 2D: `from`, `to`, `depth?`, `until?`, `ids?` | `depth` from 0 to 1 is the share of the body that the blade goes through, in the direction `into`. 1 is a complete cut. `until` is a point where the blade stops, in place of `depth`. `kerf` is the width of the blade. Returns `{complete, partial, soft, joints, springs, pieces, message}`. |
| `joint` | `a`, `b`, `kind: "hinge" \| "motor" \| "fixed" \| "spring"`, `anchor?`, `axis?`, `limits?: [low, high]` | Connects two bodies. 3D also has `"ball"`, and 2D has `"distance"` and `"cord"`. Returns `{ids}`. |
| `path` | `points: [[x, y, z], ...]`, `id?`, `closed?` | 3D: draws a curve, or adds points to the end of the path `id`. Objects follow it with their properties `follow.*`. Returns `{ids}`. |
| `sculpt` | `points: [[x, y, z], ...]`, `id?`, `brush?: "raise" \| "lower" \| "smooth" \| "flatten"`, `radius?`, `amount?` | Moves a brush over fixed Hills in 2D (world x, y, 0) or terrain in 3D (world x, y, z). `amount` is in meters to raise or lower, and a share from 0 to 1 to smooth or flatten. |
| `heights` | `count: [x, z]`, `heights: [...]`, `id?` | 3D: gives a terrain these heights in meters, row after row along x. |
| `boolean` | `a`, `b`, `op: "union" \| "difference" \| "intersection"` | |
| `fracture` | `id?`, `pieces`, `seed?` | Breaks a body into pieces. |
| `unwrap` | `id?`, `method: "charts" \| "box" \| "planar" \| "cylinder" \| "sphere"` | New texture coordinates. |
| `smooth`, `subdivide`, `decimate`, `remesh`, `tetrahedralize` | `id?`, `amount?` | Mesh tools. |
| `texture` | `id?`, `recipe`, `slot?` | Makes a texture from noise and puts it on the material. |
| `play`, `pause`, `reset` | | Not undone. |
| `step` | `count?`, `budget_ms?` | At most 10 000 steps. Stops early when the time is used up. Returns `{steps, time, ms}` with the steps really done. Not undone. |
| `timeline` | `enabled?`, `loop?`, `speed?`, `clear?` | Settings of the recording. Not undone. |
| `seek` | `frame` or `time` | Shows a recorded frame, or the one nearest to a time in seconds. Not undone. |
| `replay` | | Plays the recording from its start. Counts as one replay. Not undone. |
| `resume` | | Goes on simulating from the frame that is shown, and forgets the later frames. Not undone. |
| `set_profile` | `id?`, `samples: [[x, y], ...]` | Set local elevations on the exported 2D Hills grid. An empty array clears edits. |
| `set_profile3d` | `id?`, `heights: [y, ...]` | Set local terrain heights in row order, x first. An empty array clears edits. |
| `field` | `point: [x, y, z]`, `field`, `radius`, `strength`, `direction?` | Apply one step at rigid body centers or read the nearest body with `probe`. |
| `tool` | `name: "select" \| "move" \| "rotate" \| "scale" \| "cut" \| "grab" \| "decal" \| "path" \| "sculpt" \| "field" \| "draw"` | `sculpt` and `field` work in both spaces. `path` belongs to 3D, `draw` to 2D. Not undone. |
| `view` | `name: "home" \| "camera" \| "focus" \| "top" \| "front" \| "right" \| "perspective" \| "orthographic" \| "free"` | `free` goes back from the camera to where the view was. Not undone. |
| `camera_from_view` | | 3D: the camera of the scene takes the place of the view. Makes a camera if there is none. |

Messages name the field, the value and the allowed range, for example `physics.mass: -2 is not between 0.001 and 100000`, so that a person or an assistant can correct the call.

## The class `Studio`

In Rust the same functions are methods of `editor::Studio`, with plain Rust types. Several of them can live side by side. The WASM class only wraps them.

```js
import init, { Studio } from "./pkg/editor.js";
await init();
const studio = new Studio();
studio.run('{"type":"add","kind":"sphere"}');   // string in, string out, throws an Error with a message
```

| Function | Result |
|---|---|
| `run(json)` | Runs a command. |
| `catalog()` | JSON for the active space: what can be added, skies, shadings, texture recipes, export formats. The demo scenes (`presets`) and the `scenarios` of both spaces, each with its `space`. |
| `state(known?)` | JSON: scene tree, selection, tool, timeline. Read it again when `revision()` changes. With the last `tree_key`, the tree is left out while it is the same. |
| `revision()` | Number that grows with every change of `state` or of the document. |
| `pictureKey()` | Text that stays the same as long as the path tracer would draw the same picture. Selecting something does not change it. |
| `inspect(tab, id?)` | JSON: the fields of one tab of the inspector, for the selection or for `id`, without selecting it. |
| `stats()` | JSON: counters and times. Cheap enough for every frame. |
| `bodies()` | JSON list of everything that can move, as it is at this step: `{id, name, position, rotation, velocity, spin, awake, island}`. |
| `document(space?)` | The scene file as readable JSON, of the active space or of the one that is named. |
| `restore(json)` | Opens a scene in its space as it was left: no step of undo, and the active space stays. |
| `tick(ms)` | Advances the simulation or the replay by the time that passed. |
| `attach(canvas, backend)` | Promise. `backend` is `"auto"`, `"webgpu"` or `"webgl2"`. A canvas keeps its first kind of context, so changing the backend needs a new canvas. |
| `resize(width, height, scale)` | CSS pixels and device pixel ratio. |
| `draw()` | Draws the viewport. |
| `polish()` | Paints a sharper sky for some milliseconds. Call it in frames without `draw()`. `true` if the viewport should be drawn again. |
| `drawCamera(id?)` | Draws what a camera sees, for a small picture: the one of the scene, or the camera `id`. `false` if there is no camera. Call `draw()` in the same task. |
| `maps()` | JSON list with a report for each SLAM: `{id, robot, sensor, name, error, wheel_error, key_frames, loops, version, corner, cell, size, places}`. Lengths are meters. `places` are the true one, the one of the wheels alone and the estimate, each as `[x, z, angle]`. |
| `mapPicture(id)` | RGBA of a map from above, `size` cells wide and high. |
| `mapLines(id)` | `Float32Array` of `x1, z1, x2, z2, kind`: 0 the true way, 1 the way of the wheels, 2 a link between key frames, 3 a link that closes a loop. |
| `setFlying(on)`, `fly(right, up, ahead)` | While flying, dragging turns the head. `fly` moves the view by meters. |
| `pointer(kind, x, y, button, buttons, keys)` | `kind` is `"down"`, `"move"`, `"up"`, `"double"` or `"leave"`; `keys` has the bits shift 1, control 2, alt 4. Returns JSON `{changed, cursor, popover, message, readout}`. `popover: {id, x, y}` asks for the window of a clicked object, `readout` is the size of the present drag, such as `1.25 m`, and what does not apply is `null`. |
| `place(x, y)` | `[x, y, z]` of the scene under a point of the viewport, or an empty array. For dropping something there. |
| `wheel(delta, x, y)` | Zoom. |
| `project(id)` | `[x, y]` of an object in CSS pixels, or an empty array. |
| `importFile(name, bytes)` | Adds or opens a file by its ending. Returns JSON `{ids, message}`. |
| `exportFile(format, options)` | `Uint8Array` of the file. `options` is JSON: `{animation, fps, textures, texture_size, selection}`, all optional. `png` is the picture of the path tracer. The page saves the one of the viewport from its canvas. |
| `texturePixels(recipe, size)` | RGBA of a texture recipe, for previews. |
| `skyPixels(name, width, height)` | RGBA of a sky, for previews. |
| `uvLines(id)` | `Float32Array` of pairs `u, v` for each edge of the UV map. |
| `markFace(id, x, y, onMap)` | Marks a triangle of the UV map in the viewport: the one at `u, v`, or without `onMap` the one under a point of the viewport. Where several lie over each other, the next call at the same place takes the next one. Returns its number, how many triangles share its place, and the `u, v` of its three corners, or an empty array. |
| `forgetFace()` | Takes that mark away. |
| `offlineScene()` | `Uint8Array` with what the path tracer needs of the present state: camera, triangles, materials, lights, sky. For a worker with an instance of its own. |
| `offlineStart(options, scene?)` | Prepares the path tracer, for the present state or for the bytes of `offlineScene`. `options.camera` shows the scene without moving the view of the person: `{eye, target, fov}` with degrees, or `{view: "top" \| "front" \| "right" \| "all"}`. |
| `offlineSample(ms)` | Traces for some time. Returns JSON `{samples, target, progress, noise, done, rays, ms, width, height}`. |
| `offlinePixels()` | RGBA of the picture so far. |
| `offlineCommand(file, output, frames, fps)` | The command that renders a saved file like the path tracer here, with all settings, the camera and the time. `frames` is for an animation. |
| `offlineFilm()` | `Uint8Array` of a `.dimshot` file: the recording for `dimension-render`. |

### `state()`

```json
{
  "space": "3d", "name": "Box stack", "revision": 12, "dirty": true,
  "can_undo": true, "can_redo": false, "undo_label": "Move Box 2",
  "tool": "select", "selection": [3], "playing": false, "camera_view": false, "flying": false,
  "edits": 7, "tree_key": 81274,
  "tree": [{ "id": 1, "parent": null, "name": "Floor", "kind": "ground", "icon": "ground",
             "group": "environment", "visible": true, "locked": false, "color": "#8892a6" }],
  "tabs": [{ "id": "object", "label": "Object", "icon": "cube" }],
  "timeline": { "enabled": true, "mode": "live", "frame": 120, "frames": 240, "time": 2.0,
                "duration": 4.0, "replays": 3, "loop": false, "speed": 1.0, "start": 0.0,
                "markers": [{ "frame": 90, "time": 1.5, "kind": "cut", "label": "Cut" }] }
}
```

`group` is one of `environment`, `light`, `rigid`, `mesh`, `soft`, `fluid`, `joint`, `decal`, `empty`. `mode` is `live` or `replay`. Tabs depend on the space and on the selection: `object`, `material`, `physics`, `mesh`, `uv`, `light`, `decal` for a selection, and always `world` (simulation), `sky`, `render`, `offline`, `debug`. The tab `tool` has the options of the active tool, such as the depth of a cut or the grid for moving, and is shown next to the tool.

### `catalog().textures`

```json
[{ "id": "wood", "label": "Wood", "icon": "wood", "decal": false, "recipe": { "kind": "wood", "seed": 1, "scale": 4 },
   "fields": [{ "path": "scale", "label": "Size", "type": "slider", "value": 4, "min": 1, "max": 32, "step": 0.1 }] }]
```

The `path` of these fields is a key of the recipe. The page changes the recipe itself, shows it with `texturePixels` and sends it with the command `texture`.

### `inspect(tab)`

```json
{ "title": "Box 2", "icon": "cube", "sections": [{ "id": "transform", "label": "Transform", "icon": "move",
  "fields": [{ "path": "transform.position", "id": 3, "label": "Position", "type": "vector", "value": [0, 1, 0],
               "min": -100, "max": 100, "step": 0.01, "unit": "m", "hint": "Center of the object" }] }] }
```

`type` is one of `number`, `slider`, `toggle`, `choice` (with `options: [{value, label, icon?}]`), `color` (`#rrggbb`), `vector`, `text`, `texture` (a recipe, or `null`), `info` (read only) or `button` (with `command`, which goes to `run`). A field may have a `default`, so that the page can offer to set it back. To change a field, send `{"type": "set", "id": field.id, "path": field.path, "value": …}`. A field without `id` belongs to the scene; `{"type": "set", "path": "name", "value": …}` renames it.

### `stats()`

```json
{ "time": 2.0, "steps": 120, "nodes": 9, "bodies": 7, "awake": 4, "particles": 240, "soft_bodies": 1,
  "tets": 96, "joints": 0, "contacts": 18, "islands": 3, "energy": 12.5, "solver": "soft-step",
  "frame": 120, "frames": 120, "replays": 0, "step_ms": 0.8, "build_ms": 0.3, "draw_ms": 0.4, "sky_ready": true,
  "gpu": { "backend": "webgpu", "adapter": "NVIDIA", "ms": 1.2, "draw_calls": 14, "triangles": 8200, "bytes": 52428800 },
  "wasm_bytes": 33554432, "recording_bytes": 1048576, "recording_limit": 201326592, "recording_stride": 1 }
```

`sky_ready` is false while a sharper sky is still being painted. The page adds frames per second and the memory of JavaScript. Browsers do not tell a page the load of the whole computer.

## Recording

The timeline keeps the pose of everything that moves for each step. What did not change is shared between frames and counted once. At `recording_limit` every second frame goes, and from then on only every second step is kept, which `recording_stride` tells. So frames are not evenly spaced, and the page places everything by time.

Settings, looks, names and the tree change nothing about the past, so the recording stays. A change of the bodies during a replay goes on from the frame that is shown and forgets the later ones, unless the command fails. With `timeline: {enabled: false}` nothing is copied at all.

## The page

On a touchscreen, drag to orbit in 3D. Slide two fingers together to pan or pinch to zoom. Studio samples both fingers together before drawing and applies any remaining movement when a finger lifts.

`js/bridge.js` is the only file that talks to Rust. `COMMANDS` in `js/commands.js` has every action once, with its icon, its key and the part it belongs to: menus, keys, the palette (`Ctrl+K`) and the window of shortcuts read it, so a new entry shows up in all of them. `editor/#shortcuts` opens that window from a link.

The physics panel (`js/physics.js`) shows fields of `inspect("world")` and `inspect("debug")`. Its presets are fields of type `button` whose `command` is a `batch` of `set`. Setting `world.solver` also sets the substeps and iterations that suit the new solver, for the same quality.

The key `U`, or the button in the head of the tab Material, opens the UV map beside the viewport (`js/uv.js`). A click on the map or on the object marks one triangle in both.

`js/collision.js` switches collision off for all selected bodies. In 3D the property `physics.collides` is one of `all`, `others`, `same` and `none`, in 2D it is `true` or `false`. A body without collision passes through everything, so it falls through the floor. Joints and gravity still move it.

The page keeps the scene of each space in the browser (`js/store.js`), and brings both back at the next visit.

## 2D and 3D are separate

They share the commands and nothing else. The 3D space uses `physics::PhysicsWorld` with boxes, balls, capsules and convex hulls. The 2D space uses `physics::flat::World`: polygons, contacts by clipping edges, one angle instead of a quaternion, and cuts along a line through a polygon. Each has its own document, catalog, inspector and scenes.

## Drawing in 2D

A point of an outline is `[x, y]` for a corner. `[x, y, hx, hy]` is a round point: the line leaves along the handle `(hx, hy)` and arrives from the other side, so two neighbors make a cubic Bézier curve. Two more numbers give the handle behind another direction. `editor::outline` turns this into corners that are close enough together to look round, and a line drawn by hand into few points: the largest loop counts, sharp turns stay corners, and the rest gets handles.

An outline may have corners that point inside, and holes. The solver only knows convex parts, so `physics::flat::region_parts` first joins each hole to the outline with a bridge of no width, then cuts off ears, and joins triangles again as long as the parts stay convex.

The tool `draw` (key `E`) has five kinds of outlines and nine materials, `tool.draw.shape`, `tool.draw.material` and `tool.draw.cut`. It also moves the points of the selected body: drag a point or a handle, press on the line for a new point, double click to make a corner round, and control with a click takes a point away.

## Materials in 2D

`physics.material` is steel, wood, ice, rubber, glass, stone, foam or paper. It sets the density, the friction, the bounce, the rolling, the drag of the air, the strength and the look, and each of these can be changed afterwards. `plain` sets the numbers of a new body.

`physics.breaks`, `physics.strength` and `physics.pieces` work as in 3D, only in the plane. The speed of a hit is the push of the contact, divided by the mass of the body. Wood breaks into splinters along its length, glass and ice into shards that point away from the hit, and the others into lumps. A cut or a new joint makes objects of the pieces, because a change needs them in the document.

## Cuts

A cut takes a thin slab out of the body and then counts the loose parts. One part means that the cut was partial: the body stays whole, with a slit. More parts are more bodies, each with the mass, the center and the inertia of its own shape, and all of them together keep the momentum. So a second partial cut that meets the first one separates the body.

## Breaking

A body with `physics.breaks` falls to pieces when a hit changes its speed by more than `physics.strength`, in m/s. The solver gives the push of each contact, and `fracture_criterion` weighs what goes along and across. `geometry::shatter` cuts the body into Voronoi cells, small ones near the hit. The rest of the push goes back to both bodies, because the body gave way before it arrived. The pieces live only in the running simulation: the document keeps the whole body, so `reset` makes it whole again.

## Magnets in 3D

Open File > Scenarios > Magnetic lift and press Play. Each magnet has a nominal pull of 150 N. The 10 kg magnet stays on the iron plate and the 20 kg magnet drops. In the Physics panel, toggle Magnetic field to show or hide the lines. They start red at the north pole and turn blue toward the south pole.

Select a rigid body and set `physics.magnet` to `magnet`, `iron` or `none`. The north pole (`physics.north`) follows the chosen face as the body turns. Pull (`physics.pull`) is the nominal holding force in newtons against thick iron. The inspector shows the force and the field from other bodies in milliteslas.

The solver samples each body with dipoles and computes induced moments for up to 96 iron samples in the strongest fields. It splits a step into up to four parts for strong interactions. The [magnets demo](../demos/wasm-demo/magnets/index.html) explains the approximation.

## Liquids

A liquid is a block of drops. `water.liquid` picks water, oil, honey, ketchup, toothpaste, starch in water, concrete or lava, and sets the numbers behind it:

- `water.thickness` is the viscosity in Pa·s. `physics::fluid` solves for it implicitly, so honey needs no smaller steps than water.
- `water.yield_stress` holds the liquid like a solid below a stress in Pa, and `water.power` makes it thinner or thicker when it is stirred.
- `water.temperature`, `water.cooling` and `water.decade` let lava lose heat at its surface and get stiff.

Two liquids push each other aside. They do not mix, and no heat goes from one to the other.

`geometry::LiquidSurface` puts a surface around the drops. The live renderer takes light away along the way through the liquid, and the path tracer bends and colors it. `water.drops` shows the drops instead, and `debug.fluid` colors them by speed, crowding, thickness or heat.

[Its page](../demos/wasm-demo/thick-fluids/index.html) explains the forces.

## Terrain

Press B for Sculpt. Drag over unlocked fixed Hills or a terrain. Control digs and Shift smooths. The pointer samples the stroke every quarter of the radius in meters. Each raise or lower sample moves the center by 0.4 times Strength times that spacing. In 2D the pointer can raise the surface at most 5 cm per batch and cannot dig below local y = -0.99 m. Smooth blends neighboring heights. Flatten uses the starting height. Escape cancels a stroke. Undo restores the ground while the vehicle keeps its motion.

Select one of these surfaces and choose File, Export selected profile as CSV (`profile_csv`). The columns in a `.profile.csv` file are `x_local_m,y_local_m` or `x_local_m,z_local_m,y_local_m`. Keep the same rows and grid coordinates and edit only the final elevation. Import accepts up to 12 MiB. The scene JSON keeps editable offsets. A static GLB bakes the surface into the mesh. Rigid animation tracks cannot replay changing terrain.

Press Q for Local field. Hold to apply `gravity`, `repel`, `pressure`, `wind` or `vortex` in m/s². Click for an `impulse` in N·s or hover with `probe` to read the count, distance and speed. Strength falls linearly to zero at the radius. Pressure falls quadratically. Wind defaults to positive x. The vortex turns around z in 2D and y in 3D.

A terrain is a table of heights over a block. `shape.land` picks how it is made and `shape.seed` changes it. The brush of `sculpt` and a picture from the menu "Object" go on top. What was dug stays when the numbers of the land change.

`collision::HeightField` looks only at the triangles below a body, so a large terrain costs no more than a small one. It has no underside: what gets below the surface is pushed up. [Its page](../demos/wasm-demo/terrain/index.html) shows which triangles are looked at.

## Path tracer

"Render image" makes a picture of any size in the background. "Path traced view" (key 7) draws the viewport itself this way: it waits until nothing changes, then the picture gets clearer over the live one. Both use the settings of the tab `offline`. `offline.quality` sets samples, bounces and caustics together: `draft`, `good`, `fine` or `glass`.

`crew.js` shares a picture between up to eight workers. Each has a WASM and a copy of the scene of its own, because the website cannot give them a common memory, and traces every n-th tile (`Tracer::share`). They send only tiles that changed. At the end one worker gets the sums of the others (`Tracer::join`) and takes the noise out, so the picture is the same as from a single worker. If only the camera moves, the workers keep the scene and its ray tree (`Tracer::aim`), and the new picture starts at once.

## Paths

A path is a few points and a kind of curve: straight, smooth (through the points) or loose (a B-spline near them). `geometry::path::Route` turns it into short lines with a table of lengths, so that everything on it has an even speed.

Rigid bodies, groups, lights and cameras can follow a path, with everything below them in the tree. `follow.path` is the id of the path. The others are `follow.speed` in m/s, `follow.start` from 0 to 1, `follow.height`, `follow.turn` and `follow.back`. A body on a path is moved by its speed and not by jumps, so it pushes, carries and wakes what it touches, and nothing stops it. Where it is depends only on the time, so a replay ends at the same places. Dragging it moves its start along the path.

While the view is that of the camera, it goes along when the camera follows a path. Turning or moving the view lets go.

## Looks

- **Shading**: `render.shading` is the style of the whole scene, and `material.shading` the one of an object. `"scene"` follows the scene. Objects with the same mesh still go into one draw call, because the style is a number of the instance. Styles with ink also draw borders, and those of an object end at that object.
- **Skies**: a picture with 256 × 128 pixels lights the scene at once. For some milliseconds per frame, a painter then works on sharper ones: one with 1024 × 512 pixels for mirrors and exports, and one for the background, with 1024 and 2048 pixels around the horizon, and 4096 for rooms. The largest ones look again only at the borders of the one before. The background shader adds what a picture of the whole horizon is too coarse for: noise moves the borders of the clouds and the light on their lumps, and the hills, the trees on them, the sun, the moon and the stars are drawn for each pixel of the screen. See the page `demos/sky`. A `.hdr` file with fewer than 2048 pixels is enlarged along its borders.
- **Clouds and fog**: boxes with noise (`cloud.*`). The shader walks through the box, `cloud.steps` steps along each ray. They have no body, and the path tracer leaves them out.
- The ground fades into the horizon from `shape.size` on, and goes on forever for the physics.

## Robots

The group "Robots" of the menu "Add" has a car, a robot, a LiDAR and SLAM. A sensor is an object like any other. It belongs to the object above it in the tree and moves with it, so it can be dragged, turned, copied, moved to another vehicle, or mounted on the hand of a robot arm.

- **Vehicles** drive along a path, explore by themselves, or stand still: `vehicle.drive`, `vehicle.path`, `vehicle.speed`, `vehicle.turning`.
- **LiDAR** casts real rays at the shapes of the physics: `lidar.beams`, `lidar.channels`, `lidar.fov`, `lidar.vertical`, `lidar.range`, `lidar.rate`, `lidar.noise`.
- **Cameras** measure distances too when `camera.depth` is more than 0 beams.
- **SLAM** uses one of the sensors of its robot (`slam.sensor`) and wheels with an error (`slam.wheel_error`). `slam.method` chooses what it trusts: the wheels alone, also the scans, or also the loops. It never sees the true place, which is only there to compare. The map is flat, so it is less exact on a terrain.

All of it acts while the simulation runs. A change that the old map would not fit, such as another sensor or another size of its cells, starts a new map. What the robots know is part of every recorded frame, so an earlier moment shows the map of that moment, and going on from there gives the same map again.

The scenes "Mapping a city" and "Mapping a flat" show it. The [page about SLAM](https://antoinebou12.github.io/Dimension/demos/slam/) explains the algorithm.

## Files

| Format | Contents |
|---|---|
| `.dimension.json` | The whole document, to open it again. |
| `.glb` | Meshes, materials, textures, lights and the timeline as animation. Soft bodies become morph targets. |
| `.usda`, `.usdz` | The same as a USD stage, with time samples and `UsdPhysics` bodies. |
| `.ecs.json` | Entities and components in tables, see the page `demos/ecs`. |
| `.obj`, `.stl` | Meshes at the present frame. |
| `.png` | The viewport, or the picture of the path tracer. |
| `.csv` | Poses and velocities of all bodies at each step. |
| `.dimshot` | The recording for the program [`dimension-render`](offline-rendering.md), which makes pictures and animations on all cores. |

## MCP server

Start it as [the README of the editor](../editor/README.md#mcp-server) says; `.mcp.json` at the root of the repository has the settings.

`editor/src/mcp.rs` speaks the protocol, one JSON-RPC message per line: revision 2026-07-28 without a handshake, and 2025-11-25, 2025-06-18 and 2024-11-05 with one. `mcp/tools.rs` is the table of all tools and of the commands of `edit_scene`, `mcp/params.rs` checks arguments and writes their JSON schemas, and `mcp/adapter.rs` is the only file that knows the Studio.

- Each open scene is a `Studio` of its own, with its own undo. At most 16 are open. A tool without `scene_id` works on the one that was opened last.
- `studio_schema` with a `kind` and `get_node` return the fields of `inspect`, so a new property needs no change in the server.
- `edit_scene` is one `batch`. It refuses fields that a command does not have.
- `step_simulation` warns if a body is below the floor or the energy grew. If a number is not finite any more, it resets and returns an error.
- `render_screenshot` uses the path tracer for up to about 10 s and says how many samples it reached. It draws no 2D scenes.
- Files are written only to an `output_path`, and replaced only with `overwrite`. `import_asset` takes text and reads no files.
- Resources: `studio://schema`, `studio://scene`, `studio://stats`, `studio://scene/{scene_id}`, `studio://scene/{scene_id}/stats` and `studio://scenario/{name}`.

## Tests

- `cargo test -p editor`: whole behaviors through `run`, without a browser. `tests/desk.rs` plays, scrubs and edits a recording in a random order.
- `just e2e-editor`: the page in Chromium. `window.DimensionStudio` offers `run`, `state` and `stats` to tests and scripts.
- Elements that tests use have a `data-testid`.
