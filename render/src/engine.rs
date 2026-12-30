//! Engine: a window or canvas, worlds, a camera and the renderer.

use algorithms::rendering::sky::Sky;
use mathlib::math3d::matrix4f_inverse;

use crate::backend::Camera;
use crate::error::RenderError;
use crate::gizmo::{GizmoAxis, GizmoMode};
use crate::grid::GridCubeDescriptor;
use crate::material::{builtin_materials, MaterialRegistry};
use crate::painter::{Painter, Stage};
use crate::pick::screen_ray_to_world;
use crate::scene::{EntityId, World};
use crate::slice_plane::SlicePlane;
use crate::studio::{Light, LightKind, StudioRenderer, ViewSettings, PICTURE};
use crate::ui::UiLayer;
use crate::view_mode::ViewMode;

#[cfg(target_arch = "wasm32")]
use {crate::studio::BackendKind, web_sys::HtmlCanvasElement};
#[cfg(not(target_arch = "wasm32"))]
use {std::sync::Arc, winit::window::Window};

/// State for an active gizmo drag (translate, rotate, or scale along one axis).
#[derive(Clone, Debug)]
pub struct GizmoDragState {
    pub entity_id: EntityId,
    pub axis: GizmoAxis,
    pub mode: GizmoMode,
    pub start_screen: (f32, f32),
    pub start_world_pos: [f32; 3],
    /// Ray-plane hit on the view plane at drag start (for rotate angle reference).
    pub start_plane_hit: [f32; 3],
    /// World-space axis direction (normalized) at drag start.
    pub axis_direction: [f32; 3],
    pub start_rotation: [f32; 3],
    pub start_scale: [f32; 3],
    /// For rotate: entity world rotation at drag start (so we apply delta from start to current).
    pub start_world_rot_quat: mathlib::Quat4f,
    /// For rotate: parent's inverse rotation (world to local).
    pub parent_inv_rot_quat: mathlib::Quat4f,
}

/// World-space view direction (from camera toward scene). Normalized.
fn view_forward_world(camera: &Camera) -> [f32; 3] {
    let view = camera.view_matrix();
    let view_inv = matrix4f_inverse(&view);
    let x = -view_inv.get(0, 2);
    let y = -view_inv.get(1, 2);
    let z = -view_inv.get(2, 2);
    let len = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / len, y / len, z / len]
}

/// Ray-plane intersection. Returns t such that origin + t*dir lies on the plane. Returns None if parallel.
fn ray_plane_intersection(
    origin: &[f32; 3],
    dir: &[f32; 3],
    plane_pt: &[f32; 3],
    plane_normal: &[f32; 3],
) -> Option<f32> {
    let denom = plane_normal[0] * dir[0] + plane_normal[1] * dir[1] + plane_normal[2] * dir[2];
    if denom.abs() < 1e-9 {
        return None;
    }
    let diff = [
        plane_pt[0] - origin[0],
        plane_pt[1] - origin[1],
        plane_pt[2] - origin[2],
    ];
    let t =
        (diff[0] * plane_normal[0] + diff[1] * plane_normal[1] + diff[2] * plane_normal[2]) / denom;
    Some(t)
}

/// Rotation part of world matrix column for the given axis (X=0, Y=1, Z=2). Normalized.
fn world_axis_direction(world_mat: &mathlib::math3d::Matrix4f, axis: GizmoAxis) -> [f32; 3] {
    let col = match axis {
        GizmoAxis::X => 0,
        GizmoAxis::Y => 1,
        GizmoAxis::Z => 2,
    };
    let x = world_mat.get(0, col);
    let y = world_mat.get(1, col);
    let z = world_mat.get(2, col);
    let len = (x * x + y * y + z * z).sqrt().max(1e-9);
    [x / len, y / len, z / len]
}

/// Project point onto plane through origin with given normal. Returns point on plane.
fn project_onto_plane(point: &[f32; 3], origin: &[f32; 3], normal: &[f32; 3]) -> [f32; 3] {
    let dx = point[0] - origin[0];
    let dy = point[1] - origin[1];
    let dz = point[2] - origin[2];
    let d = dx * normal[0] + dy * normal[1] + dz * normal[2];
    [
        point[0] - d * normal[0],
        point[1] - d * normal[1],
        point[2] - d * normal[2],
    ]
}

/// Angle in radians from start to current in the ring plane (around axis). Returns None if vectors too short.
fn gizmo_rotate_delta_angle(
    origin: &[f32; 3],
    start_plane: &[f32; 3],
    current_plane: &[f32; 3],
    axis: &[f32; 3],
) -> Option<f32> {
    let start_proj = project_onto_plane(start_plane, origin, axis);
    let current_proj = project_onto_plane(current_plane, origin, axis);
    let start_vec = [
        start_proj[0] - origin[0],
        start_proj[1] - origin[1],
        start_proj[2] - origin[2],
    ];
    let current_vec = [
        current_proj[0] - origin[0],
        current_proj[1] - origin[1],
        current_proj[2] - origin[2],
    ];
    let start_len =
        (start_vec[0] * start_vec[0] + start_vec[1] * start_vec[1] + start_vec[2] * start_vec[2])
            .sqrt();
    let current_len = (current_vec[0] * current_vec[0]
        + current_vec[1] * current_vec[1]
        + current_vec[2] * current_vec[2])
        .sqrt();
    if start_len < 1e-6 || current_len < 1e-6 {
        return None;
    }
    let cross = [
        start_vec[1] * current_vec[2] - start_vec[2] * current_vec[1],
        start_vec[2] * current_vec[0] - start_vec[0] * current_vec[2],
        start_vec[0] * current_vec[1] - start_vec[1] * current_vec[0],
    ];
    let cross_dot_axis = cross[0] * axis[0] + cross[1] * axis[1] + cross[2] * axis[2];
    let dot = start_vec[0] * current_vec[0]
        + start_vec[1] * current_vec[1]
        + start_vec[2] * current_vec[2];
    let dot = (dot / (start_len * current_len)).clamp(-1.0, 1.0);
    Some(cross_dot_axis.signum() * dot.acos())
}

/// Apply a world-space rotation (delta_angle around axis from start rotation) to the entity.
fn apply_gizmo_rotate_delta_from_start(
    world: &mut World,
    entity_id: EntityId,
    axis_direction: &[f32; 3],
    delta_angle: f32,
    start_world_rot_quat: &mathlib::Quat4f,
    parent_inv_rot_quat: &mathlib::Quat4f,
) {
    use mathlib::cg::vector3;

    let axis_v = vector3(axis_direction[0], axis_direction[1], axis_direction[2]);
    let r_delta = mathlib::Quat4f::from_axis_angle(&axis_v, delta_angle);
    let new_world_quat = r_delta * *start_world_rot_quat;
    let new_local_quat = *parent_inv_rot_quat * new_world_quat;
    let (r, p, y) = new_local_quat.to_euler_angles();
    if let Some(data) = world.get_mut(entity_id) {
        data.transform.rotation = [r, p, y];
        data.transform.rotation_quat = Some(new_local_quat);
    }
}

/// A round floor below the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    /// Height of its upper side.
    pub height: f32,
    /// Radius in units of the world.
    pub radius: f32,
    /// Name of a material in [`Engine::materials`].
    pub material: String,
    /// Linear color, for materials that take one.
    pub color: [f32; 4],
}

impl Ground {
    /// A floor of a material.
    #[must_use]
    pub fn new(height: f32, radius: f32, material: &str) -> Self {
        Self {
            height,
            radius,
            material: material.to_owned(),
            color: [0.35, 0.35, 0.37, 1.0],
        }
    }
}

/// Per-frame statistics for overlay (FPS, CPU/GPU time, element count).
#[derive(Clone, Debug, Default)]
pub struct FrameStats {
    /// Frames per second (smoothed).
    pub fps: f32,
    /// CPU time for the last frame in milliseconds.
    pub cpu_time_ms: f32,
    /// GPU time for the last frame in milliseconds, if available.
    pub gpu_time_ms: Option<f32>,
    /// Number of entities in the active world that have a primitive (drawn elements).
    pub element_count: usize,
}

/// Count entities in `world` that have a primitive (drawn elements).
fn element_count(world: &World) -> usize {
    world
        .entities_dfs()
        .iter()
        .filter(|id| world.get(**id).and_then(|n| n.primitive).is_some())
        .count()
}

/// Number of the sun in [`Engine::lights`] that belongs to the sky.
const SUN: u32 = u32::MAX;

/// Direction and light of the part of a sky that differs from its opposite side. The second band of
/// the spherical harmonics holds exactly that.
fn brightest_side(sky: &Sky) -> ([f32; 3], [f32; 3]) {
    let harmonics = sky.smaller(8).harmonics();
    let sides = [harmonics[3], harmonics[1], harmonics[2]];
    let direction = sides.map(|[r, g, b]| 0.2126 * r + 0.7152 * g + 0.0722 * b);
    let size = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
    let direction = direction.map(|v| v / size.max(1e-9));
    // Basis function times the cosine lobe: 0.4886 · 2π/3.
    let light = std::array::from_fn(|c| {
        let along: f32 = (0..3).map(|k| sides[k][c] * direction[k]).sum();
        1.0233 * along.max(0.0)
    });
    (direction, light)
}

/// Holds the worlds, the camera and the renderer with its window or canvas.
pub struct Engine {
    renderer: StudioRenderer,
    painter: Painter,
    size: [u32; 2],
    has_sky: bool,
    #[cfg(not(target_arch = "wasm32"))]
    place: usize,
    /// Scene worlds; at least one. [`Self::active_world`] indexes the one used for rendering.
    worlds: Vec<World>,
    /// Index into [`Self::worlds`] for the current scene.
    active_world: usize,
    /// Entity selected in the scene UI (e.g. for primitive selector).
    selected_entity: Option<EntityId>,
    camera: Camera,
    /// Optional UI layer (windows, buttons, sliders, checkboxes); rendered after the scene.
    pub ui: Option<UiLayer>,
    /// How scene geometry is drawn.
    view_mode: ViewMode,
    /// Gizmo mode when an entity is selected (translate, rotate, scale).
    gizmo_mode: GizmoMode,
    /// When true, the gizmo is not drawn (e.g. when Ctrl is held for camera-only mode).
    gizmo_hidden: bool,
    /// Active gizmo drag state (axis, start screen, start world position, axis direction).
    gizmo_drag: Option<GizmoDragState>,
    /// Optional slice plane overlay (see-through checkerboard).
    slice_plane: Option<SlicePlane>,
    /// Optional grid cube overlay.
    grid_overlay: Option<GridCubeDescriptor>,
    /// Points to draw in this frame (position, color, size).
    points: Vec<([f32; 3], [f32; 4], f32)>,
    /// Lines to draw in this frame (vertices, color).
    polylines: Vec<(Vec<[f32; 3]>, [f32; 4])>,
    /// Shading, exposure, tone curve, background and effects.
    pub settings: ViewSettings,
    /// Lamps next to the light of the sky.
    pub lights: Vec<Light>,
    /// The floor, if there is one.
    pub ground: Option<Ground>,
    /// Materials that entities can name.
    pub materials: MaterialRegistry,
    /// Last frame stats (FPS, CPU/GPU time, element count); set by platform after each frame.
    last_frame_stats: Option<FrameStats>,
    last_gpu_time_ms: Option<f32>,
    /// Dropped after the renderer, which draws into it.
    #[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
    _sdl_window: Option<sdl3::video::Window>,
}

impl Engine {
    /// Create engine from winit window (native only).
    ///
    /// # Errors
    /// Returns error if wgpu init fails.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn new(window: Arc<Window>) -> Result<Self, RenderError> {
        let size = window.inner_size();
        let ratio = window.scale_factor() as f32;
        let mut renderer = StudioRenderer::for_window(window, size.width, size.height).await?;
        renderer.set_pixel_ratio(ratio);
        Ok(Self::with_renderer(renderer, size.width, size.height))
    }

    /// Create engine from SDL3 window (native only, requires sdl3 feature).
    ///
    /// # Errors
    /// Returns error if wgpu init fails.
    #[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
    pub async fn new_sdl3(window: sdl3::video::Window) -> Result<Self, RenderError> {
        let (width, height) = window.size_in_pixels();
        // SAFETY: The engine keeps the window, and drops it after the renderer.
        let renderer = unsafe {
            let raw = wgpu::SurfaceTargetUnsafe::from_window(&window)
                .map_err(|e| RenderError::WgpuInit(e.to_string()))?;
            StudioRenderer::for_raw_window(raw, width, height).await?
        };
        let mut engine = Self::with_renderer(renderer, width, height);
        engine._sdl_window = Some(window);
        Ok(engine)
    }

    /// Create engine without a window, for tests and for pictures (native only).
    ///
    /// # Errors
    /// Returns error if there is no graphics card.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn headless(width: u32, height: u32) -> Result<Self, RenderError> {
        let renderer = StudioRenderer::headless(width, height).await?;
        Ok(Self::with_renderer(renderer, width, height))
    }

    /// Create engine from canvas (WASM only).
    ///
    /// # Errors
    /// Returns error if wgpu init fails or canvas has zero dimensions.
    #[cfg(target_arch = "wasm32")]
    pub async fn new_wasm(canvas: HtmlCanvasElement) -> Result<Self, RenderError> {
        let width = canvas.width();
        let height = canvas.height();
        if width == 0 || height == 0 {
            return Err(RenderError::WgpuInit(format!(
                "Canvas has zero dimensions ({width}x{height}). Ensure the canvas has explicit width/height or is visible."
            )));
        }
        let ratio = width as f32 / canvas.client_width().max(1) as f32;
        let mut renderer = StudioRenderer::for_canvas(canvas, BackendKind::Auto).await?;
        renderer.set_pixel_ratio(ratio);
        Ok(Self::with_renderer(renderer, width, height))
    }

    /// Puts the scene into one of the photographed [`PLACES`](crate::places::PLACES).
    ///
    /// # Errors
    /// Returns error if there is no place with this name.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_place(&mut self, name: &str) -> Result<(), RenderError> {
        self.set_sky(&crate::places::place(name)?);
        let places = crate::places::PLACES.iter();
        self.place = places.take_while(|place| **place != name).count();
        Ok(())
    }

    /// The next of the [`PLACES`](crate::places::PLACES), in a circle.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn next_place(&mut self) {
        let places = crate::places::PLACES;
        let _ = self.set_place(places[(self.place + 1) % places.len()]);
    }

    fn with_renderer(renderer: StudioRenderer, width: u32, height: u32) -> Self {
        Self {
            renderer,
            painter: Painter::default(),
            size: [width, height],
            has_sky: false,
            #[cfg(not(target_arch = "wasm32"))]
            place: 0,
            worlds: vec![World::new()],
            active_world: 0,
            selected_entity: None,
            camera: Camera::new_perspective(
                width as f32,
                height as f32,
                std::f32::consts::FRAC_PI_4,
            ),
            ui: None,
            view_mode: ViewMode::default(),
            gizmo_mode: GizmoMode::default(),
            gizmo_hidden: false,
            gizmo_drag: None,
            slice_plane: None,
            grid_overlay: None,
            points: Vec::new(),
            polylines: Vec::new(),
            settings: ViewSettings {
                background_blur: 0.0,
                grid: false,
                // The borders of the relief are inside of triangles, where MSAA does not help.
                fxaa: true,
                ..ViewSettings::default()
            },
            lights: Vec::new(),
            ground: None,
            materials: builtin_materials(),
            last_frame_stats: None,
            last_gpu_time_ms: None,
            #[cfg(all(not(target_arch = "wasm32"), feature = "sdl3"))]
            _sdl_window: None,
        }
    }

    /// The renderer below, for example to read a picture back on a web page.
    pub fn renderer_mut(&mut self) -> &mut StudioRenderer {
        &mut self.renderer
    }

    /// Sets the background, which also gives the light and the reflections. A sun in it becomes a
    /// lamp with shadows in [`Self::lights`]. Under a cloudy sky, a weaker lamp shines from the
    /// brightest side. Without a call, there is a painted photo studio.
    pub fn set_sky(&mut self, sky: &Sky) {
        /// A lower sun would throw shadows without an end.
        const LOWEST: f32 = 0.35;
        self.has_sky = true;
        self.lights.retain(|light| light.id != SUN);
        let mut upload = |sky: &Sky| {
            self.renderer
                .set_sky(sky.width as u32, sky.height as u32, &sky.rgb);
        };
        let sun = sky.brightest();
        if sun.is_some() {
            upload(&sky.without_sun());
        } else {
            upload(sky);
        }
        let ([x, y, z], light) = sun.unwrap_or_else(|| brightest_side(sky));
        let height = y.max(LOWEST);
        let flat = ((1.0 - height * height) / (x * x + z * z).max(1e-9)).sqrt();
        let intensity = light.into_iter().fold(1e-6, f32::max);
        self.lights.push(Light {
            id: SUN,
            kind: LightKind::Sun,
            position: [0.0; 3],
            direction: [-x * flat, -height, -z * flat],
            color: light.map(|v| v / intensity),
            intensity,
            range: 0.0,
            casts_shadow: true,
        });
    }

    /// Enable the UI layer (semi-transparent windows, buttons, sliders, checkboxes). Call after construction.
    ///
    /// # Errors
    /// Returns error if UI pipeline creation fails.
    pub fn enable_ui(&mut self) -> Result<(), RenderError> {
        let [width, height] = self.size.map(|side| side as f32);
        let layer = UiLayer::new(
            self.renderer.device(),
            self.renderer.queue(),
            PICTURE,
            width,
            height,
        )?;
        self.ui = Some(layer);
        Ok(())
    }

    /// Resize viewport.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.size = [width, height];
            self.renderer.resize(width, height);
            self.camera.resize(width, height);
            if let Some(ref mut ui) = self.ui {
                ui.resize(self.renderer.queue(), width as f32, height as f32);
            }
        }
    }

    /// Current viewport width in pixels (for UI layout, e.g. stats panel position).
    #[must_use]
    pub fn viewport_width(&self) -> u32 {
        self.size[0]
    }

    /// Queue a 3D point to be drawn this frame. Cleared after [`Self::render_frame`].
    pub fn draw_point(&mut self, position: [f32; 3], color: [f32; 4], size: f32) {
        self.points.push((position, color, size));
    }

    /// Queue a thin line through the `vertices` to be drawn this frame. Cleared after
    /// [`Self::render_frame`].
    pub fn draw_polyline(&mut self, vertices: impl Into<Vec<[f32; 3]>>, color: [f32; 4]) {
        self.polylines.push((vertices.into(), color));
    }

    /// Render one frame (scene, then UI if enabled).
    ///
    /// # Errors
    /// Returns error if the graphics device was lost.
    pub fn render_frame(&mut self) -> Result<(), RenderError> {
        #[cfg(target_arch = "wasm32")]
        for change in crate::page::changes() {
            change(self);
        }
        if !self.has_sky {
            if let Some(sky) = Sky::preset("studio", 512) {
                self.set_sky(&sky);
            }
        }
        let stage = Stage {
            world: &self.worlds[self.active_world],
            camera: &self.camera,
            materials: &self.materials,
            settings: self.settings,
            lights: &self.lights,
            view_mode: self.view_mode,
            selected: self.selected_entity,
            handles: (!self.gizmo_hidden).then_some(self.gizmo_mode),
            ground: self.ground.as_ref(),
            slice_plane: self.slice_plane.as_ref(),
            grid: self.grid_overlay.as_ref(),
            points: &self.points,
            polylines: &self.polylines,
        };
        let report = self
            .painter
            .paint(&mut self.renderer, &stage, self.ui.as_mut());
        self.points.clear();
        self.polylines.clear();
        self.last_gpu_time_ms = report?.gpu_ms;
        Ok(())
    }

    /// Set last frame stats. Call from platform after each frame with FPS and CPU time;
    /// [`Self`] fills `element_count` from the active world.
    pub fn set_last_frame_stats(&mut self, mut stats: FrameStats) {
        stats.element_count = element_count(&self.worlds[self.active_world]);
        self.last_frame_stats = Some(stats);
    }

    /// Last frame stats (FPS, CPU/GPU time, element count), if set by the platform.
    #[must_use]
    pub fn last_frame_stats(&self) -> Option<&FrameStats> {
        self.last_frame_stats.as_ref()
    }

    /// Last completed GPU time in milliseconds (from timestamp queries), if available.
    #[must_use]
    pub fn last_gpu_time_ms(&self) -> Option<f32> {
        self.last_gpu_time_ms
    }

    /// Number of entities in the active world that have a primitive (drawn elements).
    #[must_use]
    pub fn active_world_element_count(&self) -> usize {
        element_count(&self.worlds[self.active_world])
    }

    /// Captures the current picture as raw RGB pixel data (3 bytes per pixel), row by row from the
    /// bottom to the top. Native only; on a web page, use [`Self::renderer_mut`].
    ///
    /// Call [`Self::render_frame`] at least once before.
    ///
    /// # Example
    /// ```ignore
    /// let mut pixels = Vec::new();
    /// engine.snap(&mut pixels);
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn snap(&self, out: &mut Vec<u8>) {
        let [width, height] = self.size.map(|side| side as usize);
        self.snap_rect(out, 0, 0, width, height);
    }

    /// Like [`Self::snap`], for the rectangle whose lower left corner is `x`, `y`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn snap_rect(&self, out: &mut Vec<u8>, x: usize, y: usize, width: usize, height: usize) {
        out.clear();
        let Ok(image) = self.snap_image() else {
            return;
        };
        for row in y..(y + height).min(image.height) {
            let start = image.width * (image.height - 1 - row);
            let columns = start + x.min(image.width)..start + (x + width).min(image.width);
            let pixels = &image.data[4 * columns.start..4 * columns.end];
            out.extend(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[0], p[1], p[2]]),
            );
        }
    }

    /// Captures the current picture. The first row is at the top.
    ///
    /// # Errors
    /// Returns error if nothing was drawn yet.
    ///
    /// # Example
    /// ```ignore
    /// std::fs::write("screenshot.png", engine.snap_image()?.to_png())?;
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn snap_image(&self) -> Result<parse::image::ImageData, RenderError> {
        let picture = crate::block_on(self.renderer.read_pixels()?)?;
        Ok(parse::image::ImageData {
            width: picture.width as usize,
            height: picture.height as usize,
            data: picture.rgba,
        })
    }

    /// Reference to the active world.
    #[must_use]
    pub fn world(&self) -> &World {
        &self.worlds[self.active_world]
    }

    /// Mutable reference to the active world.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.worlds[self.active_world]
    }

    /// All worlds. Use [`Self::active_world`] to index.
    #[must_use]
    pub fn worlds(&self) -> &[World] {
        &self.worlds
    }

    /// Mutable slice of all worlds.
    pub fn worlds_mut(&mut self) -> &mut [World] {
        &mut self.worlds
    }

    /// Index of the active world in [`Self::worlds`].
    #[must_use]
    pub fn active_world(&self) -> usize {
        self.active_world
    }

    /// Set the active world by index. No-op if index is out of bounds.
    pub fn set_active_world(&mut self, index: usize) {
        if index < self.worlds.len() {
            self.active_world = index;
        }
    }

    /// Currently selected entity (for scene UI primitive selector).
    #[must_use]
    pub fn selected_entity(&self) -> Option<EntityId> {
        self.selected_entity
    }

    /// Set the selected entity.
    pub fn set_selected_entity(&mut self, id: Option<EntityId>) {
        self.selected_entity = id;
    }

    /// Returns and clears the last clicked UI button's control id, if any. Call after [`Self::ui_mouse_up`].
    #[must_use]
    pub fn take_clicked_control(&mut self) -> Option<crate::ui::ControlId> {
        self.ui.as_mut().and_then(|u| u.take_clicked_control())
    }

    /// Reference to the camera (for unproject, etc.).
    #[must_use]
    pub fn camera(&self) -> &Camera {
        &self.camera
    }

    /// Mutable reference to the camera.
    pub fn camera_mut(&mut self) -> &mut Camera {
        &mut self.camera
    }

    /// Orbit camera by delta (radians). Use for mouse drag navigation.
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        self.camera.orbit(dyaw, dpitch);
    }

    /// Zoom camera (scroll wheel).
    pub fn zoom(&mut self, delta: f32) {
        self.camera.zoom(delta);
    }

    /// Pan camera (move look-at target in view plane). Use for Ctrl+drag camera control.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.camera.pan(dx, dy);
    }

    /// Reset camera orbit to default (yaw 0, pitch 0, distance 2.5). Use when the user clicks a "Reset" button.
    pub fn reset_camera(&mut self) {
        self.camera.reset_orbit();
    }

    /// Forward cursor position to UI; call from platform on cursor move.
    pub fn ui_mouse_move(&mut self, x: f32, y: f32) {
        if let Some(ref mut ui) = self.ui {
            ui.ui_mouse_move(x, y);
        }
    }

    /// Forward mouse down to UI; call from platform when left button is pressed.
    pub fn ui_mouse_down(&mut self) {
        if let Some(ref mut ui) = self.ui {
            ui.ui_mouse_down();
        }
    }

    /// Forward mouse up to UI; call from platform when left button is released.
    pub fn ui_mouse_up(&mut self) {
        if let Some(ref mut ui) = self.ui {
            ui.ui_mouse_up();
        }
    }

    /// Advance UI spring animations by `dt` seconds. Call each frame from the platform (e.g. before [`Self::render_frame`]).
    pub fn update_ui_springs(&mut self, dt: f32) {
        if let Some(ref mut ui) = self.ui {
            ui.update_springs(dt);
        }
    }

    /// Scroll the topmost scrollable window under the cursor by `delta` (positive = content up).
    /// Call from platform on mouse wheel when cursor is over UI; otherwise use [`Self::zoom`] for camera.
    pub fn ui_scroll(&mut self, delta: f32) {
        if let Some(ref mut ui) = self.ui {
            ui.scroll_window_at_cursor(delta);
        }
    }

    /// Returns true if the cursor is over any UI control (e.g. skip orbit when true).
    #[must_use]
    pub fn is_cursor_over_ui(&self) -> bool {
        self.ui.as_ref().is_some_and(|ui| ui.is_cursor_over_ui())
    }

    /// Current view mode (solid, wireframe, vertex points, color map).
    #[must_use]
    pub fn view_mode(&self) -> ViewMode {
        self.view_mode
    }

    /// Set view mode for scene rendering.
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        self.view_mode = mode;
    }

    /// Current gizmo mode (translate, rotate, scale).
    #[must_use]
    pub fn gizmo_mode(&self) -> GizmoMode {
        self.gizmo_mode
    }

    /// Set gizmo mode for the overlay when an entity is selected.
    pub fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        self.gizmo_mode = mode;
    }

    /// Whether the gizmo is hidden (e.g. when Ctrl is held for camera-only mode).
    #[must_use]
    pub fn gizmo_hidden(&self) -> bool {
        self.gizmo_hidden
    }

    /// Set whether the gizmo is hidden. When true, the gizmo is not drawn even if an entity is selected.
    pub fn set_gizmo_hidden(&mut self, hidden: bool) {
        self.gizmo_hidden = hidden;
    }

    /// Returns true if a gizmo drag is currently active.
    #[must_use]
    pub fn is_gizmo_dragging(&self) -> bool {
        self.gizmo_drag.is_some()
    }

    /// Start a gizmo drag. Call when the user picks a gizmo handle. Returns true if started.
    pub fn gizmo_drag_start(
        &mut self,
        entity_id: EntityId,
        axis: GizmoAxis,
        screen_x: f32,
        screen_y: f32,
    ) -> bool {
        let world = &self.worlds[self.active_world];
        let Some(world_mat) = world.entity_world_matrix(entity_id) else {
            return false;
        };
        let Some(start_world_pos) = world.entity_world_position(entity_id) else {
            return false;
        };
        let Some(node) = world.get(entity_id) else {
            return false;
        };
        let axis_direction = world_axis_direction(&world_mat, axis);
        let view_forward = view_forward_world(&self.camera);
        let start_plane_hit = match screen_ray_to_world(&self.camera, screen_x, screen_y) {
            Some((origin, dir)) => {
                match ray_plane_intersection(&origin, &dir, &start_world_pos, &view_forward) {
                    Some(t) if t > 0.0 => [
                        origin[0] + dir[0] * t,
                        origin[1] + dir[1] * t,
                        origin[2] + dir[2] * t,
                    ],
                    _ => start_world_pos,
                }
            }
            None => start_world_pos,
        };
        let mut start_rot =
            mathlib::math3d::Matrix3f::with_storage(3, 3, mathlib::types::Storage::Column);
        for i in 0..3 {
            for j in 0..3 {
                start_rot.set(i, j, world_mat.get(i, j));
            }
        }
        let start_world_rot_quat = mathlib::Quat4f::from_rotation_matrix3(&start_rot);
        let parent_inv_rot_quat = world
            .parent(entity_id)
            .and_then(|pid| {
                world.entity_world_matrix(pid).map(|parent_world| {
                    let parent_inv = matrix4f_inverse(&parent_world);
                    let mut pr = mathlib::math3d::Matrix3f::with_storage(
                        3,
                        3,
                        mathlib::types::Storage::Column,
                    );
                    for i in 0..3 {
                        for j in 0..3 {
                            pr.set(i, j, parent_inv.get(i, j));
                        }
                    }
                    mathlib::Quat4f::from_rotation_matrix3(&pr)
                })
            })
            .unwrap_or(mathlib::Quat4f::identity());
        self.gizmo_drag = Some(GizmoDragState {
            entity_id,
            axis,
            mode: self.gizmo_mode,
            start_screen: (screen_x, screen_y),
            start_world_pos,
            start_plane_hit,
            axis_direction,
            start_rotation: node.transform.rotation,
            start_scale: node.transform.scale,
            start_world_rot_quat,
            parent_inv_rot_quat,
        });
        true
    }

    /// Update entity transform during a gizmo drag. No-op if not dragging.
    pub fn gizmo_drag_move(&mut self, screen_x: f32, screen_y: f32) {
        let Some(ref drag) = self.gizmo_drag else {
            return;
        };
        let world = &mut self.worlds[self.active_world];
        if world.get(drag.entity_id).is_none() {
            self.gizmo_drag = None;
            return;
        }
        let (origin, dir) = match screen_ray_to_world(&self.camera, screen_x, screen_y) {
            Some(r) => r,
            None => return,
        };
        let view_forward = view_forward_world(&self.camera);
        let plane_t =
            match ray_plane_intersection(&origin, &dir, &drag.start_world_pos, &view_forward) {
                Some(t) if t > 0.0 => t,
                _ => return,
            };
        let current_plane = [
            origin[0] + dir[0] * plane_t,
            origin[1] + dir[1] * plane_t,
            origin[2] + dir[2] * plane_t,
        ];
        match drag.mode {
            GizmoMode::Translate => {
                let delta = [
                    current_plane[0] - drag.start_world_pos[0],
                    current_plane[1] - drag.start_world_pos[1],
                    current_plane[2] - drag.start_world_pos[2],
                ];
                let t = delta[0] * drag.axis_direction[0]
                    + delta[1] * drag.axis_direction[1]
                    + delta[2] * drag.axis_direction[2];
                let new_pos = [
                    drag.start_world_pos[0] + t * drag.axis_direction[0],
                    drag.start_world_pos[1] + t * drag.axis_direction[1],
                    drag.start_world_pos[2] + t * drag.axis_direction[2],
                ];
                world.set_entity_world_position(drag.entity_id, new_pos[0], new_pos[1], new_pos[2]);
            }
            GizmoMode::Rotate => {
                if let Some(delta_angle) = gizmo_rotate_delta_angle(
                    &drag.start_world_pos,
                    &drag.start_plane_hit,
                    &current_plane,
                    &drag.axis_direction,
                ) {
                    apply_gizmo_rotate_delta_from_start(
                        world,
                        drag.entity_id,
                        &drag.axis_direction,
                        delta_angle,
                        &drag.start_world_rot_quat,
                        &drag.parent_inv_rot_quat,
                    );
                }
            }
            GizmoMode::Scale => {
                let delta = [
                    current_plane[0] - drag.start_world_pos[0],
                    current_plane[1] - drag.start_world_pos[1],
                    current_plane[2] - drag.start_world_pos[2],
                ];
                let t = delta[0] * drag.axis_direction[0]
                    + delta[1] * drag.axis_direction[1]
                    + delta[2] * drag.axis_direction[2];
                let scale_factor = (1.0 + t * 2.0_f32).max(0.01);
                let new_scale = match drag.axis {
                    GizmoAxis::X => [
                        (drag.start_scale[0] * scale_factor).max(0.01),
                        drag.start_scale[1],
                        drag.start_scale[2],
                    ],
                    GizmoAxis::Y => [
                        drag.start_scale[0],
                        (drag.start_scale[1] * scale_factor).max(0.01),
                        drag.start_scale[2],
                    ],
                    GizmoAxis::Z => [
                        drag.start_scale[0],
                        drag.start_scale[1],
                        (drag.start_scale[2] * scale_factor).max(0.01),
                    ],
                };
                if let Some(data) = world.get_mut(drag.entity_id) {
                    data.transform.scale = new_scale;
                }
            }
        }
    }

    /// End the current gizmo drag.
    pub fn gizmo_drag_end(&mut self) {
        self.gizmo_drag = None;
    }

    /// Optional slice plane overlay. `None` = disabled.
    #[must_use]
    pub fn slice_plane(&self) -> Option<&SlicePlane> {
        self.slice_plane.as_ref()
    }

    /// Set the slice plane overlay. Pass `None` to disable.
    pub fn set_slice_plane(&mut self, plane: Option<SlicePlane>) {
        self.slice_plane = plane;
    }

    /// Optional grid cube overlay. `None` = disabled.
    #[must_use]
    pub fn grid_overlay(&self) -> Option<&GridCubeDescriptor> {
        self.grid_overlay.as_ref()
    }

    /// Set the grid cube overlay. Pass `None` to disable.
    pub fn set_grid_overlay(&mut self, overlay: Option<GridCubeDescriptor>) {
        self.grid_overlay = overlay;
    }
}
