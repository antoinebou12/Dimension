//! Pictures with smooth shades, which show bands if there are only a few colors.

use super::{Color, from_screen};

/// What a picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// A shiny ball, and a ramp from black to white.
    Ball,
    /// A tilted ring.
    Ring,
    /// An evening sky above water.
    Sunset,
}

/// Draws a scene.
///
/// One unit of a scene has as many pixels across as down, so round things stay round in a picture
/// of any shape. The edges of objects are blended with what is behind them.
#[must_use]
pub fn draw(scene: Scene, width: usize, height: usize) -> Vec<Color> {
    let size = [width as f32, height as f32];
    let paint = match scene {
        Scene::Ball => ball,
        Scene::Ring => ring,
        Scene::Sunset => sunset,
    };
    let pixel = |i: usize| paint([(i % width) as f32 + 0.5, (i / width) as f32 + 0.5], size);
    (0..width * height)
        .map(|i| pixel(i).map(from_screen))
        .collect()
}

/// A color between two others: `a` for 0 and `b` for 1.
fn blend(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The radius of the ball, if the shorter side of the picture has the length 2.2.
const BALL: f32 = 0.56;

/// A shiny ball in front of a smooth background, and a ramp from black to white below.
fn ball([x, y]: [f32; 2], [w, h]: [f32; 2]) -> Color {
    let (u, v) = (x / w, y / h);
    if v > 0.80 {
        return [u; 3];
    }
    let bg = 0.08 + 0.36 * u + 0.16 * (1.0 - v);
    let bg = [bg * 0.55, bg * 0.85, bg * 1.15];
    // The same factor for both directions, or the ball would be an ellipse.
    let unit = 2.2 / w.min(h);
    let (px, py) = ((x - 0.5 * w) * unit, (0.40 * h - y) * unit);
    let distance = px.hypot(py);
    // The part of the pixel that the ball covers. The edge goes through the outermost pixels.
    let covered = ((BALL - distance) / unit + 0.5).clamp(0.0, 1.0);
    if covered == 0.0 {
        return bg;
    }
    // The pixels at the edge get the light of the edge itself.
    let inward = (BALL / distance.max(1e-6)).min(1.0) / BALL;
    let (nx, ny) = (px * inward, py * inward);
    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
    let light = [0.48_f32, 0.56, 0.67];
    let ndotl = (nx * light[0] + ny * light[1] + nz * light[2]).max(0.0);
    let half = [light[0], light[1], light[2] + 1.0];
    let length = (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt();
    let shine = ((nx * half[0] + ny * half[1] + nz * half[2]) / length)
        .max(0.0)
        .powf(28.0);
    let shade = 0.08 + 0.78 * ndotl + 0.38 * shine;
    let ball = [shade * 1.05, shade * 0.62, shade * 0.4].map(|c| c.min(1.0));
    blend(bg, ball, covered)
}

/// A tilted ring. Four rays per pixel blend its edges.
fn ring([x, y]: [f32; 2], [w, h]: [f32; 2]) -> Color {
    let bg = 0.12 + 0.52 * (1.0 - y / h);
    let bg = [bg * 0.85, bg * 0.92, bg * 1.05];
    let unit = 2.1 / w.min(h);
    let mut sum = [0.0; 3];
    for (dx, dy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
        let (px, py) = ((x + dx - 0.5 * w) * unit, (0.5 * h - y - dy) * unit);
        let color = ring_ray(px, py).unwrap_or(bg);
        sum = std::array::from_fn(|i| sum[i] + 0.25 * color[i]);
    }
    sum
}

/// The distance from a point to the surface of the ring.
fn ring_distance(p: [f32; 3]) -> f32 {
    let (sin, cos) = 0.45_f32.sin_cos();
    let y = p[1] * cos - p[2] * sin;
    let z = p[1] * sin + p[2] * cos;
    ((p[0].hypot(z) - 0.62).powi(2) + y * y).sqrt() - 0.27
}

/// The light of the ring along one ray, or nothing if the ray misses it.
fn ring_ray(px: f32, py: f32) -> Option<Color> {
    let length = (px * px + (py - 0.16).powi(2) + 2.6 * 2.6).sqrt();
    let ray = [px / length, (py - 0.16) / length, -2.6 / length];
    let mut way = 0.0;
    for _ in 0..38 {
        let p = [ray[0] * way, 0.45 + ray[1] * way, 2.75 + ray[2] * way];
        let d = ring_distance(p);
        if d < 0.004 {
            let slope: [f32; 3] = std::array::from_fn(|i| {
                let (mut a, mut b) = (p, p);
                a[i] += 0.005;
                b[i] -= 0.005;
                ring_distance(a) - ring_distance(b)
            });
            let steepness = (slope.iter().map(|s| s * s).sum::<f32>()).sqrt().max(1e-6);
            let [nx, ny, nz] = slope.map(|s| s / steepness);
            let ndotl = (nx * 0.5 + ny * 0.65 + nz * 0.57).max(0.0);
            let facing = -(nx * ray[0] + ny * ray[1] + nz * ray[2]);
            let rim = (1.0 - facing.max(0.0)).powf(2.5);
            let base = 0.14 + 0.72 * ndotl + 0.22 * rim;
            let color = [
                base * 0.96,
                base * 0.72 + 0.12 * rim,
                base * 0.52 + 0.28 * rim,
            ];
            return Some(color.map(|c| c.min(1.0)));
        }
        way += d;
        if way > 6.5 {
            break;
        }
    }
    None
}

/// An evening sky above water.
fn sunset([x, y]: [f32; 2], [w, h]: [f32; 2]) -> Color {
    let (u, v) = (x / w, y / h);
    let horizon = 0.62;
    let color = if v < horizon {
        let t = v / horizon;
        // Both ways as a part of the height, so the glow of the sun is round.
        let glow = (-4.8 * ((u - 0.52) * w / h).hypot(v - 0.44)).exp();
        [
            0.14 + 0.80 * t.powf(0.85) + 0.45 * glow,
            0.22 + 0.46 * t.powf(1.3) + 0.35 * glow,
            0.58 + 0.22 * (1.0 - t) - 0.28 * t + 0.18 * glow,
        ]
    } else {
        let t = (v - horizon) / (1.0 - horizon);
        // The sun is mirrored in the waves, which look flatter the farther away they are.
        let beside = (u - 0.52) * w / h;
        let waves = 0.65 + 0.35 * (40.0 * t.sqrt()).sin();
        let glow = (-14.0 * beside * beside).exp() * (1.0 - t) * waves;
        [
            0.38 * (1.0 - t) + 0.08 * t + 0.62 * glow,
            0.28 * (1.0 - t) + 0.18 * t + 0.42 * glow,
            0.48 * (1.0 - t) + 0.32 * t + 0.1 * glow,
        ]
    };
    color.map(|c| c.clamp(0.0, 1.0))
}
