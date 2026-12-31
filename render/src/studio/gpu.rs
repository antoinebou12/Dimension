//! The device, and buffers and textures that know their size.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::backend::bytes::{bytes_of, cast_slice, Pod};

use crate::error::RenderError;

/// All bytes that the renderer holds on the graphics card.
#[derive(Clone, Debug, Default)]
pub(super) struct Memory(Arc<AtomicU64>);

impl Memory {
    pub fn bytes(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn hold(&self, bytes: u64) -> Held {
        self.0.fetch_add(bytes, Ordering::Relaxed);
        Held {
            bytes,
            memory: self.clone(),
        }
    }
}

/// Counts as long as it lives.
#[derive(Debug)]
struct Held {
    bytes: u64,
    memory: Memory,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.memory.0.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

pub(super) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub memory: Memory,
    pub backend: &'static str,
    pub adapter: String,
    /// The HDR format can have four samples per pixel.
    pub smooth: bool,
    pub timestamps: bool,
    /// Largest side of a texture.
    pub max_side: u32,
    lost: Arc<Mutex<Option<String>>>,
}

impl Gpu {
    pub async fn new(adapter: &wgpu::Adapter) -> Result<Self, RenderError> {
        let features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        // The limits of WebGL2 everywhere, so that no backend gets a shader that another refuses.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let max_side = limits.max_texture_dimension_2d;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("studio"),
                required_features: features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                trace: wgpu::Trace::default(),
            })
            .await
            .map_err(|e| RenderError::WgpuInit(e.to_string()))?;

        let hdr = adapter.get_texture_format_features(HDR);
        if !hdr
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        {
            return Err(RenderError::WgpuInit(
                "the graphics card cannot draw into half float textures".into(),
            ));
        }
        let smooth = hdr
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
            && hdr
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE);

        let lost = Arc::new(Mutex::new(None));
        let note = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            if let Ok(mut note) = note.lock() {
                *note = Some(if message.is_empty() {
                    format!("{reason:?}")
                } else {
                    message
                });
            }
        });

        let info = adapter.get_info();
        Ok(Self {
            device,
            queue,
            memory: Memory::default(),
            backend: match info.backend {
                wgpu::Backend::BrowserWebGpu => "webgpu",
                wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => "webgl2",
                wgpu::Backend::Gl => "opengl",
                wgpu::Backend::Vulkan => "vulkan",
                wgpu::Backend::Metal => "metal",
                wgpu::Backend::Dx12 => "dx12",
                wgpu::Backend::Noop => "none",
            },
            adapter: adapter_name(&info),
            smooth,
            timestamps: features.contains(wgpu::Features::TIMESTAMP_QUERY),
            max_side,
            lost,
        })
    }

    /// Notes that the browser took the WebGL context away, which wgpu does not notice.
    #[cfg(target_arch = "wasm32")]
    pub fn watch(&self, canvas: &web_sys::HtmlCanvasElement) -> Result<(), RenderError> {
        use wasm_bindgen::{closure::Closure, JsCast};
        let lost = Arc::clone(&self.lost);
        let note = Closure::<dyn FnMut()>::new(move || {
            if let Ok(mut lost) = lost.lock() {
                *lost = Some("the browser took the WebGL context away".into());
            }
        });
        canvas
            .add_event_listener_with_callback(
                "webglcontextlost",
                note.into_js_value().unchecked_ref(),
            )
            .map_err(|_| RenderError::WgpuInit("the canvas accepts no listener".into()))
    }

    /// Fails after the device was lost, for example because the driver crashed.
    pub fn check(&self) -> Result<(), RenderError> {
        match self.lost.lock().ok().and_then(|note| note.clone()) {
            Some(message) => Err(RenderError::DeviceLost(message)),
            None => Ok(()),
        }
    }

    pub fn uniform<T: Pod>(&self, label: &str) -> Uniform<T> {
        Uniform {
            buffer: self.buffer(label, wgpu::BufferUsages::UNIFORM, size_of::<T>() as u64),
            kind: std::marker::PhantomData,
        }
    }

    pub fn buffer(&self, label: &str, usage: wgpu::BufferUsages, bytes: u64) -> Buffer {
        let bytes = bytes.max(16).next_multiple_of(4);
        Buffer {
            raw: self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            _held: self.memory.hold(bytes),
        }
    }

    pub fn texture(&self, label: &str, shape: &Shape) -> Texture {
        let size = wgpu::Extent3d {
            width: shape.width.max(1),
            height: shape.height.max(1),
            depth_or_array_layers: shape.layers,
        };
        let raw = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: shape.levels,
            sample_count: shape.samples,
            dimension: wgpu::TextureDimension::D2,
            format: shape.format,
            usage: shape.usage,
            view_formats: &[],
        });
        let view = raw.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(if shape.layers == 6 {
                wgpu::TextureViewDimension::Cube
            } else {
                wgpu::TextureViewDimension::D2
            }),
            ..Default::default()
        });
        let texel = u64::from(shape.format.block_copy_size(None).unwrap_or(4));
        let texels: u64 = (0..shape.levels)
            .map(|level| {
                u64::from((size.width >> level).max(1)) * u64::from((size.height >> level).max(1))
            })
            .sum();
        let bytes = texels * texel * u64::from(shape.layers) * u64::from(shape.samples);
        Texture {
            raw,
            view,
            _held: self.memory.hold(bytes),
        }
    }

    /// Fills the first level.
    pub fn upload(&self, texture: &Texture, bytes: &[u8], width: u32, height: u32) {
        self.queue.write_texture(
            texture.raw.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((bytes.len() / height as usize) as u32),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn bind(
        &self,
        label: &str,
        layout: &wgpu::BindGroupLayout,
        entries: &[(u32, wgpu::BindingResource<'_>)],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = entries
            .iter()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries,
        })
    }
}

fn adapter_name(info: &wgpu::AdapterInfo) -> String {
    [&info.name, &info.driver_info, &info.driver]
        .into_iter()
        .find(|text| !text.is_empty())
        .cloned()
        .unwrap_or_else(|| "unknown".into())
}

/// Format of all light before the tone map.
pub(super) const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Light in four bytes, only for reading.
pub(super) const SHARED_EXPONENT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb9e5Ufloat;
/// Format of the finished picture. The shaders write sRGB values into it.
pub const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub(super) struct Shape {
    pub width: u32,
    pub height: u32,
    /// 6 for a cube.
    pub layers: u32,
    pub levels: u32,
    pub samples: u32,
    pub format: wgpu::TextureFormat,
    pub usage: wgpu::TextureUsages,
}

impl Shape {
    /// A texture that passes write and read.
    pub fn target(width: u32, height: u32, format: wgpu::TextureFormat) -> Self {
        Self {
            width,
            height,
            layers: 1,
            levels: 1,
            samples: 1,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        }
    }

    /// A picture that is uploaded and then only read.
    pub fn picture(width: usize, height: usize, format: wgpu::TextureFormat) -> Self {
        Self {
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            ..Self::target(width as u32, height as u32, format)
        }
    }

    /// A target that is only written, with several samples per pixel.
    pub fn samples(width: u32, height: u32, format: wgpu::TextureFormat, samples: u32) -> Self {
        Self {
            samples,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            ..Self::target(width, height, format)
        }
    }

    pub fn with_levels(self, levels: u32) -> Self {
        Self { levels, ..self }
    }

    pub fn with_usage(self, usage: wgpu::TextureUsages) -> Self {
        Self {
            usage: self.usage | usage,
            ..self
        }
    }
}

pub(super) struct Texture {
    pub raw: wgpu::Texture,
    pub view: wgpu::TextureView,
    _held: Held,
}

impl Texture {
    pub fn read(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::TextureView(&self.view)
    }

    /// One level of one layer, to draw into it or to read only from it.
    pub fn level(&self, level: u32, layer: u32) -> wgpu::TextureView {
        self.raw.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: level,
            mip_level_count: Some(1),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        })
    }
}

pub(super) struct Buffer {
    pub raw: wgpu::Buffer,
    _held: Held,
}

/// A buffer that is filled again in each frame and grows when needed.
pub(super) struct Stream {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: Option<Buffer>,
    /// What the card has.
    sent: Vec<u8>,
}

impl Stream {
    pub fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage,
            buffer: None,
            sent: Vec::new(),
        }
    }

    /// Sends the blocks that differ from what the card has, and says whether anything changed.
    pub fn write<T: Pod>(&mut self, gpu: &Gpu, data: &[T]) -> bool {
        const BLOCK: usize = 1 << 14;
        let bytes: &[u8] = cast_slice(data);
        let mut changed = self.sent.len() != bytes.len();
        if bytes.is_empty() {
            self.sent.clear();
            return changed;
        }
        let needed = bytes.len() as u64;
        let buffer = match self.buffer.take() {
            Some(buffer) if buffer.raw.size() >= needed => buffer,
            _ => {
                self.sent.clear();
                gpu.buffer(self.label, self.usage, needed + needed / 2)
            }
        };
        let mut first = None;
        for start in (0..bytes.len()).step_by(BLOCK).chain([bytes.len()]) {
            let end = bytes.len().min(start + BLOCK);
            if start < end && self.sent.get(start..end) != Some(&bytes[start..end]) {
                first.get_or_insert(start);
            } else if let Some(first) = first.take() {
                changed = true;
                let part = &bytes[first..start];
                gpu.queue.write_buffer(&buffer.raw, first as u64, part);
            }
        }
        if changed {
            self.sent.clear();
            self.sent.extend_from_slice(bytes);
        }
        self.buffer = Some(buffer);
        changed
    }

    /// The part from `start` bytes on. Only after [`Self::write`] with data.
    pub fn from(&self, start: u64) -> Option<wgpu::BufferSlice<'_>> {
        self.buffer.as_ref().map(|b| b.raw.slice(start..))
    }
}

/// A buffer with one value.
pub(super) struct Uniform<T> {
    pub buffer: Buffer,
    kind: std::marker::PhantomData<T>,
}

impl<T: Pod> Uniform<T> {
    pub fn write(&self, gpu: &Gpu, value: &T) {
        gpu.queue.write_buffer(&self.buffer.raw, 0, bytes_of(value));
    }

    pub fn read(&self) -> wgpu::BindingResource<'_> {
        self.buffer.raw.as_entire_binding()
    }
}
