//! Surfaces that grow, weather or break: stone, wood, rust, leather and so on.

use super::Recipe;
use super::bake::{Sample, Surface};
use super::grain::{Grain, Rgb, blend, floor, mix, ramp, random, shade, split};
use std::f32::consts::{PI, TAU};

pub fn surface(r: &Recipe, grain: Grain) -> Option<Surface<'_>> {
    Some(match r.kind.as_str() {
        "noise" => noise(r, grain),
        "clouds" => clouds(r, grain),
        "marble" => marble(r, grain),
        "wood" => wood(r, grain),
        "concrete" => concrete(r, grain),
        "rust" => rust(r, grain),
        "leather" => leather(r, grain),
        "camouflage" => camouflage(r, grain),
        "cracks" => cracks(r, grain),
        _ => return None,
    })
}

/// Moves a place by noise, to bend what is there.
fn bender(r: &Recipe, grain: Grain, period: i32, slot: u32) -> impl Fn(f32, f32) -> (f32, f32) {
    let ways = [slot, slot + 1].map(|slot| grain.layers([period; 2], 3, 0.5, slot));
    let reach = 0.35 * r.warp / period as f32;
    move |u, v| {
        if reach == 0.0 {
            return (u, v);
        }
        (
            u + reach * ways[0].around(u, v),
            v + reach * ways[1].around(u, v),
        )
    }
}

/// Noise in the style of the recipe, from about −1 to 1. The formulas are on the page `noise-kinds`.
fn pattern(r: &Recipe, grain: Grain, n: i32) -> Box<dyn Fn(f32, f32) -> f32> {
    let smooth = |slot| grain.layers([n; 2], r.detail, r.gain, slot);
    // Each layer by itself, to fold it before they are added.
    let folded = |fold: fn(f32) -> f32| {
        let gain = r.gain;
        let octaves: Vec<_> = (0..r.detail)
            .take_while(|&k| k == 0 || (n << k) <= grain.size as i32 / 2)
            .map(|k| {
                (
                    gain.powi(k as i32),
                    grain.layers([n << k; 2], 1, 1.0, 3 + k),
                )
            })
            .collect();
        let whole: f32 = octaves.iter().map(|(part, _)| part).sum();
        Box::new(move |u: f32, v: f32| {
            let sum: f32 = octaves
                .iter()
                .map(|(part, layer)| part * fold(layer.around(u, v).abs().min(1.0)))
                .sum();
            2.0 * sum / whole - 1.0
        })
    };
    match r.style.as_str() {
        "ridged" => folded(|height| (1.0 - height) * (1.0 - height)),
        "billow" => folded(|height| 1.6 * height),
        "warped" => {
            let ways = [21, 22, 23, 24].map(|slot| grain.layers([n; 2], 3, 0.5, slot));
            let last = smooth(3);
            let reach = 0.55 / n as f32;
            Box::new(move |u, v| {
                let (a, b) = (ways[0].around(u, v), ways[1].around(u, v));
                let (x, y) = (u + reach * a, v + reach * b);
                let (a, b) = (ways[2].around(x, y), ways[3].around(x, y));
                last.around(u + reach * a, v + reach * b)
            })
        }
        "cells" => {
            let cells = grain.cells(n, 3);
            Box::new(move |u, v| 1.0 - 2.0 * cells.at(u, v).distance.min(1.0))
        }
        "cracks" => {
            let cells = grain.cells(n, 3);
            Box::new(move |u, v| 2.0 * ramp(0.0, 0.28, cells.at(u, v).border) - 1.0)
        }
        "sparse" => {
            // One small piece of a wave around each point, all in about the same direction.
            let seed = grain.seed_of(3);
            Box::new(move |u, v| {
                let ((i, x), (j, y)) = (split(u * n as f32), split(v * n as f32));
                let mut sum = 0.0;
                for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
                    let own = |slot: i32| {
                        let (column, row) = ((i + a).rem_euclid(n), (j + b).rem_euclid(n));
                        random(column, 8 * row + slot, seed)
                    };
                    for k in [0, 4] {
                        let (dx, dy) = (x - a as f32 - own(k), y - b as f32 - own(k + 1));
                        let near = (1.0 - dx * dx - dy * dy).max(0.0);
                        let angle = 0.6 + 0.9 * (own(k + 2) - 0.5);
                        let phase = 4.0 * TAU * (dx * angle.cos() + dy * angle.sin());
                        sum += near * near * (phase + TAU * own(k + 3)).cos();
                    }
                }
                0.8 * sum
            })
        }
        "curl" => {
            // Speed of the flow that goes around the hills. R. Bridson et al., 2007.
            let hills = grain.layers([n; 2], r.detail.min(4), r.gain, 3);
            let step = (0.03 / n as f32).max(grain.pixel());
            Box::new(move |u, v| {
                let slope =
                    |a: f32, b: f32| hills.around(u + a, v + b) - hills.around(u - a, v - b);
                let (x, y) = (slope(step, 0.0), slope(0.0, step));
                let speed = (x * x + y * y).sqrt() / (2.0 * step * n as f32);
                0.45 * speed - 1.0
            })
        }
        _ => {
            let layers = smooth(3);
            Box::new(move |u, v| layers.around(u, v))
        }
    }
}

fn noise(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [low, middle, high] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, n, 1);
    let pattern = pattern(r, grain, n);
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let value = (0.5 + r.contrast * pattern(x, y) * 0.6).clamp(0.0, 1.0);
        let color = if value < 0.5 {
            blend(low, middle, 2.0 * value)
        } else {
            blend(middle, high, 2.0 * value - 1.0)
        };
        Sample {
            height: 0.12 * value / n as f32,
            color,
            rough: 1.0 - value,
            ..Sample::default()
        }
    })
}

fn clouds(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [sky, dark, light] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, n, 1);
    let layers = grain.layers([n; 2], r.detail, r.gain, 3);
    // Light comes from the top left. Where the cloud gets thicker that way, it is in the shade.
    let step = 0.09 / n as f32;
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let thick = layers.at(x, y);
        let above = layers.at(x - step, y - step);
        let cover = ramp(
            0.5 - 0.02 / (0.1 + r.contrast),
            0.5 + 0.28 / (0.3 + r.contrast),
            thick,
        );
        let lit = ramp(0.16, -0.12, (above - thick) + 0.35 * (thick - 0.6));
        Sample {
            color: blend(sky, blend(dark, light, lit), cover),
            rough: cover,
            ..Sample::default()
        }
    })
}

fn marble(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [stone, veins, warm] = r.rgb();
    let n = r.count();
    let bend = grain.layers([n; 2], r.detail, 0.85 * r.gain, 1);
    let second = grain.layers([n + 1, n], r.detail, r.gain, 2);
    let patches = grain.layers([n; 2], 4, 0.5, 3);
    let clouds = grain.layers([n, n + 1], 5, 0.6, 4);
    // Thin where the wave crosses zero. The waves repeat, because they fit a whole number of times.
    let vein = |turns: f32, width: f32| {
        let wave = (PI * turns).sin().abs();
        width / (width + wave)
    };
    Box::new(move |u, v| {
        let twist = bend.around(u, v) * r.warp;
        let patch = patches.at(u, v);
        let across = n as f32 * (u + v);
        let thick = 0.018 + 0.12 * ramp(0.5, 0.95, patch);
        let main = vein(across + 1.5 * twist, thick) * ramp(0.25, 0.7, patch);
        let twist = second.around(u, v) * r.warp;
        let fine = vein(n as f32 * (2.0 * u - v) + 1.9 * twist, 0.022) * ramp(0.62, 0.35, patch);
        let cloud = ramp(0.45, 1.0, clouds.at(u, v) + 0.25 * main);
        let mut color = blend(stone, veins, (0.32 * cloud * r.contrast).min(1.0));
        color = blend(color, warm, (0.75 * fine * r.contrast).min(1.0));
        color = blend(color, veins, (0.95 * main * r.contrast).min(1.0));
        Sample {
            height: -0.002 * main,
            color,
            rough: main.max(0.6 * fine),
            ..Sample::default()
        }
    })
}

fn wood(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [light, dark] = r.rgb();
    let boards = r.style == "boards";
    let rows = if boards { r.count() } else { 1 };
    let n = r.count();
    let slow = grain.layers([2, if boards { 1 } else { 2 }], 2, 0.4, 1);
    let shake = grain.layers([5, 4 * n], 3, 0.5, 2);
    let fibers = grain.layers([6, 48 * n], r.detail, 0.75, 3);
    let pores = grain.layers([22, 64 * n], 1, 0.5, 4);
    let tone = grain.layers([2, 2 * n], 3, 0.5, 5);
    let rings = if boards { 7.0 } else { 9.0 + 2.0 * n as f32 };
    let gap = 0.0012_f32.max(0.6 * grain.pixel());
    Box::new(move |u, v| {
        let (row, across) = split(v * rows as f32);
        // One or two boards per row, with the ends at random places.
        let pick = |slot: i32| random(row, slot, grain.seed_of(9));
        let turned = u + pick(0);
        let cut = 0.35 + 0.3 * pick(1);
        let (_, along) = split(turned);
        let (part, end) = if !boards {
            (0, 1.0)
        } else if along < cut {
            (0, along.min(cut - along))
        } else {
            (1, (along - cut).min(1.0 - along))
        };
        let own = |slot: i32| random(row * 2 + part, slot, grain.seed_of(10));
        let border = if boards {
            end.min(across.min(1.0 - across) / rows as f32)
        } else {
            1.0
        };

        // Rings of the trunk, bent by noise that is long in the direction of the wood.
        // Whole pixels keep the fibers sharp.
        let whole = |t: f32| floor(t * grain.size as f32) as f32 * grain.pixel();
        let (du, dv) = if boards {
            (whole(own(1)), whole(own(2)))
        } else {
            (0.0, 0.0)
        };
        let (x, y) = (u + du, v + dv);
        let middle = if boards {
            1.3 * (across - own(3))
        } else {
            0.35 * (TAU * v).cos()
        };
        let bend = r.warp * (0.42 * slow.around(x, y) + 0.035 * shake.around(x, y));
        let (_, ring) = split(rings * (0.8 * middle.abs() + bend) + own(4));
        // Slow dark growth, then a sudden light start of the next year.
        let late = ramp(0.15, 0.92, ring) * ramp(1.0, 0.94, ring);
        let fiber = fibers.around(x, y);
        let pore = ramp(0.62, 0.85, pores.at(x, y)) * (0.35 + 0.65 * late);
        let age = tone.at(x, y);

        let board = if boards { own(5) } else { 0.5 };
        let depth = 0.18 + 0.4 * late + 0.16 * fiber + 0.3 * (board - 0.5) + 0.35 * (age - 0.5);
        let mut color = blend(
            light,
            dark,
            (0.45 + r.contrast * (depth - 0.45)).clamp(0.0, 1.15),
        );
        color = shade(
            color,
            (1.0 - 0.3 * pore * r.contrast) * mix(0.93, 1.07, own(6)),
        );
        let edge = ramp(0.0, 3.0 * gap, border - 0.5 * gap);
        color = shade(color, mix(0.28, 1.0, edge));
        Sample {
            height: 0.0022 * edge - 0.00035 * pore + 0.00012 * fiber - 0.00025 * late
                + 0.0006 * (board - 0.5),
            color,
            rough: 0.35 + 0.25 * late + 0.4 * pore + 0.5 * (1.0 - edge),
            ..Sample::default()
        }
    })
}

fn concrete(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [light, dark] = r.rgb();
    let n = r.count();
    let stains = grain.layers([n; 2], r.detail, r.gain, 1);
    let clouds = grain.layers([n, n + 1], 3, 0.5, 2);
    let sand = grain.layers([96; 2], 2, 0.8, 3);
    // Air bubbles, large and small.
    let sizes = [(13, 0.5, 5), (17, 0.35, 6), (41, 0.55, 7), (57, 0.4, 8)];
    let holes = sizes.map(|(period, share, slot)| {
        grain.dots(period, slot, share * r.wear, |t| 0.05 + 0.2 * t * t * t)
    });
    Box::new(move |u, v| {
        let stain = stains.around(u, v);
        let grit = sand.around(u, v);
        let hole = holes
            .iter()
            .fold(0.0, |most: f32, hole| most.max(hole(u, v)));
        let depth = 0.42 + r.contrast * (0.36 * stain + 0.22 * clouds.around(u, v) + 0.1 * grit);
        let color = blend(light, dark, depth.clamp(-0.15, 1.2));
        Sample {
            height: 0.0004 * grit - 0.0012 * stain - 0.006 * hole,
            color: shade(color, 1.0 - 0.45 * hole),
            rough: 0.45 + 0.4 * stain.abs() + 0.2 * grit + 0.4 * hole,
            ..Sample::default()
        }
    })
}

fn rust(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [metal, orange, old] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, n, 1);
    let spread = grain.layers([n; 2], r.detail, r.gain, 3);
    let runs = grain.layers([10 * n, n], 4, 0.6, 4);
    let grit = grain.layers([32; 2], 4, 0.8, 5);
    let tones = grain.layers([3 * n; 2], 5, 0.6, 6);
    let brush = grain.layers([3, 120], 2, 0.7, 7);
    let limit = mix(1.02, 0.08, r.wear);
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let value = 0.8 * spread.at(x, y) + 0.2 * runs.at(u, v) + 0.05 * grit.around(u, v);
        let rusty = ramp(limit - 0.02, limit + 0.035, value);
        // A brown stain runs ahead of the rust.
        let stain = ramp(limit - 0.17, limit, value) * (1.0 - rusty);
        let inner = ramp(limit + 0.02, limit + 0.28, value);
        let (fine, tone) = (grit.around(u, v), tones.around(x, y));
        let bare = shade(metal, 1.0 + 0.07 * brush.around(u, v) + 0.05 * tone);
        let depth = (0.75 * inner + 0.4 * tone + 0.22 * fine).clamp(0.0, 1.0);
        let rust = shade(blend(orange, old, depth), 1.0 + 0.16 * fine);
        Sample {
            height: rusty * (0.0016 + 0.0022 * inner + 0.0011 * fine + 0.001 * tone),
            color: blend(blend(bare, orange, 0.45 * stain), rust, rusty),
            rough: mix(
                0.12 + 0.35 * stain + 0.08 * tone.abs(),
                0.88 + 0.1 * fine,
                rusty,
            ),
            metal: 1.0 - rusty,
            ..Sample::default()
        }
    })
}

fn leather(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [skin, crease] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, (n / 3).max(1), 1);
    let fine = grain.layers([4 * n; 2], r.detail, 0.6, 3);
    let wide = grain.layers([3; 2], 4, 0.5, 4);
    let cells = grain.cells(n, 5);
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let cell = cells.at(x, y);
        let grit = fine.around(u, v);
        let fold = ramp(0.17 + 0.05 * grit, -0.03, cell.border);
        // A round pebble between the folds.
        let pebble = 1.0 - ramp(0.0, 0.75, cell.distance);
        let worn = wide.at(u, v);
        let depth = 0.6 * fold + 0.08 + 0.3 * (0.5 - worn) + 0.1 * grit - 0.1 * pebble;
        let color = blend(skin, crease, (depth * r.contrast).clamp(-0.12, 0.95));
        Sample {
            height: (0.08 * pebble - 0.04 * fold + 0.008 * grit) / n as f32,
            color: shade(color, 0.96 + 0.08 * cell.random(1)),
            rough: 0.35 + 0.5 * fold + 0.4 * (0.5 - worn) + 0.1 * grit,
            ..Sample::default()
        }
    })
}

fn camouflage(r: &Recipe, grain: Grain) -> Surface<'_> {
    let colors: [Rgb; 4] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, 2 * n, 1);
    let spots = [3, 4, 5].map(|slot| grain.layers([n; 2], r.detail, r.gain, slot));
    let threads = 128.min(grain.size as i32 / 4) as f32;
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let mut color = colors[0];
        for (spot, (paint, limit)) in spots.iter().zip([(1, 0.53), (2, 0.6), (3, 0.66)]) {
            let width = 1.2 * n as f32 * grain.pixel();
            color = blend(
                color,
                colors[paint],
                ramp(limit - width, limit + width, spot.at(x, y)),
            );
        }
        let weave = (TAU * threads * u).sin() * (TAU * threads * v).sin();
        Sample {
            height: 0.0006 * weave,
            color: shade(color, 1.0 + 0.05 * weave),
            rough: 0.6 - 0.3 * weave,
            ..Sample::default()
        }
    })
}

fn cracks(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [ground, other, gap] = r.rgb();
    let n = r.count();
    let bend = bender(r, grain, 2 * n, 1);
    let widths = grain.layers([2 * n; 2], 3, 0.5, 3);
    let dust = grain.layers([2 * n; 2], r.detail + 1, r.gain, 4);
    let grit = grain.layers([64; 2], 3, 0.8, 5);
    let pixel = n as f32 * grain.pixel();
    let width = 0.01 + 0.13 * r.wear;
    let (plates, pieces) = (grain.cells(n, 6), grain.cells(3 * n, 7));
    Box::new(move |u, v| {
        let (x, y) = bend(u, v);
        let plate = plates.at(x, y);
        let uneven = 0.45 + 1.1 * widths.at(u, v);
        let crack = |border: f32, width: f32| ramp(width + pixel, 0.35 * width, border);
        let main = crack(plate.border, 0.5 * width * uneven);
        // Finer cracks in some of the plates, which end before they reach the border.
        let split = ramp(0.45, 0.6, plate.random(1)) * ramp(0.7, 0.4, widths.at(v, u));
        let fine = if split > 0.0 {
            0.7 * split * crack(pieces.at(x, y).border / 3.0, 0.16 * width * uneven)
        } else {
            0.0
        };
        let open = main.max(fine);
        if r.transparent {
            let dark = shade(gap, 0.9 + 0.2 * dust.at(u, v));
            let height = -0.05 * open * width.min(0.1);
            return Sample {
                height,
                color: dark,
                alpha: open,
                rough: 1.0,
                ..Sample::default()
            };
        }
        let (stain, grain) = (dust.around(u, v), grit.around(u, v));
        let tone = 0.5 * plate.random(2) + 0.35 * stain + 0.08 * grain;
        let color = blend(
            ground,
            other,
            (0.4 + r.contrast * (tone - 0.1)).clamp(0.0, 1.2),
        );
        let curl = ramp(0.35, 0.05, plate.border) * (1.0 - main);
        Sample {
            height: (0.045 * curl - 0.16 * main - 0.05 * fine
                + 0.03 * (plate.random(3) - 0.5)
                + 0.008 * grain
                + 0.015 * stain)
                / n as f32,
            color: blend(shade(color, 1.0 + 0.07 * curl), gap, 0.95 * open),
            rough: 0.5 + 0.3 * stain + 0.4 * open,
            ..Sample::default()
        }
    })
}
