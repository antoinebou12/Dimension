//! Reads a GLB again, checks the rules of the format, and plays the animation.

mod common;

use common::{STEPS, stage};
use exchange::{MOST_SHAPES, write_glb};
use serde_json::Value;

struct Glb {
    json: Value,
    bytes: Vec<u8>,
}

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

impl Glb {
    fn read(file: &[u8]) -> Self {
        assert_eq!(&file[..8], b"glTF\x02\0\0\0");
        assert_eq!(word(file, 8), file.len());
        let text = word(file, 12);
        assert_eq!(&file[16..20], b"JSON");
        let binary = 20 + text;
        assert_eq!(&file[binary + 4..binary + 8], b"BIN\0");
        assert_eq!(binary + 8 + word(file, binary), file.len());
        assert!(text.is_multiple_of(4) && file.len().is_multiple_of(4));
        let json: Value = serde_json::from_slice(&file[20..binary]).unwrap();
        assert_eq!(json["buffers"][0]["byteLength"], word(file, binary));
        Self {
            json,
            bytes: file[binary + 8..].to_vec(),
        }
    }

    fn list(&self, name: &str) -> &[Value] {
        self.json[name].as_array().map_or(&[], Vec::as_slice)
    }

    /// The numbers of an accessor, and how many belong together. Checks its place in the buffer.
    fn numbers(&self, accessor: &Value) -> (Vec<f32>, usize) {
        let accessor = &self.list("accessors")[index(accessor)];
        let view = &self.list("bufferViews")[index(&accessor["bufferView"])];
        let width = match accessor["type"].as_str().unwrap() {
            "SCALAR" => 1,
            kind => kind[3..].parse().unwrap(),
        };
        let size = if accessor["componentType"] == 5123 {
            2
        } else {
            4
        };
        let count = index(&accessor["count"]) * width;
        assert!(count > 0);
        let (start, length) = (index(&view["byteOffset"]), index(&view["byteLength"]));
        assert!(start % 4 == 0 && start + length <= self.bytes.len());
        assert_eq!(length, count * size);
        let bytes = self.bytes[start..start + length].chunks_exact(size);
        let numbers: Vec<f32> = bytes
            .map(|b| match (size, &accessor["componentType"]) {
                (2, _) => f32::from(u16::from_le_bytes([b[0], b[1]])),
                (_, kind) if *kind == 5125 => word(b, 0) as f32,
                _ => f32::from_le_bytes(b.try_into().unwrap()),
            })
            .collect();
        for (edge, pick) in [("min", f32::min as fn(f32, f32) -> f32), ("max", f32::max)] {
            for (k, bound) in accessor[edge].as_array().into_iter().flatten().enumerate() {
                let column = numbers.iter().skip(k).step_by(width).copied();
                assert_eq!(column.reduce(pick).unwrap(), bound.as_f64().unwrap() as f32);
            }
        }
        (numbers, width)
    }

    /// Value of an animated property at a time. `None` if it does not move.
    fn play(&self, node: &str, path: &str, time: f32) -> Option<Vec<f32>> {
        let animation = &self.list("animations")[0];
        let channel = animation["channels"].as_array()?.iter().find(|channel| {
            let target = &self.list("nodes")[index(&channel["target"]["node"])];
            target["name"] == node && channel["target"]["path"] == path
        })?;
        let sampler = &animation["samplers"][index(&channel["sampler"])];
        let (times, _) = self.numbers(&sampler["input"]);
        let (values, _) = self.numbers(&sampler["output"]);
        assert!(times[0] >= 0.0 && times.is_sorted_by(|a, b| a < b));
        let width = values.len() / times.len();
        let key = times.partition_point(|&t| t <= time).max(1) - 1;
        let next = (key + 1).min(times.len() - 1);
        let row = |key: usize| &values[key * width..(key + 1) * width];
        if sampler["interpolation"] == "STEP" || next == key {
            return Some(row(key).to_vec());
        }
        let share = ((time - times[key]) / (times[next] - times[key])).max(0.0);
        let pairs = row(key).iter().zip(row(next));
        let mut mixed: Vec<f32> = pairs.map(|(a, b)| a + (b - a) * share).collect();
        if path == "rotation" {
            let length = mixed.iter().map(|x| x * x).sum::<f32>().sqrt();
            mixed.iter_mut().for_each(|x| *x /= length);
        }
        Some(mixed)
    }
}

fn index(value: &Value) -> usize {
    value.as_u64().unwrap() as usize
}

#[test]
fn a_glb_follows_the_rules() {
    let file = write_glb(&stage()).unwrap();
    let glb = Glb::read(&file);
    for i in 0..glb.list("accessors").len() {
        glb.numbers(&Value::from(i));
    }
    for mesh in glb.list("meshes") {
        for primitive in mesh["primitives"].as_array().unwrap() {
            let (corners, _) = glb.numbers(&primitive["attributes"]["POSITION"]);
            let (triangles, _) = glb.numbers(&primitive["indices"]);
            let most = triangles.iter().copied().fold(0.0, f32::max);
            assert!((most as usize) < corners.len() / 3 && triangles.len() % 3 == 0);
            let (normals, _) = glb.numbers(&primitive["attributes"]["NORMAL"]);
            for n in normals.as_chunks::<3>().0 {
                assert!((n.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-5);
            }
        }
    }
    let uses = |list: &str, target: u64| {
        let accessors = glb.list("accessors").iter();
        accessors
            .filter(|a| glb.json[list][index(&a["bufferView"])]["target"] == target)
            .count()
    };
    assert!(uses("bufferViews", 34962) > 6 && uses("bufferViews", 34963) >= 2);

    // Every node has one parent at most, and the scene has all the others.
    let mut parents = vec![0; glb.list("nodes").len()];
    let children = glb.list("nodes").iter().map(|node| &node["children"]);
    for list in children.chain([&glb.json["scenes"][0]["nodes"]]) {
        for child in list.as_array().into_iter().flatten() {
            parents[index(child)] += 1;
        }
    }
    assert!(parents.iter().all(|&count| count == 1), "{parents:?}");

    let used = glb.json["extensionsUsed"].to_string();
    for name in [
        "lights_punctual",
        "clearcoat",
        "texture_transform",
        "emissive_strength",
    ] {
        assert!(
            used.contains(name) && glb.json.to_string().matches(name).count() > 1,
            "{name}"
        );
    }
    // Another reader, which also decodes the pictures.
    let meshes = parse::gltf::parse(&file).unwrap();
    assert_eq!(meshes["Cube"].vertices.len(), 36);
}

#[test]
fn the_animation_is_the_recording() {
    let stage = stage();
    let glb = Glb::read(&write_glb(&stage).unwrap());
    let clip = stage.clip.as_ref().unwrap();
    let mesh = &stage.meshes[1];
    let cloth = glb
        .list("meshes")
        .iter()
        .find(|mesh| mesh["name"] == "Cloth")
        .unwrap();
    let targets = cloth["primitives"][0]["targets"].as_array().unwrap();
    let targets: Vec<Vec<f32>> = targets
        .iter()
        .map(|target| glb.numbers(&target["POSITION"]).0)
        .collect();
    assert!((20..=MOST_SHAPES).contains(&targets.len()));

    for k in 0..STEPS {
        let time = clip.times[k] - clip.times[0];
        let near = |a: &[f32], b: &[f32], most: f32| {
            let far = a
                .iter()
                .zip(b)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(
                a.len() == b.len() && far < most,
                "step {k}: {a:?} is not {b:?}"
            );
        };
        let place = glb.play("Box 1", "translation", time).unwrap();
        near(&place, &clip.tracks[0].translations[k], 5e-5);
        let mut turn = glb.play("Box 1", "rotation", time).unwrap();
        let expected = clip.tracks[0].rotations[k];
        if turn[1] * expected[1] + turn[3] * expected[3] < 0.0 {
            turn.iter_mut().for_each(|x| *x = -*x);
        }
        near(&turn, &expected, 1e-3);
        let size = glb.play("2 Bälle (mesh)", "scale", time).unwrap();
        assert_eq!(size, [if clip.tracks[1].visible[k] { 1.0 } else { 0.0 }; 3]);

        let weights = glb.play("Cloth", "weights", time).unwrap();
        let mut shape = mesh.positions.as_flattened().to_vec();
        for (weight, target) in weights.iter().zip(&targets) {
            for (x, away) in shape.iter_mut().zip(target) {
                *x += weight * away;
            }
        }
        near(&shape, clip.tracks[2].positions[k].as_flattened(), 1e-3);
    }
    // The ball moves on a line, so the first and the last key are enough.
    let text = glb.json["animations"][0]["channels"].as_array().unwrap();
    assert_eq!(text.len(), 5);
    let accessors = glb.list("accessors").iter().filter(|a| a["count"] == 2);
    assert!(accessors.count() >= 2);
}

#[test]
fn a_contradiction_is_an_error() {
    let mut broken = stage();
    broken.nodes[2].parent = Some(2);
    assert!(
        write_glb(&broken)
            .unwrap_err()
            .to_string()
            .contains("parent")
    );
    let mut broken = stage();
    broken.meshes[0].triangles[3] = [0, 1, 99];
    assert!(write_glb(&broken).unwrap_err().to_string().contains("99"));
    let mut broken = stage();
    broken.nodes[1].translation[1] = f32::NAN;
    assert!(write_glb(&broken).is_err());
    let empty = write_glb(&exchange::Stage::default()).unwrap();
    assert_eq!(word(&empty, 8), empty.len());
}
