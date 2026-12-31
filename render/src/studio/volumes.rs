//! Clouds and fog.

use algorithms::images::cloud_noise::CloudNoise;
use wgpu::{BindingResource, TextureUsages};

use super::gpu::{Gpu, Uniform};
use super::pipelines::{volume_pipeline, Layouts};
use super::shaders::Modules;
use super::types::{Volume, VolumeKind};
use crate::pod;

pub(super) const MOST: usize = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct VolumeData {
    center: [f32; 4],
    axes: [[f32; 4]; 3],
    color: [f32; 4],
    noise: [f32; 4],
    drift: [f32; 4],
}
pod!(VolumeData: center, axes, color, noise, drift);

impl VolumeData {
    fn new(volume: &Volume) -> Self {
        let [x, y, z] = volume.center;
        let [r, g, b] = volume.color;
        let repeats = 1.0 / volume.scale.max(1e-3);
        let kind = match volume.kind {
            VolumeKind::Fog => 0.0,
            VolumeKind::Cloud => 1.0,
        };
        Self {
            center: [x, y, z, kind],
            axes: std::array::from_fn(|k| {
                let [x, y, z] = volume.axes[k];
                [x, y, z, volume.half[k].max(1e-4)]
            }),
            color: [r, g, b, volume.density.max(0.0)],
            noise: [
                repeats,
                volume.cover.clamp(0.0, 1.0),
                volume.softness.clamp(0.0, 1.0),
                volume.steps as f32,
            ],
            drift: [
                (volume.drift[0] * repeats).fract(),
                (volume.drift[1] * repeats).fract(),
                (volume.drift[2] * repeats).fract(),
                volume.forward.clamp(0.0, 0.95),
            ],
        }
    }
}

/// The noise of all clouds, in a texture that repeats.
pub(super) struct Noise {
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// Whether it is only one texel, for scenes without clouds.
    pub is_empty: bool,
}

impl Noise {
    pub fn empty(gpu: &Gpu) -> Self {
        Self {
            is_empty: true,
            ..Self::of(gpu, 1, &[128])
        }
    }

    pub fn new(gpu: &Gpu) -> Self {
        let noise = CloudNoise::shared();
        Self::of(gpu, noise.size as u32, &noise.bytes())
    }

    fn of(gpu: &Gpu, side: u32, bytes: &[u8]) -> Self {
        let size = wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: side,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cloud noise"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side),
                rows_per_image: Some(side),
            },
            size,
        );
        let repeat = wgpu::AddressMode::Repeat;
        Self {
            view: texture.create_view(&Default::default()),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("cloud noise"),
                address_mode_u: repeat,
                address_mode_v: repeat,
                address_mode_w: repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            is_empty: false,
        }
    }

    pub fn read(&self) -> [BindingResource<'_>; 2] {
        [
            BindingResource::TextureView(&self.view),
            BindingResource::Sampler(&self.sampler),
        ]
    }
}

/// What scenes with clouds or fog need. Others do not make it.
pub(super) struct Volumes {
    pub pipeline: wgpu::RenderPipeline,
    pub samples: u32,
    slots: Vec<(Uniform<VolumeData>, wgpu::BindGroup)>,
}

impl Volumes {
    pub fn new(gpu: &Gpu, modules: &Modules, layouts: &Layouts, samples: u32) -> Self {
        Self {
            pipeline: volume_pipeline(gpu, modules, layouts, samples),
            samples,
            slots: Vec::new(),
        }
    }

    /// For another number of samples per pixel.
    pub fn resample(&mut self, gpu: &Gpu, modules: &Modules, layouts: &Layouts, samples: u32) {
        if self.samples != samples {
            self.pipeline = volume_pipeline(gpu, modules, layouts, samples);
            self.samples = samples;
        }
    }

    pub fn write(&mut self, gpu: &Gpu, layouts: &Layouts, volumes: &[Volume]) {
        for (index, volume) in volumes.iter().take(MOST).enumerate() {
            if index == self.slots.len() {
                let data = gpu.uniform::<VolumeData>("volume");
                let group = gpu.bind("volume", &layouts.volume, &[(0, data.read())]);
                self.slots.push((data, group));
            }
            self.slots[index].0.write(gpu, &VolumeData::new(volume));
        }
    }

    pub fn group(&self, index: usize) -> &wgpu::BindGroup {
        &self.slots[index].1
    }
}
