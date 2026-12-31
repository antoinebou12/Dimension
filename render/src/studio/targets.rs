//! Textures with the size of the picture. The ones that not every picture needs are made on demand
//! and stay until the size changes.

use wgpu::{TextureFormat, TextureUsages};

use super::gpu::{Gpu, Shape, Texture, DEPTH, HDR, PICTURE};
use super::pipelines::{COVERAGE, OPEN};

/// A target that may have several samples per pixel, and the texture with their mean.
pub(super) struct Smooth {
    samples: Option<Texture>,
    pub mean: Texture,
}

impl Smooth {
    fn new(gpu: &Gpu, label: &str, size: [u32; 2], format: TextureFormat, n: u32) -> Self {
        let [width, height] = size;
        let mean = Shape::target(width, height, format).with_usage(TextureUsages::COPY_SRC);
        Self {
            samples: (n > 1).then(|| gpu.texture(label, &Shape::samples(width, height, format, n))),
            mean: gpu.texture(label, &mean),
        }
    }

    pub fn attach(&self) -> wgpu::RenderPassColorAttachment<'_> {
        let clear = wgpu::Color::TRANSPARENT;
        match &self.samples {
            Some(samples) => super::passes::color(&samples.view, Some(&self.mean.view), clear),
            None => super::passes::color(&self.mean.view, None, clear),
        }
    }

    /// Like [`attach`](Self::attach), for the first of two passes.
    pub fn attach_first(&self) -> wgpu::RenderPassColorAttachment<'_> {
        let mut attachment = self.attach();
        attachment.ops.store = wgpu::StoreOp::Store;
        attachment
    }

    /// For a pass that draws over an earlier one.
    pub fn attach_again(&self) -> wgpu::RenderPassColorAttachment<'_> {
        let mut attachment = self.attach();
        attachment.ops.load = wgpu::LoadOp::Load;
        attachment
    }
}

pub(super) struct Geometry {
    pub map: Texture,
    pub depth: Texture,
}

pub(super) struct Glow {
    pub map: Texture,
    pub levels: Vec<wgpu::TextureView>,
}

pub(super) struct Targets {
    pub size: [u32; 2],
    pub samples: u32,
    pub light: Smooth,
    pub coverage: Smooth,
    pub depth: Texture,
    pub overlay: Smooth,
    pub picture: Texture,
    /// The picture before its borders are smoothed.
    pub sharp: Option<Texture>,
    pub geometry: Option<Geometry>,
    /// Two, because the blur goes back and forth.
    pub occlusion: Option<[Texture; 2]>,
    pub glow: Option<Glow>,
    pub mask: Option<Smooth>,
    /// The picture without glass, for the light that glass bends.
    pub behind: Option<Texture>,
    /// Length of the way through water and the like.
    pub thickness: Option<Texture>,
}

/// What a picture needs besides the targets that all pictures need.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Extras {
    pub sharp: bool,
    pub geometry: bool,
    pub occlusion: bool,
    pub glow: bool,
    pub mask: bool,
    pub behind: bool,
    pub thickness: bool,
}

impl Targets {
    pub fn new(gpu: &Gpu, size: [u32; 2], samples: u32) -> Self {
        let [width, height] = size;
        Self {
            size,
            samples,
            light: Smooth::new(gpu, "light", size, HDR, samples),
            coverage: Smooth::new(gpu, "coverage", size, COVERAGE, samples),
            depth: gpu.texture("depth", &Shape::samples(width, height, DEPTH, samples)),
            overlay: Smooth::new(gpu, "overlay", size, PICTURE, samples),
            picture: gpu.texture(
                "picture",
                &Shape::target(width, height, PICTURE).with_usage(TextureUsages::COPY_SRC),
            ),
            sharp: None,
            geometry: None,
            occlusion: None,
            glow: None,
            mask: None,
            behind: None,
            thickness: None,
        }
    }

    /// Makes what is missing. Returns whether something is new.
    pub fn provide(&mut self, gpu: &Gpu, extras: Extras) -> bool {
        let [width, height] = self.size;
        let mut new = false;
        if extras.sharp && self.sharp.is_none() {
            self.sharp = Some(gpu.texture("sharp", &Shape::target(width, height, PICTURE)));
            new = true;
        }
        if extras.geometry && self.geometry.is_none() {
            self.geometry = Some(Geometry {
                map: gpu.texture("geometry", &Shape::target(width, height, HDR)),
                depth: gpu.texture("geometry depth", &Shape::samples(width, height, DEPTH, 1)),
            });
            new = true;
        }
        if extras.occlusion && self.occlusion.is_none() {
            let shape = || Shape::target(width.div_ceil(2), height.div_ceil(2), OPEN);
            self.occlusion = Some([(); 2].map(|()| gpu.texture("occlusion", &shape())));
            new = true;
        }
        if extras.glow && self.glow.is_none() {
            let count = (width.min(height).max(8).ilog2() - 2).min(6);
            let map = gpu.texture(
                "glow",
                &Shape::target((width / 2).max(1), (height / 2).max(1), HDR).with_levels(count),
            );
            let levels = (0..count).map(|level| map.level(level, 0)).collect();
            self.glow = Some(Glow { map, levels });
            new = true;
        }
        if extras.mask && self.mask.is_none() {
            self.mask = Some(Smooth::new(gpu, "mask", self.size, PICTURE, self.samples));
            new = true;
        }
        if extras.thickness && self.thickness.is_none() {
            let shape = Shape::target(width, height, TextureFormat::R16Float);
            self.thickness = Some(gpu.texture("thickness", &shape));
            new = true;
        }
        if extras.behind && self.behind.is_none() {
            let shape = Shape::target(width, height, HDR).with_usage(TextureUsages::COPY_DST);
            self.behind = Some(gpu.texture("behind the glass", &shape));
            new = true;
        }
        new
    }
}
