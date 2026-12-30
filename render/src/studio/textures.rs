//! Uploaded textures and the groups of maps that materials use together.

use std::collections::HashMap;

use wgpu::{BindingResource, TextureFormat, TextureUsages};

use super::gpu::{Gpu, Shape, Texture};
use super::passes::screen_pass;
use super::pipelines::screen_pipeline;
use super::shaders::Modules;
use super::types::{Material, TextureId};

/// The maps of a material: color, normals, and occlusion with roughness and metal.
pub(super) type Maps = [Option<TextureId>; 3];

pub(super) fn maps_of(material: &Material) -> Maps {
    [material.base_map, material.normal_map, material.orm_map]
}

pub(super) struct Textures {
    all: HashMap<TextureId, Texture>,
    next: u32,
    groups: HashMap<Maps, wgpu::BindGroup>,
    white: Texture,
    flat_normal: Texture,
    sampler: wgpu::Sampler,
    level_sampler: wgpu::Sampler,
    halve_linear: wgpu::RenderPipeline,
    halve_srgb: wgpu::RenderPipeline,
}

impl Textures {
    pub fn new(gpu: &Gpu, modules: &Modules) -> Self {
        let linear = wgpu::FilterMode::Linear;
        let halve =
            |format| screen_pipeline(&gpu.device, &modules.environment, "fs_halve", format, None);
        Self {
            all: HashMap::new(),
            next: 1,
            groups: HashMap::new(),
            white: single(gpu, "white", [255; 4]),
            flat_normal: single(gpu, "flat normal", [128, 128, 255, 255]),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("maps"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: linear,
                min_filter: linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            level_sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("levels"),
                mag_filter: linear,
                min_filter: linear,
                ..Default::default()
            }),
            halve_linear: halve(TextureFormat::Rgba8Unorm),
            halve_srgb: halve(TextureFormat::Rgba8UnormSrgb),
        }
    }

    pub fn white(&self) -> &Texture {
        &self.white
    }

    pub fn add(
        &mut self,
        gpu: &Gpu,
        width: u32,
        height: u32,
        rgba: &[u8],
        srgb: bool,
    ) -> TextureId {
        assert!(
            width > 0 && height > 0 && rgba.len() == width as usize * height as usize * 4,
            "{} bytes do not fit a texture of {width} x {height}",
            rgba.len()
        );
        let mut size = [width, height];
        let mut smaller: Option<Vec<u8>> = None;
        while size[0].max(size[1]) > gpu.max_side {
            smaller = Some(halved(smaller.as_deref().unwrap_or(rgba), &mut size));
        }
        let pixels = smaller.as_deref().unwrap_or(rgba);
        let levels = size[0].max(size[1]).ilog2() + 1;
        let (format, pipeline) = if srgb {
            (TextureFormat::Rgba8UnormSrgb, &self.halve_srgb)
        } else {
            (TextureFormat::Rgba8Unorm, &self.halve_linear)
        };
        let texture = gpu.texture(
            "map",
            &Shape::target(size[0], size[1], format)
                .with_levels(levels)
                .with_usage(TextureUsages::COPY_DST),
        );
        gpu.upload(&texture, pixels, size[0], size[1]);
        self.fill_levels(gpu, &texture, levels, pipeline);
        let id = TextureId(self.next);
        self.next += 1;
        self.all.insert(id, texture);
        id
    }

    fn fill_levels(
        &self,
        gpu: &Gpu,
        texture: &Texture,
        levels: u32,
        pipeline: &wgpu::RenderPipeline,
    ) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for level in 1..levels {
            let above = texture.level(level - 1, 0);
            let group = gpu.bind(
                "level",
                &pipeline.get_bind_group_layout(0),
                &[
                    (2, BindingResource::TextureView(&above)),
                    (4, BindingResource::Sampler(&self.level_sampler)),
                ],
            );
            screen_pass(&mut encoder, &texture.level(level, 0), pipeline, &group);
        }
        gpu.queue.submit([encoder.finish()]);
    }

    pub fn remove(&mut self, id: TextureId) {
        self.all.remove(&id);
        self.groups.retain(|maps, _| !maps.contains(&Some(id)));
    }

    /// Makes the group for these maps. A map that was removed counts as missing.
    pub fn prepare(&mut self, gpu: &Gpu, layout: &wgpu::BindGroupLayout, maps: &Maps) {
        if self.groups.contains_key(maps) {
            return;
        }
        let find = |id: Option<TextureId>| id.and_then(|id| self.all.get(&id));
        let group = gpu.bind(
            "maps",
            layout,
            &[
                (0, find(maps[0]).unwrap_or(&self.white).read()),
                (1, find(maps[1]).unwrap_or(&self.flat_normal).read()),
                (2, find(maps[2]).unwrap_or(&self.white).read()),
                (3, BindingResource::Sampler(&self.sampler)),
            ],
        );
        self.groups.insert(*maps, group);
    }

    pub fn group(&self, maps: &Maps) -> Option<&wgpu::BindGroup> {
        self.groups.get(maps)
    }
}

fn single(gpu: &Gpu, label: &str, texel: [u8; 4]) -> Texture {
    let texture = gpu.texture(
        label,
        &Shape::target(1, 1, TextureFormat::Rgba8Unorm).with_usage(TextureUsages::COPY_DST),
    );
    gpu.upload(&texture, &texel, 1, 1);
    texture
}

/// Mean of four pixels each, for pictures that are too large for the card.
fn halved(rgba: &[u8], size: &mut [u32; 2]) -> Vec<u8> {
    let [width, height] = size.map(|v| v as usize);
    *size = size.map(|v| (v / 2).max(1));
    let [new_width, new_height] = size.map(|v| v as usize);
    let mut out = Vec::with_capacity(new_width * new_height * 4);
    for y in 0..new_height {
        for x in 0..new_width {
            for channel in 0..4 {
                let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| {
                        let column = (2 * x + dx).min(width - 1);
                        let row = (2 * y + dy).min(height - 1);
                        u32::from(rgba[(row * width + column) * 4 + channel])
                    })
                    .sum();
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}
