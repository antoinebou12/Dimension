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
mod photons;
mod samples;
mod scene;
mod surface;
mod threads;
mod world;

use super::float3::{F3, f3};
use super::tone::ToneCurve;
use bvh::Ray;
use paths::{Found, Rules};
use photons::{Caster, PhotonMap};
use samples::Source;
use std::f32::consts::TAU;
use std::sync::Mutex;
use threads::{in_order, together};
use world::World;

pub use lights::Mixing;
pub use samples::Sampler;
pub use scene::{
    TraceError, TraceLater, TraceLight, TraceLightKind, TraceMaterial, TraceMesh, TraceScene,
};

/// How to find the light of a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Integrator {
    /// Path tracing with rays to the lights at each turn: all light, with little noise.
    #[default]
    Path,
    /// Path tracing that meets lights only by chance, like [`Mixing::Surfaces`]. Lights without a
    /// size stay dark.
    Naive,
    /// Path tracing, with progressive photon mapping for the light that mirrors and glass throw on
    /// other things. It finds the bright patterns that paths alone hardly ever find.
    Photons,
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
    /// How rays to the lights and random turns share the work.
    pub mixing: Mixing,
    /// Paths per pixel until the picture is done.
    pub samples: u32,
    /// Most turns of a path after the first surface. 0 gives direct light only.
    pub bounces: u32,
    /// Limit for one path of indirect light, against single bright dots. 0 for none. A limit makes
    /// the picture a little too dark.
    pub clamp: f32,
    /// Relative noise at which a part of the picture is good enough and gets no more paths, for
    /// example 0.01. 0 gives all parts the same number.
    pub noise: f32,
    /// Photons of each round, or 0 for as many as there are pixels, within limits.
    pub photons: u32,
    /// Radius in meters of the circles in which the first round collects its photons, or 0 for one
    /// that fits the scene.
    pub gather: f32,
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
            mixing: Mixing::Power,
            samples: 128,
            bounces: 6,
            clamp: 20.0,
            noise: 0.0,
            photons: 0,
            gather: 0.0,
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
    fn ray(&self, x: f32, y: f32, random: [f32; 2], time: f32) -> Ray {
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
        Ray::new(origin, direction.unit(), time)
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
/// Paths per pixel before a tile may rest, and between two looks at its noise.
const LOOK: u32 = 16;

/// A square part of the picture.
struct Tile {
    left: usize,
    top: usize,
    size: [usize; 2],
    /// Empty before the first path.
    pixels: Vec<Pixel>,
    /// Paths that each of its pixels has, and how many it had when it was shown last.
    rounds: u32,
    shown: u32,
    rests: bool,
}

impl Pixel {
    const NUMBERS: usize = 12;

    fn numbers(&self) -> [f32; Self::NUMBERS] {
        let [[r, g, b], [x, y, z], [i, j, k]] =
            [self.light, self.color, self.normal].map(Into::into);
        let (square, cover, distance) = (self.square, self.cover, self.distance);
        [r, g, b, square, cover, x, y, z, i, j, k, distance]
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
            shown: 0,
            rests: false,
        })
        .collect()
    }

    /// Turns a sum over the paths into a mean.
    fn part(&self) -> f32 {
        1.0 / self.rounds.max(1) as f32
    }

    /// Mean standard error and mean brightness of the pixels.
    fn noise(&self) -> [f32; 2] {
        let n = self.rounds as f32;
        let (mut errors, mut sum) = (0.0, 0.0);
        for p in self.pixels.iter().filter(|_| self.rounds >= 2) {
            let mean = p.light.brightness() / n;
            errors += ((p.square / n - mean * mean).max(0.0) / (n - 1.0)).sqrt();
            sum += mean;
        }
        [errors, sum].map(|v| v / self.pixels.len().max(1) as f32)
    }
}

/// What all threads read.
struct Studio {
    world: World,
    lens: Lens,
    settings: TraceSettings,
    rules: Rules,
    source: Source,
    /// Size of the whole picture, and the corner of the part that is traced.
    whole: [usize; 2],
    corner: [usize; 2],
    caster: Option<Caster>,
}

impl Studio {
    /// Adds one path to each pixel of a tile.
    fn add_round(&self, tile: &mut Tile, photons: Option<&PhotonMap>, rays: &mut u64) {
        let [width, height] = tile.size;
        tile.pixels.resize(width * height, Pixel::default());
        for (i, pixel) in tile.pixels.iter_mut().enumerate() {
            let (x, y) = (tile.left + i % width, tile.top + i / width);
            self.add_path([x, y], tile.rounds, photons, pixel, rays);
        }
        tile.rounds += 1;
    }

    fn add_path(
        &self,
        [x, y]: [usize; 2],
        round: u32,
        photons: Option<&PhotonMap>,
        pixel: &mut Pixel,
        rays: &mut u64,
    ) {
        let [x, y] = [x + self.corner[0], y + self.corner[1]];
        let mut samples = self.source.start(x, y, self.whole[0], round);
        let offset = self.settings.filter.offset(samples.pair());
        let lens = samples.pair();
        let time = match photons {
            Some(photons) => photons.time,
            None if self.world.is_moving() => samples.one(),
            None => 0.0,
        };
        let ray = self.ray([x as f32 + 0.5, y as f32 + 0.5], offset, lens, time);
        let (world, rules) = (&self.world, &self.rules);
        let Found {
            light,
            cover,
            color,
            normal,
            distance,
        } = match self.settings.integrator {
            Integrator::Path | Integrator::Naive | Integrator::Direct | Integrator::Photons => {
                paths::path(world, rules, photons, ray, &mut samples, rays)
            }
            Integrator::Whitted => paths::whitted(world, rules, ray, rays),
            Integrator::Occlusion => paths::occlusion(world, rules, ray, &mut samples, rays),
        };
        debug_assert!(light.is_finite(), "{light:?} at {x}, {y}");
        pixel.light += light;
        pixel.square += light.brightness() * light.brightness();
        pixel.cover += cover;
        pixel.color += color;
        pixel.normal += normal;
        pixel.distance += distance;
    }

    /// The ray through a point of the whole picture, in pixels.
    fn ray(&self, [x, y]: [f32; 2], [dx, dy]: [f32; 2], lens: [f32; 2], time: f32) -> Ray {
        let [width, height] = self.whole;
        let scale = 2.0 / height as f32;
        self.lens.ray(
            (x + dx) * scale - width as f32 / height as f32,
            1.0 - (y + dy) * scale,
            lens,
            time,
        )
    }

    fn shoot(&self, round: u32, threads: usize) -> Option<PhotonMap> {
        let caster = self.caster.as_ref()?;
        let count = match self.settings.photons {
            0 => (self.whole[0] * self.whole[1]).clamp(50_000, 500_000),
            some => some as usize,
        };
        let size = (count, self.settings.gather, round);
        Some(caster.round(&self.world, &self.rules, &self.source, size, threads))
    }
}

/// What the camera sees through the middle of a pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// Distance from the camera in meters.
    pub distance: f32,
    /// Number of the material.
    pub material: usize,
}

/// A picture that gets better with each tile.
pub struct Tracer {
    studio: Studio,
    size: [usize; 2],
    /// The tiles, from the middle of the picture to its border.
    tiles: Vec<Tile>,
    /// Number of the first tile, and how many shares the picture has.
    share: [usize; 2],
    /// The next tile of the present round.
    next: usize,
    rounds: u32,
    photons: Option<PhotonMap>,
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
        Self::part(
            scene,
            camera,
            settings,
            [width, height],
            [0, 0, width, height],
        )
    }

    /// Like [`new`](Self::new), but traces only a part of the picture: left, top, width and height
    /// in pixels. It looks exactly like the same part of the whole.
    pub fn part(
        scene: TraceScene,
        camera: TraceCamera,
        settings: TraceSettings,
        whole: [usize; 2],
        [left, top, width, height]: [usize; 4],
    ) -> Result<Self, TraceError> {
        const MOST: usize = 16_384;
        let fits = |start: usize, size: usize, whole: usize| {
            size > 0 && whole <= MOST && start <= whole && size <= whole - start
        };
        if !fits(left, width, whole[0]) || !fits(top, height, whole[1]) {
            return Err(TraceError::Size);
        }
        let numbers = [settings.clamp, settings.noise, settings.gather];
        if !(numbers.iter().all(|v| *v >= 0.0) && settings.reach > 0.0) {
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
        let caster = (settings.integrator == Integrator::Photons)
            .then(|| Caster::new(&world))
            .flatten();
        Ok(Self {
            studio: Studio {
                world,
                lens,
                rules: Rules {
                    bounces,
                    clamp: settings.clamp,
                    mixing: if settings.integrator == Integrator::Naive {
                        Mixing::Surfaces
                    } else {
                        settings.mixing
                    },
                    hide_sky: settings.transparent,
                    // Photons bring the light that glass bends, so it must not come straight too.
                    caustics: settings.caustics || settings.integrator == Integrator::Photons,
                    reach: settings.reach,
                    ambient,
                },
                source: Source::new(settings.sampler, settings.seed),
                settings,
                whole,
                corner: [left, top],
                caster,
            },
            size: [width, height],
            tiles: Tile::share([width, height], [0, 1]),
            share: [0, 1],
            next: 0,
            rounds: 0,
            photons: None,
            rays: 0,
        })
    }

    /// Leaves most of the picture to others: only every `count`-th tile stays here, from number
    /// `index`. So several workers can share a picture without a common memory. With a limit for the
    /// noise, each share looks only at its own tiles.
    pub fn share(&mut self, index: usize, count: usize) {
        self.share = [index, count.max(1)];
        self.tiles = Tile::share(self.size, self.share);
        (self.next, self.rays, self.photons) = (0, 0, None);
        // Without a tile there is nothing to do.
        let done = self.tiles.is_empty();
        self.rounds = if done {
            self.studio.settings.samples
        } else {
            0
        };
    }

    /// Looks from somewhere else. The picture starts again, but the scene stays prepared.
    pub fn aim(&mut self, camera: &TraceCamera) -> Result<(), TraceError> {
        self.studio.lens = Lens::new(camera)?;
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
    /// the same as if nobody had shared it. Tiles of others get no more paths here.
    pub fn join(&mut self, index: usize, count: usize, sums: &[f32]) -> Result<(), TraceError> {
        let mut rest = sums;
        for mut tile in Tile::share(self.size, [index, count.max(1)]) {
            let (rounds, after) = rest.split_first().ok_or(TraceError::Size)?;
            (tile.rounds, tile.rests) = (*rounds as u32, true);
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
        if self.is_done() {
            return false;
        }
        if self.next == 0 {
            self.shoot(1);
        }
        while self.tiles[self.next].rests {
            self.next += 1;
        }
        let tile = &mut self.tiles[self.next];
        (self.studio).add_round(tile, self.photons.as_ref(), &mut self.rays);
        self.next += 1;
        if self.tiles[self.next..].iter().all(|tile| tile.rests) {
            self.next = 0;
            self.rounds += 1;
            self.look(1);
        }
        !self.is_done()
    }

    /// Adds `count` paths to each pixel, on this thread and `threads − 1` others. The picture is the
    /// same for any number of threads, and the same as that of [`tile`](Self::tile). Returns false
    /// when all samples are done.
    pub fn rounds(&mut self, count: u32, threads: usize) -> bool {
        while self.next > 0 {
            self.tile();
        }
        let mut left = count;
        while left > 0 && !self.is_done() {
            let some = left.min(self.studio.settings.samples - self.rounds);
            let some = match self.studio.caster {
                Some(_) => 1,
                None => some.min(LOOK - self.rounds % LOOK),
            };
            self.shoot(threads);
            let (studio, photons) = (&self.studio, self.photons.as_ref());
            let rays: Vec<u64> = {
                let queue = Mutex::new(self.tiles.iter_mut().filter(|tile| !tile.rests));
                together(threads, || {
                    let mut rays = 0;
                    loop {
                        let next = queue.lock().ok().and_then(|mut queue| queue.next());
                        let Some(tile) = next else { return rays };
                        for _ in 0..some {
                            studio.add_round(tile, photons, &mut rays);
                        }
                    }
                })
            };
            self.rays += rays.into_iter().sum::<u64>();
            self.rounds += some;
            left -= some;
            self.look(threads);
        }
        !self.is_done()
    }

    /// Photons for the round that starts now.
    fn shoot(&mut self, threads: usize) {
        self.photons = self.studio.shoot(self.rounds, threads);
        self.rays += self.photons.as_ref().map_or(0, |photons| photons.rays);
    }

    /// Whether all samples are done, or no part has more noise than it may have.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.rounds >= self.studio.settings.samples || self.tiles.iter().all(|tile| tile.rests)
    }

    /// Lets the tiles rest that are good enough, if those around them are too.
    ///
    /// H. Dammertz and others, *A Hierarchical Automatic Stopping Condition for Monte Carlo Global
    /// Illumination*, 2010, with squares of one size and the noise of the samples themselves.
    fn look(&mut self, threads: usize) {
        let most = self.studio.settings.noise;
        if most <= 0.0 || !self.rounds.is_multiple_of(LOOK) {
            return;
        }
        let tiles = &self.tiles;
        let noise = in_order(threads, tiles.len(), 64, |part| {
            part.map(|i| tiles[i].noise()).collect()
        });
        let mean = noise.iter().map(|[_, light]| light).sum::<f32>() / noise.len() as f32;
        let columns = self.size[0].div_ceil(TILE);
        let place = |tile: &Tile| [tile.left / TILE, tile.top / TILE];
        let mut good = vec![true; columns * self.size[1].div_ceil(TILE)];
        for (tile, [error, light]) in self.tiles.iter().zip(noise) {
            let [x, y] = place(tile);
            // Noise is easy to see in the dark, but not where nearly nothing is to be seen.
            good[y * columns + x] = tile.rests || error <= most * 0.5 * (light + mean);
        }
        for tile in &mut self.tiles {
            let [x, y] = place(tile);
            tile.rests |= good
                .chunks(columns)
                .skip(y.saturating_sub(1))
                .take(2 + y.min(1))
                .all(|row| {
                    row.iter()
                        .skip(x.saturating_sub(1))
                        .take(2 + x.min(1))
                        .all(|good| *good)
                });
        }
    }

    /// Paths per pixel so far, in all parts of the picture that do not rest.
    #[must_use]
    pub fn samples(&self) -> u32 {
        self.rounds
    }

    /// Paths per pixel so far, as a mean of all pixels.
    #[must_use]
    pub fn effort(&self) -> f32 {
        let paths = |tile: &Tile| f64::from(tile.rounds) * tile.pixels.len() as f64;
        let all: f64 = self.tiles.iter().map(paths).sum();
        (all / (self.size[0] * self.size[1]) as f64) as f32
    }

    /// Finished part of the picture, from 0 to 1.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.is_done() {
            return 1.0;
        }
        let most = self.studio.settings.samples;
        let done = |tile: &Tile| f64::from(if tile.rests { most } else { tile.rounds });
        let all: f64 = self.tiles.iter().map(done).sum();
        (all / (f64::from(most) * self.tiles.len() as f64)) as f32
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
        self.studio.world.radius()
    }

    /// Switches the denoiser on or off. It works on a copy, so the samples stay as they are.
    pub fn set_denoise(&mut self, on: bool) {
        self.studio.settings.denoise = on;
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

    fn mean(&self, threads: usize) -> Vec<F3> {
        if self.studio.settings.denoise {
            let pixels = self.rows(Pixel::default(), |_, pixel| *pixel);
            let counts = self.rows(0.0, |tile, _| tile.rounds as f32);
            return denoise::denoise(&pixels, &counts, self.size[0], threads);
        }
        self.rows(F3::ZERO, |tile, p| p.light * tile.part())
    }

    /// The picture as linear RGB, row by row from the top. A hidden sky is black.
    #[must_use]
    pub fn film(&self) -> Vec<f32> {
        self.film_with(1)
    }

    /// Like [`film`](Self::film), with several threads for the denoiser.
    #[must_use]
    pub fn film_with(&self, threads: usize) -> Vec<f32> {
        let mean = self.mean(threads).into_iter();
        mean.flat_map(<[f32; 3]>::from).collect()
    }

    /// Share of each pixel that is not the hidden sky.
    #[must_use]
    pub fn cover(&self) -> Vec<f32> {
        self.rows(0.0, |tile, p| p.cover * tile.part())
    }

    /// Mean color of the surfaces, without light. The background is white.
    #[must_use]
    pub fn colors(&self) -> Vec<[f32; 3]> {
        self.rows([1.0; 3], |tile, p| (p.color * tile.part()).into())
    }

    /// Mean normal of the surfaces in the world. The background has none.
    #[must_use]
    pub fn normals(&self) -> Vec<[f32; 3]> {
        self.rows([0.0; 3], |_, p| p.normal.unit_or(F3::ZERO).into())
    }

    /// The first surface behind the middle of each pixel when the shutter opens. See-through ones do
    /// not count.
    #[must_use]
    pub fn seen(&self, threads: usize) -> Vec<Option<Seen>> {
        let ([width, height], studio) = (self.size, &self.studio);
        let look = |i: usize| {
            let at = [i % width + studio.corner[0], i / width + studio.corner[1]];
            let start = studio.ray(at.map(|v| v as f32 + 0.5), [0.0; 2], [0.0; 2], 0.0);
            let mut ray = start;
            for _ in 0..paths::LAYERS {
                let hit = studio.world.closest(&ray, f32::INFINITY)?;
                let surface = studio.world.surface(&ray, &hit);
                if surface.opacity > 0.5 {
                    return Some(Seen {
                        distance: (surface.point - start.origin).length(),
                        material: studio.world.owner(&hit) as usize,
                    });
                }
                ray = Ray::new(world::off(surface.point, -surface.flat), ray.direction, 0.0);
            }
            None
        };
        in_order(threads, width * height, 4096, |part| {
            part.map(look).collect()
        })
    }

    /// Relative noise: the mean standard error of the pixels, divided by their mean brightness.
    #[must_use]
    pub fn noise(&self) -> f32 {
        let (mut errors, mut sum) = (0.0_f64, 0.0_f64);
        for tile in &self.tiles {
            let [error, light] = tile.noise();
            let share = tile.pixels.len() as f64;
            errors += share * f64::from(error);
            sum += share * f64::from(light);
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
        self.show(&self.mean(1), exposure, tone_map)
    }

    /// Like [`pixels`](Self::pixels), from the light of [`film_with`](Self::film_with).
    #[must_use]
    pub fn developed(&self, film: &[f32], exposure: f32, tone_map: ToneCurve) -> Vec<u8> {
        let light = film.as_chunks::<3>().0.iter();
        self.show(
            &light.map(|v| F3::from(*v)).collect::<Vec<_>>(),
            exposure,
            tone_map,
        )
    }

    fn show(&self, mean: &[F3], exposure: f32, tone_map: ToneCurve) -> Vec<u8> {
        let each = mean.iter().zip(self.cover());
        each.flat_map(|(light, cover)| self.byte(*light, cover, exposure, tone_map))
            .collect()
    }

    fn byte(&self, light: F3, cover: f32, exposure: f32, tone_map: ToneCurve) -> [u8; 4] {
        let cover = if self.studio.settings.transparent {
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
            if tile.shown == tile.rounds {
                continue;
            }
            let part = tile.part();
            let pixels = tile.pixels.iter();
            let pixels =
                pixels.flat_map(|p| self.byte(p.light * part, p.cover * part, exposure, tone_map));
            news.push(Piece {
                left: tile.left,
                top: tile.top,
                width: tile.size[0],
                pixels: pixels.collect(),
            });
            self.tiles[k].shown = self.tiles[k].rounds;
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
