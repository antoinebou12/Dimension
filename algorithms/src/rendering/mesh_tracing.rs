//! A path tracer for scenes of triangles, with materials, textures, lamps and a sky.
//!
//! It is the big sister of [`path_tracing`](super::path_tracing): the same idea, but built for
//! thousands of triangles. A tree of boxes finds the triangle that a ray hits, reflection and light
//! are picked by importance, and the picture gets better tile by tile, so that a page stays alive.
//!
//! M. Pharr, W. Jakob and G. Humphreys, *Physically Based Rendering*, 4th edition, 2023. Each part
//! names its own sources.

mod bvh;
mod denoise;
mod lights;
mod paths;
mod samples;
mod scene;
mod surface;
mod world;

use super::float3::F3;
use super::tone::ToneCurve;
use bvh::Ray;
use paths::{Found, Rules};
use samples::Source;
use std::f32::consts::TAU;
use world::World;

pub use samples::Sampler;
pub use scene::{TraceError, TraceLight, TraceLightKind, TraceMaterial, TraceMesh, TraceScene};

/// How to find the light of a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Integrator {
    /// Path tracing with rays to the lights at each turn: all light, with little noise.
    #[default]
    Path,
    /// Path tracing that meets lights only by chance. Lights without a size stay dark.
    Naive,
    /// Only light that comes straight from a lamp or from the sky.
    Direct,
    /// Whitted's ray tracing of 1980: sharp shadows, perfect mirrors, even light from the sky, and
    /// no noise.
    Whitted,
    /// Ambient occlusion: how free the space around each point is.
    Occlusion,
}

/// How the samples of a pixel are spread over its surroundings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PixelFilter {
    /// Evenly over the pixel. Sharp, with steps at the edges.
    Box,
    /// More in the middle, up to the middle of the neighbors.
    Tent,
    /// A bell curve, up to 1.5 pixels away. Soft and even.
    #[default]
    Gaussian,
}

/// Settings of a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceSettings {
    /// How to find light.
    pub integrator: Integrator,
    /// Paths per pixel until the picture is done.
    pub samples: u32,
    /// Most turns of a path after the first surface. 0 gives direct light only.
    pub bounces: u32,
    /// Limit for one path of indirect light, against single bright dots. 0 for none. A limit makes
    /// the picture a little too dark.
    pub clamp: f32,
    /// Where the random numbers come from.
    pub sampler: Sampler,
    /// Smoothing of edges.
    pub filter: PixelFilter,
    /// Another number gives another noise.
    pub seed: u32,
    /// Leaves the sky out of the background. It still gives light.
    pub transparent: bool,
    /// Removes noise in the finished picture, see [`Tracer::set_denoise`].
    pub denoise: bool,
    /// Sends rays to bright parts of the sky, and not anywhere.
    pub sky_by_brightness: bool,
    /// Distance in meters at which [`Integrator::Occlusion`] stops to look.
    pub reach: f32,
    /// Finds the light that glass and water gather on a floor, which takes many samples. Without
    /// it, lamps and the sky shine through glass as if it did not bend their light.
    pub caustics: bool,
}

impl Default for TraceSettings {
    fn default() -> Self {
        Self {
            integrator: Integrator::Path,
            samples: 128,
            bounces: 6,
            clamp: 20.0,
            sampler: Sampler::Sobol,
            filter: PixelFilter::Gaussian,
            seed: 0,
            transparent: false,
            denoise: false,
            sky_by_brightness: true,
            reach: 1.0,
            caustics: true,
        }
    }
}

/// The eye.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceCamera {
    /// Place in the world.
    pub position: [f32; 3],
    /// Point in the middle of the picture.
    pub target: [f32; 3],
    /// Direction to the top of the picture.
    pub up: [f32; 3],
    /// Height of the picture in radians, or in meters if `orthographic`.
    pub height: f32,
    /// No perspective.
    pub orthographic: bool,
    /// Radius of the lens in meters. Everything that is not in focus gets blurred. 0 for none.
    pub aperture: f32,
    /// Distance of the sharp plane in meters, or 0 for the one through `target`.
    pub focus: f32,
}

impl Default for TraceCamera {
    fn default() -> Self {
        Self {
            position: [3.0, 2.0, 5.0],
            target: [0.0; 3],
            up: [0.0, 1.0, 0.0],
            height: 0.7,
            orthographic: false,
            aperture: 0.0,
            focus: 0.0,
        }
    }
}

struct Lens {
    position: F3,
    right: F3,
    up: F3,
    ahead: F3,
    /// Half the height of the picture at a distance of 1, or in meters.
    half: f32,
    orthographic: bool,
    aperture: f32,
    focus: f32,
}

impl Lens {
    fn new(camera: &TraceCamera) -> Result<Self, TraceError> {
        let (position, target) = (F3::from(camera.position), F3::from(camera.target));
        let way = target - position;
        let distance = way.length();
        if !(distance.is_finite() && distance > 1e-6) {
            return Err(TraceError::Number("the camera must look at another place"));
        }
        let widest = if camera.orthographic { 1e9 } else { 3.1 };
        if !(camera.height > 0.0 && camera.height < widest) {
            return Err(TraceError::Number("the height of the camera"));
        }
        let good = |v: f32| (0.0..=1e9).contains(&v);
        if !good(camera.aperture) || !good(camera.focus) || !F3::from(camera.up).is_finite() {
            return Err(TraceError::Number("the lens of the camera"));
        }
        let ahead = way * (1.0 / distance);
        let side = ahead.cross(F3::from(camera.up));
        // Looking along `up`, any other direction can be at the top.
        let right = if side.length() > 1e-4 * F3::from(camera.up).length() {
            side.unit()
        } else {
            ahead.frame().0
        };
        Ok(Self {
            position,
            right,
            up: right.cross(ahead),
            ahead,
            half: if camera.orthographic {
                0.5 * camera.height
            } else {
                (0.5 * camera.height).tan()
            },
            orthographic: camera.orthographic,
            aperture: camera.aperture,
            focus: if camera.focus > 0.0 {
                camera.focus
            } else {
                distance
            },
        })
    }

    /// The ray through a place, where `x` and `y` are 1 at the upper border in the middle.
    fn ray(&self, x: f32, y: f32, random: [f32; 2]) -> Ray {
        let aside = self.right * (x * self.half) + self.up * (y * self.half);
        let (mut origin, mut direction) = if self.orthographic {
            (self.position + aside, self.ahead)
        } else {
            (self.position, self.ahead + aside)
        };
        if self.aperture > 0.0 {
            let sharp = origin + direction * self.focus;
            let radius = self.aperture * random[0].sqrt();
            let (sin, cos) = (TAU * random[1]).sin_cos();
            origin += self.right * (radius * cos) + self.up * (radius * sin);
            direction = sharp - origin;
        }
        Ray::new(origin, direction.unit())
    }
}

/// Sums over all paths of a pixel.
#[derive(Clone, Copy, Default)]
struct Pixel {
    light: F3,
    /// Sum of the squared brightness, for the noise.
    square: f32,
    cover: f32,
    color: F3,
    normal: F3,
    distance: f32,
}

const TILE: usize = 16;

/// A picture that gets better with each tile.
pub struct Tracer {
    world: World,
    lens: Lens,
    settings: TraceSettings,
    rules: Rules,
    source: Source,
    size: [usize; 2],
    pixels: Vec<Pixel>,
    /// Corners of the tiles, from the middle of the picture to its border.
    tiles: Vec<[usize; 2]>,
    /// Tiles of the present round that are done.
    next: usize,
    rounds: u32,
    rays: u64,
}

impl Tracer {
    /// Builds the tree and prepares the lights. `width` and `height` are in pixels.
    pub fn new(
        scene: TraceScene,
        camera: TraceCamera,
        settings: TraceSettings,
        width: usize,
        height: usize,
    ) -> Result<Self, TraceError> {
        if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
            return Err(TraceError::Size);
        }
        if !(settings.clamp >= 0.0 && settings.reach > 0.0) {
            return Err(TraceError::Number("a limit or a distance of the settings"));
        }
        let lens = Lens::new(&camera)?;
        let whitted = settings.integrator == Integrator::Whitted;
        let world = World::new(scene, whitted || settings.sky_by_brightness);
        let sky = world.lights.dome.as_ref().filter(|_| whitted);
        let ambient = sky.map_or([[0.0; 3]; 9], lights::Dome::harmonics);
        let bounces = match settings.integrator {
            Integrator::Direct => 0,
            Integrator::Whitted => settings.bounces.min(12),
            _ => settings.bounces,
        };
        let mut tiles: Vec<[usize; 2]> = (0..height.div_ceil(TILE))
            .flat_map(|y| (0..width.div_ceil(TILE)).map(move |x| [x * TILE, y * TILE]))
            .collect();
        tiles.sort_by_key(|[x, y]| {
            let away = |at: usize, size: usize| (2 * at + TILE).abs_diff(size);
            away(*x, width).pow(2) + away(*y, height).pow(2)
        });
        Ok(Self {
            world,
            lens,
            rules: Rules {
                bounces,
                clamp: settings.clamp,
                ask: settings.integrator != Integrator::Naive,
                hide_sky: settings.transparent,
                reach: settings.reach,
                caustics: settings.caustics,
                ambient,
            },
            source: Source::new(settings.sampler, settings.seed),
            settings,
            size: [width, height],
            pixels: vec![Pixel::default(); width * height],
            tiles,
            next: 0,
            rounds: 0,
            rays: 0,
        })
    }

    /// Adds one path to each pixel of the next tile of 16 × 16 pixels, so that the caller can watch
    /// the clock. Returns false when all samples are done.
    pub fn tile(&mut self) -> bool {
        if self.rounds >= self.settings.samples {
            return false;
        }
        let [left, top] = self.tiles[self.next];
        let [width, height] = self.size;
        for y in top..(top + TILE).min(height) {
            for x in left..(left + TILE).min(width) {
                self.add_path(x, y);
            }
        }
        self.next += 1;
        if self.next == self.tiles.len() {
            self.next = 0;
            self.rounds += 1;
        }
        self.rounds < self.settings.samples
    }

    fn add_path(&mut self, x: usize, y: usize) {
        let [width, height] = self.size;
        let mut samples = self.source.start(x, y, width, self.rounds);
        let [dx, dy] = self.settings.filter.offset(samples.pair());
        let scale = 2.0 / height as f32;
        let ray = self.lens.ray(
            (x as f32 + 0.5 + dx) * scale - width as f32 / height as f32,
            1.0 - (y as f32 + 0.5 + dy) * scale,
            samples.pair(),
        );
        let (world, rules, rays) = (&self.world, &self.rules, &mut self.rays);
        let Found {
            light,
            cover,
            color,
            normal,
            distance,
        } = match self.settings.integrator {
            Integrator::Path | Integrator::Naive | Integrator::Direct => {
                paths::path(world, rules, ray, &mut samples, rays)
            }
            Integrator::Whitted => paths::whitted(world, rules, ray, rays),
            Integrator::Occlusion => paths::occlusion(world, rules, ray, &mut samples, rays),
        };
        debug_assert!(light.is_finite(), "{light:?} at {x}, {y}");
        let pixel = &mut self.pixels[y * width + x];
        pixel.light += light;
        pixel.square += light.brightness() * light.brightness();
        pixel.cover += cover;
        pixel.color += color;
        pixel.normal += normal;
        pixel.distance += distance;
    }

    /// Paths per pixel so far, in all parts of the picture.
    #[must_use]
    pub fn samples(&self) -> u32 {
        self.rounds
    }

    /// Finished part of the picture, from 0 to 1.
    #[must_use]
    pub fn progress(&self) -> f32 {
        let rounds = self.rounds as f32 + self.next as f32 / self.tiles.len() as f32;
        (rounds / self.settings.samples.max(1) as f32).min(1.0)
    }

    /// Rays so far, with those to the lights.
    #[must_use]
    pub fn rays(&self) -> u64 {
        self.rays
    }

    /// Width and height in pixels.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// Distance from the middle to a corner of the box around all triangles.
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.world.radius()
    }

    /// Switches the denoiser on or off. It works on a copy, so the samples stay as they are.
    pub fn set_denoise(&mut self, on: bool) {
        self.settings.denoise = on;
    }

    /// Paths that each pixel has so far.
    fn counts(&self) -> Vec<f32> {
        let [width, height] = self.size;
        let mut counts = vec![self.rounds as f32; width * height];
        for [left, top] in &self.tiles[..self.next] {
            for y in *top..(top + TILE).min(height) {
                counts[y * width + left..y * width + (left + TILE).min(width)]
                    .fill(self.rounds as f32 + 1.0);
            }
        }
        counts
    }

    fn mean(&self) -> Vec<F3> {
        let counts = self.counts();
        if self.settings.denoise {
            return denoise::denoise(&self.pixels, &counts, self.size[0]);
        }
        let mean = |(p, n): (&Pixel, &f32)| p.light * (1.0 / n.max(1.0));
        self.pixels.iter().zip(&counts).map(mean).collect()
    }

    /// The picture as linear RGB, row by row from the top. A hidden sky is black.
    #[must_use]
    pub fn film(&self) -> Vec<f32> {
        self.mean().into_iter().flat_map(<[f32; 3]>::from).collect()
    }

    /// Relative noise: the mean standard error of the pixels, divided by their mean brightness.
    #[must_use]
    pub fn noise(&self) -> f32 {
        let (mut errors, mut sum) = (0.0_f64, 0.0_f64);
        for (p, n) in self.pixels.iter().zip(self.counts()) {
            if n >= 2.0 {
                let mean = p.light.brightness() / n;
                errors += f64::from(((p.square / n - mean * mean).max(0.0) / (n - 1.0)).sqrt());
                sum += f64::from(mean);
            }
        }
        if sum > 0.0 {
            (errors / sum) as f32
        } else {
            0.0
        }
    }

    /// RGBA for a screen, at an exposure in stops. A hidden sky is transparent.
    #[must_use]
    pub fn pixels(&self, exposure: f32, tone_map: ToneCurve) -> Vec<u8> {
        let counts = self.counts();
        let mean = self.mean();
        let mut bytes = Vec::with_capacity(4 * mean.len());
        for ((light, pixel), count) in mean.into_iter().zip(&self.pixels).zip(counts) {
            let cover = if self.settings.transparent {
                pixel.cover / count.max(1.0)
            } else {
                1.0
            };
            let light = light * (1.0 / cover.max(1e-3));
            bytes.extend(tone_map.bytes(light.into(), exposure));
            bytes.push((255.0 * cover + 0.5) as u8);
        }
        bytes
    }
}

impl PixelFilter {
    /// Offset from the middle of the pixel. Picking places by the filter replaces weights.
    fn offset(self, [a, b]: [f32; 2]) -> [f32; 2] {
        match self {
            Self::Box => [a - 0.5, b - 0.5],
            Self::Tent => [a, b].map(|r| {
                if r < 0.5 {
                    (2.0 * r).sqrt() - 1.0
                } else {
                    1.0 - (2.0 - 2.0 * r).sqrt()
                }
            }),
            Self::Gaussian => {
                const WIDTH: f32 = 0.45;
                const END: f32 = 1.5;
                let inside = 1.0 - (-0.5 * (END / WIDTH).powi(2)).exp();
                let radius = WIDTH * (-2.0 * (1.0 - a * inside).ln()).sqrt();
                let (sin, cos) = (TAU * b).sin_cos();
                [radius * cos, radius * sin]
            }
        }
    }
}
