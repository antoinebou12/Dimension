//! Materials by name: what the surface of an entity is made of.

use std::collections::BTreeMap;

use algorithms::rendering::surface_maps::{generate_maps, normals_from_height, SurfacePreset};

/// What a surface is made of. The color comes from the entity.
#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// 0 for plastic, 1 for metal.
    pub metallic: f32,
    /// 0 for a mirror, 1 for chalk.
    pub roughness: f32,
    /// Strength of a clear coat.
    pub clearcoat: f32,
    /// 0 for clear glass, 1 for a solid body.
    pub opacity: f32,
    /// Takes the color of the entity. Without it, the textures keep their own color.
    pub tinted: bool,
    /// Makes the textures. They are made once, when the material is first seen.
    pub maps: Option<fn() -> Maps>,
    /// Depth of the relief, as a share of one repeat of the textures.
    pub relief: f32,
}

impl Default for Material {
    /// Shiny plastic.
    fn default() -> Self {
        Self {
            metallic: 0.0,
            roughness: 0.38,
            clearcoat: 0.25,
            opacity: 1.0,
            tinted: true,
            maps: None,
            relief: 0.0,
        }
    }
}

/// Square textures with four bytes per pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Maps {
    /// Pixels along one side.
    pub size: u32,
    /// Color in sRGB.
    pub color: Vec<u8>,
    /// Normals with +Y up, and the height in the last byte.
    pub normal: Vec<u8>,
    /// Occlusion, roughness and metal.
    pub orm: Vec<u8>,
}

/// Materials by name, see [`crate::Engine::materials`].
pub type MaterialRegistry = BTreeMap<String, Material>;

/// Depth of the stones and bricks.
const RELIEF: f32 = 0.07;

/// The materials that every engine knows.
#[must_use]
pub fn builtin_materials() -> MaterialRegistry {
    let plastic = Material::default();
    let metal = |roughness| Material {
        metallic: 1.0,
        clearcoat: 0.0,
        roughness,
        ..plastic
    };
    let stone = |maps, relief| Material {
        roughness: 1.0,
        clearcoat: 0.0,
        tinted: false,
        maps: Some(maps),
        relief,
        ..plastic
    };
    let all = [
        (
            "Bark",
            stone(|| relief_maps(SurfacePreset::RuggedBark), RELIEF),
        ),
        (
            "Bricks",
            stone(|| relief_maps(SurfacePreset::WeatheredBrick), 0.6 * RELIEF),
        ),
        (
            "Checkerboard",
            Material {
                maps: Some(checkerboard),
                ..plastic
            },
        ),
        (
            "Cobblestones",
            stone(|| relief_maps(SurfacePreset::Cobblestone), RELIEF),
        ),
        (
            "Glass",
            Material {
                roughness: 0.05,
                clearcoat: 0.0,
                opacity: 0.25,
                ..plastic
            },
        ),
        (
            "Matte",
            Material {
                roughness: 0.9,
                clearcoat: 0.0,
                ..plastic
            },
        ),
        ("Metal", metal(0.3)),
        ("Mirror", metal(0.04)),
        ("Plastic", plastic),
        (
            "Rock",
            stone(|| relief_maps(SurfacePreset::CrackedRock), RELIEF),
        ),
    ];
    all.map(|(name, material)| (name.to_owned(), material))
        .into()
}

fn relief_maps(preset: SurfacePreset) -> Maps {
    let maps = generate_maps(preset, 256, 1.0);
    let size = maps.size;
    // The slopes belong to the depth of the relief.
    let slopes = normals_from_height(&maps.height, size, size as f32 * RELIEF);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut result = Maps {
        size: size as u32,
        color: Vec::with_capacity(4 * size * size),
        normal: Vec::with_capacity(4 * size * size),
        orm: Vec::with_capacity(4 * size * size),
    };
    for i in 0..size * size {
        let [r, g, b] = [0, 1, 2].map(|c| maps.diffuse_rgb[3 * i + c]);
        let [x, y, z] = [0, 1, 2].map(|c| slopes[3 * i + c]);
        result.color.extend([r, g, b, 255]);
        // Rows go down, but +Y goes up.
        result.normal.extend([x, 255 - y, z, byte(maps.height[i])]);
        result
            .orm
            .extend([byte(maps.ao[i]), byte(maps.roughness[i]), 0, 255]);
    }
    result
}

fn checkerboard() -> Maps {
    const SIZE: u32 = 128;
    let mut color = Vec::with_capacity((4 * SIZE * SIZE) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let gray = if (8 * x / SIZE + 8 * y / SIZE).is_multiple_of(2) {
                255
            } else {
                70
            };
            color.extend([gray, gray, gray, 255]);
        }
    }
    let every = |pixel: [u8; 4]| pixel.repeat((SIZE * SIZE) as usize);
    Maps {
        size: SIZE,
        color,
        normal: every([128, 128, 255, 255]),
        orm: every([255, 255, 255, 255]),
    }
}
