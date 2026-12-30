//! Finds a graphics card, and a surface if there is a canvas.

use super::gpu::Gpu;
use crate::error::RenderError;

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn headless() -> Result<Gpu, RenderError> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = request(&instance, None).await?;
    Gpu::new(&adapter).await
}

/// A window of the desktop.
#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn for_window(
    surface: impl FnOnce(&wgpu::Instance) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError>,
    size: [u32; 2],
) -> Result<(Gpu, Screen), RenderError> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    let surface = surface(&instance).map_err(|e| RenderError::WgpuInit(e.to_string()))?;
    let adapter = request(&instance, Some(&surface)).await?;
    let gpu = Gpu::new(&adapter).await?;
    let screen = Screen::new(size, surface, &adapter, &gpu)?;
    Ok((gpu, screen))
}

async fn request(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, RenderError> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
        })
        .await
        .map_err(|e| RenderError::WgpuInit(e.to_string()))
}

/// The canvas on the page or the window, and how pictures get there.
pub(super) struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Screen {
    fn new(
        size: [u32; 2],
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        gpu: &Gpu,
    ) -> Result<Self, RenderError> {
        let abilities = surface.get_capabilities(adapter);
        // The shaders write sRGB values. A format that converts would do it a second time.
        let format = abilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .ok_or_else(|| RenderError::WgpuInit("the canvas has no plain format".into()))?;
        let mut screen = Self {
            surface,
            config: wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: 1,
                height: 1,
                present_mode: wgpu::PresentMode::Fifo,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                view_formats: vec![],
                desired_maximum_frame_latency: 2,
            },
        };
        let [width, height] = size.map(|v| v.clamp(1, gpu.max_side));
        screen.resize(gpu, width, height);
        Ok(screen)
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&gpu.device, &self.config);
    }

    /// The next picture. `None` if the browser has none right now.
    pub fn next(&self, gpu: &Gpu) -> Result<Option<wgpu::SurfaceTexture>, RenderError> {
        use wgpu::SurfaceError;
        match self.surface.get_current_texture() {
            Ok(texture) => Ok(Some(texture)),
            Err(SurfaceError::Timeout) => Ok(None),
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                self.surface.configure(&gpu.device, &self.config);
                match self.surface.get_current_texture() {
                    Ok(texture) => Ok(Some(texture)),
                    Err(SurfaceError::Timeout) => Ok(None),
                    Err(_) => Err(RenderError::SurfaceLost),
                }
            }
            Err(SurfaceError::OutOfMemory) => Err(RenderError::DeviceLost("out of memory".into())),
            Err(SurfaceError::Other) => Err(RenderError::SurfaceLost),
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) use web::for_canvas;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{request, Gpu, RenderError, Screen};
    use crate::studio::types::BackendKind;
    use wgpu::Backends;

    /// A canvas keeps its first kind of context. So WebGPU has to prove that it works before it may
    /// touch the canvas, else WebGL2 could not use it any more.
    pub async fn for_canvas(
        canvas: web_sys::HtmlCanvasElement,
        backend: BackendKind,
    ) -> Result<(Gpu, Screen), RenderError> {
        match backend {
            BackendKind::WebGpu => web_gpu(canvas).await.map_err(|(_, error)| error),
            BackendKind::WebGl2 => web_gl(canvas).await,
            BackendKind::Auto => match web_gpu(canvas).await {
                Ok(done) => Ok(done),
                Err((Some(canvas), first)) => web_gl(canvas).await.map_err(|second| {
                    let [first, second] = [first, second].map(|error| match error {
                        RenderError::WgpuInit(message) => message,
                        other => other.to_string(),
                    });
                    RenderError::WgpuInit(format!("no WebGPU: {first}; no WebGL2: {second}"))
                }),
                Err((None, error)) => Err(error),
            },
        }
    }

    type Unused = Option<web_sys::HtmlCanvasElement>;

    async fn web_gpu(
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<(Gpu, Screen), (Unused, RenderError)> {
        if !wgpu::util::is_browser_webgpu_supported().await {
            let error = RenderError::WgpuInit("this browser does not offer WebGPU here".into());
            return Err((Some(canvas), error));
        }
        let instance = instance(Backends::BROWSER_WEBGPU);
        let adapter = match request(&instance, None).await {
            Ok(adapter) => adapter,
            Err(error) => return Err((Some(canvas), error)),
        };
        let gpu = match Gpu::new(&adapter).await {
            Ok(gpu) => gpu,
            Err(error) => return Err((Some(canvas), error)),
        };
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| (None, RenderError::WgpuInit(e.to_string())))?;
        let size = [canvas.width(), canvas.height()];
        let screen = Screen::new(size, surface, &adapter, &gpu).map_err(|error| (None, error))?;
        Ok((gpu, screen))
    }

    async fn web_gl(canvas: web_sys::HtmlCanvasElement) -> Result<(Gpu, Screen), RenderError> {
        if !cfg!(feature = "webgl") {
            return Err(RenderError::WgpuInit(
                "this build has no WebGL2, see the feature `webgl`".into(),
            ));
        }
        let instance = instance(Backends::GL);
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|_| {
                RenderError::WgpuInit(
                    "WebGL2 is not available, or the canvas belongs to another context".into(),
                )
            })?;
        let adapter = request(&instance, Some(&surface)).await?;
        let gpu = Gpu::new(&adapter).await?;
        gpu.watch(&canvas)?;
        let screen = Screen::new([canvas.width(), canvas.height()], surface, &adapter, &gpu)?;
        Ok((gpu, screen))
    }

    fn instance(backends: Backends) -> wgpu::Instance {
        wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        })
    }
}
