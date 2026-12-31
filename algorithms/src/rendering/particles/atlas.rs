//! Pictures for particles, many small ones on one large sheet. Then all particles can be drawn at
//! once, because the graphics card does not have to change its texture.

use crate::images::curl_noise::perlin;
use std::f64::consts::{FRAC_PI_3, TAU};

/// The sheet has this many frames in each row and in each column.
pub const FRAMES: usize = 4;

/// Runs `paint` for each pixel, with the number of the frame and the place in it from −1 to 1, where
/// y goes up.
fn sheet(side: usize, paint: impl Fn(usize, f64, f64) -> [u8; 2]) -> Vec<u8> {
    let width = side * FRAMES;
    let place = |i: usize| 2.0 * ((i % side) as f64 + 0.5) / side as f64 - 1.0;
    (0..width * width)
        .flat_map(|i| {
            let (column, row) = (i % width, i / width);
            paint(
                row / side * FRAMES + column / side,
                place(column),
                -place(row),
            )
        })
        .collect()
}

/// A puff of smoke that dissolves in 16 frames. Each pixel has two bytes: how dense the smoke is,
/// and how much light from above gets there.
///
/// The noise has three directions, and the third one is the time.
#[must_use]
pub fn puffs(side: usize) -> Vec<u8> {
    let last = (FRAMES * FRAMES - 1) as f64;
    let dense = |frame: usize, x: f64, y: f64| {
        let time = frame as f64 / last;
        let middle = 1.0 - x.hypot(y);
        if middle <= 0.0 {
            return 0.0;
        }
        let (mut noise, mut size, mut part) = (0.0, 1.9, 0.62);
        for layer in 0..3 {
            let place = [x * size + 3.0, y * size + 3.0, 1.7 * time + 0.5];
            noise += part * perlin(place, 16, 11 + layer).0;
            size *= 2.0;
            part *= 0.55;
        }
        // Holes open where the noise is low, and they grow.
        let solid = 1.25 * middle.powf(0.75) + 0.95 * noise - 0.12 - 0.6 * time;
        let edge = (4.0 * middle).min(1.0);
        solid.clamp(0.0, 1.0) * edge * edge * (3.0 - 2.0 * edge)
    };
    sheet(side, |frame, x, y| {
        let here = dense(frame, x, y);
        // Smoke above swallows light.
        let above: f64 = (1..=6)
            .map(|k| dense(frame, x * 0.97, y + 0.13 * f64::from(k)))
            .sum();
        let light = (-0.42 * above).exp();
        [here, light].map(|v| (255.0 * v).round() as u8)
    })
}

/// Sixteen flakes of snow with six arms, each one different.
#[must_use]
pub fn flakes(side: usize) -> Vec<u8> {
    sheet(side, |frame, x, y| {
        let far = x.hypot(y);
        // Fold all six arms onto one half of one arm.
        let turned = (y.atan2(x) + TAU).rem_euclid(FRAC_PI_3);
        let angle = turned.min(FRAC_PI_3 - turned);
        let (along, across) = (far * angle.cos(), far * angle.sin());
        let line = |distance: f64, width: f64| (1.0 - (distance / width)).clamp(0.0, 1.0);
        let mut best = if along < 0.88 {
            line(across, 0.11)
        } else {
            0.0
        };
        for branch in 0..3 {
            let start = 0.22 + 0.2 * f64::from(branch) + 0.05 * (frame % 4) as f64;
            let long = 0.36 - 0.09 * f64::from(branch) - 0.03 * (frame / 4) as f64;
            // Branches leave the arm at 60 degrees.
            let (u, v) = (along - start, across);
            let t = (u * 0.5 + v * 0.866).clamp(0.0, long);
            best = best.max(line((u - 0.5 * t).hypot(v - 0.866 * t), 0.085));
        }
        best = best.max(line(far, 0.24));
        [(255.0 * best.min(1.0)).round() as u8, 255]
    })
}
