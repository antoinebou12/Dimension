//! Wavefront OBJ with its materials (MTL) and pictures: the visible meshes as they are now.
//!
//! The scale of the textures is part of the coordinates, and roughness and metal get pictures of
//! their own, because MTL knows neither a scale for all maps nor three channels in one map.

use crate::check::check;
use crate::pose::{Motion, wide};
use crate::stage::{Material, Stage, Texture};
use crate::zip::zip;
use crate::{ExchangeError, encode_png};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Writes `scene.obj`, `scene.mtl` and the folder `textures` as a ZIP archive.
pub fn write_obj_zip(stage: &Stage) -> Result<Vec<u8>, ExchangeError> {
    check(stage)?;
    let usual = Material::default();
    let material = |index: Option<usize>| index.map_or(&usual, |i| &stage.materials[i]);
    let names: BTreeMap<Option<usize>, String> = (stage.nodes.iter())
        .map(|node| {
            let number = node.material.map_or(0, |i| i + 1);
            let name = format!("{number}_{}", word(&material(node.material).name));
            (node.material, name)
        })
        .collect();

    let mut obj = String::from("# Written by Dimension\nmtllib scene.mtl\n");
    let (mut corners, mut coordinates, mut normals) = (1, 1, 1);
    let world = Motion::new(stage).world(None);
    for (i, node) in stage.nodes.iter().enumerate() {
        let Some(mesh) = node.mesh.map(|mesh| &stage.meshes[mesh]) else {
            continue;
        };
        if !node.visible || mesh.triangles.is_empty() {
            continue;
        }
        let name = word(&node.name);
        let _ = writeln!(obj, "o {i}_{name}\nusemtl {}", names[&node.material]);
        for &p in &mesh.positions {
            let [x, y, z] = world[i].point(wide(p)).map(|x| x as f32);
            let _ = writeln!(obj, "v {x} {y} {z}");
        }
        let [scale_u, scale_v] = material(node.material).uv_scale;
        for [u, v] in &mesh.uvs {
            let _ = writeln!(obj, "vt {} {}", u * scale_u, 1.0 - v * scale_v);
        }
        for &n in &mesh.normals {
            let [x, y, z] = world[i].normal(wide(n)).map(|x| x as f32);
            let _ = writeln!(obj, "vn {x} {y} {z}");
        }
        for &[a, b, c] in &mesh.triangles {
            // A mirror turns the triangles around.
            let triangle = if world[i].mirrors() {
                [a, c, b]
            } else {
                [a, b, c]
            };
            obj.push('f');
            for corner in triangle.map(|corner| corner as usize) {
                let _ = write!(obj, " {}", corners + corner);
                match (mesh.uvs.is_empty(), mesh.normals.is_empty()) {
                    (true, true) => {}
                    (false, true) => _ = write!(obj, "/{}", coordinates + corner),
                    (true, false) => _ = write!(obj, "//{}", normals + corner),
                    (false, false) => {
                        let _ = write!(obj, "/{}/{}", coordinates + corner, normals + corner);
                    }
                }
            }
            obj.push('\n');
        }
        corners += mesh.positions.len();
        coordinates += mesh.uvs.len();
        normals += mesh.normals.len();
    }

    let mut mtl = String::from("# Written by Dimension\n");
    let mut pictures = BTreeMap::new();
    for (index, name) in &names {
        let material = material(*index);
        let [r, g, b, a] = material.base_color;
        let [er, eg, eb] = material.emissive;
        let _ = write!(
            mtl,
            "\nnewmtl {name}\nKd {r} {g} {b}\nKe {er} {eg} {eb}\nd {a}\nPr {}\nPm {}\nPc {}\n",
            material.roughness, material.metallic, material.clearcoat
        );
        let mut picture = |key: &str, map: Option<usize>, channel: Option<usize>| {
            let Some(map) = map else { return };
            let texture = &stage.textures[map];
            let suffix = channel.map_or("", |c| ["", "_roughness", "_metallic"][c]);
            let file = format!("textures/{map}_{}{suffix}.png", word(&texture.name));
            let _ = writeln!(mtl, "{key} {file}");
            pictures
                .entry(file)
                .or_insert_with(|| encode(texture, channel));
        };
        picture("map_Kd", material.base_map, None);
        picture("norm", material.normal_map, None);
        picture("map_Pr", material.orm_map, Some(1));
        picture("map_Pm", material.orm_map, Some(2));
    }

    let mut files = vec![
        ("scene.obj".to_owned(), obj.into_bytes()),
        ("scene.mtl".to_owned(), mtl.into_bytes()),
    ];
    files.extend(pictures);
    zip(&files)
}

/// The whole picture, or one channel of it in gray.
fn encode(texture: &Texture, channel: Option<usize>) -> Vec<u8> {
    let Some(channel) = channel else {
        return encode_png(texture.width, texture.height, &texture.rgba);
    };
    let gray = |pixel: &[u8; 4]| [pixel[channel], pixel[channel], pixel[channel], 255];
    let rgba: Vec<u8> = texture
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(gray)
        .collect();
    encode_png(texture.width, texture.height, &rgba)
}

/// A name without spaces.
fn word(name: &str) -> String {
    let allowed = |c: char| {
        if c.is_alphanumeric() || c == '-' {
            c
        } else {
            '_'
        }
    };
    name.trim().chars().map(allowed).collect()
}
