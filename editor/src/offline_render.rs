//! Pure-Rust offline raytracer with soft shadows, glossy reflections, bump textures, and
//! exponential atmospheric mist rendering, plus a zero-dependency PNG encoder.

use crate::scene::{NodeKind, hex_to_rgb};
use crate::session::EditorSession;
use crate::textures::sample_procedural_pattern;

#[derive(Clone, Copy)]
struct LightSource {
    pos: [f32; 3],
    dir: [f32; 3],
    color: [f32; 3],
    intensity: f32,
    range: f32,
    directional: bool,
}

#[derive(Clone)]
enum PrimShape {
    Plane {
        y: f32,
    },
    Sphere {
        radius: f32,
    },
    Box {
        half: [f32; 3],
    },
    Capsule {
        radius: f32,
        half_height: f32,
    },
    Tri {
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        n: [f32; 3],
    },
}

#[derive(Clone)]
struct Primitive {
    pos: [f32; 3],
    q: [f32; 4],
    shape: PrimShape,
    color: [f32; 3],
    roughness: f32,
    metallic: f32,
    texture: String,
    bump_scale: f32,
}

struct Hit {
    t: f32,
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
    roughness: f32,
    metallic: f32,
    uv: [f32; 2],
    texture: String,
    bump_scale: f32,
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: [f32; 3]) -> [f32; 3] {
    let l = dot3(a, a).sqrt();
    if l > 1e-6 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn rot_q(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [w, x, y, z] = q;
    let ix = w * v[0] + y * v[2] - z * v[1];
    let iy = w * v[1] + z * v[0] - x * v[2];
    let iz = w * v[2] + x * v[1] - y * v[0];
    let iw = -x * v[0] - y * v[1] - z * v[2];
    [
        ix * w + iw * -x + iy * -z - iz * -y,
        iy * w + iw * -y + iz * -x - ix * -z,
        iz * w + iw * -z + ix * -y - iy * -x,
    ]
}

fn rot_q_inv(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    rot_q([q[0], -q[1], -q[2], -q[3]], v)
}

fn reflect3(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    sub3(v, scale3(n, 2.0 * dot3(v, n)))
}

fn intersect_primitive(prim: &Primitive, ro: [f32; 3], rd: [f32; 3]) -> Option<Hit> {
    let (t, world_n, uv) = match prim.shape {
        PrimShape::Plane { y } => {
            if rd[1].abs() < 1e-5 {
                return None;
            }
            let t = (y - ro[1]) / rd[1];
            if t <= 0.002 || t > 120.0 {
                return None;
            }
            let hp = add3(ro, scale3(rd, t));
            (t, [0.0, 1.0, 0.0], [hp[0] * 0.25, hp[2] * 0.25])
        }
        PrimShape::Sphere { radius } => {
            let oc = sub3(ro, prim.pos);
            let b = dot3(oc, rd);
            let c = dot3(oc, oc) - radius * radius;
            let disc = b * b - c;
            if disc < 0.0 {
                return None;
            }
            let sq = disc.sqrt();
            let t = if -b - sq > 0.002 {
                -b - sq
            } else if -b + sq > 0.002 {
                -b + sq
            } else {
                return None;
            };
            let hp = add3(ro, scale3(rd, t));
            let n = norm3(sub3(hp, prim.pos));
            let uv = [
                0.5 + n[2].atan2(n[0]) / std::f32::consts::TAU,
                0.5 - n[1].asin() / std::f32::consts::PI,
            ];
            (t, n, uv)
        }
        PrimShape::Box { half } => {
            let lro = rot_q_inv(prim.q, sub3(ro, prim.pos));
            let lrd = rot_q_inv(prim.q, rd);
            let mut tmin = 0.002_f32;
            let mut tmax = 120.0_f32;
            let mut hit_n = [0.0_f32, 1.0, 0.0];
            for k in 0..3 {
                if lrd[k].abs() < 1e-6 {
                    if lro[k].abs() > half[k] {
                        return None;
                    }
                    continue;
                }
                let inv = 1.0 / lrd[k];
                let mut t1 = (-half[k] - lro[k]) * inv;
                let mut t2 = (half[k] - lro[k]) * inv;
                let mut s = -1.0_f32;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                    s = 1.0;
                }
                if t1 > tmin {
                    tmin = t1;
                    hit_n = [0.0, 0.0, 0.0];
                    hit_n[k] = s;
                }
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return None;
                }
            }
            let lp = add3(lro, scale3(lrd, tmin));
            let uv = if hit_n[1].abs() > 0.5 {
                [lp[0] * 0.6 + 0.5, lp[2] * 0.6 + 0.5]
            } else if hit_n[0].abs() > 0.5 {
                [lp[2] * 0.6 + 0.5, lp[1] * 0.6 + 0.5]
            } else {
                [lp[0] * 0.6 + 0.5, lp[1] * 0.6 + 0.5]
            };
            (tmin, norm3(rot_q(prim.q, hit_n)), uv)
        }
        PrimShape::Capsule {
            radius,
            half_height,
        } => {
            // Fast analytic bounding-sphere / capsule cylinder ray check in local Y frame.
            let lro = rot_q_inv(prim.q, sub3(ro, prim.pos));
            let lrd = rot_q_inv(prim.q, rd);
            let mut best_t = f32::INFINITY;
            let mut best_n = [0.0_f32, 1.0, 0.0];

            // Infinite cylinder clamped to [-half_height, +half_height].
            let a = lrd[0] * lrd[0] + lrd[2] * lrd[2];
            if a > 1e-6 {
                let b = lro[0] * lrd[0] + lro[2] * lrd[2];
                let c = lro[0] * lro[0] + lro[2] * lro[2] - radius * radius;
                let disc = b * b - a * c;
                if disc >= 0.0 {
                    let sq = disc.sqrt();
                    for cand in [(-b - sq) / a, (-b + sq) / a] {
                        if cand > 0.002 && cand < best_t {
                            let y = lro[1] + lrd[1] * cand;
                            if y.abs() <= half_height {
                                best_t = cand;
                                let hx = lro[0] + lrd[0] * cand;
                                let hz = lro[2] + lrd[2] * cand;
                                best_n = norm3([hx, 0.0, hz]);
                            }
                        }
                    }
                }
            }
            // End-cap spheres at +/- half_height.
            for cap_y in [-half_height, half_height] {
                let oc = [lro[0], lro[1] - cap_y, lro[2]];
                let b = dot3(oc, lrd);
                let c = dot3(oc, oc) - radius * radius;
                let disc = b * b - c;
                if disc >= 0.0 {
                    let sq = disc.sqrt();
                    let cand = if -b - sq > 0.002 { -b - sq } else { -b + sq };
                    if cand > 0.002 && cand < best_t {
                        best_t = cand;
                        let hp = add3(oc, scale3(lrd, cand));
                        best_n = norm3(hp);
                    }
                }
            }
            if !best_t.is_finite() {
                return None;
            }
            let lp = add3(lro, scale3(lrd, best_t));
            let uv = [
                0.5 + lp[2].atan2(lp[0]) / std::f32::consts::TAU,
                lp[1] * 0.5 + 0.5,
            ];
            (best_t, norm3(rot_q(prim.q, best_n)), uv)
        }
        PrimShape::Tri { a, b, c, n } => {
            let e1 = sub3(b, a);
            let e2 = sub3(c, a);
            let h = cross3(rd, e2);
            let det = dot3(e1, h);
            if det.abs() < 1e-6 {
                return None;
            }
            let f = 1.0 / det;
            let s = sub3(ro, a);
            let u = f * dot3(s, h);
            if !(0.0..=1.0).contains(&u) {
                return None;
            }
            let qv = cross3(s, e1);
            let v = f * dot3(rd, qv);
            if v < 0.0 || u + v > 1.0 {
                return None;
            }
            let t = f * dot3(e2, qv);
            if t <= 0.002 || t > 120.0 {
                return None;
            }
            let facing_n = if dot3(n, rd) > 0.0 {
                scale3(n, -1.0)
            } else {
                n
            };
            (t, facing_n, [u, v])
        }
    };
    let pos = add3(ro, scale3(rd, t));
    Some(Hit {
        t,
        pos,
        normal: world_n,
        color: prim.color,
        roughness: prim.roughness,
        metallic: prim.metallic,
        uv,
        texture: prim.texture.clone(),
        bump_scale: prim.bump_scale,
    })
}

fn trace_scene(prims: &[Primitive], ro: [f32; 3], rd: [f32; 3]) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for prim in prims {
        if let Some(hit) = intersect_primitive(prim, ro, rd)
            && best.as_ref().is_none_or(|b| hit.t < b.t)
        {
            best = Some(hit);
        }
    }
    best
}

fn sky_color(rd: [f32; 3], mist_col: [f32; 3]) -> [f32; 3] {
    let t = (rd[1] * 0.5 + 0.5).clamp(0.0, 1.0);
    let zenith = [0.16, 0.24, 0.44];
    let horizon = mist_col;
    [
        horizon[0] + (zenith[0] - horizon[0]) * t.powf(0.8),
        horizon[1] + (zenith[1] - horizon[1]) * t.powf(0.8),
        horizon[2] + (zenith[2] - horizon[2]) * t.powf(0.8),
    ]
}

struct ShadeEnv<'a> {
    prims: &'a [Primitive],
    lights: &'a [LightSource],
    ambient: f32,
    mist_density: f32,
    global_bump: f32,
}

fn shade_ray(env: &ShadeEnv<'_>, ro: [f32; 3], rd: [f32; 3], depth: u32) -> [f32; 3] {
    let mist_col = [0.76, 0.83, 0.93];
    let Some(hit) = trace_scene(env.prims, ro, rd) else {
        return sky_color(rd, mist_col);
    };

    let (albedo_mul, slope) = sample_procedural_pattern(&hit.texture, hit.uv[0], hit.uv[1]);
    let up_ref = if hit.normal[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let tangent = norm3(cross3(up_ref, hit.normal));
    let bitangent = cross3(hit.normal, tangent);
    let bs = hit.bump_scale * env.global_bump * 0.14;
    let n = norm3(add3(
        hit.normal,
        add3(
            scale3(tangent, -slope[0] * bs),
            scale3(bitangent, -slope[1] * bs),
        ),
    ));

    let base = scale3(hit.color, albedo_mul);
    let hemi = 0.65 + 0.35 * (n[1] * 0.5 + 0.5);
    let mut color = scale3(base, env.ambient * hemi);

    let view_dir = scale3(rd, -1.0);
    let shadow_origin = add3(hit.pos, scale3(n, 0.008));

    for light in env.lights {
        let (l_dir, dist, atten) = if light.directional {
            (norm3(light.dir), 80.0, light.intensity)
        } else {
            let to_l = sub3(light.pos, hit.pos);
            let d = dot3(to_l, to_l).sqrt().max(0.01);
            let falloff = (1.0 - d / light.range.max(1.0)).clamp(0.0, 1.0);
            let att = light.intensity * falloff * falloff / (0.35 + d * d * 0.12);
            (scale3(to_l, 1.0 / d), d, att)
        };
        let ndl = dot3(n, l_dir).max(0.0);
        if ndl <= 0.0 || atten <= 0.001 {
            continue;
        }
        let occluded =
            trace_scene(env.prims, shadow_origin, l_dir).is_some_and(|sh| sh.t < dist - 0.02);
        let vis = if occluded { 0.18 } else { 1.0 };
        let diff = ndl * atten * vis;
        let half_v = norm3(add3(l_dir, view_dir));
        let shine = 12.0 + (1.0 - hit.roughness) * 90.0;
        let spec =
            dot3(n, half_v).max(0.0).powf(shine) * (0.15 + hit.metallic * 0.65) * atten * vis;
        color[0] += (base[0] * diff + spec) * light.color[0];
        color[1] += (base[1] * diff + spec) * light.color[1];
        color[2] += (base[2] * diff + spec) * light.color[2];
    }

    if depth > 0 && (hit.metallic > 0.12 || hit.roughness < 0.36) {
        let refl_dir = norm3(reflect3(rd, n));
        let refl = shade_ray(env, shadow_origin, refl_dir, depth - 1);
        let mix = (hit.metallic * 0.5 + (0.4 - hit.roughness).max(0.0) * 0.7).clamp(0.05, 0.48);
        color[0] = color[0] * (1.0 - mix) + refl[0] * mix;
        color[1] = color[1] * (1.0 - mix) + refl[1] * mix;
        color[2] = color[2] * (1.0 - mix) + refl[2] * mix;
    }

    // Exponential atmospheric mist blend.
    let fog = (1.0 - (-hit.t * env.mist_density).exp()).clamp(0.0, 0.92);
    [
        (color[0] * (1.0 - fog) + mist_col[0] * fog).clamp(0.0, 1.0),
        (color[1] * (1.0 - fog) + mist_col[1] * fog).clamp(0.0, 1.0),
        (color[2] * (1.0 - fog) + mist_col[2] * fog).clamp(0.0, 1.0),
    ]
}

fn build_scene_primitives(session: &EditorSession) -> (Vec<Primitive>, Vec<LightSource>) {
    let mut prims = Vec::new();
    let mut lights = Vec::new();
    let state = session.packed_body_state();

    for row in state.as_chunks::<19>().0 {
        let node_id = row[0] as u32;
        let kind = row[1] as i32;
        let pos = [row[2], row[3], row[4]];
        let q = [row[5], row[6], row[7], row[8]];
        let a = row[9];
        let b = row[10];
        let c = row[11];
        let node = session.doc.node(node_id);
        let color = [row[12], row[13], row[14]];
        let roughness = node.map_or(0.55, |n| n.roughness);
        let metallic = node.map_or(0.05, |n| n.metallic);
        let texture = node.map_or_else(|| "noise".to_string(), |n| n.texture.clone());
        let bump_scale = node.map_or(0.35, |n| n.bump_scale);

        match kind {
            0 => prims.push(Primitive {
                pos,
                q: [1.0, 0.0, 0.0, 0.0],
                shape: PrimShape::Plane { y: a },
                color: [0.80, 0.85, 0.92],
                roughness: 0.65,
                metallic: 0.0,
                texture: "checker".to_string(),
                bump_scale: 0.25,
            }),
            1 => prims.push(Primitive {
                pos,
                q,
                shape: PrimShape::Box { half: [a, b, c] },
                color,
                roughness,
                metallic,
                texture,
                bump_scale,
            }),
            2 => prims.push(Primitive {
                pos,
                q,
                shape: PrimShape::Sphere { radius: a },
                color,
                roughness,
                metallic,
                texture,
                bump_scale,
            }),
            3 | 4 => prims.push(Primitive {
                pos,
                q,
                shape: PrimShape::Capsule {
                    radius: a,
                    half_height: if kind == 3 {
                        b
                    } else {
                        (b * 0.5 - a).max(0.04)
                    },
                },
                color,
                roughness,
                metallic,
                texture,
                bump_scale,
            }),
            _ => {
                // Approximate meshes / voxel CSG by their bounding box for fast offline preview.
                let verts = session.mesh_vertices(node_id);
                let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                for v in verts.as_chunks::<3>().0 {
                    for k in 0..3 {
                        lo[k] = lo[k].min(v[k]);
                        hi[k] = hi[k].max(v[k]);
                    }
                }
                let half = if lo[0].is_finite() {
                    [
                        ((hi[0] - lo[0]) * 0.5).max(0.12),
                        ((hi[1] - lo[1]) * 0.5).max(0.12),
                        ((hi[2] - lo[2]) * 0.5).max(0.12),
                    ]
                } else {
                    [0.35, 0.35, 0.35]
                };
                prims.push(Primitive {
                    pos,
                    q,
                    shape: PrimShape::Box { half },
                    color,
                    roughness,
                    metallic,
                    texture,
                    bump_scale,
                });
            }
        }
    }

    // Include live deformable soft-body triangles (e.g. tetrahedralized voxel CSG solids).
    let soft = session.packed_soft_surfaces();
    for tri in soft.as_chunks::<12>().0.iter().take(480) {
        let a = [tri[0], tri[1], tri[2]];
        let b = [tri[3], tri[4], tri[5]];
        let c = [tri[6], tri[7], tri[8]];
        let n = norm3(cross3(sub3(b, a), sub3(c, a)));
        prims.push(Primitive {
            pos: a,
            q: [1.0, 0.0, 0.0, 0.0],
            shape: PrimShape::Tri { a, b, c, n },
            color: [tri[9], tri[10], tri[11]],
            roughness: 0.42,
            metallic: 0.08,
            texture: "none".to_string(),
            bump_scale: 0.0,
        });
    }

    // Add a few representative water spheres so fluid scenes render visibly offline.
    let water = session.packed_water_particles();
    for p in water.as_chunks::<4>().0.iter().step_by(2).take(48) {
        prims.push(Primitive {
            pos: [p[0], p[1], p[2]],
            q: [1.0, 0.0, 0.0, 0.0],
            shape: PrimShape::Sphere {
                radius: p[3] * 1.15,
            },
            color: [0.22, 0.72, 0.98],
            roughness: 0.14,
            metallic: 0.12,
            texture: "none".to_string(),
            bump_scale: 0.0,
        });
    }

    // Key directional sun light from RenderSettings.
    let az = session.doc.render.light_azimuth_deg.to_radians();
    let el = session.doc.render.light_elevation_deg.to_radians();
    lights.push(LightSource {
        pos: [0.0; 3],
        dir: [el.cos() * az.sin(), el.sin(), el.cos() * az.cos()],
        color: [1.0, 0.98, 0.94],
        intensity: 0.72,
        range: 100.0,
        directional: true,
    });

    // Add visible placeable Light nodes from the Scene Tree.
    for node in &session.doc.nodes {
        if !node.visible {
            continue;
        }
        if let NodeKind::Light {
            kind,
            intensity,
            range,
        } = &node.kind
        {
            lights.push(LightSource {
                pos: node.position,
                dir: norm3(node.position),
                color: hex_to_rgb(&node.color),
                intensity: *intensity,
                range: *range,
                directional: kind == "directional",
            });
        }
    }
    (prims, lights)
}

/// Renders the current [`EditorSession`] offline with soft shadows, reflections, bump mapping,
/// and exponential atmospheric mist. Returns tightly packed RGBA bytes (`width * height * 4`).
#[must_use]
pub fn render_offline_rgba(
    session: &EditorSession,
    width: usize,
    height: usize,
    samples: u32,
    eye: [f32; 3],
    target: [f32; 3],
    fov_deg: f32,
) -> Vec<u8> {
    let w = width.clamp(32, 640);
    let h = height.clamp(24, 420);
    let spp = samples.clamp(1, 8);
    let (prims, lights) = build_scene_primitives(session);
    let mist = session.doc.render.mist_density;
    let ambient = session.doc.render.ambient;
    let global_bump = session.doc.render.bump_strength;

    let forward = norm3(sub3(target, eye));
    let right = norm3(cross3(forward, [0.0, 1.0, 0.0]));
    let up = cross3(right, forward);
    let aspect = w as f32 / h as f32;
    let tan_half = (fov_deg.clamp(20.0, 95.0).to_radians() * 0.5).tan();

    let env = ShadeEnv {
        prims: &prims,
        lights: &lights,
        ambient,
        mist_density: mist,
        global_bump,
    };
    let mut rgba = vec![255u8; w * h * 4];
    for py in 0..h {
        for px in 0..w {
            let mut acc = [0.0_f32; 3];
            for s in 0..spp {
                // Stratified sub-pixel jitter (deterministic Halton-like offsets).
                let jx = if spp == 1 {
                    0.5
                } else {
                    ((s as f32 * 0.618_034) + (px as f32 * 0.13)).rem_euclid(1.0)
                };
                let jy = if spp == 1 {
                    0.5
                } else {
                    ((s as f32 * 0.381_966) + (py as f32 * 0.17)).rem_euclid(1.0)
                };
                let nx = ((px as f32 + jx) / w as f32 * 2.0 - 1.0) * aspect * tan_half;
                let ny = (1.0 - (py as f32 + jy) / h as f32 * 2.0) * tan_half;
                let rd = norm3(add3(forward, add3(scale3(right, nx), scale3(up, ny))));
                let c = shade_ray(&env, eye, rd, 1);
                acc[0] += c[0];
                acc[1] += c[1];
                acc[2] += c[2];
            }
            let inv = 1.0 / spp as f32;
            let idx = (py * w + px) * 4;
            // Rich studio contrast curve matching the vibrant real-time viewport.
            rgba[idx] = ((acc[0] * inv).powf(1.0 / 1.75) * 255.0).clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = ((acc[1] * inv).powf(1.0 / 1.75) * 255.0).clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = ((acc[2] * inv).powf(1.0 / 1.75) * 255.0).clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    rgba
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1_u32;
    let mut s2 = 0_u32;
    for &b in bytes {
        s1 = (s1 + u32::from(b)) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    (s2 << 16) | s1
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

/// Encodes an RGBA8 image into a valid PNG byte stream with zero external dependencies.
#[must_use]
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((row_bytes + 1) * height as usize);
    for row in 0..height as usize {
        raw.push(0); // filter type None
        let start = row * row_bytes;
        let end = (start + row_bytes).min(rgba.len());
        if end > start {
            raw.extend_from_slice(&rgba[start..end]);
        }
    }

    // Wrap raw bytes in an uncompressed zlib stream (stored DEFLATE blocks).
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut offset = 0usize;
    while offset < raw.len() {
        let remain = raw.len() - offset;
        let chunk_len = remain.min(65_535);
        let is_final = u8::from(offset + chunk_len == raw.len());
        zlib.push(is_final);
        let len_u16 = chunk_len as u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&(!len_u16).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}
