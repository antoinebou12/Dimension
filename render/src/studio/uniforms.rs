//! Values that the shaders read, in the layout of WGSL.

use crate::pod;

use super::environment::Environment;
use super::lens::Lens;
use super::math::{add, dot, scale, sub, unit_or, Mat4, Vec3, IDENTITY};
use super::shadows::{ShadowPlan, TILES};
use super::types::{Light, LightKind, Shading, ToneMap, ViewSettings};

pub(super) const MAX_LIGHTS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct ViewData {
    view_projection: Mat4,
    to_view: Mat4,
    eye: [f32; 4],
    forward: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    size: [f32; 4],
    lens: [f32; 4],
}
pod!(ViewData: view_projection, to_view, eye, forward, right, up, size, lens);

fn with(v: Vec3, w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

impl ViewData {
    pub fn new(lens: &Lens) -> Self {
        let [width, height] = lens.size;
        Self {
            view_projection: lens.view_projection,
            to_view: lens.view,
            eye: with(lens.position, f32::from(u8::from(lens.orthographic))),
            forward: with(lens.forward, lens.focus),
            right: with(lens.right, 1.0),
            up: with(lens.up, 0.0),
            size: [width, height, 1.0 / width, 1.0 / height],
            lens: [lens.half[0], lens.half[1], lens.near, lens.far],
        }
    }

    /// For the eye: the shading of things without one of their own, and the pixels per CSS pixel.
    pub fn of_eye(lens: &Lens, shading: Shading, pixel_ratio: f32) -> Self {
        let mut data = Self::new(lens);
        data.right[3] = pixel_ratio;
        data.up[3] = match shading {
            Shading::Blueprint => 2.0,
            _ => f32::from(u8::from(has_border(shading))),
        };
        data
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct LightData {
    position: [f32; 4],
    direction: [f32; 4],
    color: [f32; 4],
    cone: [f32; 4],
}
pod!(LightData: position, direction, color, cone);

impl LightData {
    fn new(light: &Light, tile: i32) -> Self {
        let (kind, cone) = match light.kind {
            LightKind::Sun => (0.0, [0.0; 4]),
            LightKind::Point => (1.0, [0.0; 4]),
            LightKind::Spot { inner, outer } => {
                let (inner, outer) = (inner.min(outer).cos(), outer.cos());
                let slope = 1.0 / (inner - outer).max(1e-4);
                (2.0, [slope, -outer * slope, 0.0, 0.0])
            }
        };
        let fade = if light.range > 0.0 {
            1.0 / (light.range * light.range)
        } else {
            0.0
        };
        Self {
            position: with(light.position, kind),
            direction: with(unit_or(light.direction, [0.0, -1.0, 0.0]), fade),
            color: with(scale(light.color, light.intensity.max(0.0)), tile as f32),
            cone,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct SceneData {
    environment: [f32; 4],
    style: [f32; 4],
    shadow: [f32; 4],
    shadow_texels: [f32; 4],
    key: [f32; 4],
    disk: [f32; 4],
    disk_light: [f32; 4],
    fade: [f32; 4],
    shadow_tiles: [[f32; 4]; TILES],
    shadow_sources: [[f32; 4]; TILES],
    shadow_matrices: [Mat4; TILES],
    harmonics: [[f32; 4]; 9],
    land: [[f32; 4]; 5],
    lights: [LightData; MAX_LIGHTS],
}
pod!(SceneData: environment, style, shadow, shadow_texels, key, disk, disk_light, fade, shadow_tiles, shadow_sources, shadow_matrices, harmonics, land, lights);

/// The brightest that a disk in the sky is drawn. More would only make its glow larger.
const BRIGHTEST: f32 = 160.0;

impl SceneData {
    /// `fades` is the distance from which on an endless floor turns into the background.
    pub fn new(
        settings: &ViewSettings,
        lights: &[Light],
        shadows: &ShadowPlan,
        environment: &Environment,
        occlusion: bool,
        fades: [f32; 2],
    ) -> Self {
        let (sine, cosine) = settings.environment_turn.sin_cos();
        let stars = settings.stars.max(0.0);
        let (disk, disk_light) = match settings.sky_disk.filter(|disk| disk.radius > 0.0) {
            Some(disk) => {
                let area = std::f32::consts::PI * disk.radius * disk.radius;
                let most = disk.irradiance.iter().fold(1e-9_f32, |a, b| a.max(*b)) / area;
                let light = scale(disk.irradiance, most.min(BRIGHTEST) / (most * area));
                (with(disk.direction, disk.radius), with(light, stars))
            }
            None => ([0.0; 4], [0.0, 0.0, 0.0, stars]),
        };
        let mut data = Self {
            environment: [
                settings.environment.max(0.0),
                cosine,
                sine,
                environment.last_level,
            ],
            style: [
                settings.shading as u32 as f32,
                if occlusion {
                    2.0 * settings.occlusion.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                settings.background_blur.clamp(0.0, 1.0),
                lights.len().min(MAX_LIGHTS) as f32,
            ],
            shadow: [
                settings.shadow_softness.max(0.0),
                1.0 / shadows.atlas[0].max(1) as f32,
                1.0 / shadows.atlas[1].max(1) as f32,
                0.0,
            ],
            key: match environment.key.filter(|_| shadows.of_sky) {
                Some(key) => with(scale(key.light, settings.environment.max(0.0)), 1.0),
                None => [0.0; 4],
            },
            disk,
            disk_light,
            fade: [
                fades[0],
                fades[1].max(fades[0] + 1e-3),
                f32::from(u8::from(shows_sky(settings))),
                0.0,
            ],
            shadow_matrices: [IDENTITY; TILES],
            harmonics: environment.harmonics,
            land: match &environment.scenery {
                Some(scenery) => scenery.land,
                None => [[0.0; 4], [0.0; 4], [0.0; 4], [0.0, 1.0, 0.0, 0.0], [0.0; 4]],
            },
            ..Self::default()
        };
        for (i, tile) in shadows.tiles.iter().enumerate() {
            if let Some(tile) = tile {
                data.shadow_texels[i] = tile.texel;
                data.shadow_tiles[i] = shadows.area(tile);
                data.shadow_sources[i] = if tile.lens.orthographic {
                    with(scale(tile.lens.forward, -1.0), 1.0)
                } else {
                    with(tile.lens.position, 2.0)
                };
                data.shadow_matrices[i] = tile.lens.view_projection;
            }
        }
        for ((slot, light), tile) in data.lights.iter_mut().zip(lights).zip(&shadows.of_light) {
            *slot = LightData::new(light, *tile);
        }
        data
    }
}

/// Shadings that show values instead of light.
pub(super) fn shows_data(shading: Shading) -> bool {
    matches!(
        shading,
        Shading::Albedo
            | Shading::Normals
            | Shading::Depth
            | Shading::Roughness
            | Shading::Metallic
            | Shading::Uv
            | Shading::Id
    )
}

/// Shadings that mark where the distance or the direction of the surface jumps.
pub(super) fn has_border(shading: Shading) -> bool {
    matches!(
        shading,
        Shading::Toon
            | Shading::Gooch
            | Shading::Hatching
            | Shading::Ink
            | Shading::Halftone
            | Shading::Blueprint
    )
}

/// sRGB colors of the paper behind a drawing, at the top and at the bottom.
fn paper(shading: Shading) -> Option<[Vec3; 2]> {
    let warm = [0.965, 0.955, 0.93];
    match shading {
        Shading::Gooch => Some([[0.90, 0.91, 0.93], [0.74, 0.76, 0.80]]),
        Shading::Hatching | Shading::Ink | Shading::Halftone => Some([warm, warm]),
        Shading::XRay => Some([[0.02, 0.05, 0.09], [0.01, 0.02, 0.05]]),
        Shading::Blueprint => Some([[0.13, 0.29, 0.52], [0.11, 0.26, 0.48]]),
        _ => None,
    }
}

/// Pictures of data and drawings have a plain background.
pub(super) fn shows_sky(settings: &ViewSettings) -> bool {
    settings.background && !shows_data(settings.shading) && paper(settings.shading).is_none()
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct FinishData {
    curve: [f32; 4],
    top: [f32; 4],
    bottom: [f32; 4],
}
pod!(FinishData: curve, top, bottom);

impl FinishData {
    /// `borders` says whether something in the picture has them, and `glow` whether lights glow.
    pub fn new(settings: &ViewSettings, borders: bool, glow: bool, pixel_ratio: f32) -> Self {
        let curve = match settings.tone_map {
            ToneMap::Linear => 0.0,
            ToneMap::Reinhard => 1.0,
            ToneMap::Aces => 2.0,
            ToneMap::Agx => 3.0,
            ToneMap::Neutral => 4.0,
        };
        let paper = paper(settings.shading);
        let backdrop = paper.unwrap_or(settings.backdrop);
        let block = if settings.pixel_art > 0.0 {
            (settings.pixel_art * pixel_ratio).round().clamp(2.0, 64.0)
        } else {
            0.0
        };
        Self {
            curve: [
                curve,
                settings.exposure.clamp(-30.0, 30.0).exp2(),
                if glow {
                    settings.bloom.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                block,
            ],
            top: with(backdrop[0], f32::from(u8::from(borders))),
            bottom: with(backdrop[1], f32::from(u8::from(paper.is_some()))),
        }
    }
}

const RED: [f32; 4] = [0.93, 0.27, 0.33, 1.0];
const GREEN: [f32; 4] = [0.45, 0.78, 0.25, 1.0];
const BLUE: [f32; 4] = [0.27, 0.52, 0.95, 1.0];

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct OverlayData {
    grid_middle: [f32; 4],
    grid_u: [f32; 4],
    grid_v: [f32; 4],
    color_u: [f32; 4],
    color_v: [f32; 4],
    widths: [f32; 4],
}
pod!(OverlayData: grid_middle, grid_u, grid_v, color_u, color_v, widths);

impl OverlayData {
    /// The grid lies on the floor. A parallel eye that looks along the floor gets a grid behind the
    /// scene that faces it.
    pub fn new(lens: &Lens, settings: &ViewSettings, pixel_ratio: f32) -> Self {
        const X: Vec3 = [1.0, 0.0, 0.0];
        const Y: Vec3 = [0.0, 1.0, 0.0];
        const Z: Vec3 = [0.0, 0.0, 1.0];
        let ahead = lens.forward.map(f32::abs);
        let upright = lens.orthographic && ahead[1] < 0.05;
        let (normal, u, v, color_u, color_v) = match upright {
            true if ahead[2] >= ahead[0] => (Z, X, Y, RED, GREEN),
            true => (X, Z, Y, BLUE, GREEN),
            false => (Y, Z, X, BLUE, RED),
        };
        let target = add(lens.position, scale(lens.forward, lens.focus));
        let middle = sub(target, scale(normal, dot(target, normal)));
        let reach = if lens.orthographic {
            // A flat view of the floor sees more of it the lower the eye looks.
            let slant = dot(lens.forward, normal).abs().max(0.02);
            1.5 * (lens.half[0] + lens.half[1] + dot(target, normal).abs()) / slant
        } else {
            let height = dot(lens.position, normal).abs();
            (24.0 * lens.focus.max(height)).max(20.0 * settings.grid_step)
        };
        Self {
            grid_middle: with(middle, reach),
            grid_u: with(u, settings.grid_step.max(1e-4)),
            grid_v: with(v, f32::from(u8::from(upright))),
            color_u,
            color_v,
            widths: [1.6 * pixel_ratio, 2.2 * pixel_ratio, 0.0, 0.0],
        }
    }
}
