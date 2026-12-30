//! Bindings of `algorithms::rendering::sky` and `mesh_tracing` for the page about HDR lighting.

use algorithms::rendering::mesh_tracing::{
    TraceCamera, TraceMaterial, TraceMesh, TraceScene, TraceSettings, Tracer,
};
use algorithms::rendering::sky::{
    PRESETS, Sky, SkySampler, harmonic_basis, irradiance_from, place_of,
};
use algorithms::rendering::tone::ToneCurve;
use algorithms::statistic::Pcg32;
use std::f32::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

const WIDTH: usize = 1024;
/// Share of the light that the matte balls send back.
const WHITE: f32 = 0.8;

fn brightness(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// Normals of a ball that fills a square picture. The pixels beside it take the nearest border, so
/// that the page can cut out a smooth circle.
fn ball_normals(side: usize) -> impl Iterator<Item = [f32; 3]> {
    let at = move |i: usize| 2.0 * (i as f32 + 0.5) / side as f32 - 1.0;
    (0..side * side).map(move |i| {
        let (x, y) = (at(i % side), -at(i / side));
        let square = x * x + y * y;
        if square < 1.0 {
            [x, y, (1.0 - square).sqrt()]
        } else {
            [x / square.sqrt(), y / square.sqrt(), 0.0]
        }
    })
}

/// A picture of the light from all directions.
#[wasm_bindgen]
pub struct HdrSky {
    sky: Sky,
    harmonics: [[f32; 3]; 9],
    /// Exact light on a matte ball, and the width of its picture.
    exact: Vec<[f32; 3]>,
    side: usize,
}

#[wasm_bindgen]
impl HdrSky {
    #[wasm_bindgen(constructor)]
    pub fn new(id: &str) -> Result<Self, String> {
        let sky = Sky::preset(id, WIDTH).ok_or_else(|| format!("unknown sky {id}"))?;
        Ok(Self::from(sky))
    }

    /// Reads a Radiance file with the ending `.hdr`.
    #[wasm_bindgen(js_name = fromFile)]
    pub fn from_file(bytes: &[u8]) -> Result<Self, String> {
        Sky::read_hdr(bytes)
            .map(Self::from)
            .map_err(|e| e.to_string())
    }

    /// Name and label of each preset, one after the other.
    pub fn presets() -> Vec<String> {
        let pair = |(id, label): &(&str, &str)| [id.to_string(), label.to_string()];
        PRESETS.iter().flat_map(pair).collect()
    }

    /// Pixels of the picture.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> Vec<usize> {
        vec![self.sky.width, self.sky.height]
    }

    /// RGBA as a screen shows it. All light above the white of the screen is cut off.
    pub fn picture(&self, width: usize, height: usize, stops: f32) -> Vec<u8> {
        self.sky.exposed(width, height, stops, ToneCurve::Linear)
    }

    /// RGBA with a soft curve for bright light.
    pub fn preview(&self, width: usize, height: usize) -> Vec<u8> {
        self.sky.pixels(width, height)
    }

    /// The brightest pixel. The white of the screen is 1.
    #[wasm_bindgen(getter)]
    pub fn peak(&self) -> f32 {
        let (pixels, _) = self.sky.rgb.as_chunks::<3>();
        pixels.iter().map(|p| brightness(*p)).fold(0.0, f32::max)
    }

    /// Place of the sun in the picture and its share of the light on a surface that faces it, or
    /// nothing.
    pub fn sun(&self) -> Vec<f32> {
        self.sky.brightest().map_or(Vec::new(), |(way, light)| {
            let [u, v] = place_of(way);
            let all = brightness(self.sky.irradiance(way));
            vec![u, v, brightness(light) / all]
        })
    }

    /// Share of all light by brightness: entry `i` counts pixels from 2^(first + i) up to twice
    /// that. The ends take the rest.
    #[wasm_bindgen(js_name = lightByStop)]
    pub fn light_by_stop(&self, first: i32, count: usize) -> Vec<f32> {
        let mut sums = vec![0.0_f64; count.max(1)];
        let (width, height) = (self.sky.width, self.sky.height);
        for (y, row) in self.sky.rgb.chunks_exact(3 * width).enumerate() {
            let solid = f64::from((PI * (y as f32 + 0.5) / height as f32).sin());
            for p in row.as_chunks::<3>().0 {
                let light = brightness(*p);
                if light > 0.0 {
                    let stop = (light.log2().floor() as i32 - first).max(0) as usize;
                    let last = sums.len() - 1;
                    sums[stop.min(last)] += solid * f64::from(light);
                }
            }
        }
        let all: f64 = sums.iter().sum::<f64>().max(1e-30);
        sums.iter().map(|v| (v / all) as f32).collect()
    }

    /// Light on the ball, as a sum over the sky without bands, or from the spherical harmonics.
    fn matte(&mut self, side: usize, bands: usize) -> Vec<[f32; 3]> {
        if bands > 0 {
            return ball_normals(side)
                .map(|n| irradiance_from(&self.harmonics, n, bands))
                .collect();
        }
        if self.side != side {
            // Soft light needs no more than 64 pixels around.
            let small = self.sky.smaller(self.sky.width.div_ceil(64));
            self.exact = ball_normals(side).map(|n| small.irradiance(n)).collect();
            self.side = side;
        }
        self.exact.clone()
    }

    /// RGBA of a matte ball in this light. Zero bands means the exact sum over the sky.
    #[wasm_bindgen(js_name = matteBall)]
    pub fn matte_ball(&mut self, side: usize, bands: usize) -> Vec<u8> {
        let light = self.matte(side, bands).into_iter();
        light
            .flat_map(|light| {
                let seen = light.map(|v| v.max(0.0) * WHITE / PI);
                let [r, g, b] = ToneCurve::Aces.bytes(seen, 0.0);
                [r, g, b, 255]
            })
            .collect()
    }

    /// How much too bright each pixel of the ball is with so many bands, as a part of the mean
    /// light.
    #[wasm_bindgen(js_name = matteDifference)]
    pub fn matte_difference(&mut self, side: usize, bands: usize) -> Vec<f32> {
        let exact = self.matte(side, 0);
        let short = self.matte(side, bands);
        let on_ball = |(_, n): &(&[f32; 3], [f32; 3])| n[2] > 0.0;
        let seen: Vec<f32> = (exact.iter().zip(ball_normals(side)).filter(on_ball))
            .map(|(light, _)| brightness(*light))
            .collect();
        let mean = (seen.iter().sum::<f32>() / seen.len().max(1) as f32).max(1e-9);
        let pixels = exact.iter().zip(&short);
        pixels
            .map(|(exact, short)| (brightness(*short) - brightness(*exact)) / mean)
            .collect()
    }

    /// Mean and largest size of the [differences](Self::matte_difference) on the ball.
    #[wasm_bindgen(js_name = matteError)]
    pub fn matte_error(&mut self, side: usize, bands: usize) -> Vec<f32> {
        let gaps = self.matte_difference(side, bands);
        let on_ball = |(_, n): &(f32, [f32; 3])| n[2] > 0.0;
        let gaps: Vec<f32> = (gaps.into_iter().zip(ball_normals(side)).filter(on_ball))
            .map(|(gap, _)| gap.abs())
            .collect();
        let mean = gaps.iter().sum::<f32>() / gaps.len().max(1) as f32;
        vec![mean, gaps.into_iter().fold(0.0, f32::max)]
    }

    /// One of the nine basis functions on a ball.
    pub fn harmonic(index: usize, side: usize) -> Vec<f32> {
        ball_normals(side)
            .map(|n| harmonic_basis(n)[index.min(8)])
            .collect()
    }

    /// Brightness of each of the nine numbers.
    pub fn weights(&self) -> Vec<f32> {
        self.harmonics.iter().map(|c| brightness(*c)).collect()
    }

    /// Random places in the picture, all directions alike or by brightness.
    pub fn throw(&self, count: usize, by_brightness: bool, seed: u32) -> Vec<f32> {
        let mut random = Pcg32::new(u64::from(seed));
        let sampler = by_brightness.then(|| SkySampler::new(&self.sky));
        (0..count.min(100_000))
            .flat_map(|_| {
                let pair = [random.unit_f32(), random.unit_f32()];
                match &sampler {
                    Some(sampler) => place_of(sampler.sample(pair).0),
                    None => [pair[0], (1.0 - 2.0 * pair[1]).acos() / PI],
                }
            })
            .collect()
    }
}

impl From<Sky> for HdrSky {
    fn from(sky: Sky) -> Self {
        Self {
            harmonics: sky.harmonics(),
            sky,
            exact: Vec::new(),
            side: 0,
        }
    }
}

/// A ball on a round table, with no other light than the sky.
#[wasm_bindgen]
pub struct SkyBall {
    tracer: Tracer,
}

fn material(name: &str) -> Result<TraceMaterial, String> {
    let of = |r, g, b| TraceMaterial {
        base_color: [r, g, b, 1.0],
        ..Default::default()
    };
    Ok(match name {
        "matte" => TraceMaterial {
            roughness: 0.9,
            ..of(0.8, 0.8, 0.8)
        },
        "paint" => TraceMaterial {
            roughness: 0.5,
            clearcoat: 1.0,
            clearcoat_roughness: 0.04,
            ..of(0.62, 0.05, 0.04)
        },
        "gold" => TraceMaterial {
            metallic: 1.0,
            roughness: 0.28,
            ..of(1.0, 0.71, 0.29)
        },
        "mirror" => TraceMaterial {
            metallic: 1.0,
            roughness: 0.0,
            ..of(0.95, 0.95, 0.95)
        },
        "glass" => TraceMaterial {
            transmission: 1.0,
            roughness: 0.0,
            ..of(1.0, 1.0, 1.0)
        },
        _ => return Err(format!("unknown material {name}")),
    })
}

fn scene(name: &str) -> Result<TraceScene, String> {
    const RINGS: u32 = 48;
    const AROUND: u32 = 96;
    const TABLE: f32 = 2.6;
    let mut scene = TraceScene::new();
    let turn = |k: u32| (k as f32 / AROUND as f32 * TAU).sin_cos();
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for i in 0..=RINGS {
        for k in 0..=AROUND {
            let (radius, height) = (i as f32 / RINGS as f32 * PI).sin_cos();
            let (x, z) = turn(k);
            points.push([radius * x, height, radius * z]);
            if i < RINGS && k < AROUND {
                let (a, b) = (i * (AROUND + 1) + k, (i + 1) * (AROUND + 1) + k);
                triangles.extend([[a, b, a + 1], [a + 1, b, b + 1]]);
            }
        }
    }
    let ball = scene
        .add_material(material(name)?)
        .map_err(|e| e.to_string())?;
    let mesh = TraceMesh {
        positions: &points,
        normals: &points,
        triangles: &triangles,
        ..Default::default()
    };
    scene.add_mesh(&mesh, ball).map_err(|e| e.to_string())?;

    let table = TraceMaterial {
        base_color: [0.55, 0.55, 0.55, 1.0],
        roughness: 0.8,
        ..Default::default()
    };
    let table = scene.add_material(table).map_err(|e| e.to_string())?;
    let mut points = vec![[0.0, -1.0, 0.0]];
    points.extend((0..AROUND).map(|k| {
        let (x, z) = turn(k);
        [TABLE * x, -1.0, TABLE * z]
    }));
    let triangles: Vec<_> = (0..AROUND)
        .map(|k| [0, k + 1, (k + 1) % AROUND + 1])
        .collect();
    let mesh = TraceMesh {
        positions: &points,
        triangles: &triangles,
        ..Default::default()
    };
    scene.add_mesh(&mesh, table).map_err(|e| e.to_string())?;
    Ok(scene)
}

#[wasm_bindgen]
impl SkyBall {
    /// `turn` in radians turns the sky. Without `by_brightness`, the rays to the sky go to random
    /// directions, and `bounces` is the number of turns after the first surface.
    #[wasm_bindgen(constructor)]
    pub fn new(
        sky: &HdrSky,
        name: &str,
        size: &[usize],
        turn: f32,
        by_brightness: bool,
        samples: u32,
        bounces: u32,
    ) -> Result<Self, String> {
        let &[width, height] = size else {
            return Err("a size has two numbers".into());
        };
        let mut scene = scene(name)?;
        scene
            .set_sky(&sky.sky, 1.0, turn)
            .map_err(|e| e.to_string())?;
        let camera = TraceCamera {
            position: [0.0, 0.9, 6.0],
            target: [0.0, -0.1, 0.0],
            height: 0.47,
            // A small lens blurs the far hills, as in a photo.
            aperture: 0.045,
            ..Default::default()
        };
        let settings = TraceSettings {
            samples,
            bounces,
            sky_by_brightness: by_brightness,
            ..Default::default()
        };
        Tracer::new(scene, camera, settings, width, height)
            .map(|tracer| Self { tracer })
            .map_err(|e| e.to_string())
    }

    /// Traces some tiles. Returns false when all samples are done.
    pub fn run(&mut self, tiles: usize) -> bool {
        (0..tiles).all(|_| self.tracer.tile())
    }

    #[wasm_bindgen(getter)]
    pub fn samples(&self) -> u32 {
        self.tracer.samples()
    }

    #[wasm_bindgen(getter)]
    pub fn rays(&self) -> f64 {
        self.tracer.rays() as f64
    }

    pub fn pixels(&self, stops: f32) -> Vec<u8> {
        self.tracer.pixels(stops, ToneCurve::Aces)
    }

    /// Mean difference to a better picture, as a part of its mean light.
    #[wasm_bindgen(js_name = errorTo)]
    pub fn error_to(&self, better: &SkyBall) -> f32 {
        let (own, better) = (self.tracer.film(), better.tracer.film());
        let sum: f32 = better.iter().sum();
        let gap: f32 = own.iter().zip(&better).map(|(a, b)| (a - b).abs()).sum();
        gap / sum.max(1e-9)
    }
}
