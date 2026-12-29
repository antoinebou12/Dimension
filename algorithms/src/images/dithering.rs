//! Ordered dithering, error diffusion, blue noise, and fractional Interleaved Gradient Noise (IGN).
//!
//! Reduces bit depth cleanly while avoiding flat quantization banding. Reuses the void-and-cluster
//! tile from [`super::blue_noise::mask`] rather than duplicating blue-noise generation.
//!
//! Zero external dependencies.

use super::blue_noise::mask;

/// Dithering strategy used when quantizing a continuous RGB image to `levels` per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherMethod {
    /// Nearest-level rounding with no dithering (shows harsh banding).
    Threshold,
    /// Ordered 2x2 Bayer matrix.
    Bayer2,
    /// Ordered 4x4 Bayer matrix.
    Bayer4,
    /// Ordered 8x8 Bayer matrix.
    Bayer8,
    /// Serpentine Floyd-Steinberg error diffusion (`7/16, 3/16, 5/16, 1/16`).
    FloydSteinberg,
    /// Bill Atkinson's classic Macintosh diffusion (`1/8` to 6 neighbors = `6/8` total).
    Atkinson,
    /// Real-time shader Fractional Interleaved Gradient Noise (Jorge Jimenez, 2014).
    FractionalIgn,
    /// Void-and-cluster blue-noise threshold mask from `images::blue_noise`.
    BlueNoise,
}

/// Built-in continuous test scenes highlighting smooth gradients and specular banding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherScene {
    /// Shaded 3D sphere over a smooth luminance ramp.
    SphereRamp,
    /// Softly lit torus silhouette with studio falloff.
    TorusShaded,
    /// Multi-hue sunset sky gradient over water.
    ColorGradient,
}

/// Result of running a dithering pass on a generated test scene.
#[derive(Debug, Clone)]
pub struct DitherOutput {
    /// Image width in pixels.
    pub width: usize,
    /// Image height in pixels.
    pub height: usize,
    /// Original unquantized RGBA8 image.
    pub original_rgba: Vec<u8>,
    /// Dithered and quantized RGBA8 image.
    pub dithered_rgba: Vec<u8>,
    /// Per-pixel mean squared error across RGB (`0..=1`).
    pub mse: f64,
    /// Low-pass 4x4 block average error (`0..=1`), capturing perceived tone fidelity.
    pub lowpass_error: f64,
    /// Quantization levels per channel used.
    pub unique_levels: usize,
}

/// Jorge Jimenez's Interleaved Gradient Noise in `[0, 1)`.
///
/// Widely used in real-time shaders because it breaks banding cleanly with three ALU instructions
/// and zero texture lookups, and can be shifted per frame via `phase`.
#[must_use]
pub fn ign(x: usize, y: usize, phase: f32) -> f32 {
    let t = (0.067_110_56_f32 * (x as f32 + phase) + 0.005_837_15_f32 * (y as f32 + phase)).fract();
    (52.982_92_f32 * t).fract().clamp(0.0, 0.999_999)
}

fn bayer_value(x: usize, y: usize, order_bits: usize) -> f32 {
    let size = 1usize << order_bits;
    let rank = (0..order_bits).fold(0usize, |acc, bit| {
        let a = (x >> bit) & 1;
        let b = (y >> bit) & 1;
        (acc << 2) | ((a ^ b) << 1) | b
    });
    (rank as f32 + 0.5) / (size * size) as f32
}

fn quantize_channel(val: f32, levels: u8) -> f32 {
    let max_step = f32::from(levels.saturating_sub(1).max(1));
    (val.clamp(0.0, 1.0) * max_step).round() / max_step
}

/// Renders a continuous test scene (`[0, 1]` per channel, row-major), as sRGB values.
///
/// One unit of a scene has as many pixels across as down, so round things stay round in a picture
/// of any shape. The edges of objects are blended with what is behind them.
#[must_use]
pub fn render_dither_scene(scene: DitherScene, width: usize, height: usize) -> Vec<[f32; 3]> {
    let (w, h) = (width.max(1), height.max(1));
    let size = [w as f32, h as f32];
    let mut img = Vec::with_capacity(w * h);
    for row in 0..h {
        for col in 0..w {
            let at = [col as f32 + 0.5, row as f32 + 0.5];
            img.push(match scene {
                DitherScene::SphereRamp => sphere_ramp(at, size),
                DitherScene::TorusShaded => torus(at, size),
                DitherScene::ColorGradient => sunset(at, size),
            });
        }
    }
    img
}

/// A color between two others: `a` for 0 and `b` for 1.
fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The radius of the sphere, if the shorter side of the picture has the length 2.2.
const SPHERE: f32 = 0.56;

/// A shiny ball in front of a smooth background, and a ramp from black to white below.
fn sphere_ramp([x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 3] {
    let (u, v) = (x / w, y / h);
    if v > 0.80 {
        return [u; 3];
    }
    let bg = 0.08 + 0.36 * u + 0.16 * (1.0 - v);
    let bg = [bg * 0.90, bg * 0.96, bg * 1.06];
    // The same factor for both directions, or the sphere would be an ellipse.
    let unit = 2.2 / w.min(h);
    let (px, py) = ((x - 0.5 * w) * unit, (0.40 * h - y) * unit);
    let distance = px.hypot(py);
    // The part of the pixel that the sphere covers. The edge goes through the outermost pixels.
    let covered = ((SPHERE - distance) / unit + 0.5).clamp(0.0, 1.0);
    if covered == 0.0 {
        return bg;
    }
    // The pixels at the edge get the light of the edge itself.
    let inward = (SPHERE / distance.max(1e-6)).min(1.0) / SPHERE;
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
    let ball = [shade * 0.92, shade * 0.95, shade * 1.02].map(|c| c.min(1.0));
    blend(bg, ball, covered)
}

/// A tilted ring. Four rays per pixel blend its edges.
fn torus([x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 3] {
    let bg = 0.12 + 0.52 * (1.0 - y / h);
    let bg = [bg * 0.85, bg * 0.92, bg * 1.05];
    let unit = 2.1 / w.min(h);
    let mut sum = [0.0; 3];
    for (dx, dy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
        let (px, py) = ((x + dx - 0.5 * w) * unit, (0.5 * h - y - dy) * unit);
        let color = torus_ray(px, py).unwrap_or(bg);
        sum = std::array::from_fn(|i| sum[i] + 0.25 * color[i]);
    }
    sum
}

/// The distance from a point to the surface of the ring.
fn torus_distance(p: [f32; 3]) -> f32 {
    let (sin, cos) = 0.45_f32.sin_cos();
    let y = p[1] * cos - p[2] * sin;
    let z = p[1] * sin + p[2] * cos;
    ((p[0].hypot(z) - 0.62).powi(2) + y * y).sqrt() - 0.27
}

/// The light of the ring along one ray, or nothing if the ray misses it.
fn torus_ray(px: f32, py: f32) -> Option<[f32; 3]> {
    let length = (px * px + (py - 0.16).powi(2) + 2.6 * 2.6).sqrt();
    let ray = [px / length, (py - 0.16) / length, -2.6 / length];
    let mut way = 0.0;
    for _ in 0..38 {
        let p = [ray[0] * way, 0.45 + ray[1] * way, 2.75 + ray[2] * way];
        let d = torus_distance(p);
        if d < 0.004 {
            let slope: [f32; 3] = std::array::from_fn(|i| {
                let (mut a, mut b) = (p, p);
                a[i] += 0.005;
                b[i] -= 0.005;
                torus_distance(a) - torus_distance(b)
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
fn sunset([x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 3] {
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
        let ripple = ((u * 26.0 + (t * 14.0).sin()) * 0.04) * (1.0 - t);
        [
            0.38 * (1.0 - t) + 0.08 * t + ripple,
            0.28 * (1.0 - t) + 0.18 * t + ripple * 0.6,
            0.48 * (1.0 - t) + 0.32 * t,
        ]
    };
    color.map(|c| c.clamp(0.0, 1.0))
}

fn to_rgba(img: &[[f32; 3]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(img.len() * 4);
    for c in img {
        out.push((c[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.push((c[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.push((c[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        out.push(255);
    }
    out
}

/// Applies the requested dithering algorithm and returns original + dithered RGBA8 images and error stats.
#[must_use]
pub fn apply_dither(
    scene: DitherScene,
    method: DitherMethod,
    width: usize,
    height: usize,
    levels: u8,
    ign_strength: f32,
    phase: f32,
) -> DitherOutput {
    let w = width.max(8);
    let h = height.max(8);
    let lvl = levels.clamp(2, 16);
    let max_step = f32::from(lvl - 1);
    let orig = render_dither_scene(scene, w, h);
    let mut out = orig.clone();

    match method {
        DitherMethod::Threshold => {
            for p in &mut out {
                for ch in p {
                    *ch = quantize_channel(*ch, lvl);
                }
            }
        }
        DitherMethod::Bayer2 | DitherMethod::Bayer4 | DitherMethod::Bayer8 => {
            let bits = match method {
                DitherMethod::Bayer2 => 1,
                DitherMethod::Bayer4 => 2,
                _ => 3,
            };
            let spread = 1.0 / max_step;
            for row in 0..h {
                for col in 0..w {
                    let threshold = bayer_value(col, row, bits) - 0.5;
                    let p = &mut out[row * w + col];
                    for ch in p {
                        *ch = quantize_channel(*ch + threshold * spread, lvl);
                    }
                }
            }
        }
        DitherMethod::BlueNoise => {
            let side = 32usize;
            let tile = mask(side, 1);
            let inv_len = 1.0 / (side * side) as f32;
            let spread = 1.0 / max_step;
            for row in 0..h {
                for col in 0..w {
                    let bn = (f32::from(tile[(row % side) * side + (col % side)]) + 0.5) * inv_len;
                    let p = &mut out[row * w + col];
                    for ch in p {
                        *ch = quantize_channel(*ch + (bn - 0.5) * spread, lvl);
                    }
                }
            }
        }
        DitherMethod::FractionalIgn => {
            let spread = ign_strength.clamp(0.0, 2.0) / max_step;
            for row in 0..h {
                for col in 0..w {
                    let n = ign(col, row, phase) - 0.5;
                    let p = &mut out[row * w + col];
                    for ch in p {
                        *ch = quantize_channel(*ch + n * spread, lvl);
                    }
                }
            }
        }
        DitherMethod::FloydSteinberg => {
            let mut buf = orig.clone();
            for row in 0..h {
                let left_to_right = row % 2 == 0;
                for step in 0..w {
                    let col = if left_to_right { step } else { w - 1 - step };
                    let dir: isize = if left_to_right { 1 } else { -1 };
                    let idx = row * w + col;
                    let old = buf[idx];
                    let q = [
                        quantize_channel(old[0], lvl),
                        quantize_channel(old[1], lvl),
                        quantize_channel(old[2], lvl),
                    ];
                    out[idx] = q;
                    let err = [old[0] - q[0], old[1] - q[1], old[2] - q[2]];
                    let mut push = |nx: isize, ny: usize, wt: f32| {
                        if nx >= 0 && (nx as usize) < w && ny < h {
                            let target = &mut buf[ny * w + nx as usize];
                            target[0] += err[0] * wt;
                            target[1] += err[1] * wt;
                            target[2] += err[2] * wt;
                        }
                    };
                    let cx = col as isize;
                    push(cx + dir, row, 7.0 / 16.0);
                    push(cx - dir, row + 1, 3.0 / 16.0);
                    push(cx, row + 1, 5.0 / 16.0);
                    push(cx + dir, row + 1, 1.0 / 16.0);
                }
            }
        }
        DitherMethod::Atkinson => {
            let mut buf = orig.clone();
            for row in 0..h {
                for col in 0..w {
                    let idx = row * w + col;
                    let old = buf[idx];
                    let q = [
                        quantize_channel(old[0], lvl),
                        quantize_channel(old[1], lvl),
                        quantize_channel(old[2], lvl),
                    ];
                    out[idx] = q;
                    let err = [
                        (old[0] - q[0]) / 8.0,
                        (old[1] - q[1]) / 8.0,
                        (old[2] - q[2]) / 8.0,
                    ];
                    for (dx, dy) in [(1isize, 0usize), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                        let nx = col as isize + dx;
                        let ny = row + dy;
                        if nx >= 0 && (nx as usize) < w && ny < h {
                            let target = &mut buf[ny * w + nx as usize];
                            target[0] += err[0];
                            target[1] += err[1];
                            target[2] += err[2];
                        }
                    }
                }
            }
        }
    }

    // Per-pixel MSE across RGB.
    let mut sq_sum = 0.0_f64;
    for (a, b) in orig.iter().zip(&out) {
        for ch in 0..3 {
            let d = f64::from(a[ch] - b[ch]);
            sq_sum += d * d;
        }
    }
    let mse = sq_sum / (orig.len() * 3) as f64;

    // 4x4 low-pass block error matching the perceptual metric used in blue_noise.
    let block = 4usize;
    let bx = (w / block).max(1);
    let by = (h / block).max(1);
    let mut lp_sum = 0.0_f64;
    for gy in 0..by {
        for gx in 0..bx {
            let mut diff = [0.0_f64; 3];
            let mut cnt = 0.0_f64;
            for dy in 0..block {
                for dx in 0..block {
                    let row = gy * block + dy;
                    let col = gx * block + dx;
                    if row < h && col < w {
                        let k = row * w + col;
                        for ch in 0..3 {
                            diff[ch] += f64::from(orig[k][ch] - out[k][ch]);
                        }
                        cnt += 1.0;
                    }
                }
            }
            if cnt > 0.0 {
                let b_err = diff.iter().map(|d| (d / cnt).powi(2)).sum::<f64>() / 3.0;
                lp_sum += b_err;
            }
        }
    }
    let lowpass_error = (lp_sum / (bx * by) as f64).sqrt();

    DitherOutput {
        width: w,
        height: h,
        original_rgba: to_rgba(&orig),
        dithered_rgba: to_rgba(&out),
        mse,
        lowpass_error,
        unique_levels: usize::from(lvl),
    }
}
