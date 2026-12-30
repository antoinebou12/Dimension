//! Curves that turn any amount of light into the 256 steps of a screen.
//!
//! Sources: Reinhard and others, *Photographic Tone Reproduction for Digital Images*, 2002;
//! K. Narkowicz, *ACES Filmic Tone Mapping Curve*, 2016; T. Sobotka, *AgX*, 2022, in the short form
//! of B. Wrensch, 2023; Khronos Group, *PBR Neutral Tone Mapper*, 2024.

use super::float3::{F3, f3};

/// How to map light to a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneCurve {
    /// Clips at 1.
    Linear,
    /// `x / (1 + x)`, applied to the brightness.
    Reinhard,
    /// The film-like curve of ACES.
    #[default]
    Aces,
    /// Keeps the hue of strong lights, and lets them fade to white.
    Agx,
    /// Keeps the colors of products, and only presses the highlights together.
    Neutral,
}

impl ToneCurve {
    /// From linear light to linear light between 0 and 1.
    #[must_use]
    pub fn apply(self, rgb: [f32; 3]) -> [f32; 3] {
        // Above this, all curves are white, and squares still fit into the numbers.
        let c = F3::from(rgb).max(F3::ZERO).min(F3::ONE * 1e8);
        let shown = match self {
            Self::Linear => c,
            Self::Reinhard => c * (1.0 / (1.0 + c.brightness())),
            Self::Aces => {
                let curve = |x: f32| (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
                f3(curve(c.x), curve(c.y), curve(c.z))
            }
            Self::Agx => agx(c),
            Self::Neutral => neutral(c),
        };
        shown.max(F3::ZERO).min(F3::ONE).into()
    }

    /// Bytes for a screen, from linear light at an exposure in stops.
    #[must_use]
    pub fn bytes(self, rgb: [f32; 3], exposure: f32) -> [u8; 3] {
        let scale = exposure.exp2();
        self.apply(rgb.map(|v| v * scale))
            .map(|v| (255.0 * to_srgb(v) + 0.5) as u8)
    }
}

fn agx(c: F3) -> F3 {
    let into = f3(0.842_479_1, 0.042_328_24, 0.042_375_65) * c.x
        + f3(0.078_433_6, 0.878_468_6, 0.078_433_6) * c.y
        + f3(0.079_223_75, 0.079_166_13, 0.879_143) * c.z;
    let curve = |x: f32| {
        const LOW: f32 = -12.473_93;
        const HIGH: f32 = 4.026_069;
        let x = (x.max(1e-10).log2().clamp(LOW, HIGH) - LOW) / (HIGH - LOW);
        let (x2, x4) = (x * x, x * x * x * x);
        15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x
            - 0.002_32
    };
    let v = f3(curve(into.x), curve(into.y), curve(into.z));
    let out = f3(1.196_879, -0.052_896_85, -0.052_971_64) * v.x
        + f3(-0.098_020_88, 1.151_903_1, -0.098_043_45) * v.y
        + f3(-0.099_029_74, -0.098_961_18, 1.151_073_7) * v.z;
    let light = |x: f32| x.max(0.0).powf(2.2);
    f3(light(out.x), light(out.y), light(out.z))
}

fn neutral(c: F3) -> F3 {
    const START: f32 = 0.8 - 0.04;
    const DESATURATION: f32 = 0.15;
    let low = c.x.min(c.y).min(c.z);
    let offset = if low < 0.08 {
        low - 6.25 * low * low
    } else {
        0.04
    };
    let c = c + F3::ONE * -offset;
    let peak = c.largest();
    if peak < START {
        return c;
    }
    let d = 1.0 - START;
    let pressed = 1.0 - d * d / (peak + d - START);
    let gray = 1.0 - 1.0 / (DESATURATION * (peak - pressed) + 1.0);
    (c * (pressed / peak)).mix(F3::ONE * pressed, gray)
}

/// The sRGB curve, from linear light between 0 and 1.
#[inline]
#[must_use]
pub fn to_srgb(light: f32) -> f32 {
    if light <= 0.003_130_8 {
        12.92 * light
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// Linear light of an sRGB value between 0 and 1.
#[inline]
#[must_use]
pub fn from_srgb(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}
