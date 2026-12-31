//! The renderer and what it keeps between pictures.

use std::collections::HashMap;

use algorithms::rendering::sky::Backdrop;
use wgpu::{BindingResource, BufferUsages};

use super::batches::{Batch, Plan};
use super::connect::Screen;
use super::environment::{Baker, Environment, Scenery};
use super::gpu::{Gpu, Stream, Texture, Uniform, HDR, PICTURE};
use super::meshes::Mesh;
use super::pipelines::{
    screen_pipeline, BallPipelines, FluidPipelines, Layouts, ScenePipelines, ShapePipelines, OPEN,
};
use super::readback::Reading;
use super::shaders::Modules;
use super::shadows::TILES;
use super::targets::Targets;
use super::textures::Textures;
use super::timer::Timer;
use super::types::{Frame, MeshData, MeshId, Particle, TextureId};
use super::uniforms::{FinishData, OverlayData, SceneData, ViewData};
use super::volumes::Volumes;
use crate::error::RenderError;

/// Draws the scenes of the studio, into a canvas or without one.
pub struct StudioRenderer {
    pub(super) gpu: Gpu,
    pub(super) screen: Option<Screen>,
    pub(super) size: [u32; 2],
    pub(super) pixel_ratio: f32,
    pub(super) modules: Modules,
    pub(super) layouts: Layouts,
    pub(super) shape: ShapePipelines,
    /// For one and for four samples per pixel.
    pub(super) scene: [Option<ScenePipelines>; 2],
    pub(super) balls: [Option<BallPipelines>; 2],
    pub(super) fluid: Option<FluidPipelines>,
    pub(super) volumes: Option<Volumes>,
    pub(super) finish: FinishPipelines,
    baker: Baker,
    pub(super) environment: Environment,
    pub(super) textures: Textures,
    pub(super) meshes: HashMap<MeshId, Mesh>,
    next_mesh: u32,
    pub(super) targets: Option<Targets>,
    pub(super) groups: Groups,
    pub(super) view: ViewSlot,
    pub(super) lamps: [ViewSlot; TILES],
    pub(super) scene_data: Uniform<SceneData>,
    pub(super) finish_data: Uniform<FinishData>,
    pub(super) overlay_data: Uniform<OverlayData>,
    pub(super) shadow_atlas: Texture,
    pub(super) cast: Option<Cast>,
    /// The atlas does not show what is in the scene now.
    pub(super) old_shadows: bool,
    shadow_sampler: wgpu::Sampler,
    pub(super) streams: Streams,
    pub(super) plan: Plan,
    /// Balls in the order in which they are drawn, if some of them are clear.
    pub(super) sorted_balls: Vec<Particle>,
    pub(super) timer: Option<Timer>,
}

/// A camera or a lamp for the shaders.
pub(super) struct ViewSlot {
    pub data: Uniform<ViewData>,
    pub group: wgpu::BindGroup,
}

pub(super) struct Streams {
    pub instances: Stream,
    pub casters: Stream,
    pub balls: Stream,
    pub fluid: Stream,
    pub lines: Stream,
    pub lines_on_top: Stream,
    pub triangles_on_top: Stream,
}

/// The tiles of the shadow atlas with their places, and the batches in them.
#[derive(PartialEq)]
pub(super) struct Cast {
    pub atlas: [u32; 2],
    pub tiles: [Option<([[f32; 4]; 4], [u32; 2], u32)>; TILES],
    pub batches: [Vec<Batch>; TILES],
}

/// Passes over the whole picture.
pub(super) struct FinishPipelines {
    pub occlusion: wgpu::RenderPipeline,
    pub blur_across: wgpu::RenderPipeline,
    pub blur_down: wgpu::RenderPipeline,
    pub glow_start: wgpu::RenderPipeline,
    pub glow_down: wgpu::RenderPipeline,
    pub glow_up: wgpu::RenderPipeline,
    pub compose: wgpu::RenderPipeline,
    pub smooth: wgpu::RenderPipeline,
    pub show: Option<wgpu::RenderPipeline>,
}

/// Bind groups that depend on the targets, the sky or the atlas. Empty after one of them changed.
#[derive(Default)]
pub(super) struct Groups {
    pub scene: Option<wgpu::BindGroup>,
    pub overlay: Option<wgpu::BindGroup>,
    pub occlusion: Option<[wgpu::BindGroup; 3]>,
    pub glow_down: Vec<wgpu::BindGroup>,
    pub glow_up: Vec<wgpu::BindGroup>,
    pub compose: Option<wgpu::BindGroup>,
    pub smooth: Option<wgpu::BindGroup>,
    pub show: Option<wgpu::BindGroup>,
    /// The filter there and back, and the maps for the light.
    pub fluid: Option<[wgpu::BindGroup; 3]>,
}

impl StudioRenderer {
    /// Draws into a canvas. The canvas belongs to its first renderer, so another backend needs a new
    /// canvas.
    ///
    /// # Errors
    /// Fails with a message for people if the browser does not offer the backend.
    #[cfg(target_arch = "wasm32")]
    pub async fn for_canvas(
        canvas: web_sys::HtmlCanvasElement,
        backend: super::types::BackendKind,
    ) -> Result<Self, RenderError> {
        let size = [canvas.width(), canvas.height()];
        let (gpu, screen) = super::connect::for_canvas(canvas, backend).await?;
        Ok(Self::new(gpu, Some(screen), size))
    }

    /// Draws into a window of the desktop.
    ///
    /// # Errors
    /// Fails if there is no graphics card that can draw into the window.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn for_window(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let surface = |instance: &wgpu::Instance| instance.create_surface(window);
        let (gpu, screen) = super::connect::for_window(surface, [width, height]).await?;
        Ok(Self::new(gpu, Some(screen), [width, height]))
    }

    /// Like [`Self::for_window`], for windows that only offer their handle.
    ///
    /// # Errors
    /// Fails if there is no graphics card that can draw into the window.
    ///
    /// # Safety
    /// The window has to live longer than the renderer.
    #[cfg(not(target_arch = "wasm32"))]
    pub async unsafe fn for_raw_window(
        window: wgpu::SurfaceTargetUnsafe,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        // SAFETY: The caller promises that the window lives long enough.
        let surface = |instance: &wgpu::Instance| unsafe { instance.create_surface_unsafe(window) };
        let (gpu, screen) = super::connect::for_window(surface, [width, height]).await?;
        Ok(Self::new(gpu, Some(screen), [width, height]))
    }

    /// Draws without a window, for tests and for pictures.
    ///
    /// # Errors
    /// Fails if there is no graphics card.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn headless(width: u32, height: u32) -> Result<Self, RenderError> {
        let gpu = super::connect::headless().await?;
        Ok(Self::new(gpu, None, [width, height]))
    }

    fn new(gpu: Gpu, screen: Option<Screen>, size: [u32; 2]) -> Self {
        let device = &gpu.device;
        let modules = Modules::new(device);
        let layouts = Layouts::new(device);
        let baker = Baker::new(&gpu, &modules);
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let blend = Some(wgpu::BlendState {
            color: over,
            alpha: over,
        });
        let occlusion = |entry| screen_pipeline(device, &modules.occlusion, entry, OPEN, None);
        let present =
            |entry, format, blend| screen_pipeline(device, &modules.present, entry, format, blend);
        let view_slot = || {
            let data = gpu.uniform("view");
            let group = gpu.bind("view", &layouts.view, &[(0, data.read())]);
            ViewSlot { data, group }
        };
        let vertices = |label| Stream::new(label, BufferUsages::VERTEX);
        let size = size.map(|v| v.min(gpu.max_side));
        Self {
            shape: ShapePipelines::new(&gpu, &modules, &layouts),
            scene: [None, None],
            balls: [None, None],
            fluid: None,
            volumes: None,
            finish: FinishPipelines {
                occlusion: occlusion("fs_occlusion"),
                blur_across: occlusion("fs_blur_across"),
                blur_down: occlusion("fs_blur_down"),
                glow_start: present("fs_glow_start", HDR, None),
                glow_down: present("fs_glow_down", HDR, None),
                glow_up: present("fs_glow_up", HDR, blend),
                compose: present("fs_compose", PICTURE, None),
                smooth: present("fs_smooth", PICTURE, None),
                show: screen
                    .as_ref()
                    .map(|screen| present("fs_copy", screen.format(), None)),
            },
            environment: baker.bake(&gpu, 1, 1, &[0.5; 3]),
            baker,
            textures: Textures::new(&gpu, &modules),
            meshes: HashMap::new(),
            next_mesh: 1,
            targets: None,
            groups: Groups::default(),
            view: view_slot(),
            lamps: std::array::from_fn(|_| view_slot()),
            scene_data: gpu.uniform("scene"),
            finish_data: gpu.uniform("finish"),
            overlay_data: gpu.uniform("overlay"),
            shadow_atlas: shadow_atlas(&gpu, [1, 1]),
            cast: None,
            old_shadows: true,
            shadow_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
            streams: Streams {
                instances: vertices("instances"),
                casters: vertices("casters"),
                balls: vertices("balls"),
                fluid: vertices("fluid"),
                lines: vertices("lines"),
                lines_on_top: vertices("lines on top"),
                triangles_on_top: vertices("triangles on top"),
            },
            plan: Plan::default(),
            sorted_balls: Vec::new(),
            timer: Timer::new(&gpu),
            pixel_ratio: 1.0,
            size,
            modules,
            layouts,
            screen,
            gpu,
        }
    }

    /// Name of the graphics interface: `webgpu`, `webgl2`, `vulkan`, `dx12`, `metal` or `opengl`.
    #[must_use]
    pub fn backend(&self) -> &'static str {
        self.gpu.backend
    }

    /// Name of the graphics card, as far as the system tells it.
    #[must_use]
    pub fn adapter(&self) -> &str {
        &self.gpu.adapter
    }

    /// The graphics device, to prepare what [`Self::draw_under`] adds.
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    /// The queue of [`Self::device`].
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.gpu.queue
    }

    /// Changes the size of the pictures, in pixels of the screen.
    pub fn resize(&mut self, width: u32, height: u32) {
        let size = [width, height].map(|v| v.min(self.gpu.max_side));
        if size == self.size {
            return;
        }
        self.size = size;
        if let (Some(screen), true) = (&mut self.screen, size[0] > 0 && size[1] > 0) {
            screen.resize(&self.gpu, size[0], size[1]);
        }
    }

    /// Pixels of the screen per CSS pixel. Lines and outlines get this much wider.
    pub fn set_pixel_ratio(&mut self, ratio: f32) {
        self.pixel_ratio = if ratio.is_finite() {
            ratio.clamp(0.5, 8.0)
        } else {
            1.0
        };
    }

    /// Uploads a mesh.
    pub fn add_mesh(&mut self, mesh: &MeshData) -> MeshId {
        let id = MeshId(self.next_mesh);
        self.next_mesh += 1;
        self.meshes.insert(id, Mesh::new(&self.gpu, mesh));
        id
    }

    /// Replaces a mesh. This is cheap if only the vertices change and their number stays.
    pub fn update_mesh(&mut self, id: MeshId, mesh: &MeshData) {
        if let Some(old) = self.meshes.get_mut(&id) {
            old.update(&self.gpu, mesh);
            self.old_shadows = true;
        }
    }

    /// Removes a mesh. Instances that still name it are not drawn.
    pub fn remove_mesh(&mut self, id: MeshId) {
        self.meshes.remove(&id);
    }

    /// Uploads a texture with all its smaller levels. A texture larger than the graphics card can
    /// hold is halved until it fits.
    ///
    /// # Panics
    /// Panics if `rgba` does not have four bytes per pixel.
    pub fn add_texture(&mut self, width: u32, height: u32, rgba: &[u8], srgb: bool) -> TextureId {
        self.textures.add(&self.gpu, width, height, rgba, srgb)
    }

    /// Removes a texture. Materials that still name it are drawn without it.
    pub fn remove_texture(&mut self, id: TextureId) {
        self.textures.remove(id);
    }

    /// Sets the light around the scene: linear RGB in an equirectangular picture, with the top row
    /// first and -Z in the middle.
    ///
    /// # Panics
    /// Panics if `rgb` does not have three numbers per pixel.
    pub fn set_sky(&mut self, width: u32, height: u32, rgb: &[f32]) {
        self.environment = self.baker.bake(&self.gpu, width, height, rgb);
        self.groups.scene = None;
    }

    /// Replaces the picture that mirrors and the background show by a larger one of the same sky. The
    /// light in the scene stays as it is, which makes this much cheaper than [`Self::set_sky`].
    ///
    /// # Panics
    /// Panics if `rgb` does not have three numbers per pixel.
    pub fn sharpen_sky(&mut self, width: u32, height: u32, rgb: &[f32]) {
        self.environment.sky = super::environment::panorama(&self.gpu, width, height, rgb);
        self.groups.scene = None;
    }

    /// Sets what is behind the scene. The hills in it are drawn for each pixel of the screen. It stays
    /// until the next [`Self::set_sky`].
    pub fn set_backdrop(&mut self, backdrop: &Backdrop) {
        self.environment.scenery = Some(Scenery::new(&self.gpu, backdrop));
        self.groups.scene = None;
    }

    /// Reads the last picture back. In a browser, await the result; natively,
    /// [`crate::block_on`] waits for it. The renderer is free in the meantime.
    ///
    /// # Errors
    /// Fails if nothing was drawn yet.
    pub fn read_pixels(&self) -> Result<Reading, RenderError> {
        let targets = self
            .targets
            .as_ref()
            .ok_or_else(|| RenderError::Readback("nothing was drawn yet".into()))?;
        Ok(Reading::new(&self.gpu, &targets.picture.raw))
    }

    /// Makes the pipelines and the bind groups that this picture needs and that do not exist yet.
    pub(super) fn prepare_scene(&mut self, samples: u32, frame: &Frame<'_>) {
        let with_balls = !frame.particles.is_empty();
        let (gpu, modules, layouts) = (&self.gpu, &self.modules, &self.layouts);
        if !frame.fluid.is_empty() && self.fluid.as_ref().is_none_or(|f| f.samples != samples) {
            self.fluid = Some(FluidPipelines::new(gpu, modules, layouts, samples));
            self.groups.fluid = None;
        }
        if !frame.volumes.is_empty() {
            let volumes = self
                .volumes
                .get_or_insert_with(|| Volumes::new(gpu, modules, layouts, samples));
            volumes.resample(gpu, modules, layouts, samples);
            volumes.write(gpu, layouts, frame.volumes);
        }
        let balls = &mut self.balls[usize::from(samples > 1)];
        if with_balls && balls.is_none() {
            *balls = Some(BallPipelines::new(
                &self.gpu,
                &self.modules,
                &self.layouts,
                samples,
            ));
        }
        let pipelines = &mut self.scene[usize::from(samples > 1)];
        if pipelines.is_none() {
            *pipelines = Some(ScenePipelines::new(
                &self.gpu,
                &self.modules,
                &self.layouts,
                samples,
            ));
        }
        let Some(targets) = &self.targets else {
            return;
        };
        let white = self.textures.white();
        let sampler = |sampler| BindingResource::Sampler(sampler);
        if self.groups.scene.is_none() {
            let open = targets.occlusion.as_ref().map_or(white, |maps| &maps[0]);
            let geometry = targets.geometry.as_ref().map_or(white, |g| &g.map);
            let behind = targets.behind.as_ref().unwrap_or(white);
            let sky = &self.environment.sky;
            let scenery = self.environment.scenery.as_ref();
            let ridges = scenery.and_then(|s| s.ridges.as_ref()).unwrap_or(white);
            self.groups.scene = Some(self.gpu.bind(
                "scene",
                &self.layouts.scene,
                &[
                    (0, self.view.data.read()),
                    (1, self.scene_data.read()),
                    (2, self.shadow_atlas.read()),
                    (3, sampler(&self.shadow_sampler)),
                    (4, self.environment.reflections.read()),
                    (5, sky.read()),
                    (6, self.baker.table.read()),
                    (7, sampler(&self.baker.sampler)),
                    (8, sampler(&self.baker.sky_sampler)),
                    (9, open.read()),
                    (10, geometry.read()),
                    (11, behind.read()),
                    (12, scenery.map_or(sky, |s| &s.air).read()),
                    (13, ridges.read()),
                ],
            ));
        }
        if let (None, Some(maps), Some(fluid)) = (&self.groups.fluid, &targets.fluid, &self.fluid) {
            let filter = |pipeline: &wgpu::RenderPipeline, from: usize| {
                self.gpu.bind(
                    "filter",
                    &pipeline.get_bind_group_layout(0),
                    &[(0, self.view.data.read()), (1, maps.front[from].read())],
                )
            };
            self.groups.fluid = Some([
                filter(&fluid.across, 0),
                filter(&fluid.down, 1),
                self.gpu.bind(
                    "liquid",
                    &self.layouts.maps,
                    &[
                        (0, maps.front[0].read()),
                        (1, maps.inside.read()),
                        (2, white.read()),
                        (3, sampler(&self.baker.sampler)),
                    ],
                ),
            ]);
        }
        if self.groups.overlay.is_none() {
            let mask = targets.mask.as_ref().map_or(white, |mask| &mask.mean);
            self.groups.overlay = Some(self.gpu.bind(
                "overlay",
                &self.layouts.overlay,
                &[
                    (0, self.view.data.read()),
                    (1, self.overlay_data.read()),
                    (2, mask.read()),
                    (3, sampler(&self.baker.sampler)),
                ],
            ));
        }
        if self.groups.compose.is_none() {
            self.make_finish_groups();
        }
    }

    fn make_finish_groups(&mut self) {
        let Some(targets) = &self.targets else {
            return;
        };
        let gpu = &self.gpu;
        let finish = &self.finish;
        let white = self.textures.white();
        let smooth = || BindingResource::Sampler(&self.baker.sampler);
        let bind =
            |label, pipeline: &wgpu::RenderPipeline, entries: &[(u32, BindingResource<'_>)]| {
                gpu.bind(label, &pipeline.get_bind_group_layout(0), entries)
            };
        let light = &targets.light.mean;
        let geometry = targets.geometry.as_ref().map_or(white, |g| &g.map);

        if let Some([first, second]) = &targets.occlusion {
            let view = || (0, self.view.data.read());
            self.groups.occlusion = Some([
                bind(
                    "occlusion",
                    &finish.occlusion,
                    &[view(), (1, geometry.read())],
                ),
                bind(
                    "blur across",
                    &finish.blur_across,
                    &[view(), (1, geometry.read()), (2, first.read())],
                ),
                bind(
                    "blur down",
                    &finish.blur_down,
                    &[view(), (1, geometry.read()), (2, second.read())],
                ),
            ]);
        }

        self.groups.glow_down.clear();
        self.groups.glow_up.clear();
        if let Some(glow) = &targets.glow {
            let count = glow.levels.len();
            let level = |i: usize| (2, BindingResource::TextureView(&glow.levels[i]));
            self.groups.glow_down.push(bind(
                "glow",
                &finish.glow_start,
                &[
                    (1, self.finish_data.read()),
                    (2, light.read()),
                    (3, smooth()),
                ],
            ));
            self.groups.glow_down.extend(
                (1..count).map(|i| bind("glow", &finish.glow_down, &[level(i - 1), (3, smooth())])),
            );
            self.groups.glow_up.extend(
                (1..count).map(|i| bind("glow", &finish.glow_up, &[level(i), (3, smooth())])),
            );
        }

        let glow = targets.glow.as_ref().map_or(white, |glow| &glow.map);
        self.groups.compose = Some(bind(
            "compose",
            &finish.compose,
            &[
                (1, self.finish_data.read()),
                (2, light.read()),
                (3, smooth()),
                (4, targets.coverage.mean.read()),
                (5, glow.read()),
                (6, targets.overlay.mean.read()),
                (7, geometry.read()),
            ],
        ));
        self.groups.smooth = targets.sharp.as_ref().map(|sharp| {
            bind(
                "smooth",
                &finish.smooth,
                &[(0, self.view.data.read()), (2, sharp.read()), (3, smooth())],
            )
        });
        self.groups.show = finish
            .show
            .as_ref()
            .map(|show| bind("show", show, &[(2, targets.picture.read())]));
    }
}

pub(super) fn shadow_atlas(gpu: &Gpu, size: [u32; 2]) -> Texture {
    gpu.texture(
        "shadow atlas",
        &super::gpu::Shape::target(size[0], size[1], super::gpu::DEPTH),
    )
}
