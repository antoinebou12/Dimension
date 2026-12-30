//! glTF 2.0 in one binary file (GLB), with the recording as an animation.
//!
//! Khronos, *glTF 2.0 Specification*, and the extensions `KHR_lights_punctual`,
//! `KHR_materials_clearcoat`, `KHR_materials_emissive_strength` and `KHR_texture_transform`.

use crate::check::check;
use crate::keys::{keep_changes, keep_places, keep_shapes, keep_turns, same_shape, short_way};
use crate::pose::{Motion, Quat, Smoothing, camera_rotation, direction, unit, wide};
use crate::stage::{Body, LightKind, Material, Mesh, Node, Shape, Stage, Track};
use crate::{ExchangeError, encode_png};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};

/// The most shapes that a soft body gets.
pub const MOST_SHAPES: usize = 60;

const FLOAT: u32 = 5126;
const U16: u32 = 5123;
const U32: u32 = 5125;
/// What a part of the buffer is for: corners or triangles.
const CORNERS: Option<u32> = Some(34962);
const TRIANGLES: Option<u32> = Some(34963);

/// Writes a scene as GLB.
///
/// Rigid bodies move with linear keys, and keys that lie between two others are left out. Soft
/// bodies become morph targets. They keep at most [`MOST_SHAPES`] shapes at even times, and what
/// happens in between is interpolated. A hidden object has the size zero.
///
/// glTF has no standard for physics yet, so the bodies are in the `extras` of their nodes.
pub fn write_glb(stage: &Stage) -> Result<Vec<u8>, ExchangeError> {
    check(stage)?;
    let mut writer = Writer::new(stage);
    writer.nodes();
    writer.camera();
    writer.finish()
}

/// The shortest number that gives the same float again.
pub(crate) fn number(x: f32) -> Value {
    if x.fract() == 0.0 && x.abs() < 1e7 && x.to_bits() != (-0.0_f32).to_bits() {
        return json!(x as i32);
    }
    json!(
        x.to_string()
            .parse::<f64>()
            .unwrap_or_else(|_| f64::from(x))
    )
}

pub(crate) fn numbers(all: &[f32]) -> Value {
    all.iter().map(|&x| number(x)).collect()
}

fn narrow(q: Quat) -> [f32; 4] {
    q.map(|x| x as f32)
}

struct Writer<'a> {
    stage: &'a Stage,
    motion: Motion<'a>,
    times: Vec<f32>,
    bytes: Vec<u8>,
    /// The lists of the file, by name.
    lists: Map<String, Value>,
    /// Index of what is in the lists already.
    corners: HashMap<usize, Value>,
    materials: HashMap<(Option<usize>, bool), usize>,
    textures: HashMap<usize, usize>,
    meshes: HashMap<(usize, Option<usize>, bool), usize>,
    lights: Vec<Value>,
    inputs: HashMap<Vec<usize>, usize>,
    channels: Vec<Value>,
    samplers: Vec<Value>,
    extensions: BTreeSet<&'static str>,
}

impl<'a> Writer<'a> {
    fn new(stage: &'a Stage) -> Self {
        let motion = Motion::new(stage);
        Self {
            stage,
            times: motion.times(),
            motion,
            bytes: Vec::new(),
            lists: Map::new(),
            corners: HashMap::new(),
            materials: HashMap::new(),
            textures: HashMap::new(),
            meshes: HashMap::new(),
            lights: Vec::new(),
            inputs: HashMap::new(),
            channels: Vec::new(),
            samplers: Vec::new(),
            extensions: BTreeSet::new(),
        }
    }

    /// Adds to one of the lists and returns the index.
    fn push(&mut self, list: &str, item: Value) -> usize {
        let list = self.lists.entry(list).or_insert_with(|| json!([]));
        let list = list.as_array_mut().expect("all of them are arrays");
        list.push(item);
        list.len() - 1
    }

    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(bytes);
        let mut view = json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.push("bufferViews", view)
    }

    /// Stores vectors with `N` floats. Viewers need the smallest and largest numbers of positions
    /// and times.
    fn floats<const N: usize>(
        &mut self,
        rows: &[[f32; N]],
        target: Option<u32>,
        bounds: bool,
    ) -> usize {
        let numbers = rows.as_flattened();
        let bytes: Vec<u8> = numbers.iter().flat_map(|x| x.to_le_bytes()).collect();
        let kind = ["SCALAR", "VEC2", "VEC3", "VEC4"][N - 1];
        let mut accessor = json!({
            "bufferView": self.view(&bytes, target),
            "componentType": FLOAT,
            "count": rows.len(),
            "type": kind,
        });
        if bounds {
            let edge = |pick: fn(f32, f32) -> f32| -> Value {
                let column = |k: usize| rows.iter().map(|row| row[k]).reduce(pick);
                (0..N)
                    .map(|k| f64::from(column(k).unwrap_or(0.0)))
                    .collect()
            };
            accessor["min"] = edge(f32::min);
            accessor["max"] = edge(f32::max);
        }
        self.push("accessors", accessor)
    }

    fn triangles(&mut self, mesh: &Mesh) -> usize {
        let indices = mesh.triangles.as_flattened();
        // The largest 16-bit number is reserved.
        let small = mesh.positions.len() < usize::from(u16::MAX);
        let bytes: Vec<u8> = if small {
            indices
                .iter()
                .flat_map(|&i| (i as u16).to_le_bytes())
                .collect()
        } else {
            indices.iter().flat_map(|i| i.to_le_bytes()).collect()
        };
        let view = self.view(&bytes, TRIANGLES);
        self.push(
            "accessors",
            json!({
                "bufferView": view,
                "componentType": if small { U16 } else { U32 },
                "count": indices.len(),
                "type": "SCALAR",
            }),
        )
    }

    fn texture(&mut self, index: usize) -> usize {
        if let Some(&known) = self.textures.get(&index) {
            return known;
        }
        let picture = &self.stage.textures[index];
        let png = encode_png(picture.width, picture.height, &picture.rgba);
        let view = self.view(&png, None);
        let image = json!({ "bufferView": view, "mimeType": "image/png", "name": picture.name });
        let source = self.push("images", image);
        if source == 0 {
            // Smooth from near and far, and repeated in both directions.
            let sampler =
                json!({ "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497 });
            self.push("samplers", sampler);
        }
        let texture = json!({ "sampler": 0, "source": source, "name": picture.name });
        let added = self.push("textures", texture);
        self.textures.insert(index, added);
        added
    }

    fn texture_info(&mut self, index: usize, scale: [f32; 2]) -> Value {
        let mut info = json!({ "index": self.texture(index) });
        if scale != [1.0; 2] {
            self.extensions.insert("KHR_texture_transform");
            info["extensions"] = json!({ "KHR_texture_transform": { "scale": numbers(&scale) } });
        }
        info
    }

    fn material(&mut self, index: Option<usize>, both_sides: bool) -> usize {
        if let Some(&known) = self.materials.get(&(index, both_sides)) {
            return known;
        }
        let usual = Material {
            name: "Default".into(),
            ..Material::default()
        };
        let stage = self.stage;
        let source = index.map_or(&usual, |i| &stage.materials[i]);
        let mut surface = json!({
            "baseColorFactor": numbers(&source.base_color.map(|x| x.clamp(0.0, 1.0))),
            "metallicFactor": number(source.metallic.clamp(0.0, 1.0)),
            "roughnessFactor": number(source.roughness.clamp(0.0, 1.0)),
        });
        let mut material = json!({ "name": source.name });
        let mut clear = source.base_color[3] < 1.0;
        if let Some(map) = source.base_map {
            surface["baseColorTexture"] = self.texture_info(map, source.uv_scale);
            let rgba = &stage.textures[map].rgba;
            clear |= rgba.iter().skip(3).step_by(4).any(|&alpha| alpha < 255);
        }
        if let Some(map) = source.orm_map {
            let info = self.texture_info(map, source.uv_scale);
            surface["metallicRoughnessTexture"] = info.clone();
            material["occlusionTexture"] = info;
        }
        if let Some(map) = source.normal_map {
            material["normalTexture"] = self.texture_info(map, source.uv_scale);
        }
        material["pbrMetallicRoughness"] = surface;
        if clear {
            material["alphaMode"] = json!("BLEND");
        }
        if both_sides {
            material["doubleSided"] = json!(true);
        }

        let mut extensions = Map::new();
        let glow = source.emissive.map(|x| x.max(0.0));
        let strongest = glow.iter().fold(0.0, |a: f32, &b| a.max(b));
        if strongest > 0.0 {
            let strength = strongest.max(1.0);
            material["emissiveFactor"] = numbers(&glow.map(|x| (x / strength).min(1.0)));
            if strength > 1.0 {
                let value = json!({ "emissiveStrength": number(strength) });
                extensions.insert("KHR_materials_emissive_strength".into(), value);
                self.extensions.insert("KHR_materials_emissive_strength");
            }
        }
        if source.clearcoat > 0.0 {
            let value = json!({
                "clearcoatFactor": number(source.clearcoat.min(1.0)),
                "clearcoatRoughnessFactor": 0.05,
            });
            extensions.insert("KHR_materials_clearcoat".into(), value);
            self.extensions.insert("KHR_materials_clearcoat");
        }
        if !extensions.is_empty() {
            material["extensions"] = extensions.into();
        }
        let added = self.push("materials", material);
        self.materials.insert((index, both_sides), added);
        added
    }

    /// Corners and triangles of a mesh, which several nodes with other materials may share.
    fn primitive(&mut self, index: usize, material: Option<usize>, both_sides: bool) -> Value {
        let mesh = &self.stage.meshes[index];
        let mut primitive = if let Some(known) = self.corners.get(&index) {
            known.clone()
        } else {
            let mut attributes = Map::new();
            let positions = self.floats(&mesh.positions, CORNERS, true);
            attributes.insert("POSITION".into(), json!(positions));
            if !mesh.normals.is_empty() {
                let unit = |&n: &[f32; 3]| direction(wide(n), [0.0, 1.0, 0.0]).map(|x| x as f32);
                let normals: Vec<[f32; 3]> = mesh.normals.iter().map(unit).collect();
                attributes.insert(
                    "NORMAL".into(),
                    json!(self.floats(&normals, CORNERS, false)),
                );
            }
            // Textures need coordinates, even if all of them are zero.
            let empty = vec![[0.0; 2]; mesh.positions.len()];
            let uvs = if mesh.uvs.is_empty() {
                &empty
            } else {
                &mesh.uvs
            };
            attributes.insert("TEXCOORD_0".into(), json!(self.floats(uvs, CORNERS, false)));
            let indices = self.triangles(mesh);
            let new = json!({ "attributes": attributes, "indices": indices });
            self.corners.insert(index, new.clone());
            new
        };
        primitive["material"] = json!(self.material(material, both_sides));
        primitive
    }

    fn mesh(&mut self, index: usize, material: Option<usize>, both_sides: bool) -> usize {
        let key = (index, material, both_sides);
        if let Some(&known) = self.meshes.get(&key) {
            return known;
        }
        let primitive = self.primitive(index, material, both_sides);
        let name = &self.stage.meshes[index].name;
        let added = self.push("meshes", json!({ "name": name, "primitives": [primitive] }));
        self.meshes.insert(key, added);
        added
    }

    /// A mesh of its own for a soft body: one morph target for each shape, and one weight for each
    /// target at each time.
    fn bending_mesh(&mut self, index: usize, node: &Node, at: usize, track: &Track) -> usize {
        let mesh = &self.stage.meshes[index];
        let smoothing = Smoothing::new(mesh);
        let keys = keep_shapes(&self.times, &track.positions, MOST_SHAPES);
        let mut targets = Vec::new();
        let mut target_of = Vec::new();
        for &key in &keys {
            let shape = &track.positions[key];
            if same_shape(shape, &mesh.positions) {
                target_of.push(None);
                continue;
            }
            target_of.push(Some(targets.len()));
            let away = |now: &[[f32; 3]], rest: &[[f32; 3]]| -> Vec<[f32; 3]> {
                let pairs = now.iter().zip(rest);
                pairs.map(|(a, b)| [0, 1, 2].map(|k| a[k] - b[k])).collect()
            };
            let moved = away(shape, &mesh.positions);
            let mut target = json!({ "POSITION": self.floats(&moved, CORNERS, true) });
            if !mesh.normals.is_empty() {
                let normals = smoothing.normals(shape, &mesh.triangles);
                let turned = away(&normals, &mesh.normals);
                target["NORMAL"] = json!(self.floats(&turned, CORNERS, false));
            }
            targets.push(target);
        }

        let mut primitive = self.primitive(index, node.material, true);
        let mut mesh = json!({ "name": mesh.name });
        let count = targets.len();
        if count > 0 {
            let names: Vec<String> = (0..count).map(|i| format!("Shape {}", i + 1)).collect();
            mesh["weights"] = json!(vec![0.0; count]);
            mesh["extras"] = json!({ "targetNames": names });
            primitive["targets"] = json!(targets);
            let mut weights = vec![[0.0_f32]; count * keys.len()];
            for (row, target) in target_of.iter().enumerate() {
                if let Some(target) = target {
                    weights[row * count + target] = [1.0];
                }
            }
            let output = self.floats(&weights, None, false);
            self.channel(at, "weights", "LINEAR", &keys, output);
        }
        mesh["primitives"] = json!([primitive]);
        self.push("meshes", mesh)
    }

    fn channel(&mut self, node: usize, path: &str, way: &str, keys: &[usize], output: usize) {
        let input = if let Some(&known) = self.inputs.get(keys) {
            known
        } else {
            let times: Vec<[f32; 1]> = keys.iter().map(|&key| [self.times[key]]).collect();
            let input = self.floats(&times, None, true);
            self.inputs.insert(keys.to_vec(), input);
            input
        };
        self.channels.push(json!({
            "sampler": self.samplers.len(),
            "target": { "node": node, "path": path },
        }));
        let sampler = json!({ "input": input, "output": output, "interpolation": way });
        self.samplers.push(sampler);
    }

    fn nodes(&mut self) {
        let stage = self.stage;
        let mut nodes: Vec<Value> = Vec::new();
        let mut children = vec![Vec::new(); stage.nodes.len()];
        for (i, node) in stage.nodes.iter().enumerate() {
            nodes.push(json!({
                "name": node.name,
                "translation": numbers(&node.translation),
                "rotation": numbers(&narrow(unit(node.rotation))),
                "scale": numbers(&node.scale),
            }));
            if let Some(parent) = node.parent {
                children[parent].push(i);
            }
            let extras = extras(node);
            if !extras.is_empty() {
                nodes[i]["extras"] = extras.into();
            }
            if let Some(light) = node.light.filter(|_| node.visible) {
                nodes[i]["extensions"] =
                    json!({ "KHR_lights_punctual": { "light": self.light(light) } });
            }
        }
        for (i, node) in stage.nodes.iter().enumerate() {
            let track = self.motion.track(i);
            if let Some(track) = track {
                self.movement(i, node, track);
            }
            let filled = |&index: &usize| !stage.meshes[index].triangles.is_empty();
            let Some(index) = node.mesh.filter(filled) else {
                continue;
            };
            // A size of zero hides the mesh. It must not hide the children, so the mesh moves to a
            // node of its own.
            let hides = track.is_some_and(|track| track.visible.contains(&false));
            let at = if hides || !node.visible {
                let size = [if node.visible { 1.0 } else { 0.0 }; 3];
                let name = format!("{} (mesh)", node.name);
                nodes.push(json!({ "name": name, "scale": numbers(&size) }));
                children[i].push(nodes.len() - 1);
                nodes.len() - 1
            } else {
                i
            };
            if let Some(track) = track.filter(|track| !track.visible.is_empty() && at != i) {
                let keys = keep_changes(&track.visible);
                let size = |&key: &usize| [if track.visible[key] { 1.0 } else { 0.0 }; 3];
                let sizes: Vec<[f32; 3]> = keys.iter().map(size).collect();
                let output = self.floats(&sizes, None, false);
                self.channel(at, "scale", "STEP", &keys, output);
            }
            let soft = matches!(
                node.body,
                Some(Body {
                    shape: Shape::Soft,
                    ..
                })
            );
            let bends = track.filter(|track| !track.positions.is_empty());
            nodes[at]["mesh"] = json!(match bends {
                Some(track) => self.bending_mesh(index, node, at, track),
                None => self.mesh(index, node.material, soft),
            });
        }
        for (node, children) in nodes.iter_mut().zip(children) {
            if !children.is_empty() {
                node["children"] = json!(children);
            }
        }
        self.lists.insert("nodes".into(), nodes.into());
    }

    fn movement(&mut self, i: usize, node: &Node, track: &Track) {
        let keys = keep_places(&self.times, &track.translations);
        let places: Vec<[f32; 3]> = keys.iter().map(|&key| track.translations[key]).collect();
        if !(places.is_empty() || places[..] == [node.translation]) {
            let output = self.floats(&places, None, false);
            self.channel(i, "translation", "LINEAR", &keys, output);
        }
        let turns = short_way(&track.rotations);
        let keys = keep_turns(&self.times, &turns);
        let turns: Vec<[f32; 4]> = keys.iter().map(|&key| narrow(turns[key])).collect();
        if !(turns.is_empty() || turns[..] == [narrow(unit(node.rotation))]) {
            let output = self.floats(&turns, None, false);
            self.channel(i, "rotation", "LINEAR", &keys, output);
        }
    }

    fn light(&mut self, index: usize) -> usize {
        self.extensions.insert("KHR_lights_punctual");
        let light = &self.stage.lights[index];
        let color = light.color.map(|x| x.max(0.0));
        let brightest = color.iter().fold(1.0, |a: f32, &b| a.max(b));
        let mut out = json!({
            "color": numbers(&color.map(|x| x / brightest)),
            "intensity": number(light.intensity.max(0.0) * brightest),
        });
        if light.range > 0.0 && light.kind != LightKind::Sun {
            out["range"] = number(light.range);
        }
        out["type"] = json!(match light.kind {
            LightKind::Sun => "directional",
            LightKind::Point => "point",
            LightKind::Spot { inner, outer } => {
                let outer = outer.clamp(0.001, std::f32::consts::FRAC_PI_2);
                out["spot"] = json!({
                    "innerConeAngle": number(inner.clamp(0.0, outer - 0.0005)),
                    "outerConeAngle": number(outer),
                });
                "spot"
            }
        });
        self.lights.push(out);
        self.lights.len() - 1
    }

    fn camera(&mut self) {
        let Some(camera) = &self.stage.camera else {
            return;
        };
        let lens = json!({ "yfov": number(camera.fov), "znear": 0.05 });
        let index = self.push(
            "cameras",
            json!({ "type": "perspective", "perspective": lens }),
        );
        let node = json!({
            "name": "Camera",
            "translation": numbers(&camera.position),
            "rotation": numbers(&narrow(camera_rotation(camera))),
            "camera": index,
        });
        self.push("nodes", node);
    }

    fn finish(mut self) -> Result<Vec<u8>, ExchangeError> {
        let stage = self.stage;
        let mut file = Map::new();
        file.insert(
            "asset".into(),
            json!({ "version": "2.0", "generator": "Dimension exchange" }),
        );
        let mut scene = json!({ "name": stage.name });
        let mut extras = json!({ "gravity": numbers(&stage.gravity) });
        if let Some(sky) = &stage.environment {
            extras["sky"] = json!({
                "name": sky.name,
                "intensity": number(sky.intensity),
                "turn": number(sky.turn),
            });
        }
        scene["extras"] = extras;
        let nodes = self.lists["nodes"].as_array();
        let below: BTreeSet<u64> = (nodes.into_iter().flatten())
            .filter_map(|node| node.get("children")?.as_array())
            .flatten()
            .filter_map(Value::as_u64)
            .collect();
        let count = nodes.map_or(0, Vec::len) as u64;
        let tops: Vec<u64> = (0..count).filter(|i| !below.contains(i)).collect();
        if !tops.is_empty() {
            scene["nodes"] = json!(tops);
        }
        file.insert("scene".into(), json!(0));
        file.insert("scenes".into(), json!([scene]));
        if !self.channels.is_empty() {
            let name = stage.clip.as_ref().map_or("", |clip| &clip.name);
            let (channels, samplers) = (&self.channels, &self.samplers);
            let animation = json!({ "name": name, "channels": channels, "samplers": samplers });
            self.push("animations", animation);
        }
        file.extend(
            self.lists
                .into_iter()
                .filter(|(_, list)| *list != json!([])),
        );
        if !self.bytes.is_empty() {
            self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
            file.insert(
                "buffers".into(),
                json!([{ "byteLength": self.bytes.len() }]),
            );
        }
        if !self.lights.is_empty() {
            let lights = json!({ "KHR_lights_punctual": { "lights": self.lights } });
            file.insert("extensions".into(), lights);
        }
        if !self.extensions.is_empty() {
            file.insert("extensionsUsed".into(), json!(self.extensions));
        }

        let mut text = Value::Object(file).to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut chunks = Vec::new();
        for (kind, body) in [(b"JSON", &text), (b"BIN\0", &self.bytes)] {
            if !body.is_empty() {
                let length = u32::try_from(body.len());
                let length = length.map_err(|_| ExchangeError::TooLarge("glTF"))?;
                chunks.extend(length.to_le_bytes());
                chunks.extend(kind);
                chunks.extend_from_slice(body);
            }
        }
        let length = u32::try_from(12 + chunks.len());
        let length = length.map_err(|_| ExchangeError::TooLarge("glTF"))?;
        let mut out = b"glTF\x02\0\0\0".to_vec();
        out.extend(length.to_le_bytes());
        out.extend(chunks);
        Ok(out)
    }
}

fn extras(node: &Node) -> Map<String, Value> {
    let mut extras = Map::new();
    if !node.tags.is_empty() {
        extras.insert("tags".into(), json!(node.tags));
    }
    if let Some(body) = &node.body {
        let mut value = json!({
            "shape": shape_name(&body.shape),
            "dynamic": body.dynamic,
            "mass": number(body.mass),
            "friction": number(body.friction),
            "restitution": number(body.restitution),
            "velocity": numbers(&body.velocity),
        });
        match body.shape {
            Shape::Box { half } => value["half"] = numbers(&half),
            Shape::Sphere { radius } => value["radius"] = number(radius),
            Shape::Capsule {
                radius,
                half_height,
            } => {
                value["radius"] = number(radius);
                value["half_height"] = number(half_height);
            }
            Shape::Plane | Shape::Hull | Shape::Soft | Shape::Fluid => {}
        }
        extras.insert("body".into(), value);
    }
    extras
}

pub(crate) fn shape_name(shape: &Shape) -> &'static str {
    match shape {
        Shape::Plane => "plane",
        Shape::Box { .. } => "box",
        Shape::Sphere { .. } => "sphere",
        Shape::Capsule { .. } => "capsule",
        Shape::Hull => "hull",
        Shape::Soft => "soft",
        Shape::Fluid => "fluid",
    }
}
