//! Real-time 3D G-buffer rasterizer and screen-space edge-filter shader (Sobel / Roberts Cross).
//!
//! Renders a 3D mesh (reusing [`crate::shapes::decimation::build_shape`] plus a crisp hard-edge
//! cube) into color, depth, and view-normal G-buffers, then runs an edge-detection post-process
//! with optional cel/toon quantization and fractional IGN dithering.
//!
//! Zero external dependencies.

use crate::images::dithering::ign;
use crate::shapes::decimation::{DecimationShape, TriSurface, build_shape};

/// 3D object displayed in the real-time edge-filter shader demo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeObject {
    /// Smooth genus-1 torus showing continuous silhouettes and curved shading.
    Torus,
    /// Hard-edged cube showing sharp depth silhouettes and interior normal creases.
    Cube,
    /// Perturbed bumpy sphere showing fine ridge creases.
    BumpySphere,
    /// Smooth subdivided icosphere.
    Icosphere,
}

/// Screen-space edge convolution operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeOperator {
    /// 3x3 Sobel gradient kernel (smooth, noise-resistant).
    Sobel,
    /// 2x2 Roberts Cross diagonal kernel (fast, crisp 1-pixel outlines).
    RobertsCross,
}

/// Which G-buffer signals contribute to the detected edge mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeChannel {
    /// Combine depth silhouette edges and view-normal crease edges.
    DepthAndNormal,
    /// Depth discontinuities only (outer silhouette and occlusions).
    DepthOnly,
    /// View-space normal discontinuities only (interior creases).
    NormalOnly,
}

/// Output buffer shown on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderView {
    /// Shaded object (optionally toon-banded + IGN-dithered) with ink outlines.
    Composite,
    /// Pure black-and-white edge mask (depth edges tinted cyan, normal edges amber).
    EdgesOnly,
    /// RGB-encoded view-space normal G-buffer.
    Normals,
    /// Linearized depth G-buffer.
    Depth,
    /// Shaded base color without outlines.
    Albedo,
}

/// Parameters controlling one rendered frame.
#[derive(Debug, Clone, Copy)]
pub struct EdgeShaderParams {
    /// Mesh to draw.
    pub object: EdgeObject,
    /// Camera yaw around Y in radians.
    pub yaw: f64,
    /// Camera pitch around X in radians.
    pub pitch: f64,
    /// Gradient operator.
    pub operator: EdgeOperator,
    /// Which G-buffer channels feed the edge detector.
    pub channel: EdgeChannel,
    /// Output visualization buffer.
    pub view: ShaderView,
    /// Depth edge threshold sensitivity (larger values detect weaker depth jumps).
    pub depth_sens: f32,
    /// Normal edge threshold sensitivity (larger values detect softer creases).
    pub normal_sens: f32,
    /// Number of cel/toon shading bands (`0` = smooth lighting).
    pub toon_bands: u8,
    /// Enable fractional Interleaved Gradient Noise dithering on mid-tone shading.
    pub ign_dither: bool,
}

/// Rendered frame plus edge statistics.
#[derive(Debug, Clone)]
pub struct EdgeFrame {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Final RGBA8 output image.
    pub rgba: Vec<u8>,
    /// Total pixels marked as edge (union of active channels).
    pub edge_pixels: usize,
    /// Pixels flagged by depth discontinuities.
    pub depth_edges: usize,
    /// Pixels flagged by normal discontinuities.
    pub normal_edges: usize,
    /// Triangle count rasterized.
    pub triangles: usize,
}

type IndexedMesh = (Vec<[f64; 3]>, Vec<[usize; 3]>, Vec<[f64; 3]>);

fn hard_edge_cube() -> IndexedMesh {
    let s = 0.72;
    let faces: [([[f64; 3]; 4], [f64; 3]); 6] = [
        (
            [[-s, -s, s], [s, -s, s], [s, s, s], [-s, s, s]],
            [0.0, 0.0, 1.0],
        ),
        (
            [[s, -s, -s], [-s, -s, -s], [-s, s, -s], [s, s, -s]],
            [0.0, 0.0, -1.0],
        ),
        (
            [[s, -s, s], [s, -s, -s], [s, s, -s], [s, s, s]],
            [1.0, 0.0, 0.0],
        ),
        (
            [[-s, -s, -s], [-s, -s, s], [-s, s, s], [-s, s, -s]],
            [-1.0, 0.0, 0.0],
        ),
        (
            [[-s, s, s], [s, s, s], [s, s, -s], [-s, s, -s]],
            [0.0, 1.0, 0.0],
        ),
        (
            [[-s, -s, -s], [s, -s, -s], [s, -s, s], [-s, -s, s]],
            [0.0, -1.0, 0.0],
        ),
    ];
    let mut verts = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut tris = Vec::with_capacity(12);
    for (quad, n) in faces {
        let base = verts.len();
        verts.extend(quad);
        normals.extend([n, n, n, n]);
        tris.push([base, base + 1, base + 2]);
        tris.push([base, base + 2, base + 3]);
    }
    (verts, tris, normals)
}

fn smooth_normals(surface: &TriSurface) -> Vec<[f64; 3]> {
    let mut acc = vec![[0.0; 3]; surface.vertices.len()];
    for &[a, b, c] in &surface.triangles {
        let va = surface.vertices[a];
        let vb = surface.vertices[b];
        let vc = surface.vertices[c];
        let e1 = [vb[0] - va[0], vb[1] - va[1], vb[2] - va[2]];
        let e2 = [vc[0] - va[0], vc[1] - va[1], vc[2] - va[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        for idx in [a, b, c] {
            acc[idx][0] += n[0];
            acc[idx][1] += n[1];
            acc[idx][2] += n[2];
        }
    }
    for n in &mut acc {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
        n[0] /= len;
        n[1] /= len;
        n[2] /= len;
    }
    acc
}

fn rotate_point(p: [f64; 3], yaw: f64, pitch: f64) -> [f64; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x1 = p[0] * cy + p[2] * sy;
    let z1 = -p[0] * sy + p[2] * cy;
    let y2 = p[1] * cp - z1 * sp;
    let z2 = p[1] * sp + z1 * cp;
    [x1, y2, z2]
}

fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

/// Renders one frame of the software G-buffer + screen-space edge-filter shader.
#[must_use]
pub fn render_edge_shader(width: usize, height: usize, params: EdgeShaderParams) -> EdgeFrame {
    let w = width.max(16);
    let h = height.max(16);
    let (verts, tris, vnorms) = match params.object {
        EdgeObject::Cube => hard_edge_cube(),
        EdgeObject::Torus => {
            let s = build_shape(DecimationShape::Torus);
            let n = smooth_normals(&s);
            (s.vertices, s.triangles, n)
        }
        EdgeObject::BumpySphere => {
            let s = build_shape(DecimationShape::BumpySphere);
            let n = smooth_normals(&s);
            (s.vertices, s.triangles, n)
        }
        EdgeObject::Icosphere => {
            let s = build_shape(DecimationShape::Icosphere);
            let n = smooth_normals(&s);
            (s.vertices, s.triangles, n)
        }
    };

    let bg_depth = 8.0_f32;
    let mut depth_buf = vec![bg_depth; w * h];
    let mut normal_buf = vec![[0.0_f32; 3]; w * h];
    let mut hit_buf = vec![false; w * h];
    let mut albedo_buf = vec![[0.10_f32, 0.13, 0.18]; w * h];

    let cam_z = 3.15_f64;
    let focal = 0.92 * h as f64;
    let cx = 0.5 * w as f64;
    let cy = 0.5 * h as f64;
    let obj_tint = match params.object {
        EdgeObject::Cube => [0.42_f32, 0.68, 0.95],
        EdgeObject::Torus => [0.95_f32, 0.56, 0.34],
        EdgeObject::BumpySphere => [0.38_f32, 0.80, 0.68],
        EdgeObject::Icosphere => [0.68_f32, 0.58, 0.95],
    };

    // Transform vertices and normals to view space.
    let mut view_v = Vec::with_capacity(verts.len());
    let mut view_n = Vec::with_capacity(vnorms.len());
    let mut proj = Vec::with_capacity(verts.len());
    for (v, n) in verts.iter().zip(&vnorms) {
        let vp = rotate_point(*v, params.yaw, params.pitch);
        let vn = rotate_point(*n, params.yaw, params.pitch);
        let z = (cam_z - vp[2]).max(0.25);
        let sx = (cx + vp[0] * focal / z) as f32;
        let sy = (cy - vp[1] * focal / z) as f32;
        view_v.push(vp);
        view_n.push([vn[0] as f32, vn[1] as f32, vn[2] as f32]);
        proj.push((sx, sy, z as f32));
    }

    // Subtle background sky gradient.
    for row in 0..h {
        let t = row as f32 / h as f32;
        for col in 0..w {
            albedo_buf[row * w + col] = [0.86 - 0.14 * t, 0.90 - 0.12 * t, 0.95 - 0.08 * t];
        }
    }

    let light_dir = {
        let (lx, ly, lz) = (0.48_f32, 0.68, 0.55);
        let l = (lx * lx + ly * ly + lz * lz).sqrt();
        [lx / l, ly / l, lz / l]
    };

    for &[i0, i1, i2] in &tris {
        let p0 = proj[i0];
        let p1 = proj[i1];
        let p2 = proj[i2];
        let area = edge_fn(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1);
        // Backface cull in screen space (Y points down so front CCW triangles have negative area).
        if area >= -1e-4 {
            continue;
        }
        let inv_area = 1.0 / area;

        let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as usize;
        let max_x = p0.0.max(p1.0).max(p2.0).ceil().min((w - 1) as f32) as usize;
        let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as usize;
        let max_y = p0.1.max(p1.1).max(p2.1).ceil().min((h - 1) as f32) as usize;

        let n0 = view_n[i0];
        let n1 = view_n[i1];
        let n2 = view_n[i2];
        let inv_z0 = 1.0 / p0.2;
        let inv_z1 = 1.0 / p1.2;
        let inv_z2 = 1.0 / p2.2;

        for row in min_y..=max_y {
            let py = row as f32 + 0.5;
            for col in min_x..=max_x {
                let px = col as f32 + 0.5;
                let w0 = edge_fn(p1.0, p1.1, p2.0, p2.1, px, py) * inv_area;
                let w1 = edge_fn(p2.0, p2.1, p0.0, p0.1, px, py) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let inv_z = w0 * inv_z0 + w1 * inv_z1 + w2 * inv_z2;
                let z = 1.0 / inv_z;
                let idx = row * w + col;
                if z >= depth_buf[idx] {
                    continue;
                }
                depth_buf[idx] = z;
                hit_buf[idx] = true;

                let nx = (w0 * n0[0] * inv_z0 + w1 * n1[0] * inv_z1 + w2 * n2[0] * inv_z2) * z;
                let ny = (w0 * n0[1] * inv_z0 + w1 * n1[1] * inv_z1 + w2 * n2[1] * inv_z2) * z;
                let nz = (w0 * n0[2] * inv_z0 + w1 * n1[2] * inv_z1 + w2 * n2[2] * inv_z2) * z;
                let nlen = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
                let n = [nx / nlen, ny / nlen, nz / nlen];
                normal_buf[idx] = n;

                let ndotl = (n[0] * light_dir[0] + n[1] * light_dir[1] + n[2] * light_dir[2])
                    .clamp(0.0, 1.0);
                let mut shade = 0.22 + 0.78 * ndotl;
                if params.ign_dither {
                    let jitter = (ign(col, row, 0.0) - 0.5) * 0.14;
                    shade = (shade + jitter).clamp(0.05, 1.0);
                }
                if params.toon_bands >= 2 {
                    let b = f32::from(params.toon_bands - 1);
                    shade = ((shade * b).round() / b).clamp(0.20, 1.0);
                }
                let rim = (1.0 - n[2].max(0.0)).powf(3.0) * 0.16;
                albedo_buf[idx] = [
                    (obj_tint[0] * shade + rim).clamp(0.0, 1.0),
                    (obj_tint[1] * shade + rim).clamp(0.0, 1.0),
                    (obj_tint[2] * shade + rim * 1.1).clamp(0.0, 1.0),
                ];
            }
        }
    }

    // Screen-space edge filter pass over depth & view-space normals.
    let mut rgba = vec![255u8; w * h * 4];
    let mut edge_pixels = 0usize;
    let mut depth_edges = 0usize;
    let mut normal_edges = 0usize;
    let depth_thresh = (1.6 / params.depth_sens.clamp(0.2, 8.0)).clamp(0.03, 2.5);
    let normal_thresh = (1.2 / params.normal_sens.clamp(0.2, 8.0)).clamp(0.05, 1.8);

    for row in 0..h {
        for col in 0..w {
            let idx = row * w + col;
            let mut d_grad = 0.0_f32;
            let mut n_grad = 0.0_f32;

            if row > 0 && row + 1 < h && col > 0 && col + 1 < w {
                let d = |ox: isize, oy: isize| {
                    depth_buf[(row as isize + oy) as usize * w + (col as isize + ox) as usize]
                };
                let nv = |ox: isize, oy: isize| {
                    normal_buf[(row as isize + oy) as usize * w + (col as isize + ox) as usize]
                };

                match params.operator {
                    EdgeOperator::Sobel => {
                        let gx = -d(-1, -1) + d(1, -1) - 2.0 * d(-1, 0) + 2.0 * d(1, 0) - d(-1, 1)
                            + d(1, 1);
                        let gy = -d(-1, -1) - 2.0 * d(0, -1) - d(1, -1)
                            + d(-1, 1)
                            + 2.0 * d(0, 1)
                            + d(1, 1);
                        d_grad = gx.hypot(gy);

                        let mut ng2 = 0.0_f32;
                        for ch in 0..3 {
                            let ngx = -nv(-1, -1)[ch] + nv(1, -1)[ch] - 2.0 * nv(-1, 0)[ch]
                                + 2.0 * nv(1, 0)[ch]
                                - nv(-1, 1)[ch]
                                + nv(1, 1)[ch];
                            let ngy = -nv(-1, -1)[ch] - 2.0 * nv(0, -1)[ch] - nv(1, -1)[ch]
                                + nv(-1, 1)[ch]
                                + 2.0 * nv(0, 1)[ch]
                                + nv(1, 1)[ch];
                            ng2 += ngx * ngx + ngy * ngy;
                        }
                        n_grad = ng2.sqrt();
                    }
                    EdgeOperator::RobertsCross => {
                        let d00 = d(0, 0);
                        let d11 = d(1, 1);
                        let d10 = d(1, 0);
                        let d01 = d(0, 1);
                        d_grad = (d00 - d11).hypot(d10 - d01) * 2.2;

                        let n00 = nv(0, 0);
                        let n11 = nv(1, 1);
                        let n10 = nv(1, 0);
                        let n01 = nv(0, 1);
                        let mut ng2 = 0.0_f32;
                        for ch in 0..3 {
                            let a = n00[ch] - n11[ch];
                            let b = n10[ch] - n01[ch];
                            ng2 += a * a + b * b;
                        }
                        n_grad = ng2.sqrt() * 2.2;
                    }
                }
            }

            let is_d = d_grad > depth_thresh;
            let is_n = hit_buf[idx] && n_grad > normal_thresh;
            let use_d = matches!(
                params.channel,
                EdgeChannel::DepthAndNormal | EdgeChannel::DepthOnly
            );
            let use_n = matches!(
                params.channel,
                EdgeChannel::DepthAndNormal | EdgeChannel::NormalOnly
            );
            let edge_d = use_d && is_d;
            let edge_n = use_n && is_n;
            let is_edge = edge_d || edge_n;
            if edge_d {
                depth_edges += 1;
            }
            if edge_n {
                normal_edges += 1;
            }
            if is_edge {
                edge_pixels += 1;
            }

            let rgb = match params.view {
                ShaderView::Composite => {
                    if is_edge {
                        [0.06_f32, 0.08, 0.12]
                    } else {
                        albedo_buf[idx]
                    }
                }
                ShaderView::EdgesOnly => {
                    if edge_d && edge_n {
                        [0.98, 0.98, 0.98]
                    } else if edge_d {
                        [0.20, 0.85, 0.98]
                    } else if edge_n {
                        [0.99, 0.62, 0.18]
                    } else {
                        [0.06, 0.08, 0.11]
                    }
                }
                ShaderView::Normals => {
                    if hit_buf[idx] {
                        let n = normal_buf[idx];
                        [n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5]
                    } else {
                        [0.08, 0.10, 0.14]
                    }
                }
                ShaderView::Depth => {
                    let norm_d = ((depth_buf[idx] - 1.8) / 3.4).clamp(0.0, 1.0);
                    let v = 1.0 - norm_d;
                    [v, v, v]
                }
                ShaderView::Albedo => albedo_buf[idx],
            };

            let o = idx * 4;
            rgba[o] = (rgb[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            rgba[o + 3] = 255;
        }
    }

    EdgeFrame {
        width: w,
        height: h,
        rgba,
        edge_pixels,
        depth_edges,
        normal_edges,
        triangles: tris.len(),
    }
}
