//! Pictures of the whole sky that can light a scene.
//!
//! Each pixel holds the light that comes from one direction, as an amount and not as a color for a
//! screen, so the sun may be thousands of times brighter than the blue next to it. The picture is
//! equirectangular: a direction `d` is at `u = 0.5 + atan2(d.x, −d.z) / 2π`, `v = acos(d.y) / π`.
//!
//! Sources: P. Debevec, *Rendering Synthetic Objects into Real Scenes*, 1998; R. Ramamoorthi and
//! P. Hanrahan, *An Efficient Representation for Irradiance Environment Maps*, 2001.

mod air;
mod backdrop;
mod clouds;
mod hdr;
mod indoors;
mod land;
mod outdoors;
mod painter;
mod presets;
mod sampling;
mod upscale;

use super::float3::{F3, f3};
use super::tone::ToneCurve;
use std::f32::consts::{PI, TAU};
use std::fmt;

pub use backdrop::{Backdrop, Cover};
pub use land::Ground;
pub use painter::SkyPainter;
pub use presets::PRESETS;
pub use sampling::SkySampler;

/// A picture of the light from all directions, in linear RGB.
#[derive(Debug, Clone, PartialEq)]
pub struct Sky {
    /// Pixels around the horizon.
    pub width: usize,
    /// Pixels from straight up to straight down.
    pub height: usize,
    /// Red, green and blue of each pixel, row by row from the top.
    pub rgb: Vec<f32>,
}

/// Why something is not a sky.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkyError {
    /// The file does not start like a Radiance picture.
    NotRadiance,
    /// The header asks for something that is not supported.
    Unsupported(String),
    /// The file ends too early.
    Cut,
    /// A row does not have the length that the header says.
    BadRow(usize),
    /// Width, height and the number of values do not fit together, or are too large.
    Size,
    /// A value is negative, infinite or not a number.
    Value,
}

impl fmt::Display for SkyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRadiance => write!(f, "this is not a Radiance .hdr file"),
            Self::Unsupported(what) => {
                write!(f, "the .hdr file uses {what}, which is not supported")
            }
            Self::Cut => write!(f, "the .hdr file ends too early"),
            Self::BadRow(row) => write!(f, "row {row} of the .hdr file has a wrong length"),
            Self::Size => write!(
                f,
                "the size of the sky does not fit its data, or is too large"
            ),
            Self::Value => write!(f, "light must be a number that is not negative"),
        }
    }
}

impl std::error::Error for SkyError {}

/// The unit direction of a place in the picture, with `u` and `v` from 0 to 1.
#[inline]
#[must_use]
pub fn direction_at(u: f32, v: f32) -> [f32; 3] {
    let (sin, cos) = (PI * v).sin_cos();
    let (x, z) = (TAU * (u - 0.5)).sin_cos();
    [sin * x, cos, -sin * z]
}

/// The place `[u, v]` of a unit direction in the picture.
#[inline]
#[must_use]
pub fn place_of([x, y, z]: [f32; 3]) -> [f32; 2] {
    [0.5 + x.atan2(-z) / TAU, y.clamp(-1.0, 1.0).acos() / PI]
}

/// The air over a plain with hills, for [`SkyPainter::weather`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// Height of the sun above the horizon in degrees. Below −12, the sky is almost black.
    pub sun: f32,
    /// Light that dust and drops scatter per kilometer. A clear day has 0.004.
    pub haze: f32,
    /// Share of the sky with clouds, from 0 to 1.
    pub cover: f32,
}

/// Share of red, green and blue of the sun that reaches the ground, for its height in degrees.
///
/// ```
/// use algorithms::rendering::sky::sunlight;
///
/// let ([noon, _, _], [r, _, b]) = (sunlight(60.0, 0.004), sunlight(2.0, 0.004));
/// assert!(noon > r && r > 5.0 * b);
/// ```
#[must_use]
pub fn sunlight(height: f32, haze: f32) -> [f32; 3] {
    air::Air::new(haze.max(0.0))
        .sunlight(0.0, height.to_radians().sin())
        .into()
}

/// A round light that is smaller than a pixel, such as the sun.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disk {
    /// Unit direction of its middle.
    pub direction: [f32; 3],
    /// Light on a surface that faces it.
    pub irradiance: [f32; 3],
    /// Angle from its middle to its border.
    pub radius: f32,
}

/// The sun of a picture: its pixels, and the light around them.
pub(crate) struct Sun {
    pixels: Vec<usize>,
    around: F3,
    pub direction: F3,
    pub irradiance: F3,
    /// Angle from its middle to its border, for a round disk of the same area.
    pub size: f32,
}

impl Sky {
    /// Checks the size and the values.
    pub fn new(width: usize, height: usize, rgb: Vec<f32>) -> Result<Self, SkyError> {
        let count = width.checked_mul(height).and_then(|n| n.checked_mul(3));
        if width == 0 || height == 0 || count != Some(rgb.len()) {
            return Err(SkyError::Size);
        }
        if !rgb.iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Err(SkyError::Value);
        }
        Ok(Self { width, height, rgb })
    }

    /// One of the [`PRESETS`], with a height of half the width. Widths go from 16 to 8192.
    #[must_use]
    pub fn preset(id: &str, width: usize) -> Option<Self> {
        SkyPainter::new(id, width)?.whole()
    }

    /// Reads a Radiance `.hdr` file (RGBE), flat or run-length encoded.
    pub fn read_hdr(bytes: &[u8]) -> Result<Self, SkyError> {
        hdr::read(bytes)
    }

    /// Writes a Radiance `.hdr` file. Each color keeps 8 bits and a common exponent.
    #[must_use]
    pub fn write_hdr(&self) -> Vec<u8> {
        hdr::write(self)
    }

    #[inline]
    fn pixel(&self, index: usize) -> F3 {
        let at = 3 * index;
        f3(self.rgb[at], self.rgb[at + 1], self.rgb[at + 2])
    }

    /// Light at a place, mixed from the four nearest pixels. Wraps around the horizon.
    #[inline]
    pub(crate) fn light_at(&self, [u, v]: [f32; 2]) -> F3 {
        let x = u * self.width as f32 - 0.5;
        let y = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (left, top) = (x.floor(), y.floor());
        let (a, b) = (x - left, y - top);
        let left = (left as i32).rem_euclid(self.width as i32) as usize;
        let right = if left + 1 == self.width { 0 } else { left + 1 };
        let top = top as usize;
        let below = (top + 1).min(self.height - 1);
        let row = |y: usize| {
            let start = y * self.width;
            self.pixel(start + left) * (1.0 - a) + self.pixel(start + right) * a
        };
        row(top) * (1.0 - b) + row(below) * b
    }

    /// Light from a unit direction.
    #[inline]
    #[must_use]
    pub fn look(&self, direction: [f32; 3]) -> [f32; 3] {
        self.light_at(place_of(direction)).into()
    }

    /// The solid angle of one pixel in each row. All pixels together have 4π.
    fn solid_angles(&self) -> Vec<f64> {
        let edge = |row: usize| (std::f64::consts::PI * row as f64 / self.height as f64).cos();
        let around = std::f64::consts::TAU / self.width as f64;
        (0..self.height)
            .map(|row| around * (edge(row) - edge(row + 1)))
            .collect()
    }

    /// Calls `visit(index, direction, solid angle)` for each pixel.
    fn each_pixel(&self, mut visit: impl FnMut(usize, F3, f64)) {
        let around: Vec<(f32, f32)> = (0..self.width)
            .map(|x| (TAU * ((x as f32 + 0.5) / self.width as f32 - 0.5)).sin_cos())
            .collect();
        for (row, solid) in self.solid_angles().into_iter().enumerate() {
            let (sin, cos) = (PI * (row as f32 + 0.5) / self.height as f32).sin_cos();
            for (column, (x, z)) in around.iter().enumerate() {
                visit(row * self.width + column, f3(sin * x, cos, -sin * z), solid);
            }
        }
    }

    /// The light, projected on the first nine spherical harmonics with the solid angle of each pixel.
    ///
    /// The order is `(l, m)` = (0,0), (1,−1), (1,0), (1,1), (2,−2), (2,−1), (2,0), (2,1), (2,2), and
    /// [`harmonic_basis`] gives the functions. [`irradiance_from`] turns them into diffuse light.
    #[must_use]
    pub fn harmonics(&self) -> [[f32; 3]; 9] {
        let mut sums = [[0.0_f64; 3]; 9];
        self.each_pixel(|index, direction, solid| {
            let light = self.pixel(index);
            let light = [light.x, light.y, light.z].map(|v| f64::from(v) * solid);
            for (sum, basis) in sums.iter_mut().zip(harmonic_basis(direction.into())) {
                for (sum, light) in sum.iter_mut().zip(light) {
                    *sum += light * f64::from(basis);
                }
            }
        });
        sums.map(|sum| sum.map(|v| v as f32))
    }

    /// The light that falls on a surface with this unit normal, added up over all pixels.
    #[must_use]
    pub fn irradiance(&self, normal: [f32; 3]) -> [f32; 3] {
        let normal = F3::from(normal);
        let mut sum = [0.0_f64; 3];
        self.each_pixel(|index, direction, solid| {
            let share = f64::from(direction.dot(normal)) * solid;
            if share > 0.0 {
                let light = self.pixel(index);
                for (sum, light) in sum.iter_mut().zip([light.x, light.y, light.z]) {
                    *sum += f64::from(light) * share;
                }
            }
        });
        sum.map(|v| v as f32)
    }

    pub(crate) fn sun(&self) -> Option<Sun> {
        let (mut total, mut peak, mut at) = (0.0, 0.0, F3::ZERO);
        self.each_pixel(|index, direction, solid| {
            let light = self.pixel(index).brightness();
            total += f64::from(light) * solid;
            if light > peak {
                (peak, at) = (light, direction);
            }
        });
        let mean = (total / (4.0 * std::f64::consts::PI)) as f32;
        if peak < 30.0 * mean {
            return None;
        }
        // Small pictures have a sun that is larger than in reality.
        let size = 0.07_f32.max(2.5 * PI / self.height as f32);
        let (near, far) = (size.cos(), (2.0 * size).cos());
        let (mut ring, mut ring_size) = (F3::ZERO, 0.0);
        let mut close = Vec::new();
        self.each_pixel(|index, direction, solid| {
            let cos = direction.dot(at);
            if cos >= near {
                close.push((index, direction, solid as f32));
            } else if cos >= far {
                ring += self.pixel(index) * solid as f32;
                ring_size += solid as f32;
            }
        });
        let around = ring * (1.0 / ring_size.max(f32::MIN_POSITIVE));
        let limit = (0.01 * peak).max(4.0 * around.brightness());
        let mut sun = Sun {
            pixels: Vec::new(),
            around,
            direction: F3::ZERO,
            irradiance: F3::ZERO,
            size: 0.0,
        };
        let mut area = 0.0;
        for (index, direction, solid) in close {
            let light = self.pixel(index);
            if light.brightness() > limit {
                let extra = (light - around).max(F3::ZERO) * solid;
                sun.irradiance += extra;
                sun.direction += direction * extra.brightness();
                sun.pixels.push(index);
                area += solid;
            }
        }
        sun.direction = sun.direction.unit_or(at);
        sun.size = (area / PI).sqrt();
        (f64::from(sun.irradiance.brightness()) > 0.12 * total).then_some(sun)
    }

    /// The same light with `times` fewer pixels in each direction, each the mean over the solid
    /// angle that it covers.
    #[must_use]
    pub fn smaller(&self, times: usize) -> Self {
        let times = times.max(1);
        let (width, height) = (self.width.div_ceil(times), self.height.div_ceil(times));
        let mut sums = vec![(F3::ZERO, 0.0_f32); width * height];
        for (y, solid) in self.solid_angles().into_iter().enumerate() {
            for x in 0..self.width {
                let sum = &mut sums[y / times * width + x / times];
                sum.0 += self.pixel(y * self.width + x) * solid as f32;
                sum.1 += solid as f32;
            }
        }
        let mean = |(light, solid): (F3, f32)| <[f32; 3]>::from(light * (1.0 / solid));
        Self {
            width,
            height,
            rgb: sums.into_iter().flat_map(mean).collect(),
        }
    }

    /// Direction and irradiance of the sun, if one small spot gives a large part of the light.
    #[must_use]
    pub fn brightest(&self) -> Option<([f32; 3], [f32; 3])> {
        let sun = self.sun()?;
        Some((sun.direction.into(), sun.irradiance.into()))
    }

    /// The same sky with the light around the sun in place of the sun, for renderers that draw the
    /// sun as a light of its own. Without a sun, nothing changes.
    #[must_use]
    pub fn without_sun(&self) -> Self {
        self.sun()
            .map_or_else(|| self.clone(), |sun| self.without(&sun))
    }

    pub(crate) fn without(&self, sun: &Sun) -> Self {
        let mut sky = self.clone();
        for index in &sun.pixels {
            sky.rgb[3 * index..3 * index + 3].copy_from_slice(&<[f32; 3]>::from(sun.around));
        }
        sky
    }

    /// RGBA for a preview of any size, with the tone curve [`ToneCurve::Aces`].
    #[must_use]
    pub fn pixels(&self, width: usize, height: usize) -> Vec<u8> {
        self.exposed(width, height, 0.0, ToneCurve::Aces)
    }

    /// Like [`pixels`](Self::pixels), with an exposure in stops and any tone curve.
    #[must_use]
    pub fn exposed(&self, width: usize, height: usize, exposure: f32, curve: ToneCurve) -> Vec<u8> {
        // Enough looks per pixel that a small preview does not miss the sun.
        let (nx, ny) = (
            self.width.div_ceil(width.max(1)),
            self.height.div_ceil(height.max(1)),
        );
        let share = 1.0 / (nx * ny) as f32;
        let mut bytes = Vec::with_capacity(4 * width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = F3::ZERO;
                for j in 0..ny {
                    for i in 0..nx {
                        let u = (x as f32 + (i as f32 + 0.5) / nx as f32) / width as f32;
                        let v = (y as f32 + (j as f32 + 0.5) / ny as f32) / height as f32;
                        sum += self.light_at([u, v]);
                    }
                }
                let [r, g, b] = curve.bytes((sum * share).into(), exposure);
                bytes.extend([r, g, b, 255]);
            }
        }
        bytes
    }
}

/// The first nine real spherical harmonics at a unit direction, in the order of
/// [`Sky::harmonics`].
#[inline]
#[must_use]
pub fn harmonic_basis([x, y, z]: [f32; 3]) -> [f32; 9] {
    [
        0.282_094_8,
        0.488_602_5 * y,
        0.488_602_5 * z,
        0.488_602_5 * x,
        1.092_548_4 * x * y,
        1.092_548_4 * y * z,
        0.315_391_57 * (3.0 * z * z - 1.0),
        1.092_548_4 * x * z,
        0.546_274_2 * (x * x - y * y),
    ]
}

/// Irradiance on a surface with this unit normal, from [`Sky::harmonics`].
///
/// `bands` from 1 to 3 takes the first 1, 4 or 9 of them. A surface blurs the light so much that
/// each band counts less than the one before: π, 2π/3 and π/4. Divide by π for the light that a
/// white surface sends back.
#[inline]
#[must_use]
pub fn irradiance_from(harmonics: &[[f32; 3]; 9], normal: [f32; 3], bands: usize) -> [f32; 3] {
    const BLUR: [f32; 3] = [PI, TAU / 3.0, PI / 4.0];
    let count = [0, 1, 4, 9][bands.min(3)];
    let mut sum = F3::ZERO;
    for (index, basis) in harmonic_basis(normal).into_iter().enumerate().take(count) {
        let band = [0, 1, 1, 1, 2, 2, 2, 2, 2][index];
        sum += F3::from(harmonics[index]) * (basis * BLUR[band]);
    }
    sum.into()
}
