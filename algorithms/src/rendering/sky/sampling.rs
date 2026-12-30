//! Random directions that prefer the bright parts of a sky.
//!
//! M. Pharr, W. Jakob and G. Humphreys, *Physically Based Rendering*, 4th edition, section 12.5.

use super::{Sky, place_of};
use std::f32::consts::{PI, TAU};

/// Picks directions by brightness: twice the light means twice the chance.
///
/// A first random number picks a row by its total light, and a second one a pixel in the row.
#[derive(Debug, Clone, PartialEq)]
pub struct SkySampler {
    width: usize,
    height: usize,
    /// For each row, the share of the light above its end.
    rows: Vec<f32>,
    /// The same for the pixels within each row.
    columns: Vec<f32>,
    /// Chance per solid angle in each pixel.
    chances: Vec<f32>,
}

/// Index of the first entry above `random`, and how far `random` is within its step.
#[inline]
fn find(sums: &[f32], random: f32) -> (usize, f32) {
    let index = sums.partition_point(|s| *s <= random).min(sums.len() - 1);
    let start = if index == 0 { 0.0 } else { sums[index - 1] };
    let step = sums[index] - start;
    let within = if step > 0.0 {
        (random - start) / step
    } else {
        0.5
    };
    (index, within.clamp(0.0, 1.0 - f32::EPSILON))
}

/// Running sums that end at 1. Without any light, all entries get the same share.
fn running(values: &[f64]) -> (Vec<f32>, f64) {
    let total: f64 = values.iter().sum();
    let mut sum = 0.0;
    let mut sums: Vec<f32> = values
        .iter()
        .map(|v| {
            sum += if total > 0.0 {
                v / total
            } else {
                1.0 / values.len() as f64
            };
            sum as f32
        })
        .collect();
    if let Some(last) = sums.last_mut() {
        *last = 1.0;
    }
    (sums, total)
}

impl SkySampler {
    /// Adds up the light of a sky.
    #[must_use]
    pub fn new(sky: &Sky) -> Self {
        let (width, height) = (sky.width, sky.height);
        // The mean over a pixel of the light that `Sky::look` mixes from its neighbors.
        let light: Vec<f64> = (0..width * height)
            .map(|index| f64::from(sky.pixel(index).brightness()))
            .collect();
        let mean = |x: usize, y: usize| {
            let across = |y: usize| {
                let row = &light[y * width..(y + 1) * width];
                0.125 * (row[(x + width - 1) % width] + row[(x + 1) % width]) + 0.75 * row[x]
            };
            0.125 * (across(y.saturating_sub(1)) + across((y + 1).min(height - 1)))
                + 0.75 * across(y)
        };
        let solid = sky.solid_angles();
        let mut columns = Vec::with_capacity(width * height);
        let mut chances = Vec::with_capacity(width * height);
        let mut totals = Vec::with_capacity(height);
        for (y, solid) in solid.iter().enumerate() {
            let row: Vec<f64> = (0..width).map(|x| mean(x, y)).collect();
            let (sums, total) = running(&row);
            columns.extend(sums);
            chances.extend(row.iter().map(|v| *v as f32));
            totals.push(total * solid);
        }
        let (rows, total) = running(&totals);
        if total > 0.0 {
            let scale = 1.0 / total;
            chances
                .iter_mut()
                .for_each(|c| *c = (f64::from(*c) * scale) as f32);
        } else {
            // A black sky: any direction is as good as any other.
            chances.fill(0.25 / PI);
            return Self {
                rows: (1..=height)
                    .map(|y| 0.5 * (1.0 - (PI * y as f32 / height as f32).cos()))
                    .collect(),
                width,
                height,
                columns,
                chances,
            };
        }
        Self {
            width,
            height,
            rows,
            columns,
            chances,
        }
    }

    /// A direction from two random numbers between 0 and 1, and its chance per solid angle.
    #[inline]
    #[must_use]
    pub fn sample(&self, random: [f32; 2]) -> ([f32; 3], f32) {
        let (y, down) = find(&self.rows, random[0]);
        let row = &self.columns[y * self.width..(y + 1) * self.width];
        let (x, across) = find(row, random[1]);
        let edge = |y: usize| (PI * y as f32 / self.height as f32).cos();
        // Even in height means even in solid angle.
        let height = edge(y) + (edge(y + 1) - edge(y)) * down;
        let around = TAU * ((x as f32 + across) / self.width as f32 - 0.5);
        let sin = (1.0 - height * height).max(0.0).sqrt();
        let (dx, dz) = around.sin_cos();
        (
            [sin * dx, height, -sin * dz],
            self.chances[y * self.width + x],
        )
    }

    /// The chance per solid angle that [`sample`](Self::sample) picks a direction.
    #[inline]
    #[must_use]
    pub fn chance(&self, direction: [f32; 3]) -> f32 {
        self.chance_at(place_of(direction))
    }

    #[inline]
    pub(crate) fn chance_at(&self, [u, v]: [f32; 2]) -> f32 {
        let x = (u * self.width as f32) as usize;
        let y = (v * self.height as f32) as usize;
        self.chances[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }
}
