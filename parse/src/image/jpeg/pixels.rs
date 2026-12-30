//! From the numbers of the blocks to colors.

use super::{Component, Frame};
use crate::bytes::damaged;
use crate::error::ParseError;
use crate::image::ImageData;
use algorithms::images::jpeg::{inverse_dct, to_rgb};

/// What the channels of the file mean.
#[derive(Clone, Copy)]
pub(super) enum Colors {
    Gray,
    Rgb,
    YCbCr,
    /// Inks. As in all files from Adobe programs, 255 stands for no ink.
    Cmyk,
    /// Inks, with the first three turned into brightness and colors.
    Ycck,
}

impl Colors {
    fn mix(self, [first, second, third, black]: [u8; 4]) -> [u8; 3] {
        let color = [first, second, third];
        let with_black =
            |inks: [u8; 3]| inks.map(|ink| ((u16::from(ink) * u16::from(black) + 127) / 255) as u8);
        match self {
            Self::Gray => [first; 3],
            Self::Rgb => color,
            Self::YCbCr => to_rgb(color.map(f32::from)),
            Self::Cmyk => with_black(color),
            Self::Ycck => with_black(to_rgb(color.map(f32::from)).map(|v| 255 - v)),
        }
    }
}

pub(super) fn draw(frame: Frame, colors: Colors) -> Result<ImageData, ParseError> {
    let (width, height) = (frame.width, frame.height);
    let mut planes = Vec::new();
    for component in frame.components {
        planes.push(Plane::new(component, (width, height), frame.most)?);
    }
    let mut data = vec![255; 4 * width * height];
    for (y, row) in data.chunks_exact_mut(4 * width).enumerate() {
        // First the channels go into the pixels as they are.
        for (channel, plane) in planes.iter().enumerate() {
            plane.read_row(y, row.iter_mut().skip(channel).step_by(4));
        }
        for pixel in row.as_chunks_mut().0 {
            let [r, g, b] = colors.mix(*pixel);
            *pixel = [r, g, b, 255];
        }
    }
    Ok(ImageData {
        width,
        height,
        data,
    })
}

/// The pixels of one channel, often with less detail than the image.
struct Plane {
    pixels: Vec<u8>,
    /// Bytes from one row to the next.
    stride: usize,
    width: usize,
    height: usize,
    /// Pixels of the image for each pixel here, to the right and down.
    scale: (usize, usize),
}

impl Plane {
    /// Multiplies the numbers with their steps and adds up the cosine patterns.
    fn new(
        component: Component,
        size: (usize, usize),
        most: (usize, usize),
    ) -> Result<Self, ParseError> {
        let steps = component.steps;
        let steps = steps.ok_or_else(|| damaged("jpeg: a channel has no data"))?;
        let steps = steps.map(f32::from);
        let waves = waves();
        let stride = 8 * component.columns;
        let mut pixels = vec![0; component.levels.len()];
        for (i, levels) in component.levels.as_chunks().0.iter().enumerate() {
            let start = i / component.columns * 8 * stride + i % component.columns * 8;
            for (row, line) in add_patterns(levels, &steps, &waves).iter().enumerate() {
                for (pixel, value) in pixels[start + row * stride..].iter_mut().zip(line) {
                    // `as` cuts off everything below 0 and above 255.
                    *pixel = (value + 128.5) as u8;
                }
            }
        }
        let scale = (most.0 / component.across, most.1 / component.down);
        Ok(Self {
            pixels,
            stride,
            width: size.0.div_ceil(scale.0),
            height: size.1.div_ceil(scale.1),
            scale,
        })
    }

    /// Writes a row of the image, stretched to its full width.
    fn read_row<'a>(&self, y: usize, line: impl Iterator<Item = &'a mut u8>) {
        let (right, down) = self.scale;
        let row = |y: usize| &self.pixels[y * self.stride..][..self.width];
        if self.scale == (1, 1) {
            for (value, &pixel) in line.zip(row(y)) {
                *value = pixel;
            }
            return;
        }
        if right > 2 || down > 2 {
            let row = row(y / down);
            for (x, value) in line.enumerate() {
                *value = row[x / right];
            }
            return;
        }
        // Between two pixels, the closer one counts three times as much.
        let near = row(y / down);
        let far = row(neighbor(y, down, self.height));
        let mix = |x: usize| 3 * u16::from(near[x]) + u16::from(far[x]);
        for (x, value) in line.enumerate() {
            let mixed = 3 * mix(x >> (right - 1)) + mix(neighbor(x, right, self.width));
            *value = ((mixed + 8) >> 4) as u8;
        }
    }
}

/// The 8 waves that all rows and columns of a block are made of.
fn waves() -> [[f32; 8]; 8] {
    std::array::from_fn(|u| {
        let mut levels = [0.0; 64];
        levels[u] = f32::sqrt(8.0);
        let pattern = inverse_dct(&levels);
        std::array::from_fn(|x| pattern[x])
    })
}

/// Does the same as [`inverse_dct`], but faster because most of the levels are 0.
fn add_patterns(levels: &[i16; 64], steps: &[f32; 64], waves: &[[f32; 8]; 8]) -> [[f32; 8]; 8] {
    let add = |sums: &mut [f32; 8], line: &[f32; 8], factor: f32| {
        for (sum, value) in sums.iter_mut().zip(line) {
            *sum += factor * value;
        }
    };
    let mut rows = [[0.0; 8]; 8];
    for (k, (&level, step)) in levels.iter().zip(steps).enumerate() {
        if level != 0 {
            add(&mut rows[k / 8], &waves[k % 8], f32::from(level) * step);
        }
    }
    let mut pixels = [[0.0; 8]; 8];
    for (row, wave) in rows.iter().zip(waves) {
        if *row != [0.0; 8] {
            for (line, &factor) in pixels.iter_mut().zip(wave) {
                add(line, row, factor);
            }
        }
    }
    pixels
}

/// The second closest place on a line that is stretched once or twice.
fn neighbor(place: usize, scale: usize, size: usize) -> usize {
    match (scale, place % 2) {
        (1, _) => place,
        (_, 0) => (place / 2).saturating_sub(1),
        _ => (place / 2 + 1).min(size - 1),
    }
}
