//! Procedural PBR surface maps (diffuse, normal, roughness, height, fusion ORM) and
//! Parallax Occlusion Mapping (POM) with self-shadowing.
//!
//! Renders a flat 2-triangle quad using only texture maps so learners can compare flat albedo,
//! tangent-space normal mapping, channel-packed fusion (ORM) maps, simple parallax offset,
//! multi-layer POM raymarching, and height-field self-shadowing.
//!
//! Zero external dependencies; reuses [`crate::images::noise`] and [`crate::rendering::microfacet`].

use crate::images::noise::tileable_fbm;
use crate::rendering::microfacet::{self, Surface};
use crate::rendering::vector::{Vec3, vec3};

/// Procedural tileable surface presets showcasing distinct relief and roughness profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfacePreset {
    /// Rounded cobblestones with deep dark mortar crevices and worn smooth stone tops.
    Cobblestone,
    /// Layered rugged rock fractured by cellular cracks.
    CrackedRock,
    /// Staggered clay bricks with gritty mortar joints and chipped faces.
    WeatheredBrick,
    /// Deep vertical bark furrows with rough mossy valleys.
    RuggedBark,
}

/// Shading mode comparing how each texture layer contributes to perceived depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    /// Flat albedo color with simple Lambert lighting against the geometric flat normal.
    DiffuseOnly,
    /// Adds tangent-space normal map perturbation (fake slope, fixed roughness).
    NormalMap,
    /// Full PBR shading combining diffuse, normal, roughness, and ambient occlusion (fusion ORM).
    PbrFusion,
    /// Single-step parallax UV offset from the height map.
    SimpleParallax,
    /// Multi-layer Parallax Occlusion Mapping (POM) with linear hit interpolation.
    Pom,
    /// POM plus secondary height-field raymarch toward the light for cast self-shadows.
    PomSelfShadow,
}

/// Seamlessly tileable set of PBR texture maps plus a packed Fusion (ORM) map.
#[derive(Debug, Clone)]
pub struct MaterialMaps {
    /// Texture width and height in texels.
    pub size: usize,
    /// Base color (albedo) as tightly packed RGB bytes (`3 * size * size`).
    pub diffuse_rgb: Vec<u8>,
    /// Tangent-space normal map encoded as RGB bytes (`0.5 * n + 0.5`).
    pub normal_rgb: Vec<u8>,
    /// Scalar roughness `[0, 1]` per texel.
    pub roughness: Vec<f32>,
    /// Scalar height `[0, 1]` per texel (`1` = peak, `0` = deep crevice).
    pub height: Vec<f32>,
    /// Cavity ambient occlusion `[0, 1]` per texel (`1` = exposed, `0` = deep pocket).
    pub ao: Vec<f32>,
    /// Channel-packed Fusion map (ORM): `R = AO`, `G = Roughness`, `B = Height`.
    pub fusion_orm_rgb: Vec<u8>,
}

/// One step recorded along a 1D POM cross-section raymarch.
#[derive(Debug, Clone, Copy)]
pub struct PomStep {
    /// Sampled texture coordinate `u`.
    pub u: f64,
    /// Ray depth below the top surface (`0` at top, `1` at bottom of relief band).
    pub ray_depth: f64,
    /// Height-field depth (`1 - height(u)`) at `u`.
    pub surface_depth: f64,
}

/// Result of tracing a 1D POM ray for the interactive cross-section diagram.
#[derive(Debug, Clone)]
pub struct PomTrace {
    /// Discrete raymarch samples from the entry point until the ray dips under the height profile.
    pub steps: Vec<PomStep>,
    /// Final linearly interpolated hit coordinate `u`.
    pub u_hit: f64,
    /// Final linearly interpolated hit height (`0..=1`).
    pub h_hit: f64,
    /// Offset predicted by single-step simple parallax (for visual comparison).
    pub u_simple: f64,
    /// True height at `u_hit` minus `h_hit` (interpolation error).
    pub height_error: f64,
}

fn fract1(v: f64) -> f64 {
    v.rem_euclid(1.0)
}

fn smooth(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn tileable_worley(u: f64, v: f64, cells: i64, seed: u32) -> (f64, f64) {
    let x = u * cells as f64;
    let y = v * cells as f64;
    let ix = x.floor() as i64;
    let iy = y.floor() as i64;
    let mut f1 = f64::INFINITY;
    let mut f2 = f64::INFINITY;
    let hash_f = |a: i64, b: i64, s: u32| -> f64 {
        let mut h = (a.rem_euclid(cells) as u32).wrapping_mul(374_761_393);
        h = h.wrapping_add((b.rem_euclid(cells) as u32).wrapping_mul(668_265_263));
        h = h.wrapping_add(s.wrapping_mul(2_246_822_519));
        h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
        f64::from(h ^ (h >> 16)) / f64::from(u32::MAX)
    };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let px = cx as f64 + 0.15 + 0.7 * hash_f(cx, cy, seed);
            let py = cy as f64 + 0.15 + 0.7 * hash_f(cx, cy, seed ^ 0x5bd1_e995);
            let d = (px - x).hypot(py - y);
            if d < f1 {
                f2 = f1;
                f1 = d;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2)
}

/// Computes a tangent-space normal map from any scalar height grid using central differences.
#[must_use]
pub fn normals_from_height(height: &[f32], size: usize, strength: f32) -> Vec<u8> {
    let mut rgb = vec![0u8; size * size * 3];
    for y in 0..size {
        let ym = (y + size - 1) % size;
        let yp = (y + 1) % size;
        for x in 0..size {
            let xm = (x + size - 1) % size;
            let xp = (x + 1) % size;
            let dh_dx = (height[y * size + xp] - height[y * size + xm]) * 0.5 * strength;
            let dh_dy = (height[yp * size + x] - height[ym * size + x]) * 0.5 * strength;
            let nx = -dh_dx;
            let ny = -dh_dy;
            let nz = 1.0_f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            let i = (y * size + x) * 3;
            rgb[i] = ((nx * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            rgb[i + 1] = ((ny * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            rgb[i + 2] = ((nz * inv * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    rgb
}

/// Generates a complete tileable PBR + Fusion (ORM) texture set for the chosen preset.
#[must_use]
pub fn generate_maps(preset: SurfacePreset, size: usize, ruggedness: f32) -> MaterialMaps {
    let n = size.clamp(16, 256);
    let mut height = vec![0.0_f32; n * n];
    let mut roughness = vec![0.0_f32; n * n];
    let mut diffuse_rgb = vec![0u8; n * n * 3];

    for y in 0..n {
        let v = (y as f64 + 0.5) / n as f64;
        for x in 0..n {
            let u = (x as f64 + 0.5) / n as f64;
            let idx = y * n + x;
            let fbm = tileable_fbm(u * 4.0, v * 4.0, 4, 17, 4, 0.5);
            let micro = tileable_fbm(u * 8.0, v * 8.0, 8, 91, 3, 0.5);

            let (h, r, color) = match preset {
                SurfacePreset::Cobblestone => {
                    let (f1, f2) = tileable_worley(u, v, 4, 21);
                    let edge = (f2 - f1).clamp(0.0, 1.0);
                    let stone = smooth(0.04, 0.22, edge);
                    let dome = (1.0 - (f1 * 1.15).powi(2)).clamp(0.0, 1.0);
                    let h = (stone * (0.48 + 0.36 * dome + 0.16 * fbm)).clamp(0.0, 1.0);
                    let r = (0.92 - 0.52 * stone - 0.18 * dome + 0.15 * micro).clamp(0.18, 0.96);
                    let c = if stone > 0.3 {
                        let warm = 0.72 + 0.28 * fbm;
                        [0.58 * warm, 0.54 * warm, 0.49 * warm]
                    } else {
                        [
                            0.24 + 0.08 * micro,
                            0.22 + 0.08 * micro,
                            0.19 + 0.06 * micro,
                        ]
                    };
                    (h, r, c)
                }
                SurfacePreset::CrackedRock => {
                    let (f1, f2) = tileable_worley(u, v, 3, 43);
                    let crack = smooth(0.015, 0.13, f2 - f1);
                    let slab = 0.4 + 0.6 * fbm;
                    let h = (crack * (0.35 + 0.55 * slab + 0.1 * micro)).clamp(0.0, 1.0);
                    let r = (0.95 - 0.38 * crack * slab + 0.12 * micro).clamp(0.28, 0.98);
                    let tone = 0.32 + 0.46 * crack * slab + 0.1 * f1;
                    (h, r, [tone * 1.02, tone * 0.96, tone * 0.90])
                }
                SurfacePreset::WeatheredBrick => {
                    let rows = 4.0;
                    let cols = 2.0;
                    let ry = v * rows;
                    let row_i = ry.floor();
                    let fy = ry.fract();
                    let shift = if (row_i as i64) % 2 == 0 { 0.0 } else { 0.5 };
                    let fx = (u * cols + shift).fract();
                    let mortar_y = smooth(0.05, 0.11, fy) * smooth(0.05, 0.11, 1.0 - fy);
                    let mortar_x = smooth(0.025, 0.06, fx) * smooth(0.025, 0.06, 1.0 - fx);
                    let brick = mortar_x * mortar_y;
                    let chip = (fbm * 0.6 + micro * 0.4).clamp(0.0, 1.0);
                    let h = (0.08 + brick * (0.62 + 0.28 * chip)).clamp(0.0, 1.0);
                    let r = (0.93 - 0.38 * brick + 0.18 * micro).clamp(0.32, 0.98);
                    let c = [
                        0.32 + brick * (0.34 + 0.18 * chip),
                        0.30 + brick * (0.05 + 0.10 * chip),
                        0.28 + brick * (-0.06 + 0.06 * chip),
                    ];
                    (h, r, c)
                }
                SurfacePreset::RuggedBark => {
                    let furrows = tileable_fbm(u * 8.0 + 0.35 * fbm, v * 2.0, 8, 57, 4, 0.55);
                    let ridge = (1.0 - (furrows * 2.0 - 1.0).abs()).powf(1.5);
                    let h = (0.12 + 0.72 * ridge + 0.16 * micro).clamp(0.0, 1.0);
                    let r = (0.96 - 0.28 * ridge + 0.08 * micro).clamp(0.45, 0.99);
                    let moss = (1.0 - ridge).powi(3) * (0.4 + 0.6 * fbm);
                    let c = [
                        0.24 + 0.26 * ridge - 0.08 * moss,
                        0.17 + 0.18 * ridge + 0.14 * moss,
                        0.12 + 0.10 * ridge - 0.02 * moss,
                    ];
                    (h, r, c)
                }
            };
            height[idx] = h as f32;
            roughness[idx] = r as f32;
            let ci = idx * 3;
            diffuse_rgb[ci] = (color[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            diffuse_rgb[ci + 1] = (color[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            diffuse_rgb[ci + 2] = (color[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    // Compute cavity AO from height minus local average neighborhood height.
    let mut ao = vec![1.0_f32; n * n];
    let rad = 3i32;
    for y in 0..n {
        for x in 0..n {
            let hc = height[y * n + x];
            let mut sum = 0.0_f32;
            let mut cnt = 0.0_f32;
            for dy in -rad..=rad {
                let ny = (y as i32 + dy).rem_euclid(n as i32) as usize;
                for dx in -rad..=rad {
                    let nx = (x as i32 + dx).rem_euclid(n as i32) as usize;
                    sum += height[ny * n + nx];
                    cnt += 1.0;
                }
            }
            let avg = sum / cnt;
            let occl = ((avg - hc) * 2.6).max(0.0);
            ao[y * n + x] = (1.0 - occl).clamp(0.18, 1.0) * (0.45 + 0.55 * hc);
        }
    }

    let normal_rgb = normals_from_height(&height, n, ruggedness.clamp(1.0, 20.0));
    let mut fusion_orm_rgb = vec![0u8; n * n * 3];
    for i in 0..(n * n) {
        fusion_orm_rgb[i * 3] = (ao[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        fusion_orm_rgb[i * 3 + 1] = (roughness[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        fusion_orm_rgb[i * 3 + 2] = (height[i].clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    MaterialMaps {
        size: n,
        diffuse_rgb,
        normal_rgb,
        roughness,
        height,
        ao,
        fusion_orm_rgb,
    }
}

fn sample_f32(map: &[f32], size: usize, u: f64, v: f64) -> f64 {
    let x = fract1(u) * size as f64 - 0.5;
    let y = fract1(v) * size as f64 - 0.5;
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let at = |ix: isize, iy: isize| -> f64 {
        let wx = ix.rem_euclid(size as isize) as usize;
        let wy = iy.rem_euclid(size as isize) as usize;
        f64::from(map[wy * size + wx])
    };
    let a = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let b = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    a * (1.0 - fy) + b * fy
}

fn sample_rgb(map: &[u8], size: usize, u: f64, v: f64) -> [f64; 3] {
    let x = fract1(u) * size as f64 - 0.5;
    let y = fract1(v) * size as f64 - 0.5;
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let at = |ix: isize, iy: isize, ch: usize| -> f64 {
        let wx = ix.rem_euclid(size as isize) as usize;
        let wy = iy.rem_euclid(size as isize) as usize;
        f64::from(map[(wy * size + wx) * 3 + ch]) / 255.0
    };
    [0, 1, 2].map(|ch| {
        let a = at(x0, y0, ch) * (1.0 - fx) + at(x0 + 1, y0, ch) * fx;
        let b = at(x0, y0 + 1, ch) * (1.0 - fx) + at(x0 + 1, y0 + 1, ch) * fx;
        a * (1.0 - fy) + b * fy
    })
}

fn parallax_uv(
    maps: &MaterialMaps,
    uv: [f64; 2],
    view_t: Vec3,
    depth_scale: f64,
    steps: usize,
    mode: RenderMode,
) -> ([f64; 2], f64) {
    let h0 = sample_f32(&maps.height, maps.size, uv[0], uv[1]);
    let vz = view_t.z.abs().max(0.18);
    match mode {
        RenderMode::DiffuseOnly | RenderMode::NormalMap | RenderMode::PbrFusion => (uv, 1.0 - h0),
        RenderMode::SimpleParallax => {
            let depth = (1.0 - h0) * depth_scale;
            let shift_u = (view_t.x / vz) * depth;
            let shift_v = (view_t.y / vz) * depth;
            ([uv[0] - shift_u, uv[1] - shift_v], 1.0 - h0)
        }
        RenderMode::Pom | RenderMode::PomSelfShadow => {
            let n_layers = steps.clamp(4, 48);
            let layer_depth = 1.0 / n_layers as f64;
            let du = (view_t.x / vz) * depth_scale / n_layers as f64;
            let dv = (view_t.y / vz) * depth_scale / n_layers as f64;
            let mut cur_u = uv[0];
            let mut cur_v = uv[1];
            let mut cur_depth = 0.0;
            let mut cur_h_depth = 1.0 - h0;
            let mut prev_h_depth = cur_h_depth;

            for _ in 0..n_layers {
                if cur_depth >= cur_h_depth {
                    break;
                }
                prev_h_depth = cur_h_depth;
                cur_u -= du;
                cur_v -= dv;
                cur_depth += layer_depth;
                cur_h_depth = 1.0 - sample_f32(&maps.height, maps.size, cur_u, cur_v);
            }
            // Linear interpolation between previous step (above surface) and current step (below).
            let after = cur_h_depth - cur_depth;
            let before = prev_h_depth - (cur_depth - layer_depth);
            let denom = after - before;
            let w = if denom.abs() > 1e-8 {
                (after / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let hit_u = cur_u + du * w;
            let hit_v = cur_v + dv * w;
            let hit_depth = cur_depth - layer_depth * w;
            ([hit_u, hit_v], hit_depth)
        }
    }
}

fn self_shadow(
    maps: &MaterialMaps,
    uv: [f64; 2],
    surface_depth: f64,
    light_t: Vec3,
    depth_scale: f64,
) -> f64 {
    if light_t.z <= 0.02 || surface_depth <= 0.01 {
        return 1.0;
    }
    let steps = 12usize;
    let dz = surface_depth / steps as f64;
    let du = (light_t.x / light_t.z.max(0.18)) * depth_scale * dz;
    let dv = (light_t.y / light_t.z.max(0.18)) * depth_scale * dz;
    let mut cur_u = uv[0];
    let mut cur_v = uv[1];
    let mut cur_d = surface_depth;
    let mut shadow = 0.0_f64;
    for i in 1..=steps {
        cur_u += du;
        cur_v += dv;
        cur_d -= dz;
        let sample_d = 1.0 - sample_f32(&maps.height, maps.size, cur_u, cur_v);
        if sample_d < cur_d - 0.015 {
            let weight = 1.0 - (i as f64 / (steps as f64 + 2.0));
            shadow = shadow.max((cur_d - sample_d) * 2.8 * weight);
        }
    }
    (1.0 - shadow.clamp(0.0, 0.85)).clamp(0.15, 1.0)
}

/// Renders a perspective view of a flat 2-triangle textured slab in RGBA bytes (`4 * w * h`).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn render_pom_view(
    maps: &MaterialMaps,
    width: usize,
    height: usize,
    view_yaw_deg: f64,
    view_pitch_deg: f64,
    light_az_deg: f64,
    light_el_deg: f64,
    depth_scale: f64,
    steps: usize,
    mode: RenderMode,
) -> Vec<u8> {
    let mut out = vec![0u8; width * height * 4];
    let (sy, cy) = view_yaw_deg.to_radians().sin_cos();
    let (sp, cp) = view_pitch_deg.clamp(12.0, 88.0).to_radians().sin_cos();
    // Camera orbits above the flat Z=0 tangent plane.
    let cam_dist = 2.6;
    let cam = vec3(cam_dist * cp * sy, cam_dist * cp * cy, cam_dist * sp);
    let forward = (Vec3::ZERO - cam).unit();
    let world_up = vec3(0.0, 0.0, 1.0);
    let right = forward.cross(world_up).unit();
    let up = right.cross(forward).unit();

    let (sla, cla) = light_az_deg.to_radians().sin_cos();
    let (sle, cle) = light_el_deg.clamp(8.0, 88.0).to_radians().sin_cos();
    let light_dir = vec3(cle * sla, cle * cla, sle).unit();

    let aspect = width as f64 / height.max(1) as f64;
    let fov = 0.72; // half-angle tan

    for py in 0..height {
        let ny = (1.0 - 2.0 * (py as f64 + 0.5) / height as f64) * fov;
        for px in 0..width {
            let nx = (2.0 * (px as f64 + 0.5) / width as f64 - 1.0) * fov * aspect;
            let ray = (forward + right * nx + up * ny).unit();
            let pi = (py * width + px) * 4;

            // Intersect with the flat slab at z = 0 (2 triangles covering [-1.05, 1.05]^2).
            if ray.z >= -1e-4 {
                let sky = (0.11 + 0.09 * (1.0 - py as f64 / height as f64)).clamp(0.0, 1.0);
                out[pi] = (sky * 220.0) as u8;
                out[pi + 1] = (sky * 235.0) as u8;
                out[pi + 2] = (sky * 255.0) as u8;
                out[pi + 3] = 255;
                continue;
            }
            let t = -cam.z / ray.z;
            let hit = cam + ray * t;
            if hit.x.abs() > 1.08 || hit.y.abs() > 1.08 {
                let bg = 24 + (16.0 * (1.0 - py as f64 / height as f64)) as u8;
                out[pi] = bg;
                out[pi + 1] = bg + 5;
                out[pi + 2] = bg + 14;
                out[pi + 3] = 255;
                continue;
            }

            let uv0 = [(hit.x + 1.08) * 0.55, (hit.y + 1.08) * 0.55];
            let view_t = vec3(-ray.x, -ray.y, -ray.z).unit();
            let (uv, surf_depth) = parallax_uv(maps, uv0, view_t, depth_scale, steps, mode);

            let albedo = sample_rgb(&maps.diffuse_rgb, maps.size, uv[0], uv[1]);
            let ao = match mode {
                RenderMode::DiffuseOnly | RenderMode::NormalMap => 1.0,
                _ => sample_f32(&maps.ao, maps.size, uv[0], uv[1]),
            };
            let rough = match mode {
                RenderMode::DiffuseOnly | RenderMode::NormalMap => 0.65,
                _ => sample_f32(&maps.roughness, maps.size, uv[0], uv[1]),
            };
            let normal = match mode {
                RenderMode::DiffuseOnly => vec3(0.0, 0.0, 1.0),
                _ => {
                    let nrgb = sample_rgb(&maps.normal_rgb, maps.size, uv[0], uv[1]);
                    vec3(
                        nrgb[0] * 2.0 - 1.0,
                        nrgb[1] * 2.0 - 1.0,
                        nrgb[2] * 2.0 - 1.0,
                    )
                    .unit()
                }
            };

            let shadow = if mode == RenderMode::PomSelfShadow {
                self_shadow(maps, uv, surf_depth, light_dir, depth_scale)
            } else {
                1.0
            };

            let n_dot_l = normal.dot(light_dir).max(0.0);
            let n_dot_v = normal.dot(view_t).max(1e-3);
            let spec = if mode == RenderMode::DiffuseOnly || n_dot_l <= 0.0 {
                0.0
            } else {
                let (t1, t2) = normal.frame();
                let to_local = |w: Vec3| vec3(w.dot(t1), w.dot(t2), w.dot(normal));
                let l_loc = to_local(light_dir);
                let v_loc = to_local(view_t);
                let h_loc = to_local((light_dir + view_t).unit());
                let width_a = microfacet::width_of(rough);
                let d = microfacet::distribution(h_loc, width_a);
                let g = microfacet::visible_from_both(v_loc, l_loc, width_a);
                let f = microfacet::schlick(vec3(0.04, 0.04, 0.04), v_loc.dot(h_loc).max(0.0)).x;
                (d * g * f / (4.0 * n_dot_l.max(0.05) * n_dot_v)).min(1.8) * n_dot_l
            };

            // Subtle dark bevel rim around the flat quad edge to prove it is just a flat plate.
            let edge_dist = (1.08_f64 - hit.x.abs()).min(1.08_f64 - hit.y.abs());
            let border = smooth(0.0, 0.025, edge_dist);
            let mat = Surface {
                color: vec3(albedo[0], albedo[1], albedo[2]),
                roughness: rough,
                metalness: 0.0,
            };
            let amb = 0.24 * ao;
            let lit = [
                mat.color.x * (amb + 1.05 * n_dot_l * shadow) + spec * shadow * 0.95,
                mat.color.y * (amb + 1.03 * n_dot_l * shadow) + spec * shadow * 0.94,
                mat.color.z * (amb + 1.00 * n_dot_l * shadow) + spec * shadow * 0.92,
            ];
            for ch in 0..3 {
                // Reinhard tone-map + mild gamma so specular highlights stay crisp.
                let v = (lit[ch] / (1.0 + lit[ch] * 0.35))
                    .clamp(0.0, 1.0)
                    .powf(0.85)
                    * (0.25 + 0.75 * border);
                out[pi + ch] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[pi + 3] = 255;
        }
    }
    out
}

fn sample_row(row: &[f32], u: f64) -> f64 {
    let n = row.len();
    let x = fract1(u) * n as f64 - 0.5;
    let i0 = x.floor() as isize;
    let f = x - i0 as f64;
    let a = f64::from(row[i0.rem_euclid(n as isize) as usize]);
    let b = f64::from(row[(i0 + 1).rem_euclid(n as isize) as usize]);
    a * (1.0 - f) + b * f
}

/// Traces a 1D Parallax Occlusion Mapping ray across a single height-map scanline.
#[must_use]
pub fn trace_pom_ray(
    height_row: &[f32],
    u_start: f64,
    view_angle_deg: f64,
    depth_scale: f64,
    steps: usize,
) -> PomTrace {
    let n_layers = steps.clamp(2, 48);
    let tan_theta = view_angle_deg.clamp(-75.0, 75.0).to_radians().tan();
    let du_total = tan_theta * depth_scale;
    let du = du_total / n_layers as f64;
    let layer_d = 1.0 / n_layers as f64;

    let mut cur_u = u_start;
    let mut cur_d = 0.0;
    let mut cur_surf_d = 1.0 - sample_row(height_row, cur_u);
    let mut steps_out = vec![PomStep {
        u: cur_u,
        ray_depth: cur_d,
        surface_depth: cur_surf_d,
    }];
    let mut prev_surf_d = cur_surf_d;

    for _ in 0..n_layers {
        if cur_d >= cur_surf_d {
            break;
        }
        prev_surf_d = cur_surf_d;
        cur_u -= du;
        cur_d += layer_d;
        cur_surf_d = 1.0 - sample_row(height_row, cur_u);
        steps_out.push(PomStep {
            u: cur_u,
            ray_depth: cur_d,
            surface_depth: cur_surf_d,
        });
    }

    let after = cur_surf_d - cur_d;
    let before = prev_surf_d - (cur_d - layer_d);
    let denom = after - before;
    let w = if denom.abs() > 1e-8 {
        (after / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let u_hit = cur_u + du * w;
    let d_hit = cur_d - layer_d * w;
    let h_hit = 1.0 - d_hit;
    let u_simple = u_start - tan_theta * depth_scale * (1.0 - sample_row(height_row, u_start));
    let height_error = (sample_row(height_row, u_hit) - h_hit).abs();

    PomTrace {
        steps: steps_out,
        u_hit,
        h_hit,
        u_simple,
        height_error,
    }
}
