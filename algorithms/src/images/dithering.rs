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

/// Renders a continuous linear-ish sRGB test scene (`[0, 1]` per channel, row-major).
#[must_use]
pub fn render_dither_scene(scene: DitherScene, width: usize, height: usize) -> Vec<[f32; 3]> {
    let w = width.max(1);
    let h = height.max(1);
    let mut img = vec![[0.0; 3]; w * h];
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let aspect = w as f32 / h as f32;

    for row in 0..h {
        let v = (row as f32 + 0.5) * inv_h;
        for col in 0..w {
            let u = (col as f32 + 0.5) * inv_w;
            let color = match scene {
                DitherScene::SphereRamp => {
                    // Bottom strip is a pure linear grayscale ramp to expose banding clearly.
                    if v > 0.80 {
                        let g = u;
                        [g, g, g]
                    } else {
                        let px = (u - 0.5) * 2.0 * aspect;
                        let py = (0.40 - v) * 2.2;
                        let r2 = px * px + py * py;
                        let bg = 0.08 + 0.36 * u + 0.16 * (1.0 - v);
                        if r2 < 0.56 * 0.56 {
                            let nz = (0.56 * 0.56 - r2).max(0.0).sqrt() / 0.56;
                            let nx = px / 0.56;
                            let ny = py / 0.56;
                            let l = [0.48_f32, 0.56, 0.67];
                            let ndotl = (nx * l[0] + ny * l[1] + nz * l[2]).max(0.0);
                            let hx = l[0];
                            let hy = l[1];
                            let hz = l[2] + 1.0;
                            let hlen = (hx * hx + hy * hy + hz * hz).sqrt();
                            let spec = ((nx * hx + ny * hy + nz * hz) / hlen).max(0.0).powf(28.0);
                            let shade = 0.08 + 0.78 * ndotl + 0.38 * spec;
                            [
                                (shade * 0.92).min(1.0),
                                (shade * 0.95).min(1.0),
                                (shade * 1.02).min(1.0),
                            ]
                        } else {
                            [bg * 0.90, bg * 0.96, bg * 1.06]
                        }
                    }
                }
                DitherScene::TorusShaded => {
                    let px = (u - 0.5) * 2.1 * aspect;
                    let py = (0.5 - v) * 2.1;
                    let bg_g = (0.12 + 0.52 * (1.0 - v)).clamp(0.0, 1.0);
                    let mut out = [bg_g * 0.85, bg_g * 0.92, bg_g * 1.05];
                    // Quick raymarch of a tilted torus.
                    let ro = [0.0_f32, 0.45, 2.75];
                    let dir_len = (px * px + (py - 0.16) * (py - 0.16) + 2.6 * 2.6).sqrt();
                    let rd = [px / dir_len, (py - 0.16) / dir_len, -2.6 / dir_len];
                    let mut dist = 0.0_f32;
                    let ca = 0.45_f32.cos();
                    let sa = 0.45_f32.sin();
                    let sdf = |p: [f32; 3]| {
                        let y = p[1] * ca - p[2] * sa;
                        let z = p[1] * sa + p[2] * ca;
                        let q = (p[0] * p[0] + z * z).sqrt() - 0.62;
                        (q * q + y * y).sqrt() - 0.27
                    };
                    for _ in 0..38 {
                        let p = [
                            ro[0] + rd[0] * dist,
                            ro[1] + rd[1] * dist,
                            ro[2] + rd[2] * dist,
                        ];
                        let d = sdf(p);
                        if d < 0.004 {
                            let eps = 0.005;
                            let nx = sdf([p[0] + eps, p[1], p[2]]) - sdf([p[0] - eps, p[1], p[2]]);
                            let ny = sdf([p[0], p[1] + eps, p[2]]) - sdf([p[0], p[1] - eps, p[2]]);
                            let nz = sdf([p[0], p[1], p[2] + eps]) - sdf([p[0], p[1], p[2] - eps]);
                            let nl = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
                            let (nx, ny, nz) = (nx / nl, ny / nl, nz / nl);
                            let ndotl = (nx * 0.5 + ny * 0.65 + nz * 0.57).max(0.0);
                            let rim = (1.0 - (nx * -rd[0] + ny * -rd[1] + nz * -rd[2]).max(0.0))
                                .powf(2.5);
                            let base = 0.14 + 0.72 * ndotl + 0.22 * rim;
                            out = [
                                (base * 0.96).min(1.0),
                                (base * 0.72 + 0.12 * rim).min(1.0),
                                (base * 0.52 + 0.28 * rim).min(1.0),
                            ];
                            break;
                        }
                        dist += d;
                        if dist > 6.5 {
                            break;
                        }
                    }
                    out
                }
                DitherScene::ColorGradient => {
                    let horizon = 0.62;
                    if v < horizon {
                        let t = v / horizon;
                        let sun_d = ((u - 0.52) * aspect).hypot(v - 0.44);
                        let glow = (-sun_d * 4.8).exp();
                        let r = 0.14 + 0.80 * t.powf(0.85) + 0.45 * glow;
                        let g = 0.22 + 0.46 * t.powf(1.3) + 0.35 * glow;
                        let b = 0.58 + 0.22 * (1.0 - t) - 0.28 * t + 0.18 * glow;
                        [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
                    } else {
                        let t = (v - horizon) / (1.0 - horizon);
                        let ripple = ((u * 26.0 + (t * 14.0).sin()) * 0.04) * (1.0 - t);
                        let r = 0.38 * (1.0 - t) + 0.08 * t + ripple;
                        let g = 0.28 * (1.0 - t) + 0.18 * t + ripple * 0.6;
                        let b = 0.48 * (1.0 - t) + 0.32 * t;
                        [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
                    }
                }
            };
            img[row * w + col] = color;
        }
    }
    img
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
