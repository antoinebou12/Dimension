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

use super::float3::{F3, f3};
use super::tone::ToneCurve;
use bvh::Ray;
use paths::Rules;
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

impl Pixel {
    const NUMBERS: usize = 12;

    fn numbers(&self) -> [f32; Self::NUMBERS] {
        let [[r, g, b], [x, y, z], [i, j, k]] =
            [self.light, self.color, self.normal].map(Into::into);
        [
            r,
            g,
            b,
            self.square,
            self.cover,
            x,
            y,
            z,
            i,
            j,
            k,
            self.distance,
        ]
    }

    fn of([r, g, b, square, cover, x, y, z, i, j, k, distance]: [f32; Self::NUMBERS]) -> Self {
        Self {
            light: f3(r, g, b),
            square,
            cover,
            color: f3(x, y, z),
            normal: f3(i, j, k),
            distance,
        }
    }
}

const TILE: usize = 16;

/// A square part of the picture.
struct Tile {
    left: usize,
    top: usize,
    size: [usize; 2],
    /// Empty before the first path.
    pixels: Vec<Pixel>,
    /// Paths that each of its pixels has, and how many it had when somebody last looked at it.
    rounds: u32,
    seen: u32,
}

impl Tile {
    /// Every `count`-th tile of a picture from number `index` on, sorted from the middle of the
    /// picture to its border.
    fn share([width, height]: [usize; 2], [index, count]: [usize; 2]) -> Vec<Self> {
        let rows = (0..height).step_by(TILE);
        let mut corners: Vec<[usize; 2]> = rows
            .flat_map(|top| (0..width).step_by(TILE).map(move |left| [left, top]))
            .collect();
        corners.sort_by_key(|[left, top]| {
            let away = |at: usize, size: usize| (2 * at + TILE).abs_diff(size);
            away(*left, width).pow(2) + away(*top, height).pow(2)
        });
        let own = corners.into_iter().skip(index).step_by(count);
        own.map(|[left, top]| Self {
            left,
            top,
            size: [TILE.min(width - left), TILE.min(height - top)],
            pixels: Vec::new(),
            rounds: 0,
            seen: 0,
        })
        .collect()
    }

    /// Turns a sum over the paths into a mean.
    fn part(&self) -> f32 {
        1.0 / self.rounds.max(1) as f32
    }
}

/// A part of the picture for a screen.
pub struct Piece {
    /// Its place from the left, in pixels.
    pub left: usize,
    /// Its place from the top.
    pub top: usize,
    /// How wide it is.
    pub width: usize,
    /// RGBA, row by row.
    pub pixels: Vec<u8>,
}

/// A picture that gets better with each tile.
pub struct Tracer {
    world: World,
    lens: Lens,
    settings: TraceSettings,
    rules: Rules,
    source: Source,
    size: [usize; 2],
    tiles: Vec<Tile>,
    /// Number of the first tile, and how many shares the picture has.
    share: [usize; 2],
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
            tiles: Tile::share([width, height], [0, 1]),
            share: [0, 1],
            next: 0,
            rounds: 0,
            rays: 0,
        })
    }

    /// Leaves most of the picture to others: only every `count`-th tile stays here, from number
    /// `index`. So several workers can share a picture without a common memory.
    pub fn share(&mut self, index: usize, count: usize) {
        self.share = [index, count.max(1)];
        self.tiles = Tile::share(self.size, self.share);
        (self.next, self.rays) = (0, 0);
        // Without a tile there is nothing to do.
        let done = self.tiles.is_empty();
        self.rounds = if done { self.settings.samples } else { 0 };
    }

    /// Looks from somewhere else. The picture starts again, but the scene stays prepared.
    pub fn aim(&mut self, camera: &TraceCamera) -> Result<(), TraceError> {
        self.lens = Lens::new(camera)?;
        let [index, count] = self.share;
        self.share(index, count);
        Ok(())
    }

    /// Everything about the pixels of this share, for [`join`](Self::join).
    #[must_use]
    pub fn sums(&self) -> Vec<f32> {
        let mut sums = Vec::new();
        for tile in &self.tiles {
            sums.push(tile.rounds as f32);
            sums.extend(tile.pixels.iter().flat_map(Pixel::numbers));
        }
        sums
    }

    /// Adds the tiles of another share, from [`sums`](Self::sums). With all shares, the picture is
    /// the same as if nobody had shared it.
    pub fn join(&mut self, index: usize, count: usize, sums: &[f32]) -> Result<(), TraceError> {
        let mut rest = sums;
        for mut tile in Tile::share(self.size, [index, count.max(1)]) {
            let (rounds, after) = rest.split_first().ok_or(TraceError::Size)?;
            tile.rounds = *rounds as u32;
            let pixels = if tile.rounds > 0 {
                tile.size[0] * tile.size[1]
            } else {
                0
            };
            let pixels = after.split_at_checked(pixels * Pixel::NUMBERS);
            let (pixels, after) = pixels.ok_or(TraceError::Size)?;
            let pixels = pixels.as_chunks().0.iter();
            tile.pixels = pixels.map(|numbers| Pixel::of(*numbers)).collect();
            rest = after;
            self.tiles.push(tile);
        }
        Ok(())
    }

    /// Adds one path to each pixel of the next tile of 16 × 16 pixels, so that the caller can watch
    /// the clock. Returns false when all samples are done.
    pub fn tile(&mut self) -> bool {
        if self.rounds >= self.settings.samples {
            return false;
        }
        let Self {
            world,
            lens,
            settings,
            rules,
            source,
            size: [width, height],
            tiles,
            rays,
            ..
        } = self;
        let tile = &mut tiles[self.next];
        let [across, down] = tile.size;
        tile.pixels.resize(across * down, Pixel::default());
        let scale = 2.0 / *height as f32;
        for (i, pixel) in tile.pixels.iter_mut().enumerate() {
            let [x, y] = [tile.left + i % across, tile.top + i / across];
            let mut samples = source.start(x, y, *width, tile.rounds);
            let [dx, dy] = settings.filter.offset(samples.pair());
            let ray = lens.ray(
                (x as f32 + 0.5 + dx) * scale - *width as f32 / *height as f32,
                1.0 - (y as f32 + 0.5 + dy) * scale,
                samples.pair(),
            );
            let found = match settings.integrator {
                Integrator::Path | Integrator::Naive | Integrator::Direct => {
                    paths::path(world, rules, ray, &mut samples, rays)
                }
                Integrator::Whitted => paths::whitted(world, rules, ray, rays),
                Integrator::Occlusion => paths::occlusion(world, rules, ray, &mut samples, rays),
            };
            let light = found.light;
            debug_assert!(light.is_finite(), "{light:?} at {x}, {y}");
            pixel.light += light;
            pixel.square += light.brightness() * light.brightness();
            pixel.cover += found.cover;
            pixel.color += found.color;
            pixel.normal += found.normal;
            pixel.distance += found.distance;
        }
        tile.rounds += 1;
        self.next += 1;
        if self.next == self.tiles.len() {
            self.next = 0;
            self.rounds += 1;
        }
        self.rounds < self.settings.samples
    }

    /// Paths per pixel so far, in all parts of the picture.
    #[must_use]
    pub fn samples(&self) -> u32 {
        self.rounds
    }

    /// Finished part of the picture, from 0 to 1.
    #[must_use]
    pub fn progress(&self) -> f32 {
        let rounds = self.rounds as f32 + self.next as f32 / self.tiles.len().max(1) as f32;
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

    /// One value for each pixel, row by row.
    fn rows<T: Copy>(&self, empty: T, value: impl Fn(&Tile, &Pixel) -> T) -> Vec<T> {
        let [width, height] = self.size;
        let mut all = vec![empty; width * height];
        for tile in &self.tiles {
            for (row, pixels) in tile.pixels.chunks(tile.size[0]).enumerate() {
                let start = (tile.top + row) * width + tile.left;
                for (place, pixel) in all[start..].iter_mut().zip(pixels) {
                    *place = value(tile, pixel);
                }
            }
        }
        all
    }

    fn mean(&self) -> Vec<F3> {
        if self.settings.denoise {
            let pixels = self.rows(Pixel::default(), |_, pixel| *pixel);
            let counts = self.rows(0.0, |tile, _| tile.rounds as f32);
            return denoise::denoise(&pixels, &counts, self.size[0]);
        }
        self.rows(F3::ZERO, |tile, p| p.light * tile.part())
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
        for tile in self.tiles.iter().filter(|tile| tile.rounds >= 2) {
            let n = tile.rounds as f32;
            for p in &tile.pixels {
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
        let cover = self.rows(0.0, |tile, p| p.cover * tile.part());
        let each = self.mean().into_iter().zip(cover);
        each.flat_map(|(light, cover)| self.shown(light, cover, exposure, tone_map))
            .collect()
    }

    fn shown(&self, light: F3, cover: f32, exposure: f32, tone_map: ToneCurve) -> [u8; 4] {
        let cover = if self.settings.transparent {
            cover
        } else {
            1.0
        };
        let light = light * (1.0 / cover.max(1e-3));
        let [r, g, b] = tone_map.bytes(light.into(), exposure);
        [r, g, b, (255.0 * cover + 0.5) as u8]
    }

    /// The parts of the picture that changed since the last call, as [`pixels`](Self::pixels) would
    /// show them without the denoiser.
    pub fn news(&mut self, exposure: f32, tone_map: ToneCurve) -> Vec<Piece> {
        let mut news = Vec::new();
        for k in 0..self.tiles.len() {
            let tile = &self.tiles[k];
            if tile.seen == tile.rounds {
                continue;
            }
            let part = tile.part();
            let pixels = tile.pixels.iter();
            let pixels =
                pixels.flat_map(|p| self.shown(p.light * part, p.cover * part, exposure, tone_map));
            news.push(Piece {
                left: tile.left,
                top: tile.top,
                width: tile.size[0],
                pixels: pixels.collect(),
            });
            self.tiles[k].seen = self.tiles[k].rounds;
        }
        news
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
