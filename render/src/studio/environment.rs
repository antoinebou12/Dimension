//! Light from the sky: smooth light as spherical harmonics (Ramamoorthi and Hanrahan, "An Efficient
//! Representation for Irradiance Environment Maps") and reflections as a cube with one level per
//! roughness.

use std::f32::consts::PI;

use crate::backend::bytes::{cast_slice, Pod};
use crate::pod;
use algorithms::rendering::sky::{Backdrop, Ground};
use wgpu::{BindingResource, TextureUsages};

use super::gpu::{Gpu, Shape, Texture, HDR, SHARED_EXPONENT};
use super::math::{add, dot, scale, unit_or, Vec3};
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
    pub key: Option<KeyLight>,
    pub last_level: f32,
    pub scenery: Option<Scenery>,
}

/// The sky as the eye sees it, with more detail than its light needs.
pub(super) struct Scenery {
    pub air: Texture,
    pub ridges: Option<Texture>,
    /// Whether the shader draws the borders of clouds, for which it needs their noise.
    pub has_clouds: bool,
    /// What the shader has to know about the land.
    pub land: [[f32; 4]; 5],
}

impl Scenery {
    pub fn new(gpu: &Gpu, backdrop: &Backdrop) -> Self {
        let width = backdrop.width;
        let air = match &backdrop.cover {
            Some(cover) => {
                // The other format has no room for the share of the light behind the clouds.
                let texel = |([r, g, b], left): ([f32; 3], &u8)| {
                    [r, g, b, f32::from(*left) / 255.0].map(signed_half_float)
                };
                let texels: Vec<_> = backdrop.colors().zip(&*cover.left).map(texel).collect();
                picture(gpu, "backdrop", HDR, &texels, width)
            }
            None => picture(gpu, "backdrop", SHARED_EXPONENT, &backdrop.texels, width),
        };
        let mut land = [[0.0; 4]; 5];
        if let Some(ground) = &backdrop.ground {
            let tops = ground.ridges.chunks_exact(ground.columns).step_by(2);
            let tops = tops.take(ground.hills).flatten();
            let highest = tops.fold(0.0_f32, |high, texel| high.max(texel[3]));
            let with = |[r, g, b]: [f32; 3], last| [r, g, b, last];
            land = [
                with(ground.plain, ground.hills as f32),
                with(ground.edge, ground.end),
                with(ground.lost, highest),
                [ground.eye, 0.0, 0.0, 0.0],
                [ground.mist[0], ground.mist[1], 0.0, 0.0],
            ];
        }
        if let Some(cover) = &backdrop.cover {
            (land[3][2], land[3][3], land[4][2]) = (cover.height, cover.lumps[0], cover.lumps[1]);
        }
        land[3][1] = 2.0 * backdrop.height as f32 / backdrop.width as f32;
        let ridges = |ground: &Ground| {
            let half = |texel: &[f32; 4]| texel.map(signed_half_float);
            let clear = backdrop.cover.iter().flat_map(|cover| cover.clear.iter());
            let texels: Vec<[u16; 4]> = ground.ridges.iter().chain(clear).map(half).collect();
            picture(gpu, "ridges", HDR, &texels, ground.columns)
        };
        Self {
            air,
            ridges: backdrop.ground.as_ref().map(ridges),
            has_clouds: backdrop.cover.is_some(),
            land,
        }
    }
}

/// Uploads rows of texels. A graphics card that cannot have that many in a row gets fewer.
fn picture<T: Pod>(
    gpu: &Gpu,
    label: &str,
    format: wgpu::TextureFormat,
    texels: &[T],
    width: usize,
) -> Texture {
    let skip = width.div_ceil(gpu.max_side as usize).next_power_of_two();
    let fewer: Vec<T>;
    let (texels, width) = if skip == 1 {
        (texels, width)
    } else {
        let row = |row: &[T]| -> Vec<T> { row.iter().step_by(skip).copied().collect() };
        fewer = texels.chunks_exact(width).flat_map(row).collect();
        (fewer.as_slice(), width.div_ceil(skip))
    };
    let height = texels.len() / width;
    let texture = gpu.texture(label, &Shape::picture(width, height, format));
    gpu.upload(&texture, cast_slice(texels), width as u32, height as u32);
    texture
}

/// The lamp in a sky that gives the floor most of its light, such as a softbox.
#[derive(Clone, Copy, Debug)]
pub(super) struct KeyLight {
    /// Direction to it in the sky.
    pub toward: Vec3,
    /// What it gives to a surface that faces it, divided by pi.
    pub light: Vec3,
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
        let sky = panorama(gpu, width, height, rgb);
        // Large pictures take long to add up, and the smooth light has no use for their details.
        let mut size = [width, height];
        let mut smaller: Option<Vec<f32>> = None;
        while size[0] > 1024 {
            smaller = Some(halved(smaller.as_deref().unwrap_or(rgb), &mut size));
        }
        let rgb = smaller.as_deref().unwrap_or(rgb);
        let [width, height] = size;

        let side = (width / 4).next_power_of_two().clamp(32, 256);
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
            key: KeyLight::find(width as usize, height as usize, rgb),
            last_level: last as f32,
            scenery: None,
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

/// Uploads the picture of a sky. One that is too large for the graphics card is halved.
pub(super) fn panorama(gpu: &Gpu, width: u32, height: u32, rgb: &[f32]) -> Texture {
    assert!(
        rgb.len() == width as usize * height as usize * 3,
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
    sky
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

impl KeyLight {
    const COLUMNS: usize = 48;
    const ROWS: usize = 24;
    /// Radius of a lamp, and of the ring around it that shows what is there without the lamp.
    const NEAR: f32 = 0.45;
    const FAR: f32 = 0.8;
    /// Weaker lamps cast no shadow that anyone would see.
    const LEAST_SHARE: f32 = 0.1;

    fn find(width: usize, height: usize, rgb: &[f32]) -> Option<Self> {
        let mut cells = vec![([0.0_f32; 3], [0.0_f32; 3], 0.0_f32); Self::COLUMNS * Self::ROWS];
        for (y, row) in rgb.chunks_exact(width * 3).enumerate() {
            let [top, bottom] = [y, y + 1].map(|v| (PI * v as f32 / height as f32).cos());
            let solid = 2.0 * PI / width as f32 * (top - bottom);
            let (sine, cosine) = (PI * (y as f32 + 0.5) / height as f32).sin_cos();
            for (x, color) in row.as_chunks::<3>().0.iter().enumerate() {
                let (east, north) = (2.0 * PI * ((x as f32 + 0.5) / width as f32 - 0.5)).sin_cos();
                let column = x * Self::COLUMNS / width;
                let cell = &mut cells[y * Self::ROWS / height * Self::COLUMNS + column];
                cell.0 = add(cell.0, scale([sine * east, cosine, -sine * north], solid));
                cell.1 = add(cell.1, scale(color.map(in_range), solid));
                cell.2 += solid;
            }
        }
        for cell in &mut cells {
            cell.0 = unit_or(cell.0, [0.0, -1.0, 0.0]);
        }
        let brightness = |c: Vec3| dot(c, [0.2126, 0.7152, 0.0722]);
        let on_floor: f32 = cells
            .iter()
            .map(|c| c.0[1].max(0.0) * brightness(c.1))
            .sum();

        let (near, far) = (Self::NEAR.cos(), Self::FAR.cos());
        let around = |toward: Vec3| {
            let lamp = cells.iter().filter(move |c| dot(c.0, toward) >= near);
            lamp.map(|c| brightness(c.1)).sum::<f32>() * toward[1]
        };
        let (_, middle) = cells
            .iter()
            .filter(|c| c.0[1] > 0.2)
            .map(|c| (around(c.0), c.0))
            .max_by(|a, b| a.0.total_cmp(&b.0))?;

        let (mut ring, mut ring_solid) = ([0.0; 3], 0.0);
        for (toward, light, solid) in &cells {
            if (far..near).contains(&dot(*toward, middle)) {
                ring = add(ring, *light);
                ring_solid += solid;
            }
        }
        let beside = scale(ring, 1.0 / ring_solid.max(f32::MIN_POSITIVE));
        let (mut toward, mut light) = ([0.0; 3], [0.0; 3]);
        for cell in cells.iter().filter(|c| dot(c.0, middle) >= near) {
            let extra = add(cell.1, scale(beside, -cell.2)).map(|v| v.max(0.0));
            toward = add(toward, scale(cell.0, brightness(extra)));
            light = add(light, extra);
        }
        let toward = unit_or(toward, middle);
        (brightness(light) * toward[1] > Self::LEAST_SHARE * on_floor).then(|| Self {
            toward,
            light: scale(light, 1.0 / PI),
        })
    }

    /// Direction to the lamp in the world, if the sky is turned around +Y.
    pub fn toward_in_world(&self, turn: f32) -> Vec3 {
        let (sine, cosine) = turn.sin_cos();
        let [x, y, z] = self.toward;
        [cosine * x + sine * z, y, cosine * z - sine * x]
    }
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

fn signed_half_float(v: f32) -> u16 {
    half_float(v.abs()) | if v < 0.0 { 0x8000 } else { 0 }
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

    #[test]
    fn the_key_light_is_the_lamp_that_lights_the_floor() {
        let (width, height) = (128, 64);
        let sky = |lamp: f32| -> Vec<f32> {
            let pixels = (0..width * height).map(|i| {
                let (x, y) = (i % width, i / width);
                let inside = (90..102).contains(&x) && (14..22).contains(&y);
                0.2 + if inside { lamp } else { 0.0 }
            });
            pixels.flat_map(|v| [v; 3]).collect()
        };
        assert!(KeyLight::find(width, height, &sky(0.0)).is_none());
        let key = KeyLight::find(width, height, &sky(20.0)).unwrap();
        let (up, turn) = (PI * 18.0 / 64.0, 2.0 * PI * (96.0 / 128.0 - 0.5));
        let middle = [up.sin() * turn.sin(), up.cos(), -up.sin() * turn.cos()];
        assert!(dot(key.toward, middle) > 0.999, "{key:?}");
        let solid = 2.0 * PI * 12.0 / 128.0 * PI * 8.0 / 64.0 * up.sin();
        assert!(
            (key.light[1] * PI / (20.0 * solid) - 1.0).abs() < 0.03,
            "{key:?}"
        );
    }
}
