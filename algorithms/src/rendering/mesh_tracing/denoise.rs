//! A blur that stops at edges, and where the picture is already clean.
//!
//! H. Dammertz and others, *Edge-Avoiding À-Trous Wavelet Transform for fast Global Illumination
//! Filtering*, 2010; C. Schied and others, *Spatiotemporal Variance-Guided Filtering*, 2017.

use super::Pixel;
use super::threads::in_order;
use crate::rendering::float3::F3;

const PASSES: usize = 5;
/// Pixels that a thread takes at once.
const PART: usize = 8192;
const KERNEL: [f32; 5] = [1.0 / 16.0, 0.25, 0.375, 0.25, 1.0 / 16.0];

struct Guide {
    color: F3,
    normal: F3,
    distance: f32,
    /// How much the distance changes from one pixel to the next.
    slope: f32,
}

/// Light without the color of the surface, so that textures stay sharp.
fn split(light: F3, color: F3) -> F3 {
    F3 {
        x: light.x / (color.x + 0.02),
        y: light.y / (color.y + 0.02),
        z: light.z / (color.z + 0.02),
    }
}

/// Blurs a value over the neighbors with a weight for each one.
fn around(
    at: usize,
    width: usize,
    height: usize,
    step: usize,
    mut visit: impl FnMut(usize, f32, f32),
) {
    let (x, y) = ((at % width) as isize, (at / width) as isize);
    for (j, down) in KERNEL.iter().enumerate() {
        let q = y + (j as isize - 2) * step as isize;
        if q < 0 || q >= height as isize {
            continue;
        }
        for (i, across) in KERNEL.iter().enumerate() {
            let p = x + (i as isize - 2) * step as isize;
            if p < 0 || p >= width as isize {
                continue;
            }
            let steps = i.abs_diff(2).max(j.abs_diff(2)) * step;
            visit(q as usize * width + p as usize, down * across, steps as f32);
        }
    }
}

pub(super) fn denoise(pixels: &[Pixel], counts: &[f32], width: usize, threads: usize) -> Vec<F3> {
    let height = pixels.len() / width;
    let mut guides: Vec<Guide> = pixels
        .iter()
        .zip(counts)
        .map(|(p, n)| {
            let part = 1.0 / n.max(1.0);
            Guide {
                color: p.color * part,
                normal: p.normal.unit_or(F3::ZERO),
                distance: p.distance * part,
                slope: 0.0,
            }
        })
        .collect();
    for at in 0..guides.len() {
        let (x, y) = (at % width, at / width);
        let here = guides[at].distance;
        let near = |other: usize| (guides[other].distance - here).abs();
        // The smaller difference of both sides, because the other one may cross an edge.
        let across = near(at - usize::from(x > 0)).min(near(at + usize::from(x + 1 < width)));
        let down = near(at - if y > 0 { width } else { 0 })
            .min(near(at + if y + 1 < height { width } else { 0 }));
        guides[at].slope = across.max(down);
    }

    let mut light: Vec<F3> = pixels
        .iter()
        .zip(counts)
        .zip(&guides)
        .map(|((p, n), g)| split(p.light * (1.0 / n.max(1.0)), g.color))
        .collect();
    // Squared noise of each mean. Few samples do not know their noise, so the neighbors help.
    let own: Vec<f32> = pixels
        .iter()
        .zip(counts)
        .zip(&guides)
        .map(|((p, n), g)| {
            let mean = p.light.brightness() / n.max(1.0);
            let square = (p.square / n.max(1.0) - mean * mean).max(0.0);
            square / (n - 1.0).max(1.0) / (g.color.brightness() + 0.02).powi(2)
        })
        .collect();
    let first = |at: usize| {
        let (mut sum, mut mean, mut square, mut parts) = (0.0, 0.0, 0.0, 0.0);
        around(at, width, height, 1, |other, part, _| {
            let bright = light[other].brightness();
            sum += part * own[other];
            mean += part * bright;
            square += part * bright * bright;
            parts += part;
        });
        let spread = (square / parts - (mean / parts).powi(2)).max(0.0);
        // With more samples, the pixels know better than their neighbors.
        let trust = (counts[at] / 8.0).min(1.0);
        (sum / parts) * trust + spread * (1.0 - trust)
    };
    let mut noise = in_order(threads, light.len(), PART, |part| part.map(first).collect());

    for pass in 0..PASSES {
        let step = 1 << pass;
        let blurred = |at: usize| {
            let guide = &guides[at];
            let bright = light[at].brightness();
            if guide.distance <= 0.0 || noise[at] <= 1e-10 {
                return (light[at], noise[at]);
            }
            let edge = 1.0 / (4.0 * noise[at].sqrt() + 1e-4);
            let (mut sum, mut square, mut parts) = (F3::ZERO, 0.0, 0.0);
            around(at, width, height, step, |other, part, steps| {
                let there = &guides[other];
                if there.distance <= 0.0 {
                    return;
                }
                let turn = guide.normal.dot(there.normal).max(0.0);
                let turn = turn * turn;
                let turn = turn * turn;
                let turn = turn * turn;
                let turn = turn * turn;
                let depth = (guide.distance - there.distance).abs()
                    / (guide.slope * steps * 1.5 + 0.004 * guide.distance);
                let color = guide.color - there.color;
                let away = depth
                    + (bright - light[other].brightness()).abs() * edge
                    + 12.0 * color.dot(color);
                let weight = part * turn * turn * (-away).exp();
                sum += light[other] * weight;
                square += weight * weight * noise[other];
                parts += weight;
            });
            if parts <= 0.0 {
                return (light[at], noise[at]);
            }
            (sum * (1.0 / parts), square / (parts * parts))
        };
        let results = in_order(threads, light.len(), PART, |part| {
            part.map(blurred).collect()
        });
        for (at, (value, left)) in results.into_iter().enumerate() {
            light[at] = value;
            noise[at] = left;
        }
    }
    light
        .into_iter()
        .zip(&guides)
        .map(|(light, g)| light * (g.color + F3::ONE * 0.02))
        .collect()
}
