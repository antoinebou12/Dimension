//! Surfaces that people make: bricks, tiles, cloth, metal and paint.

use super::Recipe;
use super::bake::{Sample, Surface};
use super::grain::{Grain, blend, floor, mix, ramp, random, shade, split};
use std::f32::consts::{PI, TAU};

pub fn surface(r: &Recipe, grain: Grain) -> Option<Surface<'_>> {
    Some(match r.kind.as_str() {
        "checker" => checker(r, grain),
        "brick" => brick(r, grain),
        "tiles" => tiles(r, grain),
        "brushed-metal" => brushed_metal(r, grain),
        "fabric" => fabric(r, grain),
        "hexagons" => hexagons(r, grain),
        "scratches" => scratches(r, grain),
        _ => return None,
    })
}

/// The next even number, because every second one is different.
fn even(n: i32) -> i32 {
    n + n % 2
}

/// Signed distance to a box around zero with round corners.
fn round_box(x: f32, y: f32, half: [f32; 2], radius: f32) -> f32 {
    let (dx, dy) = (x.abs() - half[0] + radius, y.abs() - half[1] + radius);
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    outside + dx.max(dy).min(0.0) - radius
}

fn checker(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [light, dark] = r.rgb();
    let n = even(r.count());
    let cloud = grain.layers([4; 2], 6, 0.6, 1);
    Box::new(move |u, v| {
        let ((i, x), (j, y)) = (split(u * n as f32), split(v * n as f32));
        let own = random(i, j, grain.seed) - 0.5;
        let stain = cloud.around(u, v);
        let border = x.min(1.0 - x).min(y.min(1.0 - y)) / n as f32;
        let groove = ramp(0.0025, 0.0005, border);
        let color = if (i + j) % 2 == 0 { light } else { dark };
        let tone = 1.0 + r.contrast * (0.1 * own + 0.06 * stain) - 0.12 * groove;
        Sample {
            height: -0.0012 * groove,
            color: shade(color, tone),
            rough: 0.5 + 0.5 * stain + own,
            ..Sample::default()
        }
    })
}

fn brick(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [clay, burnt, mortar] = r.rgb();
    let n = r.count();
    let rows = even(3 * n);
    let shift = if r.style == "running" { 0.5 } else { 0.0 };
    let edges = [1, 2].map(|slot| grain.layers([6 * n; 2], 4, 0.6, slot));
    let dirt = grain.layers([2 * n; 2], r.detail + 1, r.gain, 3);
    let sand = grain.layers([80; 2], 2, 0.8, 4);
    let pits = grain.layers([20 * n; 2], 2, 0.6, 5);
    let (length, tall) = (1.0 / n as f32, 1.0 / rows as f32);
    let joint = 0.13 * tall;
    Box::new(move |u, v| {
        let wobble = 0.05 * tall * r.warp;
        let (x, y) = (
            u + wobble * edges[0].around(u, v),
            v + wobble * edges[1].around(u, v),
        );
        let (row, up) = split(y * rows as f32);
        let (column, along) = split(x * n as f32 + shift * (row & 1) as f32);
        let own = |slot: i32| {
            random(
                column.rem_euclid(n) + n * row.rem_euclid(rows),
                slot,
                grain.seed,
            )
        };
        let half = [0.5 * (length - joint), 0.5 * (tall - joint)];
        let (dx, dy) = ((along - 0.5) * length, (up - 0.5) * tall);
        let distance = round_box(dx, dy, half, 0.1 * tall);
        let solid = ramp(0.35 * joint, -0.35 * joint, distance);

        let (stain, grit) = (dirt.around(u, v), sand.around(u, v));
        let pit = ramp(0.76, 0.95, pits.at(u, v));
        // A few bricks were closer to the fire.
        let fired = if own(1) > 0.85 { 0.75 } else { 0.35 * own(2) };
        let tone = fired + 0.3 * stain + 0.08 * grit;
        let mut color = blend(
            clay,
            burnt,
            (0.2 + r.contrast * (tone - 0.1)).clamp(0.0, 1.1),
        );
        color = shade(color, (1.0 - 0.3 * pit) * mix(0.9, 1.12, own(3)));
        color = blend(color, mortar, 0.16 * ramp(0.55, 0.9, dirt.at(v, u)));
        let filling = shade(mortar, 0.86 + 0.12 * stain + 0.1 * grit);
        let tilt = (own(4) - 0.5) * dx / length + (own(5) - 0.5) * dy / tall;
        Sample {
            height: tall
                * (solid * (0.14 + 0.05 * tilt + 0.02 * stain - 0.05 * pit + 0.012 * grit)
                    + (1.0 - solid) * 0.03 * grit),
            color: blend(filling, color, solid),
            rough: mix(1.0, 0.35 + 0.35 * stain + 0.3 * pit, solid),
            ..Sample::default()
        }
    })
}

fn tiles(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [first, second, grout] = r.rgb();
    let style = r.style.as_str();
    let n = if style == "plain" {
        r.count()
    } else {
        even(r.count())
    };
    let (rows, shift) = if style == "running" {
        (2 * n, 0.5)
    } else {
        (n, 0.0)
    };
    let waves = grain.layers([2 * n; 2], 3, 0.5, 1);
    let sand = grain.layers([90; 2], 2, 0.8, 2);
    let stains = grain.layers([3; 2], 5, 0.6, 3);
    let (wide, tall) = (1.0 / n as f32, 1.0 / rows as f32);
    let joint = 0.05 * tall;
    Box::new(move |u, v| {
        let (row, up) = split(v * rows as f32);
        let (column, along) = split(u * n as f32 + shift * (row & 1) as f32);
        let own = |slot: i32| random(column.rem_euclid(n), row * 8 + slot, grain.seed);
        let (dx, dy) = ((along - 0.5) * wide, (up - 0.5) * tall);
        let half = [0.5 * (wide - joint), 0.5 * (tall - joint)];
        let distance = round_box(dx, dy, half, 0.05 * tall);
        let solid = grain.inside(distance);
        let rim = ramp(-1.3 * joint, 0.0, distance);

        let other = match style {
            "checker" => f32::from((column + row) & 1 == 1),
            "running" => 0.0,
            _ => f32::from(own(1) > 0.8),
        };
        let wave = waves.around(u, v);
        let tone = 1.0 + r.contrast * (0.16 * (own(2) - 0.5) + 0.05 * wave) - 0.12 * rim;
        let glaze = shade(blend(first, second, other), tone);
        let (grit, stain) = (sand.around(u, v), stains.around(u, v));
        let filling = shade(grout, 0.92 + 0.1 * grit + 0.12 * stain);
        let tilt = (own(3) - 0.5) * dx + (own(4) - 0.5) * dy;
        let pillow = 1.0 - rim * rim;
        Sample {
            height: solid * (tall * (0.035 * pillow + 0.02 * r.warp * wave) + 0.03 * r.warp * tilt)
                + (1.0 - solid) * tall * (0.006 * grit - 0.01),
            color: blend(filling, glaze, solid),
            rough: mix(1.0, 0.04 + 0.05 * stain.abs(), solid),
            ..Sample::default()
        }
    })
}

fn brushed_metal(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [metal] = r.rgb();
    let n = r.count();
    let fine = (grain.size as i32 / 4).min(256);
    let lines = grain.layers([n, fine], 1, 1.0, 1);
    let long = grain.layers([n, fine / 2], 2, 0.8, 2);
    let wide = grain.layers([n, 16], r.detail.min(4), 0.7, 3);
    let clouds = grain.layers([2; 2], 4, 0.5, 4);
    Box::new(move |u, v| {
        let line = 0.5 * lines.around(u, v) + 0.45 * long.around(u, v) + 0.3 * wide.around(u, v);
        let cloud = clouds.around(u, v);
        Sample {
            height: 0.0004 * line,
            color: shade(metal, 1.0 + r.contrast * (0.1 * line + 0.03 * cloud)),
            rough: 0.5 + r.contrast * (0.45 * line + 0.2 * cloud),
            ..Sample::default()
        }
    })
}

fn fabric(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [warp, weft] = r.rgb();
    let style = r.style.as_str();
    // The weave repeats after so many threads.
    let repeat = match style {
        "twill" => 4,
        "satin" => 5,
        _ => 2,
    };
    let n = (r.count() + repeat - 1) / repeat * repeat;
    let fuzz = grain.layers([2 * n; 2], 3, 0.8, 1);
    let folds = grain.layers([3; 2], 4, 0.5, 2);
    let above = move |i: i32, j: i32| match style {
        "twill" => (i + j).rem_euclid(4) < 2,
        "satin" => (i + 2 * j).rem_euclid(5) != 0,
        _ => (i + j).rem_euclid(2) == 0,
    };
    Box::new(move |u, v| {
        let ((i, x), (j, y)) = (split(u * n as f32), split(v * n as f32));
        let lengthwise = above(i, j);
        // Along and across the thread on top, and whether it goes under the next ones.
        let (along, across, before, after) = if lengthwise {
            (y, x, above(i, j - 1), above(i, j + 1))
        } else {
            (x, y, !above(i - 1, j), !above(i + 1, j))
        };
        let dive = |goes_on: bool, to_end: f32| {
            if goes_on {
                1.0
            } else {
                ramp(-0.25, 0.5, to_end)
            }
        };
        let arch = dive(before, along) * dive(after, 1.0 - along);
        let side = 2.0 * across - 1.0;
        let round = (1.0 - 0.92 * side * side).max(0.0).sqrt();
        let height = round * (0.35 + 0.65 * arch);
        // Fibers wind around the thread.
        let fiber = (TAU * (3.0 * along + 1.4 * side)).sin();
        let thread = if lengthwise {
            random(i, 0, grain.seed)
        } else {
            random(j, 1, grain.seed)
        };
        let (hair, fold) = (fuzz.around(u, v), folds.around(u, v));
        let light = mix(0.3, 1.0, ramp(0.0, 0.85, height));
        let tone = 1.0 + 0.16 * (thread - 0.5) + 0.07 * fiber + 0.08 * hair + 0.04 * fold;
        let color = shade(
            if lengthwise { warp } else { weft },
            mix(1.0, light, r.contrast.min(1.0)) * tone,
        );
        Sample {
            height: (0.3 * height + 0.02 * fiber + 0.02 * hair) / n as f32,
            color,
            rough: 0.75 - 0.35 * height + 0.15 * hair,
            ..Sample::default()
        }
    })
}

fn hexagons(r: &Recipe, grain: Grain) -> Surface<'_> {
    const TALL: f32 = 0.866_025_4;
    let [plate, other, gap] = r.rgb();
    let n = r.count();
    // Rows of hexagons are closer together than columns. A small stretch makes them fit.
    let rows = even((n as f32 / TALL).round().max(1.0) as i32);
    let dirt = grain.layers([4; 2], 6, 0.6, 1);
    let grit = grain.layers([48; 2], 3, 0.7, 2);
    Box::new(move |u, v| {
        let (x, y) = (u * n as f32, v * rows as f32);
        // The closest of the centers in the rows above and below.
        let center = |row: i32| {
            let shift = 0.5 * (row & 1) as f32;
            let column = floor(x - shift + 0.5);
            let (dx, dy) = (x - shift - column as f32, (y - row as f32) * TALL);
            (dx * dx + dy * dy, dx, dy, column, row)
        };
        let row = floor(y);
        let (a, b) = (center(row), center(row + 1));
        let (_, dx, dy, column, row) = if a.0 < b.0 { a } else { b };
        let to_side = dx.abs().max(0.5 * dx.abs() + TALL * dy.abs());
        let border = 0.5 - to_side;
        let own = |slot: i32| {
            random(
                column.rem_euclid(n),
                row.rem_euclid(rows) * 8 + slot,
                grain.seed,
            )
        };

        let pixel = n as f32 * grain.pixel();
        let solid = ramp(0.025 - pixel, 0.025 + pixel, border);
        let bevel = ramp(0.02, 0.11, border);
        let (stain, fine) = (dirt.around(u, v), grit.around(u, v));
        let bright = own(1) > 0.86;
        let tone = 1.0 + r.contrast * (0.35 * (own(2) - 0.5) + 0.1 * stain) + 0.12 * (1.0 - bevel);
        let color = shade(if bright { other } else { plate }, tone);
        Sample {
            height: (0.07 * bevel + 0.03 * (own(3) - 0.5) * solid + 0.0015 * fine) / n as f32,
            color: blend(gap, color, solid),
            rough: mix(1.0, 0.18 + 0.35 * stain + 0.08 * fine, solid),
            metal: solid,
            ..Sample::default()
        }
    })
}

/// Depth of all scratches at each pixel, from 0 to 1.
fn draw_scratches(r: &Recipe, grain: Grain) -> Vec<f32> {
    let size = grain.size as i32;
    let mut depths = vec![0.0_f32; (size * size) as usize];
    let count = (12.0 + 420.0 * r.wear) as i32;
    let thin = size as f32 / 512.0;
    for i in 0..count {
        let own = |slot: i32| random(i, slot, grain.seed_of(1));
        let turn = if r.style == "one-way" {
            0.25 + 0.16 * (own(2) - 0.5)
        } else {
            PI * own(2)
        };
        let length = (0.25 + 2.2 * own(3).powi(2)) * size as f32 / r.scale;
        let bow = 0.8 * (own(4) - 0.5) / length;
        let depth = 0.12 + 0.88 * own(5).powi(4);
        let radius = (0.45 + 1.1 * depth * own(6)) * thin.max(0.6);
        let mut place = [own(0), own(1)].map(|p| p * size as f32);
        for step in 0..length as i32 {
            let along = step as f32 / length;
            let way = turn + bow * step as f32;
            place = [place[0] + way.cos(), place[1] + way.sin()];
            // Strongest in the middle, and it jumps now and then.
            let press = (4.0 * along * (1.0 - along)).sqrt()
                * ramp(0.06, 0.16, random(step / 5, i, grain.seed));
            let reach = radius.ceil() as i32;
            let (cx, cy) = (floor(place[0]), floor(place[1]));
            for y in cy - reach..=cy + reach {
                for x in cx - reach..=cx + reach {
                    let (dx, dy) = (x as f32 + 0.5 - place[0], y as f32 + 0.5 - place[1]);
                    let away = (dx * dx + dy * dy).sqrt();
                    let value = depth * press * (radius + 0.5 - away).clamp(0.0, 1.0);
                    let at = &mut depths[(y.rem_euclid(size) * size + x.rem_euclid(size)) as usize];
                    *at = at.max(value);
                }
            }
        }
    }
    depths
}

fn scratches(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [paint, bare] = r.rgb();
    let depths = draw_scratches(r, grain);
    let haze = grain.layers([3; 2], 6, 0.6, 2);
    Box::new(move |u, v| {
        let [x, y] = [u, v].map(|p| (p * grain.size as f32) as usize);
        let depth = depths[y * grain.size as usize + x];
        let cloud = haze.around(u, v);
        let shown = (ramp(0.0, 0.55, depth) * r.contrast).min(1.0);
        let height = -0.0016 * depth;
        if r.transparent {
            return Sample {
                height,
                color: bare,
                alpha: shown,
                rough: 0.8,
                ..Sample::default()
            };
        }
        Sample {
            height,
            color: blend(shade(paint, 1.0 + 0.05 * cloud), bare, 0.9 * shown),
            rough: 0.2 + 0.25 * cloud + 0.7 * ramp(0.0, 0.3, depth),
            ..Sample::default()
        }
    })
}
