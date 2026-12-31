# render — Architecture and usage

**render** is a 2D/3D rendering engine in the Dimension repo. It uses wgpu for GPU rendering and mathlib for all CPU math (transforms, MVP, world matrix chain, orthographic or perspective camera). WASM-first; platform code is separated for web (canvas, requestAnimationFrame) and native (winit).

The short version is [render/AGENTS.md](../render/AGENTS.md). Quick build/run: [render/README.md](../render/README.md). Public API docs follow the Rust skill doc-* rules; see [mathlib/AGENTS.md](../mathlib/AGENTS.md#documentation).

## Architecture

- **Platform**: Entry point and event loop. `wasm` — canvas element and `request_animation_frame`. `native` — winit window. `sdl3` — optional SDL3 platform via `run_sdl3()` (requires SDL3 installed).
- **Scene**: Hierarchical world built on mathlib `Tree`. `World` holds the scene tree; entities have `Transform`, `Primitive`, and `NodeData`. Parent/child structure is exposed via [`World::root_entity`], [`World::children`], [`World::parent`], and [`World::entities_dfs`]. World matrix chain and transforms use mathlib (MVP, orthographic). The same structure can be saved to bytes (see Serialization below).
- **Studio renderer** (`studio`): `StudioRenderer` draws triangles with wgpu, see [The picture](#the-picture). `Engine` turns the entities of its world into the instances of this renderer: one mesh for each different `Primitive`, and one instance for each entity.
- **Backend**: `Camera` for view and projection (mathlib orthographic or perspective via `Projection`), the triangles of the shapes (`backend::mesh`), and the chain of world matrices (`backend::math_prep`).
- **Queries**: The **cull** module provides frustum and AABB types and tests; the **spatial** module provides a BSP tree for spatial queries; **pick** uses BSP for ray traversal and ray–segment for line/curve primitives.
- **UI**: Optional wgpu-rendered 2D layer (`UiLayer`) with semi-transparent windows, buttons, sliders, checkboxes; light/dark theme. Rendered in a second pass with alpha blending after the scene. The demos do not use it: the web pages have HTML controls, and the desktop versions have keys.

## Main types

| Type | Role |
|------|------|
| `Engine` | Holds the window or canvas, a `StudioRenderer`, multiple `World`s with an active index, `Camera`, `settings`, `lights`, `ground`, `materials`, optional `UiLayer`. Use `world()`, `world_mut()` for the active world; `set_active_world`, `selected_entity` for the shape with the handles. `Engine::headless` needs no window. |
| `run` | Platform entry: takes window/canvas and runs the engine loop. |
| `World` | Scene graph (mathlib tree); entities with `Transform`, `Primitive`, `NodeData`. Use `root_entity()`, `children(id)`, `parent(id)`, `entities_dfs()` to traverse. Can be saved to bytes. |
| `StudioRenderer` | wgpu device, meshes, textures, sky and the passes of a picture. Works without the rest of the crate. |
| `Camera` | View and projection (mathlib). Use `Camera::new` for orthographic or `Camera::new_perspective` for perspective; see `Projection` enum. |
| `UiLayer` | Optional UI layer: windows, buttons, sliders, checkboxes; theme (light/dark); hit-test and input. |
| `Theme` | Light or dark semi-transparent color set for UI. |
| `Transform`, `Primitive` | Scene components. |
| `Transform::rotation_quat` | Optional quaternion rotation; when `Some`, used for the model matrix instead of Euler `rotation` (avoids gimbal lock). Prefer when syncing from kinematics or when rotating via gizmo. |
| `Vertex` | Vertex format for mesh data. |
| `FrameStats` | Per-frame statistics (FPS, CPU/GPU time, element count). Set by platform after each frame; see [Statistics](#statistics). |
| `press_key`, `KEYS`, `FrameClock` | What the desktop demos share: a key for each action, and a window title with the frames per second. |
| `ViewMode` | How scene geometry is drawn, see [View modes](#view-modes). Use `engine.set_view_mode()` and `engine.view_mode()`. |
| `GizmoMode` | Gizmo overlay mode: `Translate`, `Rotate`, `Scale`. Use `engine.set_gizmo_mode()`; gizmo is drawn when an entity is selected. |
| `pick_entity` | Ray cast from screen to world; returns `Option<EntityId>`. Perspective only; use with `engine.world()` and `engine.camera()`. |
| `Material`, `MaterialRegistry` | Surfaces by name, see [Materials](#materials). |
| `Ground` | A round floor below the scene, for example `engine.ground = Some(Ground::new(0.0, 3.0, "Cobblestones"))`. |
| `ViewSettings`, `Light` | Exposure, tone curve, background and effects in `engine.settings`, and lamps in `engine.lights`. |

### Transform

`Transform` has `position`, `rotation` (Euler roll, pitch, yaw in radians), `scale`, and optional `rotation_quat: Option<Quat4f>`. When `rotation_quat` is `Some`, it is used to build the rotation part of the model matrix; otherwise `rotation` is used. Use `rotation_quat` when you have a quaternion (e.g. from kinematics armature sync or after gizmo rotate) to avoid gimbal lock. Construct with `Transform::from_position_quat(position, q)` or set via `set_rotation_quat`.

### The picture

`Engine::render_frame` draws in linear light and with these steps:

1. **Sky**: A picture of the light from all directions is background, lamp and reflection at once. `engine.set_sky(&sky)` takes a `Sky` of `algorithms::rendering::sky`. `render::places` makes one from a photo or from a Radiance `.hdr` file, and has three photos: `engine.set_place("hills")`, `"venice"` or `"studio"`. Matte surfaces get their light from nine spherical harmonics, and reflections from a cube with one blurred level for each roughness. Without a call, there is a painted photo studio.
2. **Sun**: The sun of the sky becomes a lamp with a shadow. If the sky has none, a weaker lamp shines from its brightest side.
3. **Surfaces**: Microfacets (GGX) with metal, roughness and clear coat, or Blinn-Phong with `ViewMode::Phong`.
4. **Relief**: Materials with a height map look deep although they are flat (parallax occlusion mapping): the shader follows the view through the heights until it meets the surface, and once more towards the sun for the shadow.
5. **Lens**: Dark corners (ambient occlusion), glow, exposure in stops, and a tone curve from light to screen: ACES, AgX, Neutral, Reinhard or none.

The photos are in `render/demo/wasm-demo/photos/`, from Poly Haven (CC0). A JPEG has only 256 steps, so a second small gray JPEG says how bright each part really is (`parse::image::parse_jpeg_with_range`).

The web pages load the photos over the network. `render` exports these functions to every page: `show_photo(picture, range)`, `show_hdr(file)`, `set_exposure(stops)` and `set_tone_curve(name)`.

### Materials

`NodeData.material` holds the name of a material in `engine.materials`, or `None` for shiny plastic in the color of the entity. Flat shapes and curves without a material have the same color from all sides, like a drawing. Use `world.set_material(id, Some("Mirror"))`. The built-in names are Bark, Bricks, Checkerboard, Cobblestones, Glass, Matte, Metal, Mirror, Plastic and Rock. All but Bark, Bricks, Cobblestones and Rock take the color of the entity.

A new one is a `Material` with `metallic`, `roughness`, `clearcoat`, `opacity` and, if it has textures, a function that makes its `Maps`: color, normals with the height in alpha, and occlusion with roughness and metal.

### Gizmo

When an entity is selected (`engine.selected_entity()`), a 3D transform gizmo is drawn at that entity’s world position. Use `engine.set_gizmo_mode(GizmoMode::Translate | Rotate | Scale)` to switch handles. The gizmo is rendered as an overlay after the scene pass. Mesh generation is in `gizmo::gizmo_mesh`; axis colors are `GIZMO_X_COLOR`, `GIZMO_Y_COLOR`, `GIZMO_Z_COLOR`.

### Picking

`pick_entity(world, camera, screen_x, screen_y)` casts a ray from the given pixel (in viewport coordinates) and returns the first hit entity, if any. Requires perspective projection (`Camera::perspective_params()`); returns `None` for orthographic. Picking uses a BSP tree over world AABBs for candidate entities, then ray–triangle (Möller–Trumbore) for mesh primitives and ray–segment for line and curve primitives (LineSegment, Bézier, Hermite, B-spline). The native platform uses picking on left-click (when not over UI) to set the selected entity.

### View modes

`Engine::view_mode()` and `set_view_mode(ViewMode)` control how scene geometry is drawn:

- **Solid** (default): Surfaces with light.
- **Phong**: The same with the older Blinn-Phong model.
- **Wireframe**: The edges of the triangles over the surface.
- **VertexPoints**: The corners of the triangles as small balls.
- **Normals**: Directions of the surface as colors.
- **ColorMap**: Distance to the camera as gray.

### Spring UI

Sliders support optional spring animation: `value` moves toward `target_value` each frame. Call `engine.update_ui_springs(dt)` each frame (e.g. before `render_frame`). Use `Slider::set_target_value()` to animate to a new value. Constants `SLIDER_SPRING_STIFFNESS` and `SLIDER_SPRING_DAMPING` tune the motion.

### Scrollable windows and layout

Set [`Window::content_height`] larger than the window body height to make a window scrollable. [`Window::scroll_y`] is the current offset (clamped to 0..=max); call `engine.ui_scroll(delta)` on mouse wheel when the cursor is over UI, so the topmost scrollable window under the cursor scrolls. Use [`VerticalLayout`] or [`vertical_stack`] to lay out rows (e.g. dynamic lists of sliders) without hand-calculating positions. To repopulate a window (e.g. after switching content), find it by id with `ui.windows_mut().iter_mut().find(|w| w.id == id)` then call [`Window::clear_children`] and add new controls. Use [`Engine::reset_camera`] to restore the default orbit.

### Shaders

Shaders live in `render/shaders/`:

- **studio/** — The studio renderer: sky, shadows, surfaces, ambient occlusion, glow and the final curve. `render::studio::shader_modules()` returns the whole source of each module, and a test checks them without a graphics card.
- **ui.wgsl** — UI pass (screen-space ortho, vertex color with alpha). It draws all UI quads: window panel, title bar, button, slider track, slider thumb, checkbox, optional label background, and one quad for each letter. The texture `letters` holds the distance to the strokes of each letter (`algorithms::rendering::lettering::Atlas`), so text is sharp at every size. A quad of a letter has `uv.x >= 0`, the pen in `rect_min.x` and the pixels per unit of the letter in `rect_min.y`. Entry points: `vs_main`, `fs_main`.

### Primitives (2D and 3D)

Primitives are split at the type level: use `Primitive::TwoD(Primitive2D::…)` for 2D shapes (z = 0) and `Primitive::ThreeD(Primitive3D::…)` for 3D.

- **Primitive2D**: `Quad` (fullscreen), `Square`, `Circle`, `Ellipse`, `Triangle`.
- **Primitive3D**: `Quad`, `Triangle`, `Cube`, `RoundedCube`, `Tetrahedron`, `Cylinder`, `Sphere`, `Cone`, `Capsule`, `Torus`, `Vase`, `Pawn`; and line/curve: `LineSegment`, `Bezier`, `Hermite`, `BSpline`. All that is round comes from one function that turns an outline around an axis (`backend::mesh`).

`shapes::shape_mesh` adds smooth directions to the triangles. Edges sharper than 40° stay sharp.

### Line and curve primitives

Line and curve primitives are drawn as thin round tubes, and picked as **line lists**. Control points use [`CurvePoint`] (a wrapper over `[f32; 3]` with `Eq`/`Hash` for mesh caching).

- **LineSegment** — `start` and `end`; two vertices.
- **Bezier** — cubic Bézier with 4 control points; sampled at 32 segments by default.
- **Hermite** — cubic Hermite with 2 points and 2 tangent vectors.
- **BSpline** — cubic B-spline segment with 4 control points.

Curve evaluation uses mathlib’s `math::curve` (`linear_curve`, `bezier_curve`, `hermite_curve`, `bspline_curve`). The transform gizmo moves the whole entity; control points are in local space. Example: `cargo run -p render --example curves_gizmo` (uses `run_demo(RunDemo::Curves)` to build a curve scene).

### UI (optional)

The `ui` module provides a GPU-rendered 2D UI layer with semi-transparent panels and controls:

- **UiLayer**: Create with `UiLayer::new(device, queue, format, width, height)`, or call `engine.enable_ui()` after creating the engine. Holds a list of `Window`s, each with children: `Button`, `Slider`, `Checkbox`. Uses `Theme::light()` or `Theme::dark()` (semi-transparent RGBA). Rendered in a second pass with alpha blending over the scene. It also works on WASM. The letters are lines from `algorithms::rendering::lettering`, so there is no font file. For controls on a website, use HTML and JavaScript, as the demos do.
- **Theme**: `Theme::light()` and `Theme::dark()`; use `ui_layer.set_theme(Theme::dark())` to switch.
- **Components**: `Window` (rect, optional title bar, children), `Button`, `Slider` (value in [0, 1]), `Checkbox` (checked state), `Label` (non-interactive text line for stats). Layout is manual (set `Rect` on each control). Add controls with `window.add_button(…)`, `add_slider`, `add_checkbox`, `add_label`; add windows with `ui_layer.add_window(window)`.
- **Input**: Forward the cursor and the mouse buttons to the engine with `engine.ui_mouse_move(x, y)`, `engine.ui_mouse_down()` and `engine.ui_mouse_up()`. `engine.is_cursor_over_ui()` tells whether a drag belongs to a window or to the camera. Slider value updates on drag; checkbox toggles on click. Use `engine.take_clicked_control()` after mouse up to react to button clicks.

### Statistics

Per-frame statistics (FPS, CPU time, optional GPU time, element count) are collected by the platform and stored on the engine via `engine.set_last_frame_stats(stats)`; the engine fills `element_count` from the active world.

- **WASM**: The default demo ([render/demo/wasm-demo/index.html](../render/demo/wasm-demo/index.html)) shows the number of things and the frames per second below the picture. Rust calls `window.set_stats_overlay` each frame.
- **Native**: [`FrameClock`] writes the frames per second into the title of the window. [`engine.last_gpu_time_ms()`] is only available when the backend supports timestamp queries.
- **API**: [`FrameStats`], `engine.last_frame_stats()`, `engine.set_last_frame_stats()`, [`FrameClock`].

### Screenshot

Capture the current picture. All of these need a [`render_frame`] before and work on the desktop only. On a web page, `engine.renderer_mut().read_pixels()` returns a future.

- **`engine.snap(out)`** — Writes full-screen RGB data (3 bytes per pixel) into the provided `Vec<u8>`. Rows are ordered from bottom to top.
- **`engine.snap_rect(out, x, y, width, height)`** — Captures a rectangular region.
- **`engine.snap_image()`** — Returns a `parse::image::ImageData` with the first row on top. `std::fs::write("screenshot.png", image.to_png())` writes it to disk.

`Engine::headless(width, height)` needs no window. `cargo run -p render --example picture -- shapes venice picture.png` writes a scene of the demos into a file.

### Serialization

A world can be saved to a **compact, shareable binary format**. The full tree structure (parent/child) and all per-entity data (transform, primitive, color) are preserved. No feature is needed.

- **Format**: Little-endian numbers without any names or gaps, see the `serialization` module. It is the format that `bincode` 1 wrote before, so older files still open.
- **API**: [`world_to_bytes`] and [`world_from_bytes`] in the `serialization` module (re-exported from the crate root). Use them to save/load layouts or exchange scenes. Damaged bytes give an error and never a panic.
- **Example**: Use [`world_to_bytes`] and [`world_from_bytes`] to serialize a world, then run the render loop via `render_demo::run_native()`.
- **Tests**: `cargo test -p render --test serialization` checks the round trip, a file from an older version, and damaged bytes.

Run `cd render && cargo doc --open` for full API docs.

## Build and run

From repo root (see [justfile](../justfile)):

- **Native**: `just build-render`, `just run-render` (or `cargo run -p render-demo --example render_native` from repo root). Run `cargo run -p render-demo --example curves_native` for the curves demo.
- **Without a window**: `cargo run -p render --example picture -- solids hills picture.png`.
- **SDL3** (optional): `cargo run -p render-demo --example sdl3_quad --features sdl3`. Requires SDL3 installed (e.g. vcpkg: `vcpkg install sdl3:x64-windows`; set `SDL3_DIR` or `VCPKG_ROOT`).
- **WASM**: `just render-wasm` (build + serve). Open http://localhost:3000/render/. Requires **wasm-bindgen** on PATH (e.g. `cargo install wasm-bindgen-cli`) and **Rust (stable, see rust-toolchain.toml)**; on **Linux/WSL**, a C compiler (**clang** or **build-essential**) may be required. **wasm-opt** (binaryen) is optional.

See [render/README.md](../render/README.md) and [render/demo/README.md](../render/demo/README.md) for exact commands and examples.

## Conventions

Same as mathlib: run `cargo fmt` and `cargo clippy` in the render crate; add or update tests when changing behavior; document public API per the Rust doc conventions in [mathlib/AGENTS.md](../mathlib/AGENTS.md#documentation).
