//! The light around a scene. A picture takes a while to paint, so it is kept.

use super::document::SkyPart;
use super::shape::Key;
use crate::viewport::math::{Vec3, Y, about, scale, turn};
use crate::{clock, space};
use algorithms::rendering::sky::{Disk, PRESETS, Sky, SkyPainter};
use exchange::base64;
use parse::json::{FromJson, JsonError, ToJson, Value};
use render::studio::{Light, LightKind, SkyDisk};
use std::sync::Arc;

/// Pixels around the horizon: at once for the light, then for mirrors, and for the largest background.
/// The renderer adds the details of clouds and land, but not those of rooms.
const FIRST: usize = 256;
const MIDDLE: usize = 1024;
const OPEN: usize = 2048;
const LARGEST: usize = 4096;
/// In exported files, where a larger one needs more room than most scenes.
const IN_FILES: usize = 512;
/// Radius of the sun as an angle.
const SUN: f32 = 0.00465;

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

impl ToJson for Picture {
    fn to_json(&self) -> Value {
        base64::encode(&self.bytes).into()
    }
}

impl FromJson for Picture {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let text = String::from_json(value)?;
        let bytes = base64::decode(&text).ok_or_else(|| JsonError::new("the sky is not base64"))?;
        Self::new(bytes).map_err(JsonError::new)
    }
}

fn gray() -> Sky {
    Sky {
        width: 2,
        height: 1,
        rgb: vec![0.5; 6],
    }
}

/// The picture of one sky, and the sun that is not in it.
pub struct Painted {
    of: u64,
    pub sky: space::Sky,
    sun: Option<(Vec3, Vec3)>,
    /// Whether the pictures have the sun in them, because it is no light of its own.
    has_sun: bool,
    /// The sun or the moon to draw into the background.
    pub disk: Option<SkyDisk>,
    pub stars: f32,
    /// Works on a sharper picture, and what comes next.
    painter: Option<(SkyPainter, Step)>,
}

/// Sharper pictures of a sky, each from the one before.
#[derive(Clone, Copy)]
enum Step {
    /// The background with this many pixels around the horizon.
    Backdrop(usize),
    Mirrors,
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
        let of = Self::key(part);
        let picture = |sky: Sky| space::Sky {
            key: of,
            width: sky.width as u32,
            height: sky.height as u32,
            rgb: Arc::new(sky.rgb),
            sharp: None,
            backdrop: None,
        };
        let disk = |direction, irradiance, radius| SkyDisk {
            direction,
            irradiance,
            radius,
        };
        if let Some(full) = own {
            let sun = full.brightest();
            let still = full.without_sun();
            let wide = 2 * MIDDLE;
            let painter =
                (full.width < wide).then(|| (SkyPainter::enlarge(&still, wide), Step::Mirrors));
            return Self {
                of,
                has_sun: !part.sun,
                sun: sun.filter(|_| part.sun),
                disk: sun.map(|(toward, light)| disk(toward, light, SUN)),
                stars: 0.0,
                painter,
                sky: picture(if part.sun { still } else { full }),
            };
        }
        let Some(mut painter) = SkyPainter::new(&part.preset, FIRST) else {
            return Self {
                of,
                has_sun: !part.sun,
                sun: None,
                disk: None,
                stars: 0.0,
                painter: None,
                sky: picture(gray()),
            };
        };
        painter.paint(usize::MAX);
        let mut first = painter.sky();
        if !part.sun {
            // Without a light of its own, the sun has to be in the picture that gives the light.
            first = Sky::preset(&part.preset, FIRST);
        }
        let backdrop = painter.backdrop().map(Arc::new);
        let light = painter.disk();
        painter.restart_backdrop(MIDDLE);
        // Everything is white in it.
        let is_plain = part.preset == "white";
        Self {
            of,
            has_sun: !part.sun,
            sun: light
                .filter(|_| part.sun)
                .map(|disk| (disk.direction, disk.irradiance)),
            disk: light.map(|d| disk(d.direction, d.irradiance, d.radius)),
            stars: painter.stars(),
            painter: (!is_plain).then_some((painter, Step::Backdrop(MIDDLE))),
            sky: space::Sky {
                backdrop,
                ..picture(first.unwrap_or_else(gray))
            },
        }
    }

    /// The picture for exports.
    pub fn for_files(&self) -> Sky {
        let is_small = (self.sky.width as usize) < IN_FILES;
        let sharp = self.sky.sharp.as_deref().filter(|_| is_small);
        let picture = sharp.unwrap_or(&self.sky);
        let whole = Sky {
            width: picture.width as usize,
            height: picture.height as usize,
            rgb: picture.rgb.to_vec(),
        };
        match sharp {
            Some(_) => whole.smaller(whole.width.div_ceil(IN_FILES)),
            None => whole,
        }
    }

    /// Paints for about this many milliseconds, and says whether the sky is finished.
    pub fn polish(&mut self, ms: f64) -> bool {
        let Some((painter, step)) = &mut self.painter else {
            return true;
        };
        let start = clock::now();
        while !painter.paint(1) {
            if clock::now() - start > ms {
                return false;
            }
        }
        let next = match *step {
            Step::Backdrop(width) => {
                self.sky.backdrop = painter.backdrop().map(Arc::new);
                let backdrop = self.sky.backdrop.as_ref();
                let is_open = backdrop.is_some_and(|b| b.ground.is_some());
                match width {
                    MIDDLE => Some(Step::Mirrors),
                    LARGEST => None,
                    OPEN if is_open => None,
                    _ => Some(Step::Backdrop(2 * width)),
                }
            }
            Step::Mirrors => {
                if let Some(mut sky) = painter.sky() {
                    if let Some(disk) = self.disk.filter(|_| self.has_sun) {
                        sky.add_disk(&Disk {
                            direction: disk.direction,
                            irradiance: disk.irradiance,
                            radius: disk.radius,
                        });
                    }
                    self.sky.sharp = Some(Arc::new(space::Sky {
                        key: !self.of,
                        width: sky.width as u32,
                        height: sky.height as u32,
                        rgb: Arc::new(sky.rgb),
                        ..space::Sky::default()
                    }));
                }
                painter.backdrop().map(|_| Step::Backdrop(2 * MIDDLE))
            }
        };
        let Some(next) = next else {
            self.painter = None;
            return true;
        };
        match next {
            Step::Backdrop(width) => painter.restart_backdrop(width),
            Step::Mirrors => painter.restart(MIDDLE),
        }
        *step = next;
        false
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
