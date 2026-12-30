//! The parts of a stage that belong to no entity, as JSON and back.

use super::MOST_ENTITIES;
use super::json::{float, list, read_number, vector};
use crate::base64;
use crate::error::file;
use crate::gltf::numbers;
use crate::stage::{Camera, Clip, Environment, Material, Mesh, Stage, Texture, Track};
use crate::{ExchangeError, decode_png, encode_png};
use serde_json::{Map, Value, json};

type Read<T> = Result<T, ExchangeError>;

pub fn write(stage: &Stage) -> Map<String, Value> {
    let mut all = Map::new();
    let mut add = |name: &str, value: Value| all.insert(name.into(), value);
    add("name", json!(stage.name));
    add("gravity", numbers(&stage.gravity));
    if let Some(camera) = &stage.camera {
        let camera = json!({
            "position": numbers(&camera.position),
            "target": numbers(&camera.target),
            "fov": float(camera.fov),
        });
        add("camera", camera);
    }
    if let Some(sky) = &stage.environment {
        let bytes: Vec<u8> = sky.rgb.iter().flat_map(|x| x.to_le_bytes()).collect();
        let sky = json!({
            "name": sky.name,
            "width": sky.width,
            "height": sky.height,
            "rgb_f32": base64::encode(&bytes),
            "intensity": float(sky.intensity),
            "turn": float(sky.turn),
        });
        add("sky", sky);
    }
    if !stage.meshes.is_empty() {
        add("meshes", stage.meshes.iter().map(write_mesh).collect());
    }
    if !stage.materials.is_empty() {
        add(
            "materials",
            stage.materials.iter().map(write_material).collect(),
        );
    }
    if !stage.textures.is_empty() {
        let texture = |t: &Texture| {
            let png = encode_png(t.width, t.height, &t.rgba);
            json!({ "name": t.name, "png": base64::encode(&png) })
        };
        add("textures", stage.textures.iter().map(texture).collect());
    }
    if let Some(clip) = &stage.clip {
        let track = |track: &Track| {
            let positions: Vec<Value> = track
                .positions
                .iter()
                .map(|shape| numbers(shape.as_flattened()))
                .collect();
            json!({
                "entity": track.node,
                "translations": numbers(track.translations.as_flattened()),
                "rotations": numbers(track.rotations.as_flattened()),
                "visible": track.visible,
                "positions": positions,
            })
        };
        let tracks: Vec<Value> = clip.tracks.iter().map(track).collect();
        let times = numbers(&clip.times);
        add(
            "recording",
            json!({ "name": clip.name, "times": times, "tracks": tracks }),
        );
    }
    all
}

fn write_mesh(mesh: &Mesh) -> Value {
    json!({
        "name": mesh.name,
        "positions": numbers(mesh.positions.as_flattened()),
        "normals": numbers(mesh.normals.as_flattened()),
        "uvs": numbers(mesh.uvs.as_flattened()),
        "triangles": mesh.triangles.as_flattened(),
    })
}

fn write_material(material: &Material) -> Value {
    json!({
        "name": material.name,
        "base_color": numbers(&material.base_color),
        "metallic": float(material.metallic),
        "roughness": float(material.roughness),
        "emissive": numbers(&material.emissive),
        "clearcoat": float(material.clearcoat),
        "uv_scale": numbers(&material.uv_scale),
        "base_map": material.base_map,
        "normal_map": material.normal_map,
        "orm_map": material.orm_map,
    })
}

/// Fills everything except for the nodes and lights. `node` finds the node of an entity.
pub fn read(
    all: &Map<String, Value>,
    stage: &mut Stage,
    node: impl Fn(u32) -> Option<usize>,
) -> Read<()> {
    let each = |name: &str| -> Read<&[Value]> {
        match all.get(name) {
            None => Ok(&[]),
            Some(Value::Array(list)) => Ok(list),
            Some(_) => file(format!("the resource “{name}” is not a list")),
        }
    };
    stage.name = all
        .get("name")
        .map_or(Ok(String::new()), |x| text(x, "name"))?;
    if let Some(gravity) = all.get("gravity") {
        stage.gravity = need(vector(gravity), "gravity")?;
    }
    if let Some(camera) = all.get("camera") {
        stage.camera = Some(Camera {
            position: need(vector(&camera["position"]), "camera")?,
            target: need(vector(&camera["target"]), "camera")?,
            fov: need(read_number(&camera["fov"]), "camera")?,
        });
    }
    if let Some(sky) = all.get("sky") {
        stage.environment = Some(read_sky(sky)?);
    }
    stage.meshes = each("meshes")?.iter().map(read_mesh).collect::<Read<_>>()?;
    stage.materials = each("materials")?
        .iter()
        .map(read_material)
        .collect::<Read<_>>()?;
    stage.textures = each("textures")?
        .iter()
        .map(read_texture)
        .collect::<Read<_>>()?;
    if let Some(clip) = all.get("recording") {
        let track = |json: &Value| read_track(json, &node);
        stage.clip = Some(Clip {
            name: text(&clip["name"], "recording")?,
            times: floats(&clip["times"], "recording")?,
            tracks: list(clip, "tracks")?
                .iter()
                .map(track)
                .collect::<Read<_>>()?,
        });
    }
    Ok(())
}

fn need<T>(value: Option<T>, what: &str) -> Read<T> {
    value.map_or_else(|| file(format!("the resource “{what}” is incomplete")), Ok)
}

fn text(json: &Value, what: &str) -> Read<String> {
    need(json.as_str().map(str::to_owned), what)
}

fn floats(json: &Value, what: &str) -> Read<Vec<f32>> {
    let numbers = json
        .as_array()
        .and_then(|list| list.iter().map(read_number).collect());
    need(numbers, what)
}

fn vectors<const N: usize>(json: &Value, what: &str) -> Read<Vec<[f32; N]>> {
    let numbers = floats(json, what)?;
    let (vectors, rest) = numbers.as_chunks();
    need(rest.is_empty().then(|| vectors.to_vec()), what)
}

fn read_sky(json: &Value) -> Read<Environment> {
    let size = |name: &str| {
        need(
            json[name].as_u64().and_then(|x| u32::try_from(x).ok()),
            "sky",
        )
    };
    let bytes = need(json["rgb_f32"].as_str().and_then(base64::decode), "sky")?;
    let (numbers, rest) = bytes.as_chunks();
    need(rest.is_empty().then_some(()), "sky")?;
    Ok(Environment {
        name: text(&json["name"], "sky")?,
        width: size("width")?,
        height: size("height")?,
        rgb: numbers.iter().map(|&x| f32::from_le_bytes(x)).collect(),
        intensity: need(read_number(&json["intensity"]), "sky")?,
        turn: need(read_number(&json["turn"]), "sky")?,
    })
}

fn read_mesh(json: &Value) -> Read<Mesh> {
    let corner = |x: &Value| u32::try_from(x.as_u64()?).ok();
    let corners = json["triangles"].as_array().and_then(|list| {
        let corners: Option<Vec<u32>> = list.iter().map(corner).collect();
        corners.filter(|corners| corners.len().is_multiple_of(3))
    });
    let corners = need(corners, "meshes")?;
    Ok(Mesh {
        name: text(&json["name"], "meshes")?,
        positions: vectors(&json["positions"], "meshes")?,
        normals: vectors(&json["normals"], "meshes")?,
        uvs: vectors(&json["uvs"], "meshes")?,
        triangles: corners.as_chunks().0.to_vec(),
    })
}

fn read_material(json: &Value) -> Read<Material> {
    let what = "materials";
    let number = |name: &str| need(read_number(&json[name]), what);
    let map = |name: &str| match &json[name] {
        Value::Null => Ok(None),
        value => need(value.as_u64(), what).map(|index| Some(index as usize)),
    };
    Ok(Material {
        name: text(&json["name"], what)?,
        base_color: need(vector(&json["base_color"]), what)?,
        metallic: number("metallic")?,
        roughness: number("roughness")?,
        emissive: need(vector(&json["emissive"]), what)?,
        clearcoat: number("clearcoat")?,
        uv_scale: need(vector(&json["uv_scale"]), what)?,
        base_map: map("base_map")?,
        normal_map: map("normal_map")?,
        orm_map: map("orm_map")?,
    })
}

fn read_texture(json: &Value) -> Read<Texture> {
    let png = need(json["png"].as_str().and_then(base64::decode), "textures")?;
    let (width, height, rgba) = decode_png(&png)?;
    Ok(Texture {
        name: text(&json["name"], "textures")?,
        width,
        height,
        rgba,
    })
}

fn read_track(json: &Value, node: impl Fn(u32) -> Option<usize>) -> Read<Track> {
    let what = "recording";
    let entity = json["entity"]
        .as_u64()
        .filter(|&index| index < u64::from(MOST_ENTITIES));
    let visible = json["visible"].as_array();
    let visible = visible.and_then(|list| list.iter().map(Value::as_bool).collect());
    let shapes = need(json["positions"].as_array(), what)?;
    Ok(Track {
        node: need(entity.and_then(|index| node(index as u32)), what)?,
        translations: vectors(&json["translations"], what)?,
        rotations: vectors(&json["rotations"], what)?,
        visible: need(visible, what)?,
        positions: shapes
            .iter()
            .map(|shape| vectors(shape, what))
            .collect::<Read<_>>()?,
    })
}
