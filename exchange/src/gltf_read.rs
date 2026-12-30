//! Reads glTF 2.0: `.glb`, or `.gltf` with its data inside of it.
//!
//! Animations and skins stay behind, and only PNG pictures are read.

use crate::base64;
use crate::error::{ExchangeError, file};
use crate::png::decode_png;
use crate::pose::{Affine, dot};
use crate::stage::{Body, Light, LightKind, Material, Mesh, Node, Shape, Stage, Texture};
use serde_json::Value;
use std::collections::HashMap;

/// More corners than this are refused, so that a small file cannot ask for a lot of memory.
const MOST: usize = 1 << 25;
/// Compressed data that this reader cannot open, and how people call it.
const PACKED: [(&str, &str); 2] = [
    ("KHR_draco_mesh_compression", "Draco"),
    ("EXT_meshopt_compression", "meshopt"),
];

/// Reads the scene of a glTF file as it is at the start.
pub fn read_glb(bytes: &[u8]) -> Result<Stage, ExchangeError> {
    let (json, inside) = open(bytes)?;
    let mut reader = Reader {
        buffers: Vec::new(),
        stage: Stage::default(),
        pictures: HashMap::new(),
        json,
    };
    let needed = reader.list("extensionsRequired");
    for (name, method) in PACKED {
        if needed.iter().any(|n| n == name) {
            return file(format!(
                "its meshes are compressed with {method}, save it without"
            ));
        }
    }
    for (i, buffer) in reader.list("buffers").to_vec().iter().enumerate() {
        reader.buffers.push(match buffer["uri"].as_str() {
            None if i == 0 => inside.to_vec(),
            None => return file("a buffer has no data"),
            Some(uri) => match data_uri(uri) {
                Some(data) => data,
                None => return file(format!("“{uri}” is another file, use a .glb instead")),
            },
        });
    }
    reader.read()?;
    Ok(reader.stage)
}

/// The JSON part, and the bytes behind it.
fn open(bytes: &[u8]) -> Result<(Value, &[u8]), ExchangeError> {
    let parse = |text: &[u8]| {
        serde_json::from_slice(text).or_else(|e| file(format!("this is not glTF: {e}")))
    };
    if !bytes.starts_with(b"glTF") {
        return Ok((parse(bytes)?, &[]));
    }
    let (mut json, mut inside) = (None, &[][..]);
    let mut rest = bytes.get(12..).unwrap_or(&[]);
    while let Some((head, behind)) = rest.split_at_checked(8) {
        let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let Some((chunk, next)) = behind.split_at_checked(length) else {
            return file("the end is missing");
        };
        match &head[4..] {
            b"JSON" => json = Some(parse(chunk)?),
            b"BIN\0" if inside.is_empty() => inside = chunk,
            _ => {}
        }
        rest = next;
    }
    match json {
        Some(json) => Ok((json, inside)),
        None => file("the description of the scene is missing"),
    }
}

fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let (kind, text) = uri.strip_prefix("data:")?.split_once(',')?;
    kind.ends_with(";base64").then(|| base64::decode(text))?
}

fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|i| usize::try_from(i).ok())
}

fn number(value: &Value, usual: f32) -> f32 {
    value.as_f64().map_or(usual, |v| v as f32)
}

fn numbers<const N: usize>(value: &Value, usual: [f32; N]) -> [f32; N] {
    match value.as_array() {
        Some(list) if list.len() == N => std::array::from_fn(|i| number(&list[i], usual[i])),
        _ => usual,
    }
}

struct Reader {
    json: Value,
    buffers: Vec<Vec<u8>>,
    stage: Stage,
    /// Texture of the stage for each picture, or nothing if it cannot be read.
    pictures: HashMap<usize, Option<usize>>,
}

impl Reader {
    fn list(&self, name: &str) -> &[Value] {
        self.json[name].as_array().map_or(&[], Vec::as_slice)
    }

    fn view(&self, view: &Value) -> Result<(&[u8], usize), ExchangeError> {
        let view = index(view).and_then(|i| self.list("bufferViews").get(i));
        let bytes = view.and_then(|view| {
            let buffer = self.buffers.get(index(&view["buffer"])?)?;
            let start = index(&view["byteOffset"]).unwrap_or(0);
            let end = start.checked_add(index(&view["byteLength"])?)?;
            Some((
                buffer.get(start..end)?,
                index(&view["byteStride"]).unwrap_or(0),
            ))
        });
        bytes.map_or_else(|| file("a part of the data is missing"), Ok)
    }

    /// The numbers of an accessor, `N` for each corner.
    fn numbers<const N: usize>(&self, accessor: &Value) -> Result<Vec<[f64; N]>, ExchangeError> {
        let accessor = index(accessor).and_then(|i| self.list("accessors").get(i));
        let Some(accessor) = accessor else {
            return file("a list of numbers is missing");
        };
        let kind = ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1];
        if accessor["type"] != kind {
            return file(format!("a list has {} instead of {kind}", accessor["type"]));
        }
        if !accessor["sparse"].is_null() {
            return file("it has sparse lists, which are not supported");
        }
        let count = index(&accessor["count"]).unwrap_or(0);
        if count > MOST {
            return file("it has too many corners");
        }
        if accessor["bufferView"].is_null() {
            return Ok(vec![[0.0; N]; count]);
        }
        let (bytes, stride) = self.view(&accessor["bufferView"])?;
        let code = accessor["componentType"].as_u64().unwrap_or(0);
        let size = match code {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return file(format!("a list has numbers of the unknown type {code}")),
        };
        let shares = accessor["normalized"] == true;
        let read = |b: &[u8]| -> f64 {
            let (value, most) = match code {
                5120 => (f64::from(b[0].cast_signed()), 127.0),
                5121 => (f64::from(b[0]), 255.0),
                5122 => (f64::from(i16::from_le_bytes([b[0], b[1]])), 32767.0),
                5123 => (f64::from(u16::from_le_bytes([b[0], b[1]])), 65535.0),
                5125 => (f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])), 1.0),
                _ => (f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])), 1.0),
            };
            if shares {
                (value / most).max(-1.0)
            } else {
                value
            }
        };
        let start = index(&accessor["byteOffset"]).unwrap_or(0);
        let stride = if stride == 0 { size * N } else { stride };
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let at = i.checked_mul(stride).and_then(|at| at.checked_add(start));
            let corner = at.and_then(|at| bytes.get(at..at.checked_add(size * N)?));
            let Some(corner) = corner else {
                return file("a list of numbers ends too early");
            };
            out.push(std::array::from_fn(|k| read(&corner[k * size..])));
        }
        Ok(out)
    }

    fn read(&mut self) -> Result<(), ExchangeError> {
        for material in self.list("materials").to_vec() {
            let material = self.material(&material);
            self.stage.materials.push(material);
        }
        let mut meshes = Vec::new();
        for mesh in self.list("meshes").to_vec() {
            let mut parts = Vec::new();
            for part in mesh["primitives"].as_array().into_iter().flatten() {
                if let Some(mut own) = self.primitive(part)? {
                    own.name = mesh["name"].as_str().unwrap_or("Mesh").into();
                    self.stage.meshes.push(own);
                    let paint = index(&part["material"]);
                    let paint = paint.filter(|i| *i < self.stage.materials.len());
                    parts.push((self.stage.meshes.len() - 1, paint));
                }
            }
            meshes.push(parts);
        }
        let lights = self.json["extensions"]["KHR_lights_punctual"]["lights"].clone();
        for light in lights.as_array().into_iter().flatten() {
            self.stage.lights.push(read_light(light));
        }

        let nodes = self.list("nodes").to_vec();
        let scene = index(&self.json["scene"]).unwrap_or(0);
        self.stage.name = self
            .list("scenes")
            .get(scene)
            .map_or(String::new(), |scene| {
                scene["name"].as_str().unwrap_or_default().into()
            });
        let roots = self.list("scenes").get(scene).map(|scene| &scene["nodes"]);
        let roots: Vec<usize> = match roots.and_then(Value::as_array) {
            Some(roots) => roots.iter().filter_map(index).collect(),
            None => {
                let below: Vec<usize> = (nodes.iter())
                    .flat_map(|n| n["children"].as_array().into_iter().flatten())
                    .filter_map(index)
                    .collect();
                (0..nodes.len()).filter(|i| !below.contains(i)).collect()
            }
        };
        let mut open: Vec<(usize, Option<usize>)> =
            roots.into_iter().rev().map(|i| (i, None)).collect();
        let mut seen = vec![false; nodes.len()];
        while let Some((i, parent)) = open.pop() {
            let Some(node) = nodes
                .get(i)
                .filter(|_| !std::mem::replace(&mut seen[i], true))
            else {
                return file("the tree of its objects is broken");
            };
            let count = self.stage.nodes.len();
            self.node(node, parent, &meshes);
            let at = if self.stage.nodes.len() > count {
                count
            } else {
                parent.unwrap_or(count)
            };
            let children = node["children"].as_array().into_iter().flatten().rev();
            open.extend(children.filter_map(index).map(|child| (child, Some(at))));
        }
        Ok(())
    }

    fn node(
        &mut self,
        json: &Value,
        parent: Option<usize>,
        meshes: &[Vec<(usize, Option<usize>)>],
    ) {
        let mut node = Node {
            name: json["name"].as_str().unwrap_or("Object").into(),
            parent,
            translation: numbers(&json["translation"], [0.0; 3]),
            rotation: numbers(&json["rotation"], [0.0, 0.0, 0.0, 1.0]),
            scale: numbers(&json["scale"], [1.0; 3]),
            light: index(&json["extensions"]["KHR_lights_punctual"]["light"])
                .filter(|i| *i < self.stage.lights.len()),
            body: read_body(&json["extras"]["body"]),
            tags: (json["extras"]["tags"].as_array().into_iter().flatten())
                .filter_map(|tag| tag.as_str().map(Into::into))
                .collect(),
            ..Node::default()
        };
        if node.rotation.iter().all(|v| *v == 0.0) {
            node.rotation[3] = 1.0;
        }
        if json["matrix"].is_array() {
            let m = numbers(&json["matrix"], [0.0_f32; 16]).map(f64::from);
            let column = |i: usize| [m[4 * i], m[4 * i + 1], m[4 * i + 2]];
            let place = Affine {
                columns: [column(0), column(1), column(2)],
                shift: column(3),
            };
            place_at(&mut node, &place);
        }
        let parts = index(&json["mesh"])
            .and_then(|i| meshes.get(i))
            .map_or(&[][..], Vec::as_slice);
        if let [(mesh, material)] = parts {
            (node.mesh, node.material) = (Some(*mesh), *material);
        }
        // Our own files keep the mesh of an object that disappears in a node below, with size 0.
        if let Some(above) = parent.map(|p| &mut self.stage.nodes[p]) {
            let still = node.translation == [0.0; 3] && node.rotation == [0.0, 0.0, 0.0, 1.0];
            let is_part = node.name.strip_suffix(" (mesh)") == Some(&above.name);
            if is_part && still && node.mesh.is_some() && above.mesh.is_none() {
                above.visible = node.scale != [0.0; 3];
                (above.mesh, above.material) = (node.mesh, node.material);
                return;
            }
        }
        let at = self.stage.nodes.len();
        let name = node.name.clone();
        self.stage.nodes.push(node);
        if parts.len() > 1 {
            for (k, (mesh, material)) in parts.iter().enumerate() {
                self.stage.nodes.push(Node {
                    name: format!("{name} {}", k + 1),
                    parent: Some(at),
                    mesh: Some(*mesh),
                    material: *material,
                    ..Node::default()
                });
            }
        }
    }

    /// Triangles, strips and fans. Nothing for lines and points.
    fn primitive(&self, part: &Value) -> Result<Option<Mesh>, ExchangeError> {
        let mode = part["mode"].as_u64().unwrap_or(4);
        if !(4..=6).contains(&mode) || part["attributes"]["POSITION"].is_null() {
            return Ok(None);
        }
        let narrow = |list: Vec<[f64; 3]>| list.into_iter().map(|v| v.map(|x| x as f32)).collect();
        let attributes = &part["attributes"];
        let positions: Vec<[f32; 3]> = narrow(self.numbers(&attributes["POSITION"])?);
        let mut mesh = Mesh::default();
        if !attributes["NORMAL"].is_null() {
            mesh.normals = narrow(self.numbers(&attributes["NORMAL"])?);
        }
        if !attributes["TEXCOORD_0"].is_null() {
            let uvs = self.numbers::<2>(&attributes["TEXCOORD_0"])?;
            mesh.uvs = uvs.into_iter().map(|v| v.map(|x| x as f32)).collect();
        }
        let count = positions.len();
        let fits = |n: usize| n == 0 || n == count;
        if !fits(mesh.normals.len()) || !fits(mesh.uvs.len()) {
            return file("a mesh has a value for some corners only");
        }
        let corners: Vec<u32> = if part["indices"].is_null() {
            (0..count as u32).collect()
        } else {
            let numbers = self.numbers::<1>(&part["indices"])?;
            numbers.into_iter().map(|[i]| i as u32).collect()
        };
        if corners.iter().any(|i| *i as usize >= count) {
            return file("a triangle uses a corner that does not exist");
        }
        mesh.positions = positions;
        mesh.triangles = match mode {
            4 => corners.as_chunks::<3>().0.to_vec(),
            5 => {
                let turned = |(i, t): (usize, &[u32])| {
                    if i % 2 == 0 {
                        [t[0], t[1], t[2]]
                    } else {
                        [t[1], t[0], t[2]]
                    }
                };
                corners.windows(3).enumerate().map(turned).collect()
            }
            _ => corners
                .windows(2)
                .skip(1)
                .map(|t| [corners[0], t[0], t[1]])
                .collect(),
        };
        Ok(Some(mesh))
    }

    fn material(&mut self, json: &Value) -> Material {
        let surface = &json["pbrMetallicRoughness"];
        let extensions = &json["extensions"];
        let glow = &extensions["KHR_materials_emissive_strength"]["emissiveStrength"];
        let glow = number(glow, 1.0);
        let base = &surface["baseColorTexture"];
        let moved = &base["extensions"]["KHR_texture_transform"]["scale"];
        Material {
            name: json["name"].as_str().unwrap_or("Material").into(),
            base_color: numbers(&surface["baseColorFactor"], [1.0; 4]),
            metallic: number(&surface["metallicFactor"], 1.0),
            roughness: number(&surface["roughnessFactor"], 1.0),
            emissive: numbers(&json["emissiveFactor"], [0.0; 3]).map(|v| v * glow),
            clearcoat: number(
                &extensions["KHR_materials_clearcoat"]["clearcoatFactor"],
                0.0,
            ),
            uv_scale: numbers(moved, [1.0; 2]),
            base_map: self.texture(base),
            normal_map: self.texture(&json["normalTexture"]),
            orm_map: self.texture(&surface["metallicRoughnessTexture"]),
        }
    }

    fn texture(&mut self, info: &Value) -> Option<usize> {
        let texture = self.list("textures").get(index(&info["index"])?)?;
        let source = index(&texture["source"])?;
        if let Some(known) = self.pictures.get(&source) {
            return *known;
        }
        let image = self.list("images").get(source)?.clone();
        let decoded = match image["uri"].as_str() {
            Some(uri) => data_uri(uri).and_then(|png| decode_png(&png).ok()),
            None => self
                .view(&image["bufferView"])
                .ok()
                .and_then(|(png, _)| decode_png(png).ok()),
        };
        let added = decoded.map(|(width, height, rgba)| {
            self.stage.textures.push(Texture {
                name: image["name"].as_str().unwrap_or("picture").into(),
                width,
                height,
                rgba,
            });
            self.stage.textures.len() - 1
        });
        self.pictures.insert(source, added);
        added
    }
}

/// Splits a place into its shift, rotation and size. Shearing gets lost.
pub fn place_at(node: &mut Node, place: &Affine) {
    let [x, y, z] = place.columns.map(|c| dot(c, c).sqrt() as f32);
    node.translation = place.shift.map(|v| v as f32);
    node.rotation = place.rotation().map(|v| v as f32);
    node.scale = [x, y, if place.mirrors() { -z } else { z }];
}

fn read_light(json: &Value) -> Light {
    let cone = &json["spot"];
    Light {
        kind: match json["type"].as_str() {
            Some("directional") => LightKind::Sun,
            Some("spot") => LightKind::Spot {
                inner: number(&cone["innerConeAngle"], 0.0),
                outer: number(&cone["outerConeAngle"], std::f32::consts::FRAC_PI_4),
            },
            _ => LightKind::Point,
        },
        color: numbers(&json["color"], [1.0; 3]),
        intensity: number(&json["intensity"], 1.0),
        range: number(&json["range"], 0.0),
    }
}

/// What [`crate::write_glb`] stores next to a node.
fn read_body(json: &Value) -> Option<Body> {
    let shape = match json["shape"].as_str()? {
        "plane" => Shape::Plane,
        "box" => Shape::Box {
            half: numbers(&json["half"], [0.5; 3]),
        },
        "sphere" => Shape::Sphere {
            radius: number(&json["radius"], 0.5),
        },
        "capsule" => Shape::Capsule {
            radius: number(&json["radius"], 0.5),
            half_height: number(&json["half_height"], 0.5),
        },
        "soft" => Shape::Soft,
        "fluid" => Shape::Fluid,
        _ => Shape::Hull,
    };
    Some(Body {
        shape,
        dynamic: json["dynamic"] == true,
        mass: number(&json["mass"], 1.0),
        friction: number(&json["friction"], 0.5),
        restitution: number(&json["restitution"], 0.0),
        velocity: numbers(&json["velocity"], [0.0; 3]),
    })
}
