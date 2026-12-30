//! Light from the sky: smooth light as spherical harmonics (Ramamoorthi and Hanrahan, "An Efficient
//! Representation for Irradiance Environment Maps") and reflections as a cube with one level per
//! roughness.

use std::f32::consts::PI;

use crate::backend::bytes::cast_slice;
use crate::pod;
use wgpu::{BindingResource, TextureUsages};

use super::gpu::{Gpu, Shape, Texture, HDR};
use super::passes::{color, screen_pass};
use super::pipelines::screen_pipeline;
use super::shaders::Modules;

const TABLE_SIZE: u32 = 64;
const SAMPLES: f32 = 96.0;
/// Levels end at this size, which is enough for the light of a rough surface.
const SMALLEST_FACE: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct Face {
    settings: [f32; 4],
}
pod!(Face: settings);

/// The passes that prepare a sky.
pub(super) struct Baker {
    panorama: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    reflections: wgpu::RenderPipeline,
    pub sampler: wgpu::Sampler,
    pub sky_sampler: wgpu::Sampler,
    pub table: Texture,
}

pub(super) struct Environment {
    pub sky: Texture,
    pub reflections: Texture,
    pub harmonics: [[f32; 4]; 9],
    pub last_level: f32,
}

#[derive(Clone, Copy)]
enum Input<'a> {
    Panorama(&'a wgpu::TextureView),
    Cube(&'a wgpu::TextureView),
}

impl Baker {
    pub fn new(gpu: &Gpu, modules: &Modules) -> Self {
        let pipeline = |entry| screen_pipeline(&gpu.device, &modules.environment, entry, HDR, None);
        let smooth = wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        };
        let table = gpu.texture("brdf", &Shape::target(TABLE_SIZE, TABLE_SIZE, HDR));
        let table_pipeline = pipeline("fs_brdf_table");
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(color(&table.view, None, wgpu::Color::BLACK))],
                ..Default::default()
            });
            pass.set_pipeline(&table_pipeline);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
        Self {
            panorama: pipeline("fs_panorama"),
            copy: pipeline("fs_copy_cube"),
            reflections: pipeline("fs_reflections"),
            sampler: gpu.device.create_sampler(&smooth),
            sky_sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("sky"),
                address_mode_u: wgpu::AddressMode::Repeat,
                ..smooth
            }),
            table,
        }
    }

    /// Prepares a sky of linear RGB in rows from the top.
    pub fn bake(&self, gpu: &Gpu, width: u32, height: u32, rgb: &[f32]) -> Environment {
        assert!(
            width > 0 && height > 0 && rgb.len() == width as usize * height as usize * 3,
            "{} numbers do not fit a sky of {width} x {height}",
            rgb.len()
        );
        let mut size = [width, height];
        let mut smaller: Option<Vec<f32>> = None;
        while size[0].max(size[1]) > gpu.max_side {
            smaller = Some(halved(smaller.as_deref().unwrap_or(rgb), &mut size));
        }
        let rgb = smaller.as_deref().unwrap_or(rgb);
        let [width, height] = size;

        let sky = gpu.texture(
            "sky",
            &Shape::target(width, height, HDR).with_usage(TextureUsages::COPY_DST),
        );
        let texels: Vec<[u16; 4]> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [half_float(c[0]), half_float(c[1]), half_float(c[2]), 0x3C00])
            .collect();
        gpu.upload(&sky, cast_slice(&texels), width, height);

        let side = (width / 4).next_power_of_two().clamp(32, 512);
        let levels = side.ilog2() + 1;
        let last = levels - 1 - SMALLEST_FACE.ilog2();
        let source = cube(gpu, "sky cube", side, levels);
        let reflections = cube(gpu, "reflections", side, last + 1);

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut draw = |target: &Texture, level: u32, input: Input<'_>, roughness: f32| {
            let pipeline = match input {
                Input::Panorama(_) => &self.panorama,
                Input::Cube(_) if roughness == 0.0 => &self.copy,
                Input::Cube(_) => &self.reflections,
            };
            self.draw_faces(
                gpu,
                &mut encoder,
                target,
                level,
                side,
                pipeline,
                input,
                roughness,
            );
        };
        draw(&source, 0, Input::Panorama(&sky.view), 0.0);
        for level in 1..levels {
            let above = cube_level(&source, level - 1);
            draw(&source, level, Input::Cube(&above), 0.0);
        }
        for level in 0..=last {
            let roughness = level as f32 / last as f32;
            draw(&reflections, level, Input::Cube(&source.view), roughness);
        }
        gpu.queue.submit([encoder.finish()]);

        Environment {
            sky,
            reflections,
            harmonics: harmonics(width as usize, height as usize, rgb),
            last_level: last as f32,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_faces(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target: &Texture,
        level: u32,
        side: u32,
        pipeline: &wgpu::RenderPipeline,
        input: Input<'_>,
        roughness: f32,
    ) {
        let (picture, sampler) = match input {
            Input::Panorama(view) => ((2, BindingResource::TextureView(view)), &self.sky_sampler),
            Input::Cube(view) => ((3, BindingResource::TextureView(view)), &self.sampler),
        };
        for layer in 0..6 {
            let face = gpu.uniform::<Face>("face");
            let settings = [layer as f32, roughness, side as f32, SAMPLES];
            face.write(gpu, &Face { settings });
            let group = gpu.bind(
                "face",
                &pipeline.get_bind_group_layout(0),
                &[
                    (1, face.read()),
                    picture.clone(),
                    (4, BindingResource::Sampler(sampler)),
                ],
            );
            screen_pass(encoder, &target.level(level, layer), pipeline, &group);
        }
    }
}

fn cube(gpu: &Gpu, label: &str, side: u32, levels: u32) -> Texture {
    gpu.texture(
        label,
        &Shape {
            layers: 6,
            ..Shape::target(side, side, HDR).with_levels(levels)
        },
    )
}

fn cube_level(cube: &Texture, level: u32) -> wgpu::TextureView {
    cube.raw.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

/// Nine colors. The shader multiplies them with `1, y, z, x, xy, yz, 3z² - 1, xz, x² - y²` of the
/// normal and gets the irradiance divided by pi.
fn harmonics(width: usize, height: usize, rgb: &[f32]) -> [[f32; 4]; 9] {
    let mut sums = [[0.0_f64; 3]; 9];
    for (y, row) in rgb.chunks_exact(width * 3).enumerate() {
        let [top, bottom] = [y, y + 1].map(|v| (PI * v as f32 / height as f32).cos());
        let solid = 2.0 * PI / width as f32 * (top - bottom);
        let (sine, cosine) = (PI * (y as f32 + 0.5) / height as f32).sin_cos();
        for (x, color) in row.as_chunks::<3>().0.iter().enumerate() {
            let (east, north) = (2.0 * PI * ((x as f32 + 0.5) / width as f32 - 0.5)).sin_cos();
            let shape = basis([sine * east, cosine, -sine * north]);
            for (sum, value) in sums.iter_mut().zip(shape) {
                for (total, c) in sum.iter_mut().zip(color) {
                    *total += f64::from(in_range(*c) * value * solid);
                }
            }
        }
    }
    // Squared constant of each function times the share of its band that a matte surface keeps.
    let even = 0.282_095_f32.powi(2);
    let slope = 0.488_603_f32.powi(2) * 2.0 / 3.0;
    let mixed = 1.092_548_f32.powi(2) / 4.0;
    let along = 0.315_392_f32.powi(2) / 4.0;
    let cross = 0.546_274_f32.powi(2) / 4.0;
    let factors = [even, slope, slope, slope, mixed, mixed, along, mixed, cross];
    std::array::from_fn(|i| {
        let c = sums[i].map(|v| v as f32 * factors[i]);
        [c[0], c[1], c[2], 0.0]
    })
}

fn basis([x, y, z]: [f32; 3]) -> [f32; 9] {
    [
        1.0,
        y,
        z,
        x,
        x * y,
        y * z,
        3.0 * z * z - 1.0,
        x * z,
        x * x - y * y,
    ]
}

/// The range of a half float, so that smooth light and reflections see the same sun.
fn in_range(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 65504.0)
    }
}

fn half_float(v: f32) -> u16 {
    let v = in_range(v);
    if v < 6.103_515_6e-5 {
        return (v * 16_777_216.0).round() as u16;
    }
    let rounded = (v.to_bits() + 0x1000) >> 13;
    (rounded - (112 << 10)).min(0x7BFF) as u16
}

fn halved(rgb: &[f32], size: &mut [u32; 2]) -> Vec<f32> {
    let [width, height] = size.map(|v| v as usize);
    *size = size.map(|v| (v / 2).max(1));
    let [new_width, new_height] = size.map(|v| v as usize);
    let mut out = Vec::with_capacity(new_width * new_height * 3);
    for y in 0..new_height {
        for x in 0..new_width {
            for channel in 0..3 {
                let sum: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .map(|(dx, dy)| {
                        let column = (2 * x + dx).min(width - 1);
                        let row = (2 * y + dy).min(height - 1);
                        rgb[(row * width + column) * 3 + channel]
                    })
                    .sum();
                out.push(0.25 * sum);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_keep_their_value() {
        for (value, bits) in [
            (0.0, 0),
            (0.5, 0x3800),
            (1.0, 0x3C00),
            (65504.0, 0x7BFF),
            (1e9, 0x7BFF),
        ] {
            assert_eq!(half_float(value), bits, "{value}");
        }
    }

    #[test]
    fn light_from_above_lights_what_faces_up() {
        let (width, height) = (64, 32);
        let count = width * height * 3;
        let sky: Vec<f32> = (0..count)
            .map(|i| f32::from(u8::from(i < count / 2)))
            .collect();
        let sums = harmonics(width, height, &sky);
        let light = |n| -> f32 { basis(n).iter().zip(sums).map(|(b, c)| b * c[0]).sum() };
        assert!((light([0.0, 1.0, 0.0]) - 1.0).abs() < 0.03);
        assert!((light([1.0, 0.0, 0.0]) - 0.5).abs() < 0.03);
        assert!(light([0.0, -1.0, 0.0]).abs() < 0.03);
    }
}
