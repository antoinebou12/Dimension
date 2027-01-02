//! Orthographic volume rendering of the crib from an orbiting camera.

use super::{Fire3, H, LAYER, N, index, ramp};
use crate::simulation::burning::DENSITY;

impl Fire3 {
    /// RGBA pixels, top row first. Azimuth and elevation are in radians.
    /// The view is 384 by 256 pixels.
    #[must_use]
    pub fn picture(&self, yaw: f32, pitch: f32) -> Vec<u8> {
        self.render::<384, 256>(yaw, pitch)
    }

    /// Quarter as many rays during playback, with the same field of view.
    #[must_use]
    pub fn preview(&self, yaw: f32, pitch: f32) -> Vec<u8> {
        self.render::<192, 128>(yaw, pitch)
    }

    fn render<const WIDTH: usize, const HEIGHT: usize>(&self, yaw: f32, pitch: f32) -> Vec<u8> {
        let scale = 0.18 * (384.0 / WIDTH as f32);
        let (s, c) = yaw.sin_cos();
        let (u, v) = pitch.clamp(0.1, 1.45).sin_cos();
        let toward = [s * v, u, c * v];
        let mut out = Vec::with_capacity(WIDTH * HEIGHT * 4);
        let light = (self.power / 30000.0).min(1.0);
        for row in 0..HEIGHT {
            let y = ((HEIGHT - 1) as f32 * 0.5 - row as f32) * scale;
            for col in 0..WIDTH {
                let x = (col as f32 - (WIDTH - 1) as f32 * 0.5) * scale;
                let center = [
                    20.0 + c * x - u * s * y,
                    16.0 + v * y,
                    20.0 - s * x - u * c * y,
                ];
                let mut rgb = [0.0; 3];
                let mut through = 1.0;
                let edge = |a: f32, b: f32| {
                    if b.abs() < 1e-5 {
                        f32::INFINITY
                    } else if b > 0.0 {
                        (39.0 - a) / b
                    } else {
                        -a / b
                    }
                };
                let start = edge(center[0], toward[0])
                    .min(edge(center[2], toward[2]))
                    .min((43.0 - center[1]) / u)
                    .min(34.0);
                let mut p = [0, 1, 2].map(|k| center[k] + start * toward[k]);
                let distance = (0.5 - center[1]) / u;
                let r2 = (center[0] + distance * toward[0] - 20.0).powi(2)
                    + (center[2] + distance * toward[2] - 20.0).powi(2);
                let halo = light / (1.0 + r2 * 0.003);
                let ring = if (r2 - 440.0).abs() < 10.0 { 18.0 } else { 0.0 };
                let shadow = 0.55 + 0.45 * ramp(r2, 140.0, 335.0);
                let horizon = 1.0 - ramp(r2, 600.0, 5400.0);
                let ground = [28.0 + 114.0 * halo, 33.0 + 43.0 * halo, 41.0 + 8.0 * halo];
                let mut background = [0, 1, 2].map(|k| {
                    (ground[k] * shadow + ring) * horizon + [10.0, 15.0, 26.0][k] * (1.0 - horizon)
                });
                for _ in 0..100 {
                    let [a, b, d] = p;
                    if (0.5..4.0).contains(&b)
                        && (5.0..35.0).contains(&d)
                        && ((a - 9.0).abs() < 0.85 || (a - 31.0).abs() < 0.85)
                    {
                        background = [54.0 + 42.0 * light, 49.0, 47.0];
                        break;
                    }
                    if b < 0.5 {
                        break;
                    }
                    if (0.0..39.0).contains(&a) && (0.0..39.0).contains(&d) && b < (H - 1) as f32 {
                        let i = index(a as usize, b as usize, d as usize);
                        if self.timber[i] > 0 {
                            // Intersect the actual cell face for stable grain and shading.
                            let edge = |q: f32, dir: f32| {
                                if dir.abs() < 1e-6 {
                                    f32::INFINITY
                                } else if dir > 0.0 {
                                    (1.0 - q.fract()) / dir
                                } else {
                                    -q.fract() / dir
                                }
                            };
                            let distances = [0, 1, 2].map(|k| {
                                let stride = [1, LAYER, N][k];
                                let j = if toward[k] > 0.0 {
                                    i + stride
                                } else {
                                    i - stride
                                };
                                if self.timber[j] == self.timber[i] {
                                    f32::INFINITY
                                } else {
                                    edge(p[k], toward[k])
                                }
                            });
                            let t = distances[0].min(distances[1]).min(distances[2]).min(0.71);
                            let point = [0, 1, 2].map(|k| p[k] + t * toward[k]);
                            background = self.surface(i, point, t == distances[1], light);
                            break;
                        }
                        let heat = self.sample(p, i);
                        if heat > 30.0 {
                            let t = ramp(heat, 180.0, 1190.0);
                            let smoke = 0.018 * ramp(heat, 30.0, 200.0) * (1.0 - t);
                            let flame = t * t;
                            let emission = [125.0 * flame, 74.0 * flame * t, 24.0 * flame * t * t];
                            for k in 0..3 {
                                rgb[k] += through * (emission[k] + smoke * 95.0);
                            }
                            through *= 1.0 - smoke - 0.14 * flame;
                        }
                    }
                    for k in 0..3 {
                        p[k] -= 0.7 * toward[k];
                    }
                }
                for k in 0..3 {
                    let value = rgb[k] + through * background[k];
                    out.push((value / (1.0 + value * 0.001)) as u8);
                }
                out.push(255);
            }
        }
        out
    }

    fn sample(&self, [x, y, z]: [f32; 3], i: usize) -> f32 {
        let (a, b, c) = (x.fract(), y.fract(), z.fract());
        let line = |j: usize| self.air[j].heat * (1.0 - a) + self.air[j + 1].heat * a;
        let layer = |j| line(j) * (1.0 - c) + line(j + N) * c;
        layer(i) * (1.0 - b) + layer(i + LAYER) * b
    }

    fn surface(&self, i: usize, [x, y, z]: [f32; 3], top: bool, light: f32) -> [f32; 3] {
        let w = self.wood[i];
        let (along, across) = if self.timber[i] % 2 == 1 {
            (x, z)
        } else {
            (z, x)
        };
        let lateral = if self.timber[i] % 2 == 1 {
            i / N % N
        } else {
            i % N
        };
        let r =
            (across - ((lateral / 9) * 9 + 2) as f32).hypot(y - (4 * self.timber[i] + 2) as f32);
        let grain = 0.88 + 0.12 * (r * 10.0 + 0.7 * (along * 0.7).sin()).sin();
        let top = top && self.timber[i + LAYER] == 0;
        let shade = if top {
            1.0
        } else if !(5.7..=34.3).contains(&along) {
            0.8
        } else {
            0.57
        };
        let fresh = (w.fresh / DENSITY).sqrt();
        let glow = ramp(w.temperature, 600.0, 1400.0);
        let base = shade * grain * (0.15 + 0.85 * fresh);
        [
            base * (166.0 + 100.0 * light) + 315.0 * glow,
            base * (105.0 + 35.0 * light) + 80.0 * glow * glow,
            base * 58.0 + 8.0 * glow,
        ]
    }
}
