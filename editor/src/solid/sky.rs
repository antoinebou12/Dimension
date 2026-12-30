//! The light around a scene. A picture takes a while to paint, so it is kept.

use super::document::SkyPart;
use super::shape::Key;
use crate::space;
use crate::viewport::math::{Vec3, Y, about, scale, turn};
use algorithms::rendering::sky::{PRESETS, Sky};
use exchange::base64;
use render::studio::{Light, LightKind};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::sync::Arc;

const WIDTH: usize = 512;

pub fn names() -> impl Iterator<Item = &'static str> {
    PRESETS.iter().map(|p| p.0)
}

/// The bytes of a `.hdr` file, base64 in scene files.
#[derive(Clone, Debug)]
pub struct Picture {
    bytes: Arc<Vec<u8>>,
    key: u64,
}

impl Picture {
    pub fn new(bytes: Vec<u8>) -> Result<Self, String> {
        Sky::read_hdr(&bytes).map_err(|e| e.to_string())?;
        let mut key = Key::new();
        bytes.iter().for_each(|b| key.add(u64::from(*b)));
        Ok(Self {
            key: key.done(),
            bytes: Arc::new(bytes),
        })
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&base64::encode(&self.bytes))
    }
}

impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let text = String::deserialize(deserializer)?;
        let bytes =
            base64::decode(&text).ok_or_else(|| D::Error::custom("the sky is not base64"))?;
        Self::new(bytes).map_err(D::Error::custom)
    }
}

/// The picture of one sky, and the sun that was taken out of it.
#[derive(Clone, Debug)]
pub struct Painted {
    of: u64,
    pub sky: space::Sky,
    sun: Option<(Vec3, Vec3)>,
}

impl Painted {
    fn key(part: &SkyPart) -> u64 {
        let mut key = Key::new();
        match &part.picture {
            Some(picture) => key.add(picture.key),
            None => key.text(&part.preset),
        }
        key.add(u64::from(part.sun));
        key.done()
    }

    pub fn is_of(&self, part: &SkyPart) -> bool {
        self.of == Self::key(part)
    }

    pub fn new(part: &SkyPart) -> Self {
        let own = part
            .picture
            .as_ref()
            .and_then(|p| Sky::read_hdr(&p.bytes).ok());
        let full = own.or_else(|| Sky::preset(&part.preset, WIDTH));
        let full = full.unwrap_or_else(|| Sky {
            width: 2,
            height: 1,
            rgb: vec![0.5; 6],
        });
        let sun = full.brightest().filter(|_| part.sun);
        let sky = if sun.is_some() {
            full.without_sun()
        } else {
            full
        };
        let of = Self::key(part);
        Self {
            of,
            sun,
            sky: space::Sky {
                key: of,
                width: sky.width as u32,
                height: sky.height as u32,
                rgb: Arc::new(sky.rgb),
            },
        }
    }

    pub fn light(&self, part: &SkyPart) -> Option<Light> {
        let (toward, irradiance) = self.sun?;
        let toward = turn(about(Y, part.turn.to_radians()), toward);
        let most = irradiance.iter().fold(0.0_f32, |a, b| a.max(*b));
        (most > 0.0 && part.strength > 0.0).then(|| Light {
            id: 0,
            kind: LightKind::Sun,
            position: scale(toward, 50.0),
            direction: scale(toward, -1.0),
            color: scale(irradiance, 1.0 / most),
            intensity: most * part.strength,
            range: 0.0,
            casts_shadow: true,
        })
    }
}
