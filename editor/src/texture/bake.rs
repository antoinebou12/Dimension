//! From the surface at each place to the three maps.

use super::grain::{Grain, Rgb, mix};
use super::{Maps, Recipe, made, marks, natural};
use exchange::stage::Texture;

/// The surface at one place.
#[derive(Clone, Copy)]
pub struct Sample {
    /// In widths of the picture, so that the bumps do not depend on the number of pixels.
    pub height: f32,
    pub color: Rgb,
    pub alpha: f32,
    /// From the smoothest to the roughest value of the recipe.
    pub rough: f32,
    /// Share of the metal of the recipe.
    pub metal: f32,
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            height: 0.0,
            color: [128.0; 3],
            alpha: 1.0,
            rough: 0.5,
            metal: 1.0,
        }
    }
}

/// The surface at a place from 0 to 1, from the left and from the top.
pub type Surface<'a> = Box<dyn Fn(f32, f32) -> Sample + 'a>;

fn for_each_pixel(recipe: &Recipe, size: u32, mut use_it: impl FnMut(Sample)) {
    let grain = Grain {
        seed: recipe.seed,
        size,
    };
    let surface = natural::surface(recipe, grain)
        .or_else(|| made::surface(recipe, grain))
        .unwrap_or_else(|| marks::surface(recipe, grain));
    let place = |i: u32| (i as f32 + 0.5) * grain.pixel();
    for y in 0..size {
        for x in 0..size {
            use_it(surface(place(x), place(y)));
        }
    }
}

fn byte(value: f32) -> u8 {
    (value + 0.5) as u8
}

fn rgba(sample: &Sample) -> [u8; 4] {
    let [r, g, b] = sample.color.map(byte);
    [r, g, b, byte(sample.alpha * 255.0)]
}

pub fn colors(recipe: &Recipe, size: u32) -> Vec<u8> {
    let mut colors = Vec::with_capacity((4 * size * size) as usize);
    for_each_pixel(recipe, size, |sample| colors.extend(rgba(&sample)));
    colors
}

pub fn bake(recipe: &Recipe, size: u32) -> Maps {
    let count = (size * size) as usize;
    let mut base = Vec::with_capacity(4 * count);
    let mut orm = Vec::with_capacity(4 * count);
    let mut heights = Vec::with_capacity(count);
    let [smoothest, roughest] = recipe.roughness;
    for_each_pixel(recipe, size, |sample| {
        base.extend(rgba(&sample));
        let roughness = mix(smoothest, roughest, sample.rough.clamp(0.0, 1.0));
        let metal = recipe.metallic * sample.metal;
        orm.extend([255, byte(roughness * 255.0), byte(metal * 255.0), 255]);
        heights.push(sample.height * recipe.bump);
    });
    shade_holes(&heights, size as usize, &mut orm);
    let texture = |part: &str, rgba| Texture {
        name: format!("{} {part}", recipe.kind),
        width: size,
        height: size,
        rgba,
    };
    Maps {
        base: texture("color", base),
        normal: texture("normal", normals(&heights, size as usize)),
        orm: texture("orm", orm),
    }
}

/// Normals as in glTF: green points up in the picture.
fn normals(heights: &[f32], size: usize) -> Vec<u8> {
    let mut normals = Vec::with_capacity(4 * heights.len());
    let row = |y: usize| &heights[y * size..][..size];
    let half = 0.5 * size as f32;
    for y in 0..size {
        let (above, here, below) = (row((y + size - 1) % size), row(y), row((y + 1) % size));
        for x in 0..size {
            let right = here[if x + 1 == size { 0 } else { x + 1 }];
            let left = here[if x == 0 { size - 1 } else { x - 1 }];
            let (nx, ny) = ((left - right) * half, (below[x] - above[x]) * half);
            let scale = 127.5 / (1.0 + nx * nx + ny * ny).sqrt();
            let [r, g, b] = [nx, ny, 1.0].map(|n| byte(127.5 + n * scale));
            normals.extend([r, g, b, 255]);
        }
    }
    normals
}

/// Places below the average of their surroundings get less light.
fn shade_holes(heights: &[f32], size: usize, orm: &mut [u8]) {
    let radius = (size / 48).max(1);
    let around = blur(&blur(heights, size, radius), size, radius);
    let strength = 1.6 * size as f32 / radius as f32;
    for (texel, (height, around)) in orm
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(heights.iter().zip(&around))
    {
        let depth = (around - height) * strength;
        texel[0] = byte(255.0 * (1.0 - depth.clamp(0.0, 0.75)));
    }
}

/// The average along each row, with rows and columns exchanged. Twice, it is the average of a square.
fn blur(values: &[f32], size: usize, radius: usize) -> Vec<f32> {
    let mut blurred = vec![0.0; values.len()];
    let share = 1.0 / (2 * radius + 1) as f32;
    for (y, row) in values.chunks_exact(size).enumerate() {
        let mut sum: f32 = (0..=2 * radius)
            .map(|i| row[(i + size - radius) % size])
            .sum();
        for x in 0..size {
            blurred[x * size + y] = sum * share;
            sum += row[(x + radius + 1) % size] - row[(x + size - radius) % size];
        }
    }
    blurred
}
