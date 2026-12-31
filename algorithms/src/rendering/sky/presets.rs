//! Skies from formulas, and what they have in common.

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

/// The light from each direction, before it is drawn.
pub(super) struct Scene {
    pub light: Box<dyn Fn(F3) -> F3>,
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
        Self {
            light: Box::new(light),
            land: None,
            level,
            disk: None,
            stars: 0.0,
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
