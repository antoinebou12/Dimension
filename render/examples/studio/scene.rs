//! A scene that shows what the studio renderer can do.

use render::studio::{
    Eye, Frame, Instance, Light, LightKind, Material, MeshData, MeshId, MeshVertex, OverlayVertex,
    Particle, StudioRenderer, ViewSettings,
};
use std::f32::consts::{PI, TAU};

fn vertex(position: [f32; 3], normal: [f32; 3], tangent: [f32; 3], uv: [f32; 2]) -> MeshVertex {
    MeshVertex {
        position,
        normal,
        tangent: [tangent[0], tangent[1], tangent[2], 1.0],
        uv,
        color: [1.0; 4],
    }
}

/// Triangles of a lattice with `columns` times `rows` cells.
fn lattice(columns: u32, rows: u32) -> Vec<u32> {
    (0..rows)
        .flat_map(|y| (0..columns).map(move |x| y * (columns + 1) + x))
        .flat_map(|a| {
            let below = a + columns + 1;
            [a, below, a + 1, a + 1, below, below + 1]
        })
        .collect()
}

pub fn ball(columns: u32, rows: u32) -> MeshData {
    let mut vertices = Vec::new();
    for y in 0..=rows {
        let (sine, cosine) = (PI * y as f32 / rows as f32).sin_cos();
        for x in 0..=columns {
            let u = x as f32 / columns as f32;
            let (south, east) = (TAU * u).sin_cos();
            let n = [sine * east, cosine, -sine * south];
            let place = n.map(|v| 0.5 * v);
            let tangent = [-south, 0.0, -east];
            vertices.push(vertex(place, n, tangent, [u * 2.0, y as f32 / rows as f32]));
        }
    }
    MeshData {
        vertices,
        indices: lattice(columns, rows),
    }
}

pub fn torus(radius: f32, thickness: f32) -> MeshData {
    let (columns, rows) = (96, 40);
    let mut vertices = Vec::new();
    for y in 0..=rows {
        let (rise, reach) = (-TAU * y as f32 / rows as f32).sin_cos();
        for x in 0..=columns {
            let (sine, cosine) = (TAU * x as f32 / columns as f32).sin_cos();
            let n = [reach * cosine, rise, -reach * sine];
            let away = radius + thickness * reach;
            vertices.push(vertex(
                [away * cosine, thickness * rise, -away * sine],
                n,
                [-sine, 0.0, -cosine],
                [6.0 * x as f32 / columns as f32, y as f32 / rows as f32],
            ));
        }
    }
    MeshData {
        vertices,
        indices: lattice(columns, rows),
    }
}

/// A box of size 1 whose faces repeat their texture `repeat` times.
pub fn cube(repeat: f32) -> MeshData {
    let mut mesh = MeshData::default();
    for (n, t) in [
        ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, -1.0], [-1.0, 0.0, 0.0]),
    ] {
        let up: [f32; 3] = [
            n[1] * t[2] - n[2] * t[1],
            n[2] * t[0] - n[0] * t[2],
            n[0] * t[1] - n[1] * t[0],
        ];
        let first = mesh.vertices.len() as u32;
        for (u, v) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
            let place = std::array::from_fn(|i| 0.5 * n[i] + (u - 0.5) * t[i] + (0.5 - v) * up[i]);
            mesh.vertices
                .push(vertex(place, n, t, [u * repeat, v * repeat]));
        }
        mesh.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    mesh
}

/// A soft studio: a bright ceiling light, a window, and a warm ground.
pub fn sky(width: u32, height: u32) -> Vec<f32> {
    let lamp = |d: [f32; 3], middle: [f32; 3], size: f32, edge: f32| {
        let along: f32 = (0..3).map(|i| d[i] * middle[i]).sum();
        let size_of = middle.iter().map(|v| v * v).sum::<f32>().sqrt();
        ((along / size_of - size.cos()) / edge).clamp(0.0, 1.0)
    };
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        let (sine, cosine) = (PI * (y as f32 + 0.5) / height as f32).sin_cos();
        for x in 0..width {
            let (east, north) = (TAU * ((x as f32 + 0.5) / width as f32 - 0.5)).sin_cos();
            let d = [sine * east, cosine, -sine * north];
            let t = (d[1] * 0.5 + 0.5).powf(0.8);
            let base = [0.10 + 0.10 * t, 0.10 + 0.17 * t, 0.12 + 0.30 * t];
            let ground = (1.0 - (d[1] * 6.0 + 1.0).clamp(0.0, 1.0)) * 0.75;
            let ceiling = 3.2 * lamp(d, [-0.4, 1.0, -0.2], 0.42, 0.02);
            let window = 5.0 * lamp(d, [1.0, 0.35, 0.5], 0.26, 0.012);
            rgb.extend([
                base[0] * (1.0 - ground) + 0.10 * ground + ceiling + 0.8 * window,
                base[1] * (1.0 - ground) + 0.09 * ground + ceiling + 0.9 * window,
                base[2] * (1.0 - ground) + 0.08 * ground + ceiling + window,
            ]);
        }
    }
    rgb
}

fn placed(scale: [f32; 3], turn: f32, at: [f32; 3]) -> [[f32; 4]; 4] {
    let (s, c) = turn.sin_cos();
    [
        [c * scale[0], 0.0, -s * scale[0], 0.0],
        [0.0, scale[1], 0.0, 0.0],
        [s * scale[2], 0.0, c * scale[2], 0.0],
        [at[0], at[1], at[2], 1.0],
    ]
}

fn instance(id: u32, mesh: MeshId, transform: [[f32; 4]; 4], material: Material) -> Instance {
    let hue = id as f32 * 2.4;
    Instance {
        id,
        mesh,
        transform,
        material,
        tint: [0.0, 2.1, 4.2].map(|shift| 0.45 + 0.4 * (hue + shift).cos()),
        casts_shadow: true,
        decal: false,
    }
}

fn texture(size: u32, texel: impl Fn(f32, f32) -> [f32; 4]) -> Vec<u8> {
    (0..size * size)
        .flat_map(|i| {
            texel(
                (i % size) as f32 / size as f32,
                (i / size) as f32 / size as f32,
            )
        })
        .map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        .collect()
}

/// Height of tiles with round edges, repeating at 1.
fn tile_height(u: f32, v: f32) -> f32 {
    let edge = |x: f32| {
        let x = (x.rem_euclid(1.0) - 0.5).abs() * 2.0;
        1.0 - ((x - 0.93) / 0.07).clamp(0.0, 1.0).powi(2)
    };
    edge(u) * edge(v)
}

/// Everything to draw, with its uploaded meshes and textures.
pub struct Scene {
    pub instances: Vec<Instance>,
    pub lights: Vec<Light>,
    pub particles: Vec<Particle>,
    pub lines: Vec<OverlayVertex>,
    pub handle_lines: Vec<OverlayVertex>,
    pub handles: Vec<OverlayVertex>,
    pub selected: Vec<u32>,
}

impl Scene {
    pub fn new(renderer: &mut StudioRenderer) -> Self {
        let round = renderer.add_mesh(&ball(96, 48));
        let square = renderer.add_mesh(&cube(1.0));
        let floor = renderer.add_mesh(&cube(8.0));
        let ring = renderer.add_mesh(&torus(0.42, 0.15));

        let size = 256;
        let checks = renderer.add_texture(
            size,
            size,
            &texture(size, |u, v| {
                let odd = ((u * 2.0) as u32 + (v * 2.0) as u32) % 2 == 1;
                if odd {
                    [0.93, 0.92, 0.90, 1.0]
                } else {
                    [0.86, 0.85, 0.83, 1.0]
                }
            }),
            true,
        );
        let bumps = renderer.add_texture(
            size,
            size,
            &texture(size, |u, v| {
                let step = 1.0 / size as f32;
                let (u, v) = (u * 2.0, v * 2.0);
                let x = tile_height(u - step, v) - tile_height(u + step, v);
                // Green is up, but v goes down.
                let y = tile_height(u, v + step) - tile_height(u, v - step);
                let size = (x * x + y * y + 1.0).sqrt();
                [
                    0.5 + 0.5 * x / size,
                    0.5 + 0.5 * y / size,
                    0.5 + 0.5 / size,
                    1.0,
                ]
            }),
            false,
        );
        let ring_decal = renderer.add_texture(
            size,
            size,
            &texture(size, |u, v| {
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                let band = (1.0 - ((r - 0.38).abs() - 0.05) * 60.0).clamp(0.0, 1.0);
                let dot = (1.0 - (r - 0.16) * 60.0).clamp(0.0, 1.0);
                [0.95, 0.35, 0.15, band.max(dot)]
            }),
            true,
        );

        let plain = Material::default();
        let mut instances = vec![instance(
            1,
            floor,
            placed([16.0, 0.2, 16.0], 0.0, [0.0, -0.1, 0.0]),
            Material {
                base_color: [0.30, 0.31, 0.34, 1.0],
                roughness: 0.45,
                base_map: Some(checks),
                normal_map: Some(bumps),
                ..plain
            },
        )];
        for i in 0..7 {
            let roughness = 1.0 - i as f32 / 6.0;
            let x = (i as f32 - 3.0) * 1.15;
            let metal = Material {
                base_color: [1.0, 0.71, 0.29, 1.0],
                metallic: 1.0,
                roughness,
                ..plain
            };
            let plastic = Material {
                base_color: [0.70, 0.035, 0.045, 1.0],
                roughness,
                ..plain
            };
            let at = |z| placed([1.0; 3], 0.0, [x, 0.5, z]);
            instances.push(instance(10 + i, round, at(-1.4), metal));
            instances.push(instance(20 + i, round, at(-0.1), plastic));
        }
        let paint = Material {
            base_color: [0.02, 0.10, 0.42, 1.0],
            metallic: 0.6,
            roughness: 0.5,
            clearcoat: 1.0,
            clearcoat_roughness: 0.04,
            ..plain
        };
        let glass = Material {
            base_color: [0.75, 0.93, 0.95, 0.18],
            roughness: 0.04,
            ..plain
        };
        let glowing = Material {
            base_color: [0.02, 0.02, 0.02, 1.0],
            emissive: [9.0, 3.2, 0.7],
            ..plain
        };
        let crate_material = Material {
            base_color: [0.42, 0.55, 0.38, 1.0],
            roughness: 0.6,
            normal_map: Some(bumps),
            ..plain
        };
        let box_at = placed([1.1; 3], 0.5, [-3.0, 0.55, 1.6]);
        instances.push(instance(40, square, box_at, crate_material));
        instances.push(instance(
            41,
            ring,
            placed([1.15; 3], 0.0, [-1.2, 0.18, 1.5]),
            paint,
        ));
        instances.push(instance(
            42,
            round,
            placed([1.1; 3], 0.0, [3.3, 0.55, 1.5]),
            glass,
        ));
        instances.push(instance(
            43,
            round,
            placed([0.36; 3], 0.0, [-0.05, 0.18, 2.3]),
            glowing,
        ));
        let mut mark = instance(
            50,
            square,
            placed([1.3, 0.001, 1.3], 0.35, [-1.9, 0.0, 3.2]),
            Material {
                roughness: 0.35,
                base_color: [1.0; 4],
                base_map: Some(ring_decal),
                ..plain
            },
        );
        mark.decal = true;
        mark.casts_shadow = false;
        instances.push(mark);

        let sun = Light {
            id: 100,
            kind: LightKind::Sun,
            position: [0.0; 3],
            direction: [-0.55, -0.75, -0.35],
            color: [1.0, 0.93, 0.82],
            intensity: 2.6,
            range: 0.0,
            casts_shadow: true,
        };
        let spot = Light {
            id: 101,
            kind: LightKind::Spot {
                inner: 0.25,
                outer: 0.42,
            },
            position: [-4.5, 4.0, 4.5],
            direction: [0.55, -0.62, -0.55],
            color: [0.45, 0.62, 1.0],
            intensity: 40.0,
            range: 14.0,
            casts_shadow: true,
        };
        let lamp = Light {
            id: 102,
            kind: LightKind::Point,
            position: [-0.05, 0.55, 2.3],
            color: [1.0, 0.45, 0.12],
            intensity: 1.6,
            range: 4.0,
            casts_shadow: false,
            ..sun
        };

        Self {
            particles: heap([1.35, 0.0, 2.0]),
            lines: box_lines(&box_at, [0.35, 0.85, 1.0, 1.0]),
            handle_lines: Vec::new(),
            handles: Vec::new(),
            selected: vec![41],
            lights: vec![sun, spot, lamp],
            instances,
        }
        .with_handles([-1.2, 0.4, 1.5])
    }

    fn with_handles(mut self, at: [f32; 3]) -> Self {
        for axis in 0..3 {
            let mut color = [0.27, 0.27, 0.3, 1.0];
            color[axis] = 0.95;
            let along = |d: f32| {
                let mut p = at;
                p[axis] += d;
                p
            };
            let end = |position| OverlayVertex { position, color };
            self.handle_lines.extend([end(at), end(along(0.75))]);
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let rim = |i: u32| {
                let (s, c) = (TAU * i as f32 / 16.0).sin_cos();
                let mut p = along(0.72);
                p[a] += 0.055 * c;
                p[b] += 0.055 * s;
                p
            };
            for i in 0..16 {
                self.handles
                    .extend([end(rim(i)), end(rim(i + 1)), end(along(0.92))]);
            }
        }
        self
    }

    pub fn frame(&self, width: u32, height: u32, settings: ViewSettings) -> Frame<'_> {
        let wide = width as f32 / height as f32;
        Frame {
            eye: Eye {
                position: [2.2, 3.4, 9.4],
                target: [0.0, 0.35, 0.3],
                up: [0.0, 1.0, 0.0],
                height: if wide > 1.4 { 0.62 } else { 0.9 },
                orthographic: false,
                near: 0.05,
                far: 200.0,
            },
            settings,
            instances: &self.instances,
            lights: &self.lights,
            particles: &self.particles,
            fluid: &[],
            volumes: &[],
            lines: &self.lines,
            lines_on_top: &self.handle_lines,
            triangles_on_top: &self.handles,
            selected: &self.selected,
        }
    }
}

/// Balls in a pile, from a simple pseudo random sequence.
fn heap(at: [f32; 3]) -> Vec<Particle> {
    let mut seed = 7_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    (0..900)
        .map(|_| {
            let away = random().sqrt();
            let (s, c) = (TAU * random()).sin_cos();
            let radius = 0.035 + 0.02 * random();
            let high = 0.75 * (1.0 - away).max(0.0) * random();
            Particle {
                center: [
                    at[0] + 0.8 * away * c,
                    at[1] + radius + high,
                    at[2] + 0.6 * away * s,
                ],
                radius,
                color: [0.05, 0.28 + 0.25 * high, 0.55 + 0.4 * high, 1.0],
            }
        })
        .collect()
}

fn box_lines(m: &[[f32; 4]; 4], color: [f32; 4]) -> Vec<OverlayVertex> {
    let corner = |i: usize| {
        let sign = |bit: usize| if i >> bit & 1 == 1 { 0.53 } else { -0.53 };
        let position = std::array::from_fn(|k| {
            m[0][k] * sign(0) + m[1][k] * sign(1) + m[2][k] * sign(2) + m[3][k]
        });
        OverlayVertex { position, color }
    };
    (0..8)
        .flat_map(|i| (0..3).map(move |bit| (i, i | 1 << bit)))
        .filter(|(a, b)| a != b)
        .flat_map(|(a, b)| [corner(a), corner(b)])
        .collect()
}
