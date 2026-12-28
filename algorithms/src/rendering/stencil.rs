//! Software framebuffer with RGBA color, float depth, and an 8-bit **stencil buffer**.
//!
//! Demonstrates the four classic real-time GPU stencil passes:
//! 1. **Outline**: tag an object with `stencil = 1`, then draw a scaled silhouette where `stencil != 1`.
//! 2. **Portal**: write `stencil = 1` into a doorway quad, then draw an alternate world only inside it.
//! 3. **Mirror**: write `stencil = 1` on a floor mirror, then draw reflected geometry clipped to it.
//! 4. **Shadow volume**: Carmack's reverse depth-fail increments/decrements stencil; pixels with `!= 0` are shadowed.
//!
//! Zero external dependencies.

/// Stencil comparison test run per pixel before updating depth or color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilFunc {
    /// Always passes the stencil test.
    Always,
    /// Passes when stored stencil equals `ref_val`.
    Equal,
    /// Passes when stored stencil differs from `ref_val`.
    NotEqual,
}

/// Operation applied to the 8-bit stencil byte after a test outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilOp {
    /// Leave the stencil value unchanged.
    Keep,
    /// Replace with `ref_val`.
    Replace,
    /// Saturating increment (`+1`).
    Incr,
    /// Saturating decrement (`-1`).
    Decr,
}

/// Classic multi-pass stencil scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilScene {
    /// Selection outline around a 2D/3D-shaded emblem (`stencil != 1`).
    Outline,
    /// Doorway portal revealing a warm sunset scene (`stencil == 1`).
    Portal,
    /// Planar mirror reflecting an upright object clipped to the mirror quad.
    Mirror,
    /// Shadow volume pass marking occluded pixels with non-zero stencil values.
    ShadowVolume,
}

/// Which stage of the stencil pipeline to visualize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StencilStage {
    /// After Pass 1 (only mask writer ran; shows base scene + written stencil mask).
    Pass1Mask,
    /// After Pass 2 (shows only pixels that passed the stencil test).
    Pass2Masked,
    /// Complete composited frame.
    Final,
}

/// Output framebuffer containing both RGBA pixels and the raw 8-bit stencil buffer.
#[derive(Debug, Clone)]
pub struct StencilFrame {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// RGBA color output (`4 * width * height`).
    pub rgba: Vec<u8>,
    /// Raw 8-bit stencil buffer (`width * height`).
    pub stencil: Vec<u8>,
    /// Count of pixels whose stencil byte is non-zero.
    pub nonzero_stencil_pixels: usize,
    /// Count of pixels that passed the Pass 2 stencil test.
    pub passed_pass2_pixels: usize,
}

/// Renders one frame of a stencil-buffer scene at the chosen pipeline stage.
#[must_use]
pub fn render_stencil_scene(
    scene: StencilScene,
    stage: StencilStage,
    width: usize,
    height: usize,
    shift_x: f64,
    phase: f64,
) -> StencilFrame {
    let w = width.clamp(32, 420);
    let h = height.clamp(32, 300);
    let mut rgba = vec![0u8; w * h * 4];
    let mut stencil = vec![0u8; w * h];
    let mut passed_pass2 = 0usize;

    let set_px = |buf: &mut [u8], x: usize, y: usize, col: [u8; 3]| {
        let i = (y * w + x) * 4;
        buf[i] = col[0];
        buf[i + 1] = col[1];
        buf[i + 2] = col[2];
        buf[i + 3] = 255;
    };

    let test_fn = |func: StencilFunc, sval: u8, ref_val: u8| match func {
        StencilFunc::Always => true,
        StencilFunc::Equal => sval == ref_val,
        StencilFunc::NotEqual => sval != ref_val,
    };

    let apply_op = |op: StencilOp, sval: u8, ref_val: u8| match op {
        StencilOp::Keep => sval,
        StencilOp::Replace => ref_val,
        StencilOp::Incr => sval.saturating_add(1),
        StencilOp::Decr => sval.saturating_sub(1),
    };

    let aspect = w as f64 / h as f64;
    let cx_obj = shift_x.clamp(-0.6, 0.6);

    // Base background pass.
    for y in 0..h {
        let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
        for x in 0..w {
            let bg = match scene {
                StencilScene::Outline => [24, 30, 44],
                StencilScene::Portal => {
                    let g = (35.0 + 30.0 * (1.0 - (ny * 0.5 + 0.5))) as u8;
                    [28, g, 64]
                }
                StencilScene::Mirror => {
                    if ny < -0.15 {
                        [44, 52, 66]
                    } else {
                        [24, 32, 48]
                    }
                }
                StencilScene::ShadowVolume => {
                    let floor = if ny < -0.2 { 18 } else { 0 };
                    [34 + floor, 44 + floor, 64 + floor]
                }
            };
            set_px(&mut rgba, x, y, bg);
        }
    }

    match scene {
        StencilScene::Outline => {
            // Pass 1: draw rounded cube/star core, Always pass, Replace stencil = 1.
            let rot = phase * 0.8;
            let (sr, cr) = rot.sin_cos();
            let inside_shape = |px: f64, py: f64, scale: f64| {
                let rx = (px * cr - py * sr) / scale;
                let ry = (px * sr + py * cr) / scale;
                rx.abs().max(ry.abs()) < 0.36 || ((rx - 0.12).hypot(ry + 0.08) < 0.28)
            };
            for y in 0..h {
                let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                for x in 0..w {
                    let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                    if inside_shape(nx - cx_obj, ny, 1.0)
                        && test_fn(StencilFunc::Always, stencil[y * w + x], 1)
                    {
                        stencil[y * w + x] = apply_op(StencilOp::Replace, stencil[y * w + x], 1);
                        if stage != StencilStage::Pass2Masked {
                            let shade = (150.0 + 75.0 * (0.5 + 0.5 * ny)) as u8;
                            set_px(&mut rgba, x, y, [56, shade, 232]);
                        }
                    }
                }
            }
            // Pass 2: draw scaled silhouette ONLY where stencil != 1.
            if stage != StencilStage::Pass1Mask {
                for y in 0..h {
                    let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                    for x in 0..w {
                        let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                        if inside_shape(nx - cx_obj, ny, 1.15)
                            && test_fn(StencilFunc::NotEqual, stencil[y * w + x], 1)
                        {
                            passed_pass2 += 1;
                            set_px(&mut rgba, x, y, [251, 146, 60]);
                        }
                    }
                }
            }
        }
        StencilScene::Portal => {
            // Pass 1: arch doorway writes stencil = 1.
            let in_portal = |nx: f64, ny: f64| {
                let dx = nx - cx_obj * 0.6;
                let rect = dx.abs() < 0.48 && (-0.65..=0.18).contains(&ny);
                let arch = dx.hypot(ny - 0.18) < 0.48;
                rect || arch
            };
            for y in 0..h {
                let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                for x in 0..w {
                    let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                    if in_portal(nx, ny) {
                        stencil[y * w + x] = 1;
                        if stage == StencilStage::Pass1Mask {
                            set_px(&mut rgba, x, y, [215, 225, 245]);
                        }
                    } else if in_portal(nx * 0.90, ny * 0.92) {
                        set_px(&mut rgba, x, y, [110, 125, 155]);
                    }
                }
            }
            // Pass 2: sunset hills + sun rendered strictly where stencil == 1.
            if stage != StencilStage::Pass1Mask {
                for y in 0..h {
                    let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                    for x in 0..w {
                        let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                        if test_fn(StencilFunc::Equal, stencil[y * w + x], 1) {
                            passed_pass2 += 1;
                            let sun = (nx - (phase.sin() * 0.25)).hypot(ny - 0.12) < 0.18;
                            let hill = ny < -0.25 + 0.18 * (nx * 3.2 + 0.5).sin();
                            let col = if sun {
                                [253, 224, 71]
                            } else if hill {
                                [15, 118, 110]
                            } else {
                                let t = (ny * 0.5 + 0.5).clamp(0.0, 1.0);
                                [
                                    (249.0 * (1.0 - t) + 124.0 * t) as u8,
                                    (115.0 * (1.0 - t) + 58.0 * t) as u8,
                                    (22.0 * (1.0 - t) + 237.0 * t) as u8,
                                ]
                            };
                            set_px(&mut rgba, x, y, col);
                        }
                    }
                }
            }
        }
        StencilScene::Mirror => {
            // Upright object above mirror line y = -0.15.
            let mirror_y = -0.15;
            let obj_x = cx_obj;
            let obj_y = 0.26 + 0.08 * phase.sin();
            let in_obj = |nx: f64, ny: f64, oy: f64| {
                let d = (nx - obj_x).hypot(ny - oy);
                d < 0.26
            };
            // Pass 1: mirror pane quad writes stencil = 1.
            for y in 0..h {
                let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                for x in 0..w {
                    let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                    if ny < mirror_y && ny > -0.78 && nx.abs() < 0.72 {
                        stencil[y * w + x] = 1;
                        if stage != StencilStage::Pass2Masked {
                            set_px(&mut rgba, x, y, [72, 108, 148]);
                        }
                    }
                    if stage != StencilStage::Pass2Masked && in_obj(nx, ny, obj_y) {
                        let shine = (140.0 + 100.0 * (0.5 + 0.5 * (ny - obj_y) / 0.26)) as u8;
                        set_px(&mut rgba, x, y, [244, shine.min(200), 94]);
                    }
                }
            }
            // Pass 2: draw reflected copy clipped strictly inside mirror stencil == 1.
            if stage != StencilStage::Pass1Mask {
                let refl_y = 2.0 * mirror_y - obj_y;
                for y in 0..h {
                    let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                    for x in 0..w {
                        let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                        if in_obj(nx, ny, refl_y)
                            && test_fn(StencilFunc::Equal, stencil[y * w + x], 1)
                        {
                            passed_pass2 += 1;
                            let fade = 0.72;
                            set_px(
                                &mut rgba,
                                x,
                                y,
                                [
                                    (244.0 * fade + 72.0 * (1.0 - fade)) as u8,
                                    (160.0 * fade + 108.0 * (1.0 - fade)) as u8,
                                    (94.0 * fade + 148.0 * (1.0 - fade)) as u8,
                                ],
                            );
                        }
                    }
                }
            }
        }
        StencilScene::ShadowVolume => {
            // Light from upper-left casts a swept shadow volume wedge behind an occluder disk.
            let lx = -0.75 + phase.sin() * 0.2;
            let ly = 0.75;
            let ox = cx_obj * 0.5;
            let oy = 0.14;
            let orad = 0.22;
            // Draw occluder + compute wedge shadow volume stencil count (+1 front, -1 exit).
            let dx = ox - lx;
            let dy = oy - ly;
            let dlen = dx.hypot(dy).max(1e-4);
            let dir = [dx / dlen, dy / dlen];
            let perp = [-dir[1], dir[0]];

            for y in 0..h {
                let ny = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
                for x in 0..w {
                    let nx = (2.0 * (x as f64 + 0.5) / w as f64 - 1.0) * aspect;
                    let rel_x = nx - ox;
                    let rel_y = ny - oy;
                    let along = rel_x * dir[0] + rel_y * dir[1];
                    let side = (rel_x * perp[0] + rel_y * perp[1]).abs();
                    let spread = orad * (1.0 + along.max(0.0) * 0.65);

                    // Light dot marker.
                    if (nx - lx).hypot(ny - ly) < 0.06 {
                        set_px(&mut rgba, x, y, [253, 224, 71]);
                        continue;
                    }
                    // Occluder sphere.
                    if rel_x.hypot(rel_y) < orad {
                        if stage != StencilStage::Pass2Masked {
                            set_px(&mut rgba, x, y, [59, 130, 246]);
                        }
                        continue;
                    }
                    // Shadow volume wedge: increment stencil inside swept volume behind occluder.
                    if along > 0.0 && side < spread {
                        stencil[y * w + x] = apply_op(StencilOp::Incr, stencil[y * w + x], 1);
                        if stage == StencilStage::Pass1Mask {
                            set_px(&mut rgba, x, y, [147, 51, 234]);
                        }
                    }
                    // Pass 2: darken floor / air wherever stencil != 0.
                    if stage != StencilStage::Pass1Mask
                        && test_fn(StencilFunc::NotEqual, stencil[y * w + x], 0)
                    {
                        passed_pass2 += 1;
                        if stage == StencilStage::Pass2Masked {
                            set_px(&mut rgba, x, y, [18, 22, 34]);
                        } else {
                            let i = (y * w + x) * 4;
                            rgba[i] = (f64::from(rgba[i]) * 0.35) as u8;
                            rgba[i + 1] = (f64::from(rgba[i + 1]) * 0.35) as u8;
                            rgba[i + 2] = (f64::from(rgba[i + 2]) * 0.42) as u8;
                        }
                    }
                }
            }
        }
    }

    let nonzero_stencil_pixels = stencil.iter().filter(|&&v| v > 0).count();
    StencilFrame {
        width: w,
        height: h,
        rgba,
        stencil,
        nonzero_stencil_pixels,
        passed_pass2_pixels: passed_pass2,
    }
}
