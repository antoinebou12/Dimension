//! Zero-dependency procedural albedo and tangent-space bump texture generators.
//!
//! Shared between the real-time WebGL2/WebGPU viewports and the pure-Rust offline Mist renderer.

/// Supported procedural material texture identifiers.
pub const PROCEDURAL_TEXTURES: &[&str] = &["none", "checker", "wood", "brick", "noise", "grid"];

fn fract(v: f32) -> f32 {
    v.rem_euclid(1.0)
}

fn hash2(ix: i32, row: i32) -> f32 {
    let mut n = ix
        .wrapping_mul(374_761_393)
        .wrapping_add(row.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let bits = (n ^ (n >> 16)) as u32;
    (bits & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn smoothstep(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

fn tileable_value_noise(u: f32, v: f32, period: i32) -> f32 {
    let x = fract(u) * period as f32;
    let y = fract(v) * period as f32;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x0 + 1).rem_euclid(period);
    let y1 = (y0 + 1).rem_euclid(period);
    let tx = smoothstep(x - x0 as f32);
    let ty = smoothstep(y - y0 as f32);
    let a = hash2(x0, y0);
    let b = hash2(x1, y0);
    let c = hash2(x0, y1);
    let d = hash2(x1, y1);
    let top = a + (b - a) * tx;
    let bot = c + (d - c) * tx;
    top + (bot - top) * ty
}

fn fbm_tileable(u: f32, v: f32) -> f32 {
    let mut sum = 0.0_f32;
    let mut amp = 0.52_f32;
    let mut period = 6_i32;
    for _ in 0..3 {
        sum += tileable_value_noise(u, v, period) * amp;
        period *= 2;
        amp *= 0.5;
    }
    sum.clamp(0.0, 1.0)
}

fn pattern_height_and_tone(kind: &str, u: f32, v: f32) -> (f32, f32) {
    let su = fract(u);
    let sv = fract(v);
    match kind {
        "checker" => {
            let cu = (su * 4.0).floor() as i32;
            let cv = (sv * 4.0).floor() as i32;
            let high = (cu + cv).rem_euclid(2) == 0;
            let fu = fract(su * 4.0);
            let fv = fract(sv * 4.0);
            let edge = (fu.min(1.0 - fu).min(fv.min(1.0 - fv)) * 10.0).clamp(0.0, 1.0);
            let h = if high {
                0.78 * edge + 0.12
            } else {
                0.35 * edge + 0.10
            };
            let tone = if high { 1.08 } else { 0.72 };
            (h, tone)
        }
        "wood" => {
            let warp = fbm_tileable(su, sv) * 0.28;
            let rings = ((su * 5.0 + warp * 3.0) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let grain = tileable_value_noise(su * 2.0, sv * 6.0, 8) * 0.18;
            let h = (0.35 + rings * 0.45 + grain).clamp(0.0, 1.0);
            let tone = 0.76 + rings * 0.34;
            (h, tone)
        }
        "brick" => {
            let rows = 4.0_f32;
            let cols = 2.0_f32;
            let row_idx = (sv * rows).floor() as i32;
            let offset = if row_idx.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let bu = fract(su * cols + offset);
            let bv = fract(sv * rows);
            let mortar_u = bu < 0.07 || bu > 0.93;
            let mortar_v = bv < 0.12 || bv > 0.88;
            if mortar_u || mortar_v {
                (0.18, 0.62)
            } else {
                let jitter = (hash2(row_idx, (su * cols + offset).floor() as i32) - 0.5) * 0.14;
                let rough = tileable_value_noise(su, sv, 16) * 0.16;
                ((0.76 + rough + jitter * 0.4).clamp(0.0, 1.0), 0.96 + jitter)
            }
        }
        "grid" => {
            let gu = fract(su * 4.0);
            let gv = fract(sv * 4.0);
            let line = gu < 0.06 || gu > 0.94 || gv < 0.06 || gv > 0.94;
            let h = if line { 0.25 } else { 0.80 };
            let tone = if line { 0.68 } else { 1.02 };
            (h, tone)
        }
        "noise" => {
            let n = fbm_tileable(su, sv);
            (n, 0.86 + n * 0.24)
        }
        _ => (0.5, 1.0),
    }
}

/// Evaluates procedural albedo modulation and surface height slope `(dh/du, dh/dv)`.
#[must_use]
pub fn sample_procedural_pattern(kind: &str, u: f32, v: f32) -> (f32, [f32; 2]) {
    if kind == "none" {
        return (1.0, [0.0, 0.0]);
    }
    let eps = 1.0 / 64.0;
    let (_, tone) = pattern_height_and_tone(kind, u, v);
    let (hp_u, _) = pattern_height_and_tone(kind, u + eps, v);
    let (hm_u, _) = pattern_height_and_tone(kind, u - eps, v);
    let (hp_v, _) = pattern_height_and_tone(kind, u, v + eps);
    let (hm_v, _) = pattern_height_and_tone(kind, u, v - eps);
    (tone, [(hp_u - hm_u) * 8.0, (hp_v - hm_v) * 8.0])
}

/// Generates a tileable RGBA albedo modulation texture (`size x size x 4`).
#[must_use]
pub fn procedural_albedo_rgba(kind: &str, size: usize) -> Vec<u8> {
    let dim = size.clamp(16, 128);
    let mut out = vec![255u8; dim * dim * 4];
    for row in 0..dim {
        let v = row as f32 / dim as f32;
        for col in 0..dim {
            let u = col as f32 / dim as f32;
            let (_, tone) = pattern_height_and_tone(kind, u, v);
            let idx = (row * dim + col) * 4;
            let (tr, tg, tb) = match kind {
                "wood" => (tone * 1.03, tone * 0.96, tone * 0.88),
                "brick" => (tone * 1.04, tone * 0.95, tone * 0.92),
                _ => (tone, tone, tone),
            };
            out[idx] = (tr * 235.0).clamp(0.0, 255.0) as u8;
            out[idx + 1] = (tg * 235.0).clamp(0.0, 255.0) as u8;
            out[idx + 2] = (tb * 235.0).clamp(0.0, 255.0) as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

/// Generates a tileable tangent-space bump normal map (`R, G, B` = normal, `A` = height).
#[must_use]
pub fn procedural_bump_rgba(kind: &str, size: usize) -> Vec<u8> {
    let dim = size.clamp(16, 128);
    let mut heights = vec![0.5_f32; dim * dim];
    for row in 0..dim {
        let v = row as f32 / dim as f32;
        for col in 0..dim {
            let u = col as f32 / dim as f32;
            heights[row * dim + col] = pattern_height_and_tone(kind, u, v).0;
        }
    }

    let mut out = vec![0u8; dim * dim * 4];
    let sample = |x: isize, y: isize| -> f32 {
        let wx = x.rem_euclid(dim as isize) as usize;
        let wy = y.rem_euclid(dim as isize) as usize;
        heights[wy * dim + wx]
    };

    for row in 0..dim {
        for col in 0..dim {
            let xi = col as isize;
            let yi = row as isize;
            let gx = (sample(xi + 1, yi) - sample(xi - 1, yi)) * 3.2;
            let gy = (sample(xi, yi + 1) - sample(xi, yi - 1)) * 3.2;
            let mut nx = -gx;
            let mut ny = -gy;
            let mut nz = 1.0_f32;
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            nx /= len;
            ny /= len;
            nz /= len;
            let idx = (row * dim + col) * 4;
            out[idx] = ((nx * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            out[idx + 1] = ((ny * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            out[idx + 2] = ((nz * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            out[idx + 3] = (heights[row * dim + col] * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    out
}
