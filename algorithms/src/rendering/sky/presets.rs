//! Skies from formulas, and what they have in common.

use super::clouds::{Clouds, Seen};
use super::land::Land;
use super::{Disk, indoors, outdoors};
use crate::images::noise;
use crate::rendering::float3::{F3, f3};

/// Id and label of each sky that [`Sky::preset`](super::Sky::preset) knows.
pub const PRESETS: &[(&str, &str)] = &[
    ("studio", "Studio"),
    ("day", "Clear day"),
    ("sunset", "Golden hour"),
    ("dusk", "Blue hour"),
    ("overcast", "Overcast"),
    ("night", "Moonlight"),
    ("workshop", "Hall"),
    ("neon", "Neon"),
    ("white", "White"),
];

/// What a ray finds in the air.
#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub light: F3,
    /// Share of the light behind the clouds.
    pub left: f32,
}

/// What it takes to draw clouds finer than their picture.
pub(super) struct Layer {
    /// The light without them.
    pub clear: Box<dyn Fn(F3) -> F3>,
    /// Height of their middle in kilometers.
    pub height: f32,
    pub lumps: [f32; 2],
}

/// The light from each direction, before it is drawn.
pub(super) struct Scene {
    pub light: Box<dyn Fn(F3) -> Ray>,
    pub layer: Option<Layer>,
    /// What hides the light below the horizon.
    pub land: Option<Land>,
    /// How bright a white floor is without the sun.
    pub level: f32,
    /// The sun or the moon, which the picture leaves out.
    pub disk: Option<Disk>,
    /// Brightness of the stars, which the picture leaves out.
    pub stars: f32,
}

impl Scene {
    pub fn new(light: impl Fn(F3) -> F3 + 'static, level: f32) -> Self {
        let light = move |d: F3| Ray {
            light: light(d),
            left: 1.0,
        };
        Self {
            light: Box::new(light),
            layer: None,
            land: None,
            level,
            disk: None,
            stars: 0.0,
        }
    }

    /// Clouds in front of a clear sky. `look` finds them in a direction.
    pub fn cloudy(
        clear: impl Fn(F3) -> F3 + Clone + 'static,
        clouds: Clouds,
        look: impl Fn(&Clouds, F3) -> Seen + 'static,
        level: f32,
    ) -> Self {
        let layer = Layer {
            clear: Box::new(clear.clone()),
            height: 0.5 * (clouds.low + clouds.high),
            lumps: [
                0.44 * clouds.scale,
                0.16 + 0.22 * smooth(3.0, 30.0, clouds.thick),
            ],
        };
        let light = move |d: F3| {
            let seen = look(&clouds, d);
            Ray {
                light: clear(d) * seen.left + seen.light,
                left: seen.left,
            }
        };
        Self {
            light: Box::new(light),
            layer: Some(layer),
            ..Self::new(|_| F3::ZERO, level)
        }
    }
}

pub(super) fn scene(id: &str) -> Option<Scene> {
    Some(match id {
        "studio" => indoors::studio(),
        "day" => outdoors::day(),
        "sunset" => outdoors::golden_hour(),
        "dusk" => outdoors::blue_hour(),
        "overcast" => outdoors::overcast(),
        "night" => outdoors::moonlight(),
        "workshop" => indoors::hall(),
        "neon" => indoors::neon(),
        "white" => Scene::new(|_| F3::ONE, 1.0),
        _ => return None,
    })
}

/// From 0 at `from` to 1 at `to`.
pub(super) fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The direction at two angles in degrees: to the right of the middle, and above the horizon.
pub(super) fn toward(right: f32, up: f32) -> F3 {
    let ((sr, cr), (su, cu)) = (right.to_radians().sin_cos(), up.to_radians().sin_cos());
    f3(cu * sr, su, -cu * cr)
}

pub(super) fn layers(x: f32, y: f32, seed: u32, count: u32) -> f32 {
    noise::layers(f64::from(x), f64::from(y), seed, count, 0.5) as f32
}

/// A number from 0 to 1 that belongs to a cell.
pub(super) fn dice(x: i32, y: i32, seed: u32) -> f32 {
    noise::value_noise(f64::from(x), f64::from(y), seed) as f32
}
