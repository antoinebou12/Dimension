//! Signs, digits and dirt with a transparent background, for decals.

use super::Recipe;
use super::bake::{Sample, Surface};
use super::grain::{Grain, Rgb, blend, mix, ramp, shade, split};
use std::f32::consts::TAU;

/// Thickness of the paint.
const PAINT: f32 = 0.0012;

pub fn surface(r: &Recipe, grain: Grain) -> Surface<'_> {
    match r.kind.as_str() {
        "hazard-stripes" => stripes(r, grain),
        "warning" => warning(r, grain),
        "arrow" => arrow(r, grain),
        "number" => number(r, grain),
        "logo" => logo(r, grain),
        _ => grunge(r, grain),
    }
}

/// How much paint is left at a place, and how dirty it is.
fn weather(r: &Recipe, grain: Grain) -> impl Fn(f32, f32) -> (f32, f32) {
    let wear = r.wear;
    let chips = grain.layers([7; 2], 7, 0.72, 1);
    let dirt = grain.layers([3; 2], 6, 0.6, 2);
    let limit = 0.16 + 0.44 * wear;
    move |u, v| {
        if wear == 0.0 {
            return (1.0, 0.0);
        }
        let left = ramp(limit - 0.015, limit + 0.03, chips.at(u, v));
        (left, wear * ramp(0.35, 0.85, dirt.at(u, v)))
    }
}

/// A painted shape with a color, from how much of it covers a pixel.
fn painted(color: Rgb, cover: f32, (left, dirt): (f32, f32)) -> Sample {
    let alpha = cover * left;
    Sample {
        height: PAINT * alpha,
        color: shade(color, 1.0 - 0.35 * dirt),
        alpha,
        rough: 0.15 + 0.85 * dirt,
        metal: 1.0,
    }
}

fn stripes(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [stripe, gap] = r.rgb();
    let n = r.count() as f32;
    let weather = weather(r, grain);
    let pixel = 1.4 * n * grain.pixel();
    Box::new(move |u, v| {
        let (_, t) = split(n * (u + v));
        let edge = ((t - 0.5).abs() - 0.25) / pixel;
        let color = blend(stripe, gap, (0.5 + edge).clamp(0.0, 1.0));
        painted(color, 1.0, weather(u, v))
    })
}

/// Distance to the border of a triangle with equal sides around zero, pointing up. `reach` is the
/// distance from the middle to a side.
fn triangle(x: f32, y: f32, reach: f32) -> f32 {
    const SLOPE: f32 = 0.866_025_4;
    let sides = [y - reach, SLOPE * x.abs() - 0.5 * y - reach];
    // Beyond a corner, the corner itself is closest.
    let corner = |cx: f32, cy: f32| (x.abs() - cx).hypot(y - cy);
    let [low, side] = sides;
    if low <= 0.0 && side <= 0.0 {
        return low.max(side);
    }
    let half = 2.0 * SLOPE * reach;
    let along = 0.5 * x.abs() + SLOPE * y;
    if low > 0.0 && x.abs() <= half {
        low
    } else if y >= reach || along > 2.0 * SLOPE * reach {
        corner(half, reach)
    } else if along < -SLOPE * 2.0 * reach {
        corner(0.0, -2.0 * reach)
    } else {
        side
    }
}

fn segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (px, py) = (p[0] - a[0], p[1] - a[1]);
    let square = dx * dx + dy * dy;
    let t = if square > 0.0 {
        ((px * dx + py * dy) / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (px - t * dx, py - t * dy);
    (x * x + y * y).sqrt()
}

fn warning(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [sign, symbol] = r.rgb();
    let weather = weather(r, grain);
    Box::new(move |u, v| {
        let (x, y) = (u - 0.5, v - 0.59);
        let outer = triangle(x, y, 0.2) - 0.07;
        let rim = outer + 0.012;
        let inner = triangle(x, y, 0.2) - 0.02;
        // The exclamation mark is thinner at its lower end.
        let t = ((v - 0.4) / 0.23).clamp(0.0, 1.0);
        let stroke = segment([u, v], [0.5, 0.41], [0.5, 0.6]) - mix(0.036, 0.019, t);
        let dot = (x * x + (v - 0.692).powi(2)).sqrt() - 0.031;
        let black = grain.inside(rim).min(1.0 - grain.inside(inner));
        let black = black.max(grain.inside(stroke.min(dot)));
        painted(
            blend(sign, symbol, black),
            grain.inside(outer),
            weather(u, v),
        )
    })
}

fn arrow(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [paint] = r.rgb();
    let weather = weather(r, grain);
    let turn = r.style == "turn";
    let boxed = |x: f32, y: f32, half: [f32; 2]| {
        let (dx, dy) = (x.abs() - half[0], y.abs() - half[1]);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
    };
    // The distance to a head at `tip` that points to the right.
    let head = |u: f32, v: f32, tip: [f32; 2]| {
        let (x, y) = (u - tip[0], (v - tip[1]).abs());
        // The sides fall by 1 for 1.05 to the left.
        (0.724 * y + 0.69 * x).max(-0.26 - x)
    };
    Box::new(move |u, v| {
        let distance = if turn {
            // Up from the bottom, a quarter circle, and out to the right.
            let (cx, cy) = (u - 0.53, v - 0.53);
            let ring = if cx < 0.0 && cy < 0.0 {
                (cx.hypot(cy) - 0.23).abs() - 0.075
            } else {
                1.0
            };
            let up = boxed(u - 0.3, v - 0.72, [0.075, 0.19]);
            let out = boxed(u - 0.6, v - 0.3, [0.07, 0.075]);
            ring.min(up).min(out).min(head(u, v, [0.92, 0.3]))
        } else {
            boxed(u - 0.37, v - 0.5, [0.3, 0.095]).min(head(u, v, [0.93, 0.5]))
        };
        painted(paint, grain.inside(distance), weather(u, v))
    })
}

/// The strokes of a digit in a box from (−½, −1) to (½, 1), as corners of lines.
fn digit(digit: u32) -> Vec<Vec<[f32; 2]>> {
    // Part of an ellipse. An angle of 0 is on the right, and a quarter is at the bottom.
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32| -> Vec<[f32; 2]> {
        let point = |i: i32| {
            let angle = TAU * mix(from, to, i as f32 / 14.0);
            [cx + rx * angle.cos(), cy + ry * angle.sin()]
        };
        (0..=14).map(point).collect()
    };
    match digit {
        0 => vec![
            arc(0.0, 0.0, 0.5, 1.0, 0.0, 0.5),
            arc(0.0, 0.0, 0.5, 1.0, 0.5, 1.0),
        ],
        1 => vec![vec![[-0.32, -0.62], [0.1, -1.0], [0.1, 1.0]]],
        2 => {
            let mut top = arc(0.0, -0.5, 0.5, 0.5, 0.5, 1.09);
            top.extend([[-0.5, 1.0], [0.52, 1.0]]);
            vec![top]
        }
        3 => vec![
            arc(-0.04, -0.52, 0.5, 0.48, 0.56, 1.25),
            arc(-0.04, 0.48, 0.54, 0.52, 0.75, 1.44),
        ],
        4 => vec![vec![[0.24, 1.0], [0.24, -1.0], [-0.54, 0.42], [0.56, 0.42]]],
        5 => {
            let mut all = vec![[0.44, -1.0], [-0.38, -1.0], [-0.44, -0.12]];
            all.extend(arc(-0.02, 0.36, 0.52, 0.64, 0.64, 1.4));
            vec![all]
        }
        6 => vec![
            arc(0.0, 0.42, 0.5, 0.58, 0.0, 1.0),
            vec![[0.3, -1.0], [-0.06, -0.62], [-0.36, -0.1], [-0.5, 0.42]],
        ],
        7 => vec![vec![[-0.5, -1.0], [0.5, -1.0], [-0.14, 1.0]]],
        8 => vec![
            arc(0.0, -0.53, 0.42, 0.47, 0.0, 1.0),
            arc(0.0, 0.47, 0.5, 0.53, 0.0, 1.0),
        ],
        _ => vec![
            arc(0.0, -0.42, 0.5, 0.58, 0.0, 1.0),
            vec![[-0.3, 1.0], [0.06, 0.62], [0.36, 0.1], [0.5, -0.42]],
        ],
    }
}

fn number(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [ink, disc] = r.rgb();
    let on_disc = r.style == "disc";
    let weather = weather(r, grain);
    let two = r.number > 9;
    let tall = if on_disc { 0.25 } else { 0.36 };
    let wide = if two { 0.82 * tall } else { tall };
    let mut lines = Vec::new();
    let mut add = |value: u32, middle: f32| {
        for stroke in digit(value) {
            let place = |[x, y]: [f32; 2]| [middle + 1.1 * wide * x, 0.5 + tall * y];
            lines.extend(
                stroke
                    .windows(2)
                    .map(|pair| [place(pair[0]), place(pair[1])]),
            );
        }
    };
    if two {
        add(r.number / 10, 0.5 - 0.8 * wide);
        add(r.number % 10, 0.5 + 0.8 * wide);
    } else {
        add(r.number, 0.5);
    }
    let thick = 0.2 * tall;
    let outside = move |u: f32, v: f32| {
        let half = if two { 1.5 * wide } else { 0.7 * wide };
        (u - 0.5).abs() > half + thick || (v - 0.5).abs() > tall + thick
    };
    Box::new(move |u, v| {
        let digits = if outside(u, v) {
            0.0
        } else {
            let away = lines.iter().map(|&[a, b]| segment([u, v], a, b));
            grain.inside(away.fold(f32::INFINITY, f32::min) - thick)
        };
        if !on_disc {
            return painted(ink, digits, weather(u, v));
        }
        let radius = (u - 0.5).hypot(v - 0.5);
        let ring = grain.inside((radius - 0.445).abs() - 0.012);
        painted(
            blend(disc, ink, digits.max(ring)),
            grain.inside(radius - 0.485),
            weather(u, v),
        )
    })
}

/// A cube of three faces, with a smaller one inside, as on the pages of Dimension.
fn logo(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [top, left, right] = r.rgb();
    let weather = weather(r, grain);
    const WHITE: Rgb = [255.0; 3];
    let inner = [
        blend(top, WHITE, 0.76),
        shade(left, 0.6),
        shade(right, 0.75),
    ];
    Box::new(move |u, v| {
        // Distances from the middle along the three directions of the edges, in units of an edge.
        let (x, y) = ((u - 0.5) / 0.42, (v - 0.5) / 0.4725);
        let side = x.abs();
        // The outline is a hexagon with corners at the top, at the bottom and on both sides.
        let reach = (0.5 * side + y.abs()).max(side);
        let pixel = 2.4 * grain.pixel();
        let cover = ((1.0 - reach) / pixel + 0.5).clamp(0.0, 1.0);
        let faces = |[top, left, right]: [Rgb; 3]| {
            let share = |d: f32| (0.5 + d / pixel).clamp(0.0, 1.0);
            // The three edges meet in the middle.
            let lower = share(y + 0.5 * x.abs());
            blend(top, blend(left, right, share(x)), lower)
        };
        let small = reach * 2.0;
        let shown = ((1.0 - small) / (2.0 * pixel) + 0.5).clamp(0.0, 1.0);
        painted(
            blend(faces([top, left, right]), faces(inner), shown),
            cover,
            weather(u, v),
        )
    })
}

fn grunge(r: &Recipe, grain: Grain) -> Surface<'_> {
    let [dirt, dust] = r.rgb();
    let n = r.count();
    let bends = [1, 2].map(|salt| grain.layers([n; 2], 3, 0.5, salt));
    let spread = grain.layers([n; 2], r.detail, r.gain, 3);
    let grit = grain.layers([48; 2], 3, 0.8, 4);
    let reach = 0.3 * r.warp / n as f32;
    let limit = mix(0.85, 0.05, r.wear);
    let drops = [(11, 5), (23, 6), (37, 7)]
        .map(|(period, salt)| grain.dots(period, salt, 0.7 * r.wear, |t| 0.03 + 0.2 * t.powi(5)));
    Box::new(move |u, v| {
        let (x, y) = (
            u + reach * bends[0].around(u, v),
            v + reach * bends[1].around(u, v),
        );
        // Nothing is left at the border of the picture, or the decal would show its shape.
        let radius = 2.0 * (u - 0.5).hypot(v - 0.5);
        let fade = ramp(0.98, 0.35, radius);
        let fine = grit.around(u, v);
        let value = spread.at(x, y) + 0.05 * fine + 0.45 * (fade - 1.0);
        let film = ramp(limit - 0.16, limit + 0.25, value);
        let drop = drops
            .iter()
            .fold(0.0, |most: f32, drop| most.max(drop(u, v)));
        let spatter = drop * ramp(0.05, 0.4, fade);
        let alpha = (film * (0.8 + 0.25 * fine)).max(0.85 * spatter * r.wear.sqrt())
            * ramp(0.0, 0.15, fade);
        Sample {
            height: 0.0012 * film * (1.0 + fine),
            color: blend(
                dust,
                dirt,
                (0.25 + 0.8 * film + 0.2 * fine)
                    .max(spatter)
                    .clamp(0.0, 1.0),
            ),
            alpha: alpha.clamp(0.0, 1.0),
            rough: 0.7 + 0.3 * fine,
            ..Sample::default()
        }
    })
}
