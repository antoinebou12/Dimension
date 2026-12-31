//! Draws a sky a few rows at a time, so that a page stays responsive.

use super::backdrop::{Backdrop, Cover, differ, pack};
use super::land::{COLUMNS, neighbors};
use super::presets::{self, Scene};
use super::upscale::Small;
use super::{Disk, Sky, Weather, direction_at, outdoors, place_of};
use crate::images::noise;
use crate::rendering::float3::{F3, f3};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// Larger pictures look again only at the borders of the one before. Rooms have lines that are too thin
/// for a picture of this width, so they start one step later.
const SURE: usize = 1024;
/// Pixels of a row with clouds that are drawn in one go. A whole one would take longer than a frame.
const PART: usize = 256;
/// Rows and columns in which the light of a clear sky is known.
const CLEAR: [usize; 2] = [48, 256];

/// Draws one of the [`PRESETS`](super::PRESETS) without its sun, moon and stars.
///
/// They are smaller than a pixel. [`disk`](Self::disk) and [`stars`](Self::stars) say what a
/// renderer has to add to a picture for a screen. [`Sky::preset`] has everything in one picture.
///
/// ```
/// use algorithms::rendering::sky::SkyPainter;
///
/// let mut painter = SkyPainter::new("day", 128).unwrap();
/// while !painter.paint(8) {}
/// assert_eq!(painter.sky().unwrap().height, 64);
/// ```
pub struct SkyPainter {
    scene: Scene,
    /// Brings the light of the formulas to the level of the scene.
    scale: f32,
    /// Whether borders get more looks.
    soft: bool,
    /// The last sky without its land, and the next one.
    air: Backdrop,
    next: Backdrop,
    texels: Vec<u32>,
    left: Vec<u8>,
    /// The clouds of the last sky, with what stays the same for all of them.
    cover: Option<Cover>,
    borders: Vec<bool>,
    /// Pixels around the horizon of the picture with everything, or 0 for only a backdrop.
    width: usize,
    /// One look per pixel for a row and the ones next to it.
    looks: Vec<F3>,
    rgb: Vec<f32>,
}

/// One row in which borders get more looks, so that they are soft. `first` is the light in the middle of
/// a pixel.
fn soft_row(
    looks: &mut Vec<F3>,
    soft: bool,
    y: usize,
    [width, height]: [usize; 2],
    first: impl Fn(f32, f32) -> F3,
    look: impl Fn(f32, f32) -> F3,
    mut draw: impl FnMut(F3),
) {
    let row = |y: usize| (0..width).map(move |x| (x as f32 + 0.5, y as f32 + 0.5));
    if y == 0 {
        looks.clear();
        looks.extend(row(0).map(|(x, y)| first(x, y)));
        looks.extend_from_within(..);
    } else {
        looks.drain(..width);
    }
    if y + 1 < height {
        looks.extend(row(y + 1).map(|(x, y)| first(x, y)));
    } else {
        looks.extend_from_within(width..);
    }
    for x in 0..width {
        let at = |row: usize, x: usize| looks[row * width + x % width];
        let here = at(1, x);
        let differs = |other: F3| differ(here, other, 0.2);
        let around = [at(1, x + 1), at(1, x + width - 1), at(0, x), at(2, x)];
        if !soft || !around.into_iter().any(differs) {
            draw(here);
            continue;
        }
        const LOOKS: [[f32; 2]; 4] = [
            [0.125, 0.375],
            [0.625, 0.125],
            [0.375, 0.875],
            [0.875, 0.625],
        ];
        draw(LOOKS.iter().fold(F3::ZERO, |sum, [a, b]| {
            sum + look(x as f32 + a, y as f32 + b) * 0.25
        }));
    }
}

impl SkyPainter {
    /// Prepares a picture with a height of half the width. Widths go from 16 to 8192.
    #[must_use]
    pub fn new(id: &str, width: usize) -> Option<Self> {
        let scene = presets::scene(id).filter(|_| (16..=8192).contains(&width))?;
        Some(Self::of(scene, width))
    }

    /// Prepares a sky with this sun, haze and clouds.
    #[must_use]
    pub fn weather(weather: &Weather, width: usize) -> Self {
        Self::of(outdoors::weather(weather), width)
    }

    fn empty(scene: Scene) -> Self {
        Self {
            scene,
            scale: 1.0,
            soft: true,
            air: Backdrop::default(),
            next: Backdrop::default(),
            texels: Vec::new(),
            left: Vec::new(),
            cover: None,
            borders: Vec::new(),
            width: 0,
            looks: Vec::new(),
            rgb: Vec::new(),
        }
    }

    fn of(scene: Scene, width: usize) -> Self {
        let mut painter = Self::empty(scene);
        painter.soft = false;
        painter.restart(96);
        painter.paint(usize::MAX);
        let small = painter.sky();
        let floor = small.map_or([1.0; 3], |sky| sky.irradiance([0.0, 1.0, 0.0]));
        painter.scale = painter.scene.level * PI / F3::from(floor).brightness().max(1e-9);
        painter.air = Backdrop::default();
        painter.cover = painter.scene.layer.as_ref().map(|layer| Cover {
            left: Arc::default(),
            clear: Arc::new(clear_sky(&*layer.clear, painter.scale)),
            height: layer.height,
            lumps: layer.lumps,
        });
        painter.soft = true;
        painter.restart(width);
        painter
    }

    /// Draws a picture again with more pixels. Borders stay sharp.
    ///
    /// ```
    /// use algorithms::rendering::sky::{Sky, SkyPainter};
    ///
    /// let small = Sky::preset("neon", 64).unwrap();
    /// let mut painter = SkyPainter::enlarge(&small, 256);
    /// while !painter.paint(8) {}
    /// assert_eq!(painter.sky().unwrap().width, 256);
    /// ```
    #[must_use]
    pub fn enlarge(sky: &Sky, width: usize) -> Self {
        let small = Small::new(sky);
        let mut painter = Self::empty(Scene::new(move |d| small.look(d), 1.0));
        painter.soft = false;
        painter.restart(width);
        painter
    }

    /// Starts again with another width and the same brightness.
    pub fn restart(&mut self, width: usize) {
        self.width = (width / 2 * 2).clamp(16, 8192);
        self.looks = Vec::new();
        self.rgb = Vec::with_capacity(3 * self.width * self.width / 2);
        let has_air = self.scene.land.is_none() || self.air.width >= self.width;
        self.prepare_air(if has_air { 0 } else { self.width });
    }

    /// Starts with a picture for [`backdrop`](Self::backdrop). It takes much less time if the one
    /// before had half the width.
    pub fn restart_backdrop(&mut self, width: usize) {
        self.width = 0;
        self.looks = Vec::new();
        self.rgb = Vec::new();
        self.prepare_air((width / 4 * 4).clamp(16, 8192));
    }

    fn prepare_air(&mut self, width: usize) {
        let part = if self.scene.land.is_some() { 4 } else { 2 };
        self.next.width = width;
        self.next.height = width / part;
        self.texels = Vec::with_capacity(self.next.width * self.next.height);
        self.left = Vec::new();
        self.borders = Vec::new();
    }

    /// Draws up to this many rows, or parts of rows with clouds, and says whether the picture is
    /// finished.
    pub fn paint(&mut self, parts: usize) -> bool {
        let is_finished = |painter: &Self| {
            painter.next.width == 0 && painter.rgb.len() == 3 * painter.width * painter.width / 2
        };
        for _ in 0..parts {
            if self.next.width > 0 {
                self.paint_air();
            } else if !is_finished(self) {
                self.paint_whole();
            } else {
                return true;
            }
        }
        is_finished(self)
    }

    fn paint_air(&mut self) {
        let (width, height) = (self.next.width, self.next.height);
        let y = self.texels.len() / width;
        let around = 1.0 / width as f32;
        let (scene, air, scale) = (&self.scene, &self.air, self.scale);
        let look = |x: f32, y: f32| {
            let d = direction_at(x * around, 2.0 * y * around);
            (scene.light)(d.into())
        };
        let texels = &mut self.texels;
        let is_room = scene.land.is_none();
        let sure = if is_room { 2 * SURE } else { SURE };
        let again = width > sure && 2 * air.width == width;
        if is_room {
            // The row below is new with each odd one.
            let below = y.div_ceil(2);
            if again && (y == 0 || y % 2 == 1) && below < air.height {
                self.borders = air.borders(below);
            }
            let borders = &self.borders;
            let draw = |color| texels.push(pack(color));
            let look = |x: f32, y: f32| look(x, y).light * scale;
            let first = |x: f32, y: f32| {
                if again && !borders[x as usize / 2] {
                    air.at([x * around, 2.0 * y * around])
                } else {
                    look(x, y)
                }
            };
            let size = [width, height];
            soft_row(&mut self.looks, self.soft, y, size, first, look, draw);
        } else {
            let start = texels.len() % width;
            if again && y.is_multiple_of(2) && start == 0 {
                self.borders = air.borders(y / 2);
            }
            let borders = &self.borders;
            for x in start..width.min(start + PART) {
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let (light, left) = if again && !borders[x / 2] {
                    let place = [u * around, 2.0 * v * around];
                    (air.at(place), air.left_at(place))
                } else {
                    let ray = look(u, v);
                    (ray.light * scale, ray.left)
                };
                texels.push(pack(light));
                self.left.push((255.0 * left + 0.5) as u8);
            }
        }
        if self.texels.len() == width * height {
            self.next.texels = Arc::new(std::mem::take(&mut self.texels));
            let left = Arc::new(std::mem::take(&mut self.left));
            self.next.cover = self.cover.clone().map(|cover| Cover { left, ..cover });
            self.air = std::mem::take(&mut self.next);
        }
    }

    fn paint_whole(&mut self) {
        let (width, height) = (self.width, self.width / 2);
        let y = self.rgb.len() / (3 * width);
        let (scene, air, scale) = (&self.scene, &self.air, self.scale);
        let look = |x: f32, y: f32| {
            let place = [x / width as f32, y / height as f32];
            look_at(scene, air, scale, place, direction_at(place[0], place[1]))
        };
        let rgb = &mut self.rgb;
        let draw = |color| rgb.extend(<[f32; 3]>::from(color));
        let size = [width, height];
        soft_row(&mut self.looks, self.soft, y, size, look, look, draw);
    }

    /// The light from a unit direction, with the last picture of the air that was finished. The hills
    /// are as sharp as the directions are close to each other.
    #[must_use]
    pub fn look(&self, direction: [f32; 3]) -> [f32; 3] {
        let place = place_of(direction);
        look_at(&self.scene, &self.air, self.scale, place, direction).into()
    }

    /// The finished picture, or nothing while rows are missing.
    #[must_use]
    pub fn sky(&mut self) -> Option<Sky> {
        let (width, height) = (self.width, self.width / 2);
        if width == 0 || self.rgb.len() < 3 * width * height {
            return None;
        }
        self.looks = Vec::new();
        Some(Sky {
            width,
            height,
            rgb: std::mem::take(&mut self.rgb),
        })
    }

    /// The last picture of the air that was finished, and the land that belongs in front of it.
    #[must_use]
    pub fn backdrop(&self) -> Option<Backdrop> {
        (self.air.width > 0).then(|| Backdrop {
            ground: self.scene.land.as_ref().map(|l| l.ground(self.scale)),
            ..self.air.clone()
        })
    }

    /// The sun or the moon.
    #[must_use]
    pub fn disk(&self) -> Option<Disk> {
        self.scene.disk
    }

    /// Brightness of the stars, or zero.
    #[must_use]
    pub fn stars(&self) -> f32 {
        self.scene.stars
    }

    /// The whole picture with the sun, the moon and the stars.
    #[must_use]
    pub fn whole(mut self) -> Option<Sky> {
        self.paint(usize::MAX);
        let mut sky = self.sky()?;
        if self.scene.stars > 0.0 {
            add_stars(&mut sky, self.scene.stars);
        }
        if let Some(disk) = self.scene.disk {
            sky.add_disk(&disk);
        }
        Some(sky)
    }
}

/// The light of a sky without clouds, from the horizon up.
fn clear_sky(light: &dyn Fn(F3) -> F3, scale: f32) -> Vec<[f32; 4]> {
    let [rows, columns] = CLEAR;
    let mut texels = Vec::with_capacity(rows * COLUMNS);
    for y in 0..rows {
        let up = (y as f32 / (rows - 1) as f32).powi(2);
        let flat = (1.0 - up * up).max(0.0).sqrt();
        let known: Vec<F3> = (0..columns)
            .map(|x| {
                let (sin, cos) = (TAU * ((x as f32 + 0.5) / columns as f32 - 0.5)).sin_cos();
                light(f3(flat * sin, up, -flat * cos)) * scale
            })
            .collect();
        texels.extend((0..COLUMNS).map(|x| {
            let (a, b, share) = neighbors((x as f32 + 0.5) / COLUMNS as f32, columns);
            let [r, g, b] = known[a].mix(known[b], share).into();
            [r, g, b, 0.0]
        }));
    }
    texels
}

fn look_at(scene: &Scene, air: &Backdrop, scale: f32, place: [f32; 2], d: [f32; 3]) -> F3 {
    let d = F3::from(d);
    let Some(land) = &scene.land else {
        return (scene.light)(d).light * scale;
    };
    match land.look(d) {
        Some(light) => light * scale,
        None if air.width > 0 => air.at(place),
        None => F3::ZERO,
    }
}

impl Sky {
    /// Adds a round light. Small pictures get a larger disk of the same strength.
    pub fn add_disk(&mut self, disk: &Disk) {
        let pixel = PI / self.height as f32;
        let (center, radius) = (F3::from(disk.direction), disk.radius.max(0.75 * pixel));
        let mut parts = Vec::new();
        let mut total = 0.0;
        self.each_pixel(|index, direction, solid| {
            // The chord is exact for small angles, where the cosine is not.
            let angle = (direction - center).length();
            let part = ((radius - angle) / pixel + 0.5).clamp(0.0, 1.0) * solid as f32;
            if part > 0.0 {
                total += part;
                parts.push((index, part / solid as f32));
            }
        });
        for (index, part) in parts {
            let light = F3::from(disk.irradiance) * (part / total);
            for (v, extra) in self.rgb[3 * index..]
                .iter_mut()
                .zip(<[f32; 3]>::from(light))
            {
                *v += extra;
            }
        }
    }
}

/// Adds stars above the horizon, each one in a single pixel.
fn add_stars(sky: &mut Sky, strength: f32) {
    const COUNT: u32 = 3000;
    let part = |i: u32, seed: u32| noise::value_noise(f64::from(i), 0.0, seed) as f32;
    let pixel = TAU / sky.width as f32 * PI / sky.height as f32;
    for i in 0..COUNT {
        let (y, turn) = (part(i, 1), TAU * part(i, 2));
        let flat = (1.0 - y * y).max(0.0).sqrt();
        let [u, v] = super::place_of([flat * turn.sin(), y, flat * turn.cos()]);
        let column = ((u * sky.width as f32) as usize).min(sky.width - 1);
        let row = ((v * sky.height as f32) as usize).min(sky.height - 1);
        let tint = f3(1.0, 0.86, 0.7).mix(f3(0.72, 0.84, 1.0), part(i, 3));
        // The light of a star does not depend on the size of the pixels.
        let bright = 4e-5 * strength * (0.05 + part(i, 4).powi(8));
        let light = tint * (bright * y.min(0.2) * 5.0 / (pixel * flat.max(0.02)));
        let at = 3 * (row * sky.width + column);
        for (v, extra) in sky.rgb[at..].iter_mut().zip(<[f32; 3]>::from(light)) {
            *v += extra;
        }
    }
}
