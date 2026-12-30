//! Skies from formulas.
//!
//! Sources: A. J. Preetham, P. Shirley and B. Smits, *A Practical Analytic Model for Daylight*, 1999,
//! for the day; T. Nishita and others, *Display of the Earth Taking into Account Atmospheric
//! Scattering*, 1993, for the sunset; P. Moon and D. Spencer, *Illumination from a Non-uniform Sky*,
//! 1942, for clouds.

use super::{Sky, direction_at};
use crate::images::noise;
use crate::rendering::float3::{F3, f3};
use std::f32::consts::{PI, TAU};

/// Id and label of each sky that [`Sky::preset`] knows.
pub const PRESETS: &[(&str, &str)] = &[
    ("studio", "Studio"),
    ("day", "Clear day"),
    ("sunset", "Sunset"),
    ("overcast", "Overcast"),
    ("night", "Night city"),
    ("workshop", "Workshop"),
    ("neon", "Neon"),
    ("white", "White"),
];

/// Distance from the sun at which its disk ends, in radians.
const SUN: f32 = 0.00465;

pub(super) fn paint(id: &str, width: usize) -> Option<Sky> {
    let sky = match id {
        "studio" => studio(width),
        "day" => day(width),
        "sunset" => sunset(width),
        "overcast" => overcast(width),
        "night" => night(width),
        "workshop" => workshop(width),
        "neon" => neon(width),
        "white" => draw(width, |_| F3::ONE),
        _ => return None,
    };
    Some(sky)
}

/// Asks for the light from each direction, once per pixel, and more often where neighbors differ.
fn draw(width: usize, light: impl Fn(F3) -> F3) -> Sky {
    let height = width / 2;
    let look = |x: f32, y: f32| light(direction_at(x / width as f32, y / height as f32).into());
    let first: Vec<F3> = (0..width * height)
        .map(|i| look((i % width) as f32 + 0.5, (i / width) as f32 + 0.5))
        .collect();
    let bright: Vec<f32> = first.iter().map(|c| c.brightness()).collect();
    let mut rgb = Vec::with_capacity(3 * width * height);
    for (index, color) in first.into_iter().enumerate() {
        let (x, y) = (index % width, index / width);
        let row = y * width;
        let around = [
            row + (x + 1) % width,
            row + (x + width - 1) % width,
            y.saturating_sub(1) * width + x,
            (y + 1).min(height - 1) * width + x,
        ];
        let here = bright[index];
        let edge = around
            .iter()
            .any(|i| (bright[*i] - here).abs() > 0.15 * (bright[*i] + here));
        let color = if edge {
            let corners = [
                [0.125, 0.375],
                [0.625, 0.125],
                [0.375, 0.875],
                [0.875, 0.625],
            ];
            corners.iter().fold(F3::ZERO, |sum, [a, b]| {
                sum + look(x as f32 + a, y as f32 + b) * 0.25
            })
        } else {
            color
        };
        rgb.extend(<[f32; 3]>::from(color));
    }
    Sky { width, height, rgb }
}

/// Makes a white floor under the sky as bright as `level`.
fn expose(mut sky: Sky, level: f32) -> Sky {
    let now = F3::from(sky.irradiance([0.0, 1.0, 0.0])).brightness() / PI;
    sky.rgb.iter_mut().for_each(|v| *v *= level / now);
    sky
}

/// Adds a round light with this irradiance. Small pictures get a larger disk of the same strength.
fn add_disk(sky: &mut Sky, center: F3, radius: f32, irradiance: F3) {
    let pixel = PI / sky.height as f32;
    let radius = radius.max(0.75 * pixel);
    let mut parts = Vec::new();
    let mut total = 0.0;
    sky.each_pixel(|index, direction, solid| {
        // The chord is exact for small angles, where the cosine is not.
        let angle = (direction - center).length();
        let part = smooth(radius + 0.5 * pixel, radius - 0.5 * pixel, angle) * solid as f32;
        if part > 0.0 {
            total += part;
            parts.push((index, part / solid as f32));
        }
    });
    for (index, part) in parts {
        let light = irradiance * (part / total);
        for (v, extra) in sky.rgb[3 * index..].iter_mut().zip(<[f32; 3]>::from(light)) {
            *v += extra;
        }
    }
}

/// From 0 at `from` to 1 at `to`.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The direction at two angles in degrees: to the right of the middle, and above the horizon.
fn toward(right: f32, up: f32) -> F3 {
    let ((sr, cr), (su, cu)) = (right.to_radians().sin_cos(), up.to_radians().sin_cos());
    f3(cu * sr, su, -cu * cr)
}

fn layers(x: f32, y: f32, seed: u32, count: u32) -> f32 {
    noise::layers(f64::from(x), f64::from(y), seed, count, 0.5) as f32
}

/// Noise around the horizon without a seam.
fn ridge(d: F3, detail: f32, seed: u32) -> f32 {
    let flat = (d.x * d.x + d.z * d.z).sqrt().max(1e-6);
    layers(
        detail * d.x / flat + 31.7,
        detail * d.z / flat + 12.3,
        seed,
        5,
    )
}

/// A flat ceiling of clouds, seen from below: where the direction meets it.
fn on_ceiling(d: F3) -> (f32, f32) {
    let flat = 1.0 / (d.y.max(0.0) + 0.12);
    (d.x * flat, d.z * flat)
}

/// A plain that fades into the haze at the horizon.
fn plain(d: F3, color: F3, haze: F3) -> F3 {
    let far = 1.0 / (-d.y).max(1e-3);
    let spots = 1.0 + 0.35 * layers(1.7 * d.x * far, 1.7 * d.z * far, 5, 4);
    haze.mix(color * spots, smooth(0.0, 0.3, -d.y).sqrt())
}

/// Soft lamps in a dark gray room, as photographers use them for products.
fn studio(width: usize) -> Sky {
    struct Softbox {
        center: F3,
        right: F3,
        up: F3,
        half: [f32; 2],
        color: F3,
    }
    let softbox = |right: f32, up: f32, half: [f32; 2], color: F3| {
        let center = toward(right, up);
        let across = f3(-center.z, 0.0, center.x).unit();
        Softbox {
            center,
            right: across,
            up: across.cross(center),
            half,
            color,
        }
    };
    let boxes = [
        softbox(-52.0, 38.0, [0.50, 0.34], f3(1.0, 0.95, 0.88) * 14.0),
        softbox(68.0, 14.0, [0.15, 0.62], f3(0.86, 0.94, 1.0) * 6.5),
        softbox(158.0, 30.0, [0.75, 0.11], f3(0.95, 0.97, 1.0) * 8.0),
        softbox(-140.0, 10.0, [0.10, 0.55], f3(1.0, 0.93, 0.86) * 4.5),
        softbox(0.0, 87.0, [0.30, 0.46], f3(1.0, 0.99, 0.97) * 5.0),
    ];
    let sky = draw(width, |d| {
        let wall = f3(0.055, 0.058, 0.066) * (1.0 + 0.6 * smooth(0.5, -0.1, d.y));
        let floor = f3(0.15, 0.15, 0.155) * (0.45 + 0.9 * smooth(-0.1, -1.0, d.y));
        let mut light = wall.mix(floor, smooth(0.02, -0.16, d.y));
        for lamp in &boxes {
            let ahead = d.dot(lamp.center);
            if ahead <= 0.05 {
                continue;
            }
            let x = (d.dot(lamp.right) / ahead / lamp.half[0]).abs();
            let y = (d.dot(lamp.up) / ahead / lamp.half[1]).abs();
            let soft = |v: f32, half: f32| smooth(1.0 + 0.012 / half, 1.0 - 0.02 / half, v);
            let inside = soft(x, lamp.half[0]) * soft(y, lamp.half[1]);
            // The cloth is brightest in front of its bulb.
            let cloth = 0.55 + 0.6 * (-1.3 * (x * x + y * y)).exp();
            let glow = 0.012 * (-1.5 * (x.max(1.0) - 1.0 + y.max(1.0) - 1.0)).exp();
            light += lamp.color * (inside * cloth + glow);
        }
        light
    });
    expose(sky, 0.9)
}

/// Brightness and color after Preetham, for a sun at `sun` and the haze `turbidity`.
fn daylight(sun: F3, turbidity: f32) -> impl Fn(F3) -> F3 {
    let t = turbidity;
    let perez = [
        [
            0.1787 * t - 1.4630,
            -0.3554 * t + 0.4275,
            -0.0227 * t + 5.3251,
            0.1206 * t - 2.5771,
            -0.0670 * t + 0.3703,
        ],
        [
            -0.0193 * t - 0.2592,
            -0.0665 * t + 0.0008,
            -0.0004 * t + 0.2125,
            -0.0641 * t - 0.8989,
            -0.0033 * t + 0.0452,
        ],
        [
            -0.0167 * t - 0.2608,
            -0.0950 * t + 0.0092,
            -0.0079 * t + 0.2102,
            -0.0441 * t - 1.6537,
            -0.0109 * t + 0.0529,
        ],
    ];
    let shape = |[a, b, c, d, e]: [f32; 5], up: f32, cos: f32| {
        let angle = cos.clamp(-1.0, 1.0).acos();
        (1.0 + a * (b / up).exp()) * (1.0 + c * (d * angle).exp() + e * cos * cos)
    };
    let s = sun.y.acos();
    let (s2, s3) = (s * s, s * s * s);
    let zenith = [
        (4.0453 * t - 4.9710) * ((4.0 / 9.0 - t / 120.0) * (PI - 2.0 * s)).tan() - 0.2155 * t
            + 2.4192,
        t * t * (0.00166 * s3 - 0.00375 * s2 + 0.00209 * s)
            + t * (-0.02903 * s3 + 0.06377 * s2 - 0.03202 * s + 0.00394)
            + (0.11693 * s3 - 0.21196 * s2 + 0.06052 * s + 0.25886),
        t * t * (0.00275 * s3 - 0.00610 * s2 + 0.00317 * s)
            + t * (-0.04214 * s3 + 0.08970 * s2 - 0.04153 * s + 0.00516)
            + (0.15346 * s3 - 0.26756 * s2 + 0.06670 * s + 0.26688),
    ];
    let scale: [f32; 3] = std::array::from_fn(|i| zenith[i] / shape(perez[i], 1.0, sun.y));
    move |d| {
        let up = d.y.max(0.02);
        let cos = d.dot(sun);
        let [bright, x, y] = std::array::from_fn(|i| scale[i] * shape(perez[i], up, cos));
        let (cx, cz) = (x / y * bright, (1.0 - x - y) / y * bright);
        f3(
            3.2406 * cx - 1.5372 * bright - 0.4986 * cz,
            -0.9689 * cx + 1.8758 * bright + 0.0415 * cz,
            0.0557 * cx - 0.2040 * bright + 1.0570 * cz,
        )
        .max(F3::ZERO)
    }
}

/// Blue sky with a few clouds over hills.
fn day(width: usize) -> Sky {
    let sun = toward(-58.0, 46.0);
    let blue = daylight(sun, 2.3);
    let unit = 0.27 / blue(toward(120.0, 40.0)).brightness();
    let sky = draw(width, |d| {
        let air = |d: F3| blue(d) * unit;
        let horizon = air(f3(d.x, 0.03, d.z).unit_or(d));
        let far = 0.050 + 0.13 * ridge(d, 2.4, 3);
        let near = 0.022 + 0.10 * ridge(d, 1.4, 8);
        if d.y > far.max(near) {
            let mut light = air(d);
            let (x, z) = on_ceiling(d);
            let puffs = layers(0.62 * x, 0.62 * z, 21, 6) + 0.25 * layers(0.2 * x, 0.2 * z, 4, 2);
            let free = 1.0 - (40.0 * (d.dot(sun) - 1.0)).exp();
            let cover = smooth(0.07, 0.30, puffs) * smooth(0.03, 0.2, d.y) * free;
            if cover > 0.0 {
                // Less light arrives where the cloud continues toward the sun.
                let behind = layers(0.62 * x + 0.16 * sun.x, 0.62 * z + 0.16 * sun.z, 21, 4);
                let lit = 0.62 + 0.5 * smooth(0.35, -0.15, behind);
                let edge = 0.8 * (12.0 * (d.dot(sun) - 1.0)).exp();
                let cloud = f3(1.0, 0.985, 0.96) * (0.9 * lit + edge);
                light = light.mix(cloud, 0.92 * cover);
            }
            return light;
        }
        if d.y > near {
            return f3(0.075, 0.12, 0.13).mix(horizon, 0.38);
        }
        if d.y > 0.0 {
            return f3(0.05, 0.085, 0.03).mix(horizon, 0.10);
        }
        plain(
            d,
            f3(0.135, 0.148, 0.090),
            horizon.mix(f3(0.15, 0.17, 0.12), 0.72),
        )
    });
    let mut sky = expose(sky, 0.36);
    add_disk(&mut sky, sun, SUN, f3(1.0, 0.94, 0.84) * 3.3);
    sky
}

/// Light that the air sends to the eye, for each height above the horizon and angle around.
struct Dusk {
    light: Vec<F3>,
    /// Color of the sun after its way through the air.
    sun: F3,
}

impl Dusk {
    const UP: usize = 64;
    const AROUND: usize = 48;
    const GROUND: f32 = 6360.0;
    const TOP: f32 = 6460.0;

    /// Kilometers until a ray from the height `r` leaves the ball with this radius.
    fn way(r: f32, cos: f32, ball: f32) -> Option<f32> {
        let square = r * r * (cos * cos - 1.0) + ball * ball;
        (square >= 0.0).then(|| square.sqrt() - r * cos)
    }

    /// Density of the air, of the haze and of the ozone at a height in kilometers.
    fn density(height: f32) -> [f32; 3] {
        [
            (-height / 8.0).exp(),
            (-height / 1.2).exp(),
            (1.0 - (height - 25.0).abs() / 15.0).max(0.0),
        ]
    }

    fn lost([air, haze, ozone]: [f32; 3]) -> F3 {
        let t = f3(5.802e-3, 13.558e-3, 33.1e-3) * air
            + F3::ONE * (HAZE * 1.11 * haze)
            + f3(0.65e-3, 1.881e-3, 0.085e-3) * ozone;
        f3((-t.x).exp(), (-t.y).exp(), (-t.z).exp())
    }

    /// What sunlight passes on its way to a point at the height `r`, by the cosine to the zenith.
    fn passed(r: f32, cos: f32) -> [f32; 3] {
        let length = Self::way(r, cos, Self::TOP).unwrap_or(0.0);
        let mut sum = [0.0; 3];
        const STEPS: usize = 16;
        for i in 0..STEPS {
            // Short steps near the point, where the air is thick.
            let t = |i: f32| length * (i / STEPS as f32).powi(2);
            let (a, b) = (t(i as f32), t(i as f32 + 1.0));
            let s = 0.5 * (a + b);
            let height = (r * r + s * s + 2.0 * r * s * cos).sqrt() - Self::GROUND;
            for (sum, density) in sum.iter_mut().zip(Self::density(height.max(0.0))) {
                *sum += density * (b - a);
            }
        }
        sum
    }

    fn new(elevation: f32) -> Self {
        let up = elevation.sin();
        let eye = Self::GROUND + 0.1;
        let mut light = Vec::with_capacity(Self::UP * Self::AROUND);
        for i in 0..Self::UP {
            let y = (i as f32 / (Self::UP - 1) as f32).powi(2);
            let flat = (1.0 - y * y).max(0.0).sqrt();
            for k in 0..Self::AROUND {
                let turn = PI * k as f32 / (Self::AROUND - 1) as f32;
                let to_sun = y * up + flat * elevation.cos() * turn.cos();
                light.push(Self::along(eye, y, up, to_sun));
            }
        }
        Self {
            light,
            sun: Self::lost(Self::passed(eye, up)),
        }
    }

    /// Adds up the light that is scattered once along a ray.
    fn along(eye: f32, y: f32, up: f32, to_sun: f32) -> F3 {
        const STEPS: usize = 32;
        let length = Self::way(eye, y, Self::TOP).unwrap_or(0.0);
        let square = 1.0 + to_sun * to_sun;
        let air = 3.0 / (16.0 * PI) * square;
        const G: f32 = 0.78;
        let haze = 3.0 / (8.0 * PI) * (1.0 - G * G) * square
            / ((2.0 + G * G) * (1.0 + G * G - 2.0 * G * to_sun).powf(1.5));
        let mut sum = F3::ZERO;
        let mut before = [0.0; 3];
        for i in 0..STEPS {
            let t = |i: f32| length * (i / STEPS as f32).powi(2);
            let (a, b) = (t(i as f32), t(i as f32 + 1.0));
            let s = 0.5 * (a + b);
            let r = (eye * eye + s * s + 2.0 * eye * s * y).sqrt();
            let density = Self::density((r - Self::GROUND).max(0.0));
            let here: [f32; 3] = std::array::from_fn(|n| before[n] + 0.5 * density[n] * (b - a));
            for (sum, density) in before.iter_mut().zip(density) {
                *sum += density * (b - a);
            }
            let cos = (eye * up + s * to_sun) / r;
            // The ground hides the sun.
            if cos < 0.0 && r * (1.0 - cos * cos).max(0.0).sqrt() < Self::GROUND {
                continue;
            }
            let there = Self::passed(r, cos);
            let left = Self::lost(std::array::from_fn(|n| here[n] + there[n]));
            let scattered = f3(5.802e-3, 13.558e-3, 33.1e-3) * (density[0] * air)
                + F3::ONE * (HAZE * density[1] * haze);
            sum += left * scattered * (b - a);
        }
        sum
    }

    fn look(&self, d: F3, sun: F3) -> F3 {
        let flat = |v: F3| f3(v.x, 0.0, v.z).unit_or(f3(0.0, 0.0, -1.0));
        let turn = flat(d).dot(flat(sun)).clamp(-1.0, 1.0).acos();
        let x = turn / PI * (Self::AROUND - 1) as f32;
        let y = d.y.max(0.0).sqrt() * (Self::UP - 1) as f32;
        let (i, k) = (
            (y as usize).min(Self::UP - 2),
            (x as usize).min(Self::AROUND - 2),
        );
        let (a, b) = (y - i as f32, x - k as f32);
        let row = |i: usize| {
            let at = i * Self::AROUND + k;
            self.light[at].mix(self.light[at + 1], b)
        };
        row(i).mix(row(i + 1), a)
    }
}

/// Scattering of the haze per kilometer at the ground.
const HAZE: f32 = 7.0e-3;

/// A low sun over the sea.
fn sunset(width: usize) -> Sky {
    const UP: f32 = 10.0;
    let sun = toward(24.0, UP);
    let dusk = Dusk::new(UP.to_radians());
    // Light that is scattered more than once fills the shadows with blue.
    let air = |d: F3| dusk.look(d, sun) + f3(0.0016, 0.0017, 0.0030) * (0.5 + 0.5 * d.y.max(0.0));
    let strong = dusk.sun * (1.0 / dusk.sun.largest());
    let above = |d: F3| {
        let mut light = air(d);
        let (x, z) = on_ceiling(d);
        let streaks = layers(0.32 * x, 1.1 * z, 9, 6) + 0.3 * layers(0.17 * x, 0.3 * z, 2, 2);
        let cover = smooth(0.0, 0.42, streaks) * smooth(0.02, 0.14, d.y);
        if cover > 0.0 {
            let near = (3.2 * (d.dot(sun) - 1.0)).exp();
            let below = strong * (0.016 + 0.11 * near) + f3(0.008, 0.0045, 0.0085);
            light = light * (1.0 - 0.7 * cover) + below * (0.8 * cover * (1.1 - 0.5 * cover));
        }
        light
    };
    let sky = draw(width, |d| {
        if d.y >= 0.0 {
            return above(d);
        }
        // Waves tilt the mirror, more of them close by than far away.
        let far = 1.0 / (-d.y).max(2e-3);
        let wave = layers(1.3 * d.x * far, 1.3 * d.z * far, 6, 4) * smooth(0.0, 0.12, -d.y);
        let mirrored = f3(d.x, (-d.y + 0.1 * wave).abs() + 0.004, d.z).unit();
        let part = 0.03 + 0.97 * (1.0 + d.y).clamp(0.0, 1.0).powi(5);
        let deep = f3(0.0010, 0.0018, 0.0028);
        let across = f3(d.x, 0.0, d.z)
            .unit_or(d)
            .dot(f3(sun.x, 0.0, sun.z).unit());
        let glitter =
            (90.0 * (across - 1.0)).exp() * smooth(-0.75, 0.0, d.y) * (1.0 + 1.6 * wave).max(0.0);
        above(mirrored) * part + deep * (1.0 - part) + strong * (0.10 * glitter)
    });
    let mut sky = expose(sky, 0.27);
    add_disk(&mut sky, sun, SUN, strong * 5.0);
    sky
}

/// Light from everywhere, brightest above.
fn overcast(width: usize) -> Sky {
    let sky = draw(width, |d| {
        let gray = |up: f32| f3(0.93, 0.97, 1.04) * ((1.0 + 2.0 * up) / 3.0);
        let horizon = gray(0.16);
        let far = 0.045 + 0.13 * ridge(d, 2.2, 14);
        let near = 0.018 + 0.10 * ridge(d, 1.3, 40);
        if d.y > far.max(near) {
            let (x, z) = on_ceiling(d);
            let folds = layers(0.55 * x + 3.0, 0.9 * z, 17, 6);
            let soft = smooth(0.0, 0.25, d.y);
            return gray(d.y.max(0.16)) * (1.0 + soft * (1.15 * folds + 0.10));
        }
        if d.y > near {
            return f3(0.13, 0.16, 0.18).mix(horizon, 0.42);
        }
        if d.y > 0.0 {
            return f3(0.07, 0.09, 0.07).mix(horizon, 0.12);
        }
        plain(
            d,
            f3(0.11, 0.12, 0.09),
            horizon.mix(f3(0.14, 0.16, 0.14), 0.7),
        )
    });
    expose(sky, 0.9)
}

/// A number from 0 to 1 that belongs to a cell.
fn dice(x: i32, y: i32, seed: u32) -> f32 {
    noise::value_noise(f64::from(x), f64::from(y), seed) as f32
}

/// Moon and stars above a city.
fn night(width: usize) -> Sky {
    let moon = toward(-34.0, 38.0);
    let pixel = TAU / width as f32;
    let sky = draw(width, |d| {
        let glow = f3(1.0, 0.52, 0.22) * (0.075 * (-8.0 * d.y.max(0.0)).exp());
        let halo = f3(0.55, 0.7, 1.0) * (0.10 * (26.0 * (d.dot(moon) - 1.0)).exp());
        let dark = f3(0.011, 0.018, 0.042) * (1.0 + 0.8 * (1.0 - d.y.max(0.0)));
        let up = d.y / (1.0 - d.y * d.y).max(1e-6).sqrt();
        let turn = d.x.atan2(-d.z) / TAU + 0.5;

        // Two rows of houses. The front one is higher and darker.
        for (row, count, low, high, wall) in [
            (1, 56, 0.05, 0.30, f3(0.004, 0.004, 0.006)),
            (0, 96, 0.05, 0.17, f3(0.012, 0.010, 0.013)),
        ] {
            let house = turn * count as f32;
            let number = house as i32 % count;
            let top = low + (high - low) * dice(number, row, 71).powi(2);
            if up > top || up < -0.02 {
                continue;
            }
            let inside = house.fract();
            let window = [inside * 9.0, (up + 0.02) * count as f32 * 9.0 / TAU * 0.8];
            let cell = [window[0] as i32 + 10 * number, window[1] as i32];
            let frame = |v: f32| smooth(0.18, 0.3, v) * smooth(0.82, 0.7, v);
            let lit = dice(cell[0], cell[1], 5 + row as u32) > 0.74;
            let pane = frame(window[0].fract()) * frame(window[1].fract());
            let warm = dice(cell[0], cell[1], 90);
            let color = f3(1.0, 0.62, 0.28).mix(f3(0.75, 0.88, 1.0), smooth(0.7, 0.9, warm));
            let strength = if lit { 0.12 + 0.9 * warm.powi(4) } else { 0.0 };
            return wall + glow * 0.12 + color * (strength * pane);
        }
        if d.y > 0.0 {
            let (x, z) = on_ceiling(d);
            let haze = smooth(0.05, 0.5, layers(0.5 * x, 0.8 * z, 33, 5));
            let clouds = (glow * 0.9 + f3(0.014, 0.017, 0.030) + halo * 0.5) * (0.8 * haze);
            // One star in some cells of a grid on the ball.
            let cells = 150.0;
            let band = (d.y.clamp(-1.0, 1.0).asin() * cells) as i32;
            let around = (TAU * cells * (1.0 - d.y * d.y).max(0.0).sqrt()).max(1.0);
            let column = (turn * around) as i32;
            let mut light = dark + glow + halo + clouds;
            if dice(column, band, 7) > 0.9 {
                let place = |v: f32| 0.3 + 0.4 * v;
                let star = [
                    (turn * around).fract() - place(dice(column, band, 8)),
                    (d.y.asin() * cells).fract() - place(dice(column, band, 9)),
                ];
                let size = (0.7 * pixel * cells).max(0.07);
                let away = (star[0] * star[0] + star[1] * star[1]).sqrt();
                let bright = dice(column, band, 10).powi(6);
                let tint = f3(1.0, 0.86, 0.7).mix(f3(0.72, 0.84, 1.0), dice(column, band, 11));
                // Larger in small pictures, and then less bright.
                let share = (0.07 / size).powi(2);
                light += tint
                    * ((0.12 + 5.0 * bright) * share * smooth(size, 0.0, away))
                    * ((1.0 - haze) * smooth(0.04, 0.25, d.y));
            }
            return light;
        }
        // Wet streets with some lamps.
        let far = 1.0 / (-d.y).max(1e-3);
        let (x, z) = (1.6 * d.x * far, 1.6 * d.z * far);
        let street = f3(0.0085, 0.0085, 0.012) * (1.0 + 0.5 * layers(0.8 * x, 0.8 * z, 3, 4));
        let shine = 0.02 + 0.5 * (1.0 + d.y).clamp(0.0, 1.0).powi(4);
        street + glow * shine
    });
    let mut sky = expose(sky, 0.045);
    add_disk(&mut sky, moon, 0.013, f3(0.74, 0.86, 1.0) * 0.32);
    sky
}

/// A room around the eye: where a ray meets its walls, and the side that it meets.
fn wall_of(low: F3, high: F3, d: F3) -> (F3, usize) {
    let reach = |low: f32, high: f32, d: f32| {
        if d.abs() < 1e-9 {
            f32::INFINITY
        } else {
            (if d > 0.0 { high } else { low }) / d
        }
    };
    let ways = [
        reach(low.x, high.x, d.x),
        reach(low.y, high.y, d.y),
        reach(low.z, high.z, d.z),
    ];
    let axis = (0..3)
        .min_by(|a, b| ways[*a].total_cmp(&ways[*b]))
        .unwrap_or(0);
    let side = 2 * axis + usize::from([d.x, d.y, d.z][axis] > 0.0);
    (d * ways[axis], side)
}

/// 1 within `half` of the closest multiple of `step`, with a soft border.
fn bars(x: f32, step: f32, half: f32, soft: f32) -> f32 {
    let away = (x - step * (x / step).round()).abs();
    smooth(half + soft, half - soft, away)
}

/// A hall with windows on one side and lamps in rows.
fn workshop(width: usize) -> Sky {
    let (low, high) = (f3(-9.0, -1.6, -19.0), f3(8.0, 6.0, 13.0));
    let lamps = |p: F3| {
        bars(p.x + 0.3, 4.6, 0.28, 0.02)
            * bars(p.z - 1.0, 4.0, 1.25, 0.03)
            * f32::from(p.x.abs() < 7.0)
    };
    let panes = |p: F3| {
        let glass =
            bars(p.z + 1.0, 5.0, 1.9, 0.02) * smooth(1.18, 1.22, p.y) * smooth(4.62, 4.58, p.y);
        glass
            * (1.0 - bars(p.z + 1.0 - 0.63, 1.26, 0.04, 0.01))
            * (1.0 - bars(p.y - 1.2, 0.85, 0.035, 0.01))
    };
    let daylight = |p: F3| f3(0.78, 0.92, 1.12) * (4.2 + 1.1 * (p.y - 1.2));
    // Light that arrives at a point: from the lamps above, the windows, and from all walls.
    let arriving = |p: F3, n: F3| {
        let window = (p.x - low.x).max(0.4);
        let from_left = (1.2 + n.x).clamp(0.2, 2.2) * 1.5 / (2.2 + window);
        let from_top = (0.75 + 0.6 * n.y).max(0.12) * (0.75 + 0.03 * p.y);
        let corner = |a: f32| 1.0 - 0.45 * (-1.5 * a).exp();
        let corners = corner((p.x - low.x).min(high.x - p.x) + n.x.abs() * 9.0)
            * corner((p.y - low.y).min(high.y - p.y) + n.y.abs() * 9.0)
            * corner((p.z - low.z).min(high.z - p.z) + n.z.abs() * 9.0);
        (f3(0.8, 0.95, 1.12) * from_left + f3(1.0, 0.93, 0.8) * from_top + F3::ONE * 0.12) * corners
    };
    let surface = |p: F3, side: usize| -> F3 {
        match side {
            2 => {
                let stains = layers(0.7 * p.x, 0.7 * p.z, 13, 5);
                let joints =
                    bars(p.x + 1.3, 3.0, 0.015, 0.01).max(bars(p.z + 1.7, 3.0, 0.015, 0.01));
                let concrete = f3(0.36, 0.35, 0.335) * (1.0 + 0.45 * stains) * (1.0 - 0.5 * joints);
                let paint =
                    bars(p.x - 2.6, 100.0, 0.06, 0.01).max(bars(p.x + 2.9, 100.0, 0.06, 0.01));
                concrete.mix(f3(0.75, 0.48, 0.05), 0.85 * paint) * arriving(p, f3(0.0, 1.0, 0.0))
            }
            3 => {
                let lamp = lamps(p);
                let beam = bars(p.z + 1.0, 4.0, 0.16, 0.02).max(bars(p.x - 2.0, 4.6, 0.10, 0.02));
                let roof = f3(0.30, 0.31, 0.33).mix(f3(0.10, 0.11, 0.12), beam);
                roof * arriving(p, f3(0.0, -1.0, 0.0)) + f3(1.0, 0.94, 0.82) * (24.0 * lamp)
            }
            0 => {
                let row = ((p.y - low.y) / 0.16) as i32;
                let along = p.z + 0.18 * (row % 2) as f32;
                let gap =
                    bars(p.y - low.y, 0.16, 0.008, 0.008).max(bars(along, 0.36, 0.008, 0.008));
                let tone = 0.8 + 0.4 * dice((along / 0.36 + 100.0) as i32, row, 3);
                let brick = (f3(0.34, 0.15, 0.095) * tone).mix(f3(0.33, 0.30, 0.27), gap);
                let light = arriving(p, f3(1.0, 0.0, 0.0));
                (brick * light).mix(daylight(p), panes(p))
            }
            1 => {
                // Shelves with boxes.
                let shelf = bars(p.y - low.y, 1.1, 0.045, 0.01).max(bars(p.z, 2.4, 0.05, 0.01));
                let cell = [((p.z + 40.0) / 0.6) as i32, ((p.y - low.y) / 1.1) as i32];
                let hue = dice(cell[0], cell[1], 44);
                let full = dice(cell[0], cell[1], 45) > 0.3;
                let top = 0.35 + 0.55 * dice(cell[0], cell[1], 46);
                let in_box = full && ((p.y - low.y) / 1.1).fract() < top && p.y < 3.8;
                let color = [
                    f3(0.42, 0.29, 0.16),
                    f3(0.10, 0.22, 0.38),
                    f3(0.50, 0.13, 0.08),
                    f3(0.55, 0.40, 0.08),
                    f3(0.18, 0.20, 0.21),
                ][((hue * 5.0) as usize).min(4)];
                let back = if p.y < 3.8 {
                    f3(0.09, 0.09, 0.10)
                } else {
                    f3(0.42, 0.42, 0.40)
                };
                let shelf = if p.y < 3.8 { shelf } else { 0.0 };
                let color = if in_box { color } else { back };
                color.mix(f3(0.13, 0.17, 0.22), shelf) * arriving(p, f3(-1.0, 0.0, 0.0))
            }
            _ => {
                let gate = side == 4 && p.x.abs() < 2.6 && p.y < 3.0;
                let ribs = 1.0 - 0.35 * bars(p.y, 0.4, 0.03, 0.02);
                let color = if gate {
                    f3(0.12, 0.24, 0.30) * ribs
                } else {
                    f3(0.44, 0.43, 0.40)
                };
                let n = f3(0.0, 0.0, if side == 4 { 1.0 } else { -1.0 });
                color * (1.0 + 0.15 * layers(p.x, p.y, 23, 4)) * arriving(p, n)
            }
        }
    };
    let sky = draw(width, |d| {
        let (p, side) = wall_of(low, high, d);
        let mut light = surface(p, side);
        if side == 2 {
            // The painted floor mirrors a little.
            let up = f3(d.x, -d.y, d.z);
            let (q, over) = wall_of(low - p, high - p, up);
            let part = 0.035 + 0.6 * (1.0 + d.y).powi(5);
            light = light.mix(surface(p + q, over), part);
        }
        light
    });
    expose(sky, 0.85)
}

/// Tubes of pink and blue light in a dark room.
fn neon(width: usize) -> Sky {
    struct Tube {
        from: F3,
        to: F3,
        color: F3,
    }
    let (low, high) = (f3(-4.5, -1.5, -5.5), f3(4.5, 2.8, 5.5));
    let pink = f3(1.0, 0.06, 0.46);
    let cyan = f3(0.02, 0.68, 1.0);
    let violet = f3(0.42, 0.10, 1.0);
    let tube = |from: F3, to: F3, color: F3| Tube { from, to, color };
    let tubes = [
        tube(f3(-4.4, 1.9, -5.2), f3(-4.4, 1.9, 2.0), pink),
        tube(f3(-4.4, 1.5, -5.2), f3(-4.4, 1.5, 2.0), pink),
        tube(f3(4.4, 0.4, -4.5), f3(4.4, 2.6, -1.0), cyan),
        tube(f3(4.4, 0.4, -3.3), f3(4.4, 2.6, 0.2), cyan),
        tube(f3(4.4, 0.4, -2.1), f3(4.4, 2.6, 1.4), cyan),
        tube(f3(-1.7, 0.1, -5.4), f3(0.0, 2.3, -5.4), cyan),
        tube(f3(0.0, 2.3, -5.4), f3(1.7, 0.1, -5.4), pink),
        tube(f3(1.7, 0.1, -5.4), f3(-1.7, 0.1, -5.4), violet),
        tube(f3(-2.5, 2.7, 4.6), f3(2.5, 2.7, 4.6), violet),
        tube(f3(-4.4, -1.4, 5.3), f3(4.4, -1.4, 5.3), pink),
    ];
    let closest = |p: F3, t: &Tube| {
        let way = t.to - t.from;
        let along = ((p - t.from).dot(way) / way.dot(way)).clamp(0.0, 1.0);
        t.from + way * along
    };
    let normals = [
        f3(1.0, 0.0, 0.0),
        f3(-1.0, 0.0, 0.0),
        f3(0.0, 1.0, 0.0),
        f3(0.0, -1.0, 0.0),
        f3(0.0, 0.0, 1.0),
        f3(0.0, 0.0, -1.0),
    ];
    let wall = |p: F3, side: usize| {
        let n = normals[side];
        let mut arriving = f3(0.010, 0.010, 0.018);
        for t in &tubes {
            // A long tube: its light falls with the distance and not with the square.
            let way = closest(p, t) - p;
            let away = way.length().max(0.05);
            let facing = (way.dot(n) / away).max(0.0) + 0.06;
            let long = (t.to - t.from).length();
            arriving += t.color * (0.42 * facing / away * (long / (long + away)));
        }
        let (a, b) = match side / 2 {
            0 => (p.z, p.y),
            1 => (p.x, p.z),
            _ => (p.x, p.y),
        };
        let tiles = 1.0 - 0.6 * bars(a, 0.6, 0.012, 0.008).max(bars(b, 0.6, 0.012, 0.008));
        let grain = 1.0 + 0.3 * layers(1.5 * a, 1.5 * b, 77, 4);
        arriving * f3(0.34, 0.33, 0.36) * (tiles * grain)
    };
    // How close a ray passes to a tube.
    let seen = |origin: F3, d: F3| {
        let mut light = F3::ZERO;
        for t in &tubes {
            let way = t.to - t.from;
            let (b, c) = (d.dot(way), way.dot(way));
            let start = t.from - origin;
            let (e, f) = (d.dot(start), way.dot(start));
            let below = c - b * b;
            let along = if below > 1e-6 {
                ((b * e - f) / below).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let point = start + way * along;
            let ahead = point.dot(d);
            if ahead <= 0.0 {
                continue;
            }
            let away = (point - d * ahead).length();
            let core = smooth(0.035, 0.022, away);
            let halo = 0.10 * (-9.0 * away).exp();
            light += (t.color * 26.0 + F3::ONE * 6.0) * core + t.color * halo;
        }
        light
    };
    let sky = draw(width, |d| {
        let (p, side) = wall_of(low, high, d);
        let mut light = wall(p, side) + seen(F3::ZERO, d);
        if side == 2 {
            // Water on the floor.
            let ripple = 0.035 * layers(2.2 * p.x, 2.2 * p.z, 50, 3);
            let up = f3(d.x + ripple, -d.y, d.z + ripple).unit();
            let (q, over) = wall_of(low - p, high - p, up);
            let part = 0.12 + 0.7 * (1.0 + d.y).powi(4);
            light = light * (1.0 - part) + (wall(p + q, over) + seen(p, up)) * part;
        }
        light
    });
    expose(sky, 0.45)
}
