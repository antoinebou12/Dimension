//! Noise in a cube that repeats in all directions, for clouds and fog.
//!
//! Clouds are round on the outside and torn on the inside. Distances to random points give round
//! lumps, and random slopes give the large gaps between them. Both together are one number per
//! place, so one small cube, looked up at several sizes, makes a whole sky.
//!
//! Sources: A. Schneider and N. Vos, *The Real-time Volumetric Cloudscapes of Horizon Zero Dawn*,
//! 2015; S. Worley, *A Cellular Texture Basis Function*, 1996; K. Perlin, *Improving Noise*, 2002.

use super::noise::smooth_step;
use std::sync::OnceLock;

/// A cube of noise from 0 to 1. Every value is as common as every other one.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudNoise {
    /// Values along each edge, a power of two.
    pub size: usize,
    /// First along x, then y, then z.
    pub values: Vec<f32>,
}

fn hash(x: u32, y: u32, z: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ z.wrapping_mul(2_246_822_519)).wrapping_add(seed.wrapping_mul(3_266_489_917));
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
    h ^ (h >> 16)
}

/// Three numbers from 0 to 1 for each cell of a cube with `cells` cells along each edge.
fn points(cells: usize, seed: u32) -> Vec<[f32; 3]> {
    let part = |h: u32| (h & 0xffff) as f32 / 65536.0;
    let mut points = Vec::with_capacity(cells * cells * cells);
    for z in 0..cells as u32 {
        for y in 0..cells as u32 {
            for x in 0..cells as u32 {
                let a = hash(x, y, z, seed);
                let b = hash(z, x, y, seed ^ 0x5bd1_e995);
                points.push([part(a), part(a >> 16), part(b)]);
            }
        }
    }
    points
}

/// One minus the distance to the closest point, with one point per cell: round lumps.
struct Lumps {
    cells: usize,
    points: Vec<[f32; 3]>,
}

impl Lumps {
    fn new(cells: usize, seed: u32) -> Self {
        Self {
            cells,
            points: points(cells, seed),
        }
    }

    fn at(&self, place: [f32; 3]) -> f32 {
        let cells = self.cells as i32;
        let place = place.map(|v| v * self.cells as f32);
        let [x, y, z] = place.map(|v| v as i32);
        let mut closest = 1.0_f32;
        for k in z - 1..=z + 1 {
            for j in y - 1..=y + 1 {
                let row = (k.rem_euclid(cells) * cells + j.rem_euclid(cells)) * cells;
                for i in x - 1..=x + 1 {
                    let [a, b, c] = self.points[(row + i.rem_euclid(cells)) as usize];
                    let (a, b, c) = (
                        i as f32 + a - place[0],
                        j as f32 + b - place[1],
                        k as f32 + c - place[2],
                    );
                    closest = closest.min(a * a + b * b + c * c);
                }
            }
        }
        1.0 - closest.sqrt()
    }
}

/// Random slopes at the corners of cells, about from −1 to 1.
struct Slopes {
    cells: usize,
    slopes: Vec<[f32; 3]>,
}

impl Slopes {
    fn new(cells: usize, seed: u32) -> Self {
        let slopes = points(cells, seed).into_iter().map(|p| {
            let p = p.map(|v| 2.0 * v - 1.0);
            let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-3);
            p.map(|v| v / length)
        });
        Self {
            cells,
            slopes: slopes.collect(),
        }
    }

    fn at(&self, place: [f32; 3]) -> f32 {
        let place = place.map(|v| v * self.cells as f32);
        let cell = place.map(|v| v as usize);
        let inside: [f32; 3] = std::array::from_fn(|i| place[i] - cell[i] as f32);
        let [sx, sy, sz] = inside.map(|v| smooth_step(f64::from(v)) as f32);
        let corner = |i: usize, j: usize, k: usize| {
            let wrap = |v: usize| v % self.cells;
            let index = (wrap(cell[2] + k) * self.cells + wrap(cell[1] + j)) * self.cells;
            let [a, b, c] = self.slopes[index + wrap(cell[0] + i)];
            a * (inside[0] - i as f32) + b * (inside[1] - j as f32) + c * (inside[2] - k as f32)
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |j, k| mix(corner(0, j, k), corner(1, j, k), sx);
        let layer = |k| mix(row(0, k), row(1, k), sy);
        1.6 * mix(layer(0), layer(1), sz)
    }
}

impl CloudNoise {
    /// The cube of all clouds in this library. It takes a moment to make, so it is kept.
    #[must_use]
    pub fn shared() -> &'static Self {
        static NOISE: OnceLock<CloudNoise> = OnceLock::new();
        NOISE.get_or_init(|| Self::new(64, 5))
    }

    /// Fills a cube with `size` values along each edge, a power of two from 16 to 128.
    #[must_use]
    pub fn new(size: usize, seed: u32) -> Self {
        let size = size.next_power_of_two().clamp(16, 128);
        let lumps = [4, 8, 16].map(|cells| Lumps::new(cells, seed.wrapping_add(cells as u32)));
        let slopes = [4, 8].map(|cells| Slopes::new(cells, seed.wrapping_add(97 * cells as u32)));
        let mut values = Vec::with_capacity(size * size * size);
        let middle = |i: usize| (i as f32 + 0.5) / size as f32;
        for z in 0..size {
            for y in 0..size {
                for x in 0..size {
                    let place = [middle(x), middle(y), middle(z)];
                    let round = 0.625 * lumps[0].at(place)
                        + 0.25 * lumps[1].at(place)
                        + 0.125 * lumps[2].at(place);
                    let gaps = 0.67 * slopes[0].at(place) + 0.33 * slopes[1].at(place);
                    let gaps = (0.5 + 0.75 * gaps).clamp(0.0, 1.0);
                    values.push(round + gaps * (1.0 - round));
                }
            }
        }
        spread(&mut values);
        Self { size, values }
    }

    /// The value at a place, where 1 is the edge of the cube. It repeats outside of it.
    #[inline]
    #[must_use]
    pub fn at(&self, [x, y, z]: [f32; 3]) -> f32 {
        let last = self.size - 1;
        let split = |v: f32| {
            let v = v * self.size as f32 - 0.5;
            let low = v.floor();
            let cell = low as i32 as usize & last;
            (cell, (cell + 1) & last, v - low)
        };
        let ((x0, x1, a), (y0, y1, b), (z0, z1, c)) = (split(x), split(y), split(z));
        let row = |y: usize, z: usize| {
            let start = (z * self.size + y) * self.size;
            let (low, high) = (self.values[start + x0], self.values[start + x1]);
            low + (high - low) * a
        };
        let layer = |z: usize| {
            let (low, high) = (row(y0, z), row(y1, z));
            low + (high - low) * b
        };
        let (low, high) = (layer(z0), layer(z1));
        low + (high - low) * c
    }

    /// One byte per value, for a texture.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let byte = |v: &f32| (v * 255.0 + 0.5) as u8;
        self.values.iter().map(byte).collect()
    }
}

/// Stretches the values so that a tenth of them lies below 0.1, a half below 0.5 and so on. Then a
/// limit says directly which share of the sky has clouds.
fn spread(values: &mut [f32]) {
    const STEPS: usize = 64;
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let steps: Vec<f32> = (0..=STEPS)
        .map(|i| sorted[i * (sorted.len() - 1) / STEPS])
        .collect();
    for value in values {
        let above = steps.partition_point(|s| s <= value).clamp(1, STEPS);
        let (low, high) = (steps[above - 1], steps[above]);
        let part = ((*value - low) / (high - low).max(1e-9)).clamp(0.0, 1.0);
        *value = ((above - 1) as f32 + part) / STEPS as f32;
    }
}
