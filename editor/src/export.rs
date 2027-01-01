//! Files that leave the Studio.

use crate::desk::Desk;
use crate::space::{CatalogItem, Space};
use exchange::ecs::World;
use exchange::stage::{Camera, Stage, Texture};
use exchange::{write_csv, write_glb, write_obj_zip, write_stl, write_usda, write_usdz};
use parse::json::FromJson;

pub const FORMATS: [CatalogItem; 9] = [
    CatalogItem::new(
        "json",
        "Dimension",
        "file",
        "The whole scene, to open it again",
    ),
    CatalogItem::new(
        "glb",
        "glTF",
        "box",
        "Meshes, textures, lights and the recording as animation",
    ),
    CatalogItem::new(
        "usdz",
        "USD package",
        "layers",
        "A USD stage with time samples, physics and its pictures",
    ),
    CatalogItem::new(
        "usda",
        "USD text",
        "code",
        "The same stage as text, without pictures",
    ),
    CatalogItem::new(
        "ecs",
        "ECS tables",
        "ecs",
        "Entities and components, for game engines",
    ),
    CatalogItem::new(
        "obj",
        "OBJ",
        "mesh",
        "Meshes, materials and textures as a ZIP archive",
    ),
    CatalogItem::new("stl", "STL", "print", "Only triangles, for 3D printing"),
    CatalogItem::new(
        "csv",
        "CSV",
        "chart",
        "Places and velocities of all bodies over time",
    ),
    CatalogItem::new("png", "Picture", "image", "What the viewport shows"),
];

#[derive(Clone, Debug, FromJson)]
#[json(default)]
pub struct ExportOptions {
    pub animation: bool,
    pub fps: f32,
    pub textures: bool,
    pub texture_size: u32,
    pub selection: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            animation: true,
            fps: 30.0,
            textures: true,
            texture_size: 1024,
            selection: false,
        }
    }
}

pub fn export<S: Space>(
    desk: &Desk<S>,
    format: &str,
    options: &ExportOptions,
) -> Result<Vec<u8>, String> {
    if !(1.0..=240.0).contains(&options.fps) {
        return Err(format!("fps: {} is not between 1 and 240", options.fps));
    }
    let clip = match format {
        "csv" => desk.timeline.clip(None),
        "glb" | "usda" | "usdz" if options.animation => desk.timeline.clip(Some(options.fps)),
        _ => Vec::new(),
    };
    let only = options.selection.then(|| desk.selection());
    let mut stage = desk.space.stage(only, &clip);
    let eye = desk.view.eye();
    if !eye.orthographic {
        stage.camera = Some(Camera {
            position: eye.position,
            target: eye.target,
            fov: eye.height,
        });
    }
    if options.textures && format != "usda" {
        for texture in &mut stage.textures {
            shrink(texture, options.texture_size.max(8));
        }
    } else {
        drop_textures(&mut stage);
    }
    if format == "usda"
        && let Some(sky) = &mut stage.environment
    {
        // The text alone has no picture next to it. The light keeps its strength.
        sky.rgb.clear();
    }
    let bytes = match format {
        "glb" => write_glb(&stage),
        "usda" => write_usda(&stage).map(String::into_bytes),
        "usdz" => write_usdz(&stage),
        "ecs" => World::from_stage(&stage).map(|world| world.to_json().into_bytes()),
        "obj" => write_obj_zip(&stage),
        "stl" => write_stl(&stage),
        "csv" => write_csv(&stage).map(String::into_bytes),
        _ => {
            let ids: Vec<&str> = FORMATS.iter().map(|f| f.id).collect();
            return Err(format!(
                "format: \"{format}\" is not one of {}",
                ids.join(", ")
            ));
        }
    };
    bytes.map_err(|e| e.to_string())
}

fn drop_textures(stage: &mut Stage) {
    stage.textures.clear();
    for material in &mut stage.materials {
        (material.base_map, material.normal_map, material.orm_map) = (None, None, None);
    }
}

/// Halves a texture until no side is longer than `most`.
fn shrink(texture: &mut Texture, most: u32) {
    while texture.width.max(texture.height) > most {
        let size = [texture.width.div_ceil(2), texture.height.div_ceil(2)];
        let mut rgba = Vec::with_capacity(4 * size[0] as usize * size[1] as usize);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let [x1, y1] = [
                    (2 * x + 1).min(texture.width - 1),
                    (2 * y + 1).min(texture.height - 1),
                ];
                let places = [(2 * x, 2 * y), (x1, 2 * y), (2 * x, y1), (x1, y1)];
                for channel in 0..4 {
                    let sum: u32 = (places.iter())
                        .map(|(x, y)| 4 * (*y as usize * texture.width as usize + *x as usize))
                        .map(|first| u32::from(texture.rgba[first + channel]))
                        .sum();
                    rgba.push(((sum + 2) / 4) as u8);
                }
            }
        }
        [texture.width, texture.height] = size;
        texture.rgba = rgba;
    }
}

// Local coordinates follow the collider's grid, including the generated relief.
pub(crate) enum Profile<'a> {
    Hills(&'a crate::flat::document::Node),
    Terrain(&'a crate::solid::document::Node),
}

const XY: &str = "x_local_m,y_local_m";
const XZY: &str = "x_local_m,z_local_m,y_local_m";

fn rows<const N: usize>(bytes: &[u8], header: &str, count: usize) -> Result<Vec<[f32; N]>, String> {
    if bytes.len() > 12 * 1024 * 1024 {
        return Err("Profile CSV exceeds 12 MiB".into());
    }
    let mut lines = std::str::from_utf8(bytes)
        .map_err(|_| "Expected UTF-8 CSV")?
        .trim_start_matches('\u{feff}')
        .lines();
    if lines.next() != Some(header) {
        return Err(format!("Expected CSV header {header}"));
    }
    let mut rows = Vec::with_capacity(count);
    for (i, line) in lines.enumerate() {
        if i >= count {
            return Err(format!("Expected {count} samples. Use a matching grid."));
        }
        let mut row = [0.; N];
        let mut fields = line.split(',');
        for value in &mut row {
            *value = fields
                .next()
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("Expected {N} finite numbers on line {}", i + 2))?;
        }
        if fields.next().is_some() {
            return Err(format!("Expected {N} columns on line {}", i + 2));
        }
        rows.push(row);
    }
    if rows.len() != count {
        return Err(format!("Expected {count} samples. Use a matching grid."));
    }
    Ok(rows)
}

impl Profile<'_> {
    pub(crate) fn csv(self) -> Result<Vec<u8>, String> {
        use std::fmt::Write;
        let mut csv = String::new();
        match self {
            Self::Hills(node) => {
                writeln!(csv, "{XY}").unwrap();
                for [x, y] in crate::flat::profile::samples(node)? {
                    writeln!(csv, "{x},{y}").unwrap();
                }
            }
            Self::Terrain(node) => {
                use crate::solid::land;
                let crate::solid::document::Kind::Terrain { size, cells, .. } = node.kind else {
                    return Err("Select a terrain".into());
                };
                let [nx, nz] = land::count(size, cells);
                let surface = land::surface(&node.kind, &land::bare(&node.kind))
                    .ok_or("Invalid terrain grid")?;
                writeln!(csv, "{XZY}").unwrap();
                for [x, y, z] in &surface.points[..nx * nz] {
                    writeln!(csv, "{x},{z},{y}").unwrap();
                }
            }
        }
        Ok(csv.into_bytes())
    }

    pub(crate) fn import(self, bytes: &[u8]) -> Result<crate::command::Command, String> {
        use crate::command::Command;
        match self {
            Self::Hills(node) => {
                let grid = crate::flat::profile::samples(node)?;
                let samples = rows(bytes, XY, grid.len())?;
                crate::flat::profile::validate(&samples, &grid)?;
                Ok(Command::SetProfile {
                    id: Some(node.id),
                    samples,
                })
            }
            Self::Terrain(node) => {
                let crate::solid::document::Kind::Terrain { size, cells, .. } = node.kind else {
                    return Err("Select a terrain".into());
                };
                let [nx, nz] = crate::solid::land::count(size, cells);
                let mut heights = Vec::with_capacity(nx * nz);
                let coord = |i: usize, n: usize, side: f32| {
                    (i as f32 - 0.5 * (n - 1) as f32) * (side / (n - 1) as f32)
                };
                for (i, [x, z, y]) in rows(bytes, XZY, nx * nz)?.into_iter().enumerate() {
                    if x != coord(i % nx, nx, size[0]) || z != coord(i / nx, nz, size[2]) {
                        return Err(format!(
                            "Grid mismatch on line {}. Export the destination grid and edit only y_local_m.",
                            i + 2
                        ));
                    }
                    heights.push(y);
                }
                Ok(Command::SetProfile3d {
                    id: Some(node.id),
                    heights,
                })
            }
        }
    }
}
