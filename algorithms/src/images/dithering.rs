//! Dithering: a few colors, mixed in small dots, look like many from afar.
//!
//! There are two ways. **Error diffusion** goes from pixel to pixel, takes the closest color, and
//! hands the fraction that it has lost to the neighbors that come later. **Ordered dithering**
//! gives each pixel a threshold and compares the fraction with it. All pixels can do that at the
//! same time, so it is made for graphics cards.
//!
//! All colors are amounts of light from 0 to 1, because this is what the eye adds up from afar.
//! [`from_screen`] and [`to_screen`] convert the numbers that a screen or a file uses.

use super::blue_noise::mask;

mod scenes;
pub use scenes::{Scene, draw};

/// Red, green and blue as amounts of light.
pub type Color = [f32; 3];

/// The amount of light for a number of a screen (sRGB), both from 0 to 1.
#[must_use]
pub fn from_screen(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The number of a screen (sRGB) for an amount of light, both from 0 to 1.
#[must_use]
pub fn to_screen(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// How bright a color looks.
#[must_use]
pub fn brightness([r, g, b]: Color) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The color with the same brightness on a ramp of colors, for a palette with only one tint.
///
/// `ramp` goes from dark to bright. Its darkest color stands for black, and its brightest one for
/// white. Without such a step, a palette of greens could not show a blue sky, not even as an average.
///
/// # Panics
///
/// If the ramp has fewer than two colors.
#[must_use]
pub fn on_ramp(color: Color, ramp: &[Color]) -> Color {
    let [first, .., last] = ramp else {
        panic!("a ramp needs two colors");
    };
    let (dark, bright) = (brightness(*first), brightness(*last));
    let wanted = dark + brightness(color).clamp(0.0, 1.0) * (bright - dark);
    let next = ramp[1..ramp.len() - 1]
        .iter()
        .position(|c| brightness(*c) > wanted);
    let i = next.unwrap_or(ramp.len() - 2);
    let (a, b) = (ramp[i], ramp[i + 1]);
    let part = (wanted - brightness(a)) / (brightness(b) - brightness(a)).max(1e-9);
    std::array::from_fn(|k| a[k] + part * (b[k] - a[k]))
}

/// The colors that a picture may use.
#[derive(Debug, Clone, PartialEq)]
pub enum Palette {
    /// So many levels of red, green and blue each, evenly spread for the numbers of a screen.
    Levels(u8),
    /// Any colors. There must be at least one.
    List(Vec<Color>),
}

/// So many dots share the work of one color in ordered dithering with a list.
const DOTS: usize = 16;

impl Palette {
    /// The closest color.
    ///
    /// # Panics
    ///
    /// If the list of colors is empty.
    #[must_use]
    pub fn closest(&self, color: Color) -> Color {
        match self {
            Self::Levels(levels) => color.map(|light| {
                let (low, high, part) = between(light, *levels);
                if part < 0.5 { low } else { high }
            }),
            Self::List(colors) => {
                let far = |c: &Color| -> f32 { (0..3).map(|i| (c[i] - color[i]).powi(2)).sum() };
                *colors
                    .iter()
                    .min_by(|a, b| far(a).total_cmp(&far(b)))
                    .expect("a palette needs a color")
            }
        }
    }

    /// The color of one dot, for a threshold from 0 to 1. All thresholds together give the color.
    ///
    /// Between two levels, the brighter one wins if the fraction is above the threshold. For a list,
    /// 16 dots share the error among themselves (the pattern dithering of Thomas Knoll).
    ///
    /// # Panics
    ///
    /// If the list of colors is empty.
    #[must_use]
    pub fn dot(&self, color: Color, threshold: f32) -> Color {
        if let Self::Levels(levels) = self {
            return color.map(|light| {
                let (low, high, part) = between(light, *levels);
                if part > threshold { high } else { low }
            });
        }
        let mut wanted = color;
        let mut dots = [color; DOTS];
        for dot in &mut dots {
            *dot = self.closest(wanted.map(|v| v.clamp(0.0, 1.0)));
            wanted = std::array::from_fn(|i| wanted[i] + color[i] - dot[i]);
        }
        dots.sort_by(|a, b| brightness(*a).total_cmp(&brightness(*b)));
        dots[((threshold * DOTS as f32) as usize).min(DOTS - 1)]
    }
}

/// The levels below and above some light, and which part of the way it is from one to the other.
fn between(light: f32, levels: u8) -> (f32, f32, f32) {
    let steps = f32::from(levels.max(2) - 1);
    let below = (to_screen(light.clamp(0.0, 1.0)) * steps)
        .floor()
        .min(steps - 1.0);
    let [low, high] = [below, below + 1.0].map(|k| from_screen(k / steps));
    (low, high, (light - low) / (high - low))
}

/// Which neighbors get the error of a pixel: columns to the right, rows down, and the weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kernel {
    /// The neighbors. All of them come later.
    pub parts: &'static [(isize, usize, u8)],
    /// The weights count as parts of this.
    pub of: u8,
}

/// Four neighbors, by Robert Floyd and Louis Steinberg, 1976.
pub const FLOYD_STEINBERG: Kernel = Kernel {
    parts: &[(1, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)],
    of: 16,
};

/// Twelve neighbors, by Jarvis, Judice and Ninke, 1976. Smoother, but less sharp.
pub const JARVIS: Kernel = Kernel {
    parts: &[
        (1, 0, 7),
        (2, 0, 5),
        (-2, 1, 3),
        (-1, 1, 5),
        (0, 1, 7),
        (1, 1, 5),
        (2, 1, 3),
        (-2, 2, 1),
        (-1, 2, 3),
        (0, 2, 5),
        (1, 2, 3),
        (2, 2, 1),
    ],
    of: 48,
};

/// Six neighbors, by Bill Atkinson for the first Macintosh. It drops a quarter of the error, so dark
/// parts get black and bright parts get white.
pub const ATKINSON: Kernel = Kernel {
    parts: &[
        (1, 0, 1),
        (2, 0, 1),
        (-1, 1, 1),
        (0, 1, 1),
        (1, 1, 1),
        (0, 2, 1),
    ],
    of: 8,
};

/// What happened to one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Its column and row.
    pub at: [usize; 2],
    /// Its color plus all that its neighbors have handed on.
    pub wanted: Color,
    /// The closest color of the palette.
    pub chosen: Color,
    /// 1 if this row goes to the right and −1 if it goes to the left.
    pub forward: isize,
}

/// Error diffusion, one pixel after the other.
#[derive(Debug, Clone)]
pub struct Diffusion<'a> {
    /// The finished pixels, and what the others want by now.
    pub image: Vec<Color>,
    width: usize,
    palette: &'a Palette,
    kernel: Kernel,
    zigzag: bool,
    next: usize,
}

impl<'a> Diffusion<'a> {
    /// Starts at the top left. With `zigzag`, every second row goes from right to left, so that the
    /// error does not always run in the same direction.
    ///
    /// # Panics
    ///
    /// If the rows are not complete.
    #[must_use]
    pub fn new(
        image: &[Color],
        width: usize,
        palette: &'a Palette,
        kernel: Kernel,
        zigzag: bool,
    ) -> Self {
        assert!(width > 0 && image.len().is_multiple_of(width));
        Self {
            image: image.to_vec(),
            width,
            palette,
            kernel,
            zigzag,
            next: 0,
        }
    }
}

impl Iterator for Diffusion<'_> {
    type Item = Step;

    /// Finishes one pixel and hands its error on. What would leave the picture is lost.
    fn next(&mut self) -> Option<Step> {
        if self.next == self.image.len() {
            return None;
        }
        let (mut x, y) = (self.next % self.width, self.next / self.width);
        let backward = self.zigzag && y % 2 == 1;
        if backward {
            x = self.width - 1 - x;
        }
        self.next += 1;
        let forward = if backward { -1 } else { 1 };
        // A palette without the right colors would pile up more and more error.
        let wanted = self.image[y * self.width + x].map(|v| v.clamp(-0.5, 1.5));
        let chosen = self.palette.closest(wanted);
        self.image[y * self.width + x] = chosen;
        for &(right, down, weight) in self.kernel.parts {
            let Some(column) = x.checked_add_signed(right * forward) else {
                continue;
            };
            let index = (y + down) * self.width + column;
            if column >= self.width || index >= self.image.len() {
                continue;
            }
            let part = f32::from(weight) / f32::from(self.kernel.of);
            for (i, value) in self.image[index].iter_mut().enumerate() {
                *value += part * (wanted[i] - chosen[i]);
            }
        }
        Some(Step {
            at: [x, y],
            wanted,
            chosen,
            forward,
        })
    }
}

/// How to choose the color of each pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// The closest color. Smooth surfaces get bands.
    Closest,
    /// The thresholds of a Bayer matrix with 2, 4, 8 … pixels per side, for 1, 2, 3 …
    Bayer(u32),
    /// The thresholds of a tile of [`super::blue_noise`].
    BlueNoise,
    /// The thresholds of [`gradient_noise`], for a frame of an animation.
    GradientNoise(u32),
    /// Hand the error on.
    Diffusion(Kernel),
}

/// Noise from one short formula, by Jorge Jimenez, 2014. From 0 to 1, for a pixel of a `frame`.
///
/// Neighbor pixels get very different numbers, and any 3 × 3 of them are spread evenly.
#[must_use]
pub fn gradient_noise(x: usize, y: usize, frame: u32) -> f32 {
    let shift = 5.588_238 * (frame % 64) as f32;
    let along = 0.067_110_56 * (x as f32 + shift) + 0.005_837_15 * (y as f32 + shift);
    (52.982_918 * along.fract()).fract()
}

/// The threshold of a pixel in a Bayer matrix with 2^`order` pixels per side.
#[must_use]
pub fn bayer(x: usize, y: usize, order: u32) -> f32 {
    let rank = (0..order).fold(0, |rank, bit| {
        let (a, b) = (x >> bit & 1, y >> bit & 1);
        rank << 2 | (a ^ b) << 1 | b
    });
    (rank as f32 + 0.5) / (1_u32 << (2 * order)) as f32
}

/// The side of the tile for [`Method::BlueNoise`].
const TILE: usize = 32;

/// Draws an image with the colors of a palette only.
///
/// # Panics
///
/// If the rows are not complete, or if the list of colors is empty.
#[must_use]
pub fn dither(image: &[Color], width: usize, palette: &Palette, method: Method) -> Vec<Color> {
    let ordered = |threshold: &dyn Fn(usize, usize) -> f32| {
        let dot =
            |(i, color): (usize, &Color)| palette.dot(*color, threshold(i % width, i / width));
        image.iter().enumerate().map(dot).collect()
    };
    match method {
        Method::Closest => image.iter().map(|c| palette.closest(*c)).collect(),
        Method::Bayer(order) => ordered(&|x, y| bayer(x, y, order.clamp(1, 6))),
        Method::GradientNoise(frame) => ordered(&|x, y| gradient_noise(x, y, frame)),
        Method::BlueNoise => {
            let tile = mask(TILE, 1);
            let rank = |x: usize, y: usize| f32::from(tile[y % TILE * TILE + x % TILE]);
            ordered(&|x, y| (rank(x, y) + 0.5) / (TILE * TILE) as f32)
        }
        Method::Diffusion(kernel) => {
            let mut diffusion = Diffusion::new(image, width, palette, kernel, true);
            diffusion.by_ref().for_each(drop);
            diffusion.image
        }
    }
}

/// How different two images look from afar, from 0 to 1.
///
/// This is the average over squares of 4 × 4 pixels, each with the mean of its light.
#[must_use]
pub fn error_from_afar(a: &[Color], b: &[Color], width: usize) -> f32 {
    const SIDE: usize = 4;
    let (columns, rows) = (width / SIDE, a.len() / width / SIDE);
    let mean = |image: &[Color], column: usize, row: usize, channel: usize| {
        let pixels = (0..SIDE * SIDE)
            .map(|i| (row * SIDE + i / SIDE) * width + column * SIDE + i % SIDE)
            .map(|i| image[i][channel]);
        to_screen(pixels.sum::<f32>() / (SIDE * SIDE) as f32)
    };
    let mut sum = 0.0;
    for row in 0..rows {
        for column in 0..columns {
            for channel in 0..3 {
                sum += (mean(a, column, row, channel) - mean(b, column, row, channel)).powi(2);
            }
        }
    }
    (sum / (3 * columns * rows).max(1) as f32).sqrt()
}
