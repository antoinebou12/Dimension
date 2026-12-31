//! Whole behaviors of the Studio, through the same commands as the page and the MCP server.

use editor::Studio;
use exchange::ecs::World;
use parse::json::{Value, json};

fn run(studio: &mut Studio, command: Value) -> Value {
    let text = command.to_string();
    let result = studio
        .run_json(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    parse::json::from_str(&result).unwrap()
}

/// A field of the inspector, by its path. The id 0 stands for the scene.
fn field(studio: &Studio, tab: &str, id: u64, path: &str) -> Value {
    let panel = studio.inspect(tab, (id > 0).then_some(id as u32)).unwrap();
    let sections = panel["sections"].as_array().unwrap();
    let mut fields = sections
        .iter()
        .flat_map(|s| s["fields"].as_array().unwrap());
    fields
        .find(|f| f["path"] == path)
        .unwrap_or_else(|| panic!("no {path}"))["value"]
        .clone()
}

fn json_of_glb(glb: &[u8]) -> Value {
    assert_eq!(&glb[..4], b"glTF");
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    parse::json::from_slice(&glb[20..20 + length]).unwrap()
}

/// All scenes side by side, a few at a time, so that one run tells everything that is broken.
fn every_scene_works(space: &str) {
    let catalog = Studio::new().catalog();
    let lists = ["presets", "scenarios"].map(|list| catalog[list].as_array().unwrap());
    let [demos, scenarios] = lists;
    let both = demos
        .iter()
        .find(|d| scenarios.iter().any(|s| s["id"] == d["id"]));
    assert!(both.is_none(), "a demo scene and a scenario: {both:?}");
    let names: Vec<&str> = demos
        .iter()
        .chain(scenarios)
        .filter(|p| p["space"] == space)
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert!(names.len() >= 5, "only {names:?} in {space}");
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(2));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let broken: Vec<&str> = std::thread::scope(|scope| {
        let work = || {
            let next = || names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
            let mut broken = Vec::new();
            while let Some(name) = next() {
                if std::panic::catch_unwind(|| scene_works(space, name)).is_err() {
                    broken.push(*name);
                }
            }
            broken
        };
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect()
    });
    assert!(broken.is_empty(), "broken scenes in {space}: {broken:?}");
}

/// A slider jumps at the first touch if its value lies outside.
fn fields_fit_their_sliders(studio: &Studio, scene: &str) {
    let state = studio.state();
    let nodes = state["tree"].as_array().unwrap().iter();
    let ids: Vec<Option<u32>> = nodes
        .map(|n| Some(n["id"].as_u64().unwrap() as u32))
        .collect();
    for tab in state["tabs"].as_array().unwrap() {
        for id in ids.iter().chain([&None]) {
            let Ok(panel) = studio.inspect(tab["id"].as_str().unwrap(), *id) else {
                continue;
            };
            let sections = panel["sections"].as_array().into_iter().flatten();
            for field in sections.flat_map(|s| s["fields"].as_array().unwrap()) {
                let number = |key: &str| field[key].as_f64();
                if let (Some(low), Some(high), Some(v)) =
                    (number("min"), number("max"), number("value"))
                {
                    let slack = 1e-4 * (high - low);
                    assert!(
                        low - slack <= v && v <= high + slack,
                        "{scene}, {id:?}: {field}"
                    );
                }
            }
        }
    }
}

fn scene_works(space: &str, name: &str) {
    let mut studio = Studio::new();
    run(
        &mut studio,
        json!({"type": "load_preset", "name": name, "space": space}),
    );
    assert_eq!(studio.state()["space"], space);
    let steps = run(&mut studio, json!({"type": "step", "count": 60}))["steps"].clone();
    assert_eq!(steps, 60, "{name}");
    // A number that is not finite becomes null in JSON.
    let stats = studio.stats();
    assert!(stats["energy"].is_number(), "{name}: {stats}");
    for (body, [x, y, z]) in places(&studio) {
        let far = x.abs().max(y.abs()).max(z.abs());
        assert!(far < 60.0, "{name}: {body} is at {x} {y} {z}");
    }

    fields_fit_their_sliders(&studio, name);

    let saved = studio.document();
    let mut other = Studio::new();
    other
        .import_file("copy.dimension.json", saved.as_bytes())
        .unwrap();
    assert_eq!(other.document(), saved, "{name}");

    let glb = json_of_glb(&studio.export_file("glb", "{\"texture_size\": 64}").unwrap());
    assert!(!glb["meshes"].as_array().unwrap().is_empty(), "{name}");
    let ecs = studio.export_file("ecs", "{\"textures\": false}").unwrap();
    let world = World::from_json(std::str::from_utf8(&ecs).unwrap()).unwrap();
    assert!(!world.is_empty(), "{name}");
    for format in ["usda", "stl", "csv"] {
        let file = studio.export_file(format, "{}").unwrap();
        assert!(!file.is_empty(), "{name} as {format}");
    }
}

#[test]
fn every_3d_scene_runs_saves_and_exports() {
    every_scene_works("3d");
}

#[test]
fn every_2d_scene_runs_saves_and_exports() {
    every_scene_works("2d");
}

#[test]
fn a_cut_can_end_inside_of_a_body_or_part_it() {
    for (space, kind, cut) in [
        (
            "3d",
            "box",
            json!({"type": "cut", "origin": [0, 3, 0], "normal": [1, 0, 0], "into": [0, -1, 0]}),
        ),
        (
            "2d",
            "rectangle",
            json!({"type": "cut", "from": [0, 5], "to": [0, 1]}),
        ),
    ] {
        let mut studio = Studio::new();
        run(&mut studio, json!({"type": "new_scene", "space": space}));
        let added = run(
            &mut studio,
            json!({"type": "add", "kind": kind, "at": [0, 2.5, 0]}),
        );
        let id = added["ids"][0].as_u64().unwrap();
        let bodies = |studio: &Studio| studio.stats()["bodies"].as_u64().unwrap();
        let mass = |studio: &Studio, id: u64| field(studio, "physics", id, "physics.mass").as_f64();
        let (count, whole) = (bodies(&studio), mass(&studio, id));

        let mut part = cut.clone();
        part["depth"] = json!(0.5);
        let result = run(&mut studio, part);
        assert_eq!(
            (&result["partial"], &result["complete"]),
            (&json!(1), &json!(0)),
            "{space}"
        );
        assert_eq!(
            bodies(&studio),
            count,
            "{space}: the body stays in one piece"
        );

        run(&mut studio, json!({"type": "undo"}));
        let result = run(&mut studio, cut);
        assert_eq!(
            (&result["partial"], &result["complete"]),
            (&json!(0), &json!(1)),
            "{space}"
        );
        assert_eq!(bodies(&studio), count + 1, "{space}");
        if let Some(whole) = whole {
            let ids = result["ids"].as_array().unwrap();
            let sum: f64 = ids
                .iter()
                .filter_map(|id| mass(&studio, id.as_u64()?))
                .sum();
            assert!(
                (sum - whole).abs() < 0.05 * whole,
                "{space}: {sum} of {whole} kg"
            );
        }
        run(&mut studio, json!({"type": "step", "count": 60}));
        run(&mut studio, json!({"type": "undo"}));
        assert_eq!(bodies(&studio), count, "{space}");
    }
}

#[test]
fn the_recording_shows_what_happened_and_becomes_an_animation() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene"}));
    let added = run(
        &mut studio,
        json!({"type": "add", "kind": "sphere", "at": [0, 3, 0]}),
    );
    let id = added["ids"][0].as_u64().unwrap();
    let place = |studio: &Studio| studio.project(id as u32).unwrap();
    run(&mut studio, json!({"type": "play"}));
    let mut seen = Vec::new();
    for _ in 0..60 {
        studio.tick(1000.0 / 60.0);
        seen.push((studio.stats()["frame"].as_u64().unwrap(), place(&studio)));
    }
    assert!(
        seen[59].1[1] > seen[0].1[1] + 20.0,
        "it falls down on the screen"
    );
    for (frame, expected) in seen.iter().step_by(13) {
        run(&mut studio, json!({"type": "seek", "frame": frame}));
        let shown = place(&studio);
        assert!(
            (0..2).all(|k| (shown[k] - expected[k]).abs() < 0.01),
            "frame {frame}"
        );
    }
    let glb = json_of_glb(&studio.export_file("glb", "{\"fps\": 30}").unwrap());
    let channels = glb["animations"][0]["channels"].as_array().unwrap();
    assert!(
        channels
            .iter()
            .any(|c| c["target"]["path"] == "translation")
    );
}

#[test]
fn a_soft_body_looks_like_the_shape_it_is_made_of() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let added = run(
        &mut studio,
        json!({"type": "add", "kind": "jelly", "at": [0, 0, 0]}),
    );
    // No side is a multiple of the size of the tetrahedra.
    let size = [0.8, 0.5, 0.33];
    run(
        &mut studio,
        json!({"type": "set", "id": added["ids"][0], "path": "shape.size", "value": size}),
    );
    run(&mut studio, json!({"type": "select", "ids": added["ids"]}));
    let stl = studio.export_file("stl", "{\"selection\": true}").unwrap();
    let number = |i: usize| f64::from(f32::from_le_bytes(stl[i..i + 4].try_into().unwrap()));
    let mut volume = 0.0;
    let mut slanted = 0;
    let triangles = stl[84..].len() / 50;
    for t in 0..triangles {
        let row = |k: usize| [0, 1, 2].map(|j| number(84 + 50 * t + 12 * k + 4 * j));
        let [n, a, b, c] = [0, 1, 2, 3].map(row);
        volume += (0..3)
            .map(|i| a[i] * (b[(i + 1) % 3] * c[(i + 2) % 3] - b[(i + 2) % 3] * c[(i + 1) % 3]))
            .sum::<f64>()
            / 6.0;
        slanted += usize::from(n.iter().all(|v| v.abs() < 0.99));
    }
    assert!(triangles > 100);
    assert_eq!(slanted, 0, "of {triangles} triangles");
    let expected: f64 = size.iter().product();
    assert!(
        (volume.abs() / expected - 1.0).abs() < 0.03,
        "{volume} instead of {expected}"
    );

    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let added = run(
        &mut studio,
        json!({"type": "add", "kind": "soft-ball", "at": [0, 0, 0]}),
    );
    run(&mut studio, json!({"type": "select", "ids": added["ids"]}));
    let stl = studio.export_file("stl", "{\"selection\": true}").unwrap();
    let number = |i: usize| f64::from(f32::from_le_bytes(stl[i..i + 4].try_into().unwrap()));
    let corners = (0..(stl.len() - 84) / 50)
        .flat_map(|t| [1, 2, 3].map(|k| [0, 1, 2].map(|j| number(84 + 50 * t + 12 * k + 4 * j))));
    let corners: Vec<[f64; 3]> = corners.collect();
    let center = [0, 1, 2].map(|k| {
        let values = || corners.iter().map(|c| c[k]);
        0.5 * (values().fold(f64::MAX, f64::min) + values().fold(f64::MIN, f64::max))
    });
    let far = corners.iter().map(|c| {
        (0..3)
            .map(|k| (c[k] - center[k]).powi(2))
            .sum::<f64>()
            .sqrt()
    });
    let [near, far] = far.fold([f64::MAX, 0.0], |[a, b], d| [a.min(d), b.max(d)]);
    assert!(near > 0.93 * far, "a ball from {near} to {far}");
}

#[test]
fn files_of_the_older_studio_open_with_everything_in_them() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    let mut count = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        let old: Value = parse::json::from_slice(&bytes).unwrap();
        let mut studio = Studio::new();
        studio.import_file(&name, &bytes).unwrap();
        let state = studio.state();
        let tree = state["tree"].as_array().unwrap();
        for node in old["nodes"].as_array().unwrap() {
            assert!(
                tree.iter().any(|n| n["name"] == node["name"]),
                "{name}: {}",
                node["name"]
            );
        }
        run(&mut studio, json!({"type": "step", "count": 60}));
        assert!(studio.stats()["energy"].is_number(), "{name}");
        count += 1;
    }
    assert!(count >= 4);
}

/// Position of each moving body by its name.
fn places(studio: &Studio) -> Vec<(String, [f64; 3])> {
    let bodies = studio.bodies();
    let place = |b: &Value| {
        let number = |k: usize| b["position"][k].as_f64().expect("a finite number");
        (
            b["name"].as_str().unwrap().into(),
            [number(0), number(1), number(2)],
        )
    };
    let mut all: Vec<_> = bodies.as_array().unwrap().iter().map(place).collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

#[test]
fn exported_files_come_back_as_the_same_bodies() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    for (kind, name, at) in [
        ("box", "Crate", [0.0, 2.0, 0.0]),
        ("sphere", "Ball", [1.5, 3.0, 0.5]),
        ("gear", "Gear", [-2.0, 1.0, 0.0]),
    ] {
        run(
            &mut studio,
            json!({"type": "add", "kind": kind, "name": name, "at": at}),
        );
    }
    let before = places(&studio);
    assert_eq!(before.len(), 3);
    for (format, name) in [("glb", "a.glb"), ("usda", "a.usda"), ("ecs", "a.ecs.json")] {
        let file = studio.export_file(format, "{}").unwrap();
        let mut other = Studio::new();
        run(&mut other, json!({"type": "new_scene", "space": "3d"}));
        other
            .import_file(name, &file)
            .unwrap_or_else(|e| panic!("{e}"));
        let after = places(&other);
        assert_eq!(after.len(), before.len(), "{format}: {after:?}");
        for ((name, a), (own, b)) in before.iter().zip(&after) {
            assert_eq!(name, own, "{format}");
            let near = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
            assert!(near, "{format}, {name}: {a:?} {b:?}");
        }
        run(&mut other, json!({"type": "step", "count": 120}));
        assert!(
            places(&other).iter().all(|p| p.1[1] > -0.1),
            "{format}: {:?}",
            places(&other)
        );
        run(&mut other, json!({"type": "undo"}));
        assert!(places(&other).is_empty(), "{format}");
    }
}

#[test]
fn an_exported_terrain_keeps_the_colors_of_its_land() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let snow = json!({"shape.land": "mountains", "shape.cover": "snow"});
    let add = json!({"type": "add", "kind": "terrain", "name": "Alps", "set": snow});
    run(&mut studio, add);
    let glb = studio.export_file("glb", "{}").unwrap();
    let stage = exchange::read_glb(&glb).unwrap();
    let alps = stage.materials.iter().find(|m| m.name == "Alps").unwrap();
    let picture = &stage.textures[alps.base_map.unwrap()];
    let bright = |pixel: &&[u8; 4]| pixel[..3].iter().all(|v| *v > 200);
    let pixels = picture.rgba.as_chunks::<4>().0;
    let snow = pixels.iter().filter(bright).count();
    assert!(snow > pixels.len() / 50 && snow < pixels.len() / 2);
}

#[test]
fn an_imported_robot_hangs_on_its_joints() {
    let arm = r#"<robot name="arm">
        <link name="base"><visual><geometry><box size="0.4 0.4 0.2"/></geometry></visual></link>
        <link name="rod">
          <inertial><mass value="1"/><inertia ixx="0.03" iyy="0.03" izz="0.001" ixy="0" ixz="0" iyz="0"/></inertial>
          <visual><origin xyz="0.3 0 0"/><geometry><box size="0.6 0.05 0.05"/></geometry></visual>
        </link>
        <joint name="elbow" type="revolute">
          <parent link="base"/><child link="rod"/><origin xyz="0.25 0 0.8"/><axis xyz="0 1 0"/>
          <limit lower="-0.5" upper="0.5" effort="10" velocity="1"/>
        </joint></robot>"#;
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let added = studio.import_file("arm.urdf", arm.as_bytes()).unwrap();
    assert!(
        added["message"].as_str().unwrap().contains("2 links"),
        "{added}"
    );
    let start = places(&studio);
    let [(name, before)] = &start[..] else {
        panic!("{start:?}")
    };
    assert_eq!(name, "rod");
    run(&mut studio, json!({"type": "step", "count": 240}));
    let after = places(&studio)[0].1;
    // It falls until the hinge stops it at 0.5 rad, 0.3 m from the axis.
    let fallen = before[1] - after[1];
    assert!(
        (fallen - 0.3 * 0.5_f64.sin()).abs() < 0.03,
        "{before:?} {after:?}"
    );
}

#[test]
fn a_command_that_makes_no_sense_changes_nothing() {
    for (space, scene) in [("3d", "cut-lab"), ("2d", "slice")] {
        let mut studio = Studio::new();
        run(
            &mut studio,
            json!({"type": "load_preset", "name": scene, "space": space}),
        );
        let before = studio.document();
        let id = studio.state()["tree"][3]["id"].clone();
        for wrong in [
            json!({"type": "fly"}),
            json!({"type": "add", "kind": "unicorn"}),
            json!({"type": "add", "kind": "box", "at": [1e40, 0, 0]}),
            json!({"type": "load_preset", "name": "unicorn"}),
            json!({"type": "set", "id": 9999, "path": "physics.friction", "value": 1}),
            json!({"type": "set", "id": id, "path": "physics.magic", "value": 1}),
            json!({"type": "set", "id": id, "path": "physics.friction", "value": "much"}),
            json!({"type": "set", "id": id, "path": "physics.friction", "value": -1}),
            json!({"type": "delete", "ids": [9999]}),
            json!({"type": "step", "count": 0, "speed": 3}),
        ] {
            let answer = studio.run_json(&wrong.to_string());
            assert!(answer.is_err_and(|e| e.len() > 5), "{space}: {wrong}");
        }
        assert!(
            studio
                .import_file("broken.glb", b"glTF and nothing else")
                .is_err()
        );
        assert_eq!(studio.document(), before, "{space}");

        run(&mut studio, json!({"type": "step", "count": 20}));
        let (before, bodies) = (studio.document(), studio.bodies());
        let body = if space == "3d" { "box" } else { "rectangle" };
        let half = json!({"type": "batch", "commands": [
            {"type": "add", "kind": body, "at": [0, 2, 0]},
            {"type": "delete", "ids": [id]},
            {"type": "set", "id": 9999, "path": "physics.friction", "value": 1},
        ]});
        let answer = studio.run_json(&half.to_string());
        assert!(answer.is_err_and(|e| e.contains("3 of 3")), "{space}");
        assert_eq!(studio.stats()["steps"], 20, "{space}: it goes on");
        assert_eq!(studio.bodies(), bodies, "{space}");
        assert_eq!(studio.document(), before, "{space}");
        run(&mut studio, json!({"type": "step", "count": 5}));
        assert_ne!(studio.bodies(), bodies, "{space}");
    }
}

#[test]
fn an_added_object_rests_where_it_was_put() {
    let mut studio = Studio::new();
    for (space, body, size) in [
        ("3d", "box", json!([0.4, 3.0, 0.4])),
        ("2d", "rectangle", json!([0.4, 3.0])),
    ] {
        run(&mut studio, json!({"type": "new_scene", "space": space}));
        let turn = if space == "3d" {
            ("transform.rotation", json!([0, 0, 30]))
        } else {
            ("transform.rotation", json!(30))
        };
        for set in [
            json!({"shape.size": size}),
            json!({"shape.size": size, (turn.0): turn.1}),
        ] {
            let command = json!({"type": "add", "kind": body, "at": [2, 1, 0], "set": set});
            let id = run(&mut studio, command.clone())["ids"][0]
                .as_u64()
                .unwrap();
            let [low, high] = studio.bounds(id as u32).unwrap();
            assert!((low[1] - 1.0).abs() < 1e-3, "{space} {command}: {low:?}");
            assert!(high[1] > 3.5, "{space} {command}: {high:?}");
        }
    }

    // A turned ball is as high as before, though its box is not.
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let set = json!({"transform.rotation": [0, 0, 45], "material.color": "#ff0000", "material.texture": "wood"});
    let ball = run(
        &mut studio,
        json!({"type": "add", "kind": "sphere", "at": [0, 0, 0], "set": set}),
    );
    let id = ball["ids"][0].as_u64().unwrap();
    assert!(studio.bounds(id as u32).unwrap()[0][1].abs() < 0.02);
    assert_eq!(field(&studio, "material", id, "material.color"), "#ff0000");

    // Object 1 of a 2D scene is the floor.
    run(&mut studio, json!({"type": "new_scene", "space": "2d"}));
    let hinge = json!({"type": "add", "kind": "hinge", "at": [0, -0.2, 0]});
    assert_eq!(run(&mut studio, hinge)["ids"], json!([2]));
}

#[test]
fn a_picture_is_taken_from_the_camera_that_was_asked_for() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    // Red from above, green from the front.
    for (color, at) in [("#ff0000", [0.0, 3.0, 0.0]), ("#00ff00", [0.0, 0.5, 1.5])] {
        let added = run(
            &mut studio,
            json!({"type": "add", "kind": "sphere", "at": at}),
        );
        let set =
            json!({"type": "set", "id": added["ids"][0], "path": "material.color", "value": color});
        run(&mut studio, set);
    }
    let mut middle = |camera: Value| {
        let options = json!({"width": 32, "height": 32, "samples": 8, "camera": camera});
        studio.offline_start(&options, None).unwrap();
        while studio.offline_sample(50.0).unwrap()["done"] != true {}
        let pixel = 4 * (16 * 32 + 16);
        studio.offline_pixels().unwrap()[pixel..pixel + 3].to_vec()
    };
    let above = middle(json!({"eye": [0, 9, 0], "target": [0, 0, 0], "fov": 20}));
    // The ball stands on the point where it was added.
    let front = middle(json!({"eye": [0, 1, 9], "target": [0, 1, 0], "fov": 20}));
    assert!(above[0] > above[1] / 2 * 3, "{above:?} from above");
    assert!(front[1] > front[0] / 2 * 3, "{front:?} from the front");
    for wrong in [
        json!({"fov": 500}),
        json!({"eye": [1, 1, 1], "target": [1, 1, 1]}),
        json!({"view": "behind"}),
    ] {
        assert!(
            studio
                .offline_start(&json!({"camera": wrong}), None)
                .is_err()
        );
    }
}

#[test]
fn a_turned_view_needs_no_new_scene() {
    let mut studio = Studio::new();
    run(
        &mut studio,
        json!({"type": "load_preset", "name": "sandbox"}),
    );
    let options = json!({"width": 40, "height": 30, "samples": 2, "denoise": false});
    let trace = |studio: &mut Studio| {
        while studio.offline_sample(50.0).unwrap()["done"] != true {}
        studio.offline_pixels().unwrap()
    };
    let key = |studio: &Studio| {
        let key = studio.picture_key();
        key.split_once('|').map(|(scene, _)| scene.to_owned())
    };
    studio.offline_start(&options, None).unwrap();
    let (before, scene) = (trace(&mut studio), key(&studio));
    run(&mut studio, json!({"type": "view", "name": "top"}));
    // The camera needs a moment to get there.
    studio.tick(1000.0);
    assert_eq!(key(&studio), scene);
    let look = studio.offline_look();
    studio.offline_job().unwrap().turn(&look).unwrap();
    let turned = trace(&mut studio);
    studio.offline_start(&options, None).unwrap();
    assert!(turned == trace(&mut studio));
    assert!(turned != before);
}

#[test]
fn the_traced_view_starts_again_only_if_the_picture_changes() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let added = run(&mut studio, json!({"type": "add", "kind": "sphere"}));
    let mut changes = |command: Value| {
        let before = studio.picture_key();
        run(&mut studio, command);
        studio.tick(1000.0);
        studio.picture_key() != before
    };
    assert!(!changes(json!({"type": "select", "ids": added["ids"]})));
    assert!(!changes(json!({"type": "tool", "name": "move"})));
    assert!(changes(json!({"type": "view", "name": "top"})));
    assert!(changes(json!({"type": "step"})));
    let fine = json!({"type": "set", "path": "offline.quality", "value": "glass"});
    assert!(changes(fine));
    assert_eq!(field(&studio, "offline", 0, "offline.caustics"), true);
    let own = json!({"type": "set", "path": "offline.samples", "value": 77});
    run(&mut studio, own);
    assert_eq!(field(&studio, "offline", 0, "offline.quality"), "custom");
}

#[test]
fn a_hard_hit_breaks_a_body_until_the_simulation_starts_over() {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    let drop = |studio: &mut Studio, x: f32, strength: f32| {
        let set = json!({
            "physics.breaks": true, "physics.strength": strength, "physics.pieces": 10,
        });
        let add = json!({"type": "add", "kind": "box", "at": [x, 3.0, 0], "set": set});
        run(studio, add)["ids"][0].as_u64().unwrap()
    };
    // Both are as fast as 7.7 m/s when they arrive.
    let weak = drop(&mut studio, -2.0, 4.0);
    let strong = drop(&mut studio, 2.0, 12.0);
    let there = |studio: &Studio| -> Vec<u64> {
        let state = studio.state();
        let nodes = state["tree"].as_array().unwrap().iter();
        nodes.filter_map(|n| n["id"].as_u64()).collect()
    };
    let whole = there(&studio);
    let file = studio.document();
    run(&mut studio, json!({"type": "step", "count": 90}));

    let broken = there(&studio);
    assert!(!broken.contains(&weak) && broken.contains(&strong));
    let pieces: Vec<u64> = broken
        .iter()
        .copied()
        .filter(|id| !whole.contains(id))
        .collect();
    assert!((6..=14).contains(&pieces.len()), "{} pieces", pieces.len());
    let mass = |id: &u64| {
        field(&studio, "physics", *id, "physics.mass")
            .as_f64()
            .unwrap()
    };
    assert!((pieces.iter().map(mass).sum::<f64>() - 1.0).abs() < 1e-3);
    let bodies = studio.bodies();
    let at = |id: &u64| -> Vec<f64> {
        let bodies = bodies.as_array().unwrap();
        let body = bodies.iter().find(|b| b["id"] == *id).unwrap();
        let place = body["position"].as_array().unwrap();
        place.iter().map(|v| v.as_f64().unwrap()).collect()
    };
    assert!(
        pieces.iter().all(|id| at(id)[1] > 0.0),
        "they lie on the floor"
    );
    let wide = |k: usize| {
        let all = pieces.iter().map(|id| at(id)[k]);
        all.clone().fold(f64::MIN, f64::max) - all.fold(f64::MAX, f64::min)
    };
    assert!(wide(0).max(wide(2)) > 0.9, "they fall apart");
    let marker = &studio.state()["timeline"]["markers"][0];
    assert_eq!(marker["kind"], "fracture");
    let frame = marker["frame"].as_u64().unwrap();
    assert_eq!(studio.document(), file, "the file keeps the whole box");

    let friction = json!({"type": "set", "id": strong, "path": "physics.friction", "value": 0.9});
    run(&mut studio, friction);
    assert_eq!(there(&studio), broken);
    run(&mut studio, json!({"type": "undo"}));
    for (frame, expected) in [(frame - 1, &whole), (frame + 5, &broken)] {
        run(&mut studio, json!({"type": "step", "count": 90}));
        run(&mut studio, json!({"type": "seek", "frame": frame}));
        assert_eq!(&there(&studio), expected, "frame {frame}");
        run(&mut studio, json!({"type": "resume"}));
        run(&mut studio, json!({"type": "pause"}));
    }

    // A change of the pieces makes them part of the scene, and undo takes that back.
    run(&mut studio, json!({"type": "delete", "ids": [pieces[0]]}));
    assert_ne!(studio.document(), file);
    run(&mut studio, json!({"type": "undo"}));
    assert_eq!(there(&studio), whole);
    run(&mut studio, json!({"type": "step", "count": 90}));
    assert_eq!(there(&studio).len(), broken.len());
    run(&mut studio, json!({"type": "reset"}));
    assert_eq!(there(&studio), whole);
}

/// Clicks, a line drawn by hand and a dragged point, as the page sends them.
#[test]
fn paths_are_drawn_with_the_pointer() {
    use editor::viewport::{Pointer, PointerKind};
    let mut studio = Studio::new();
    studio.resize(1200.0, 800.0, 1.0);
    run(&mut studio, json!({ "type": "tool", "name": "path" }));
    run(&mut studio, json!({ "type": "view", "name": "top" }));
    studio.tick(10_000.0);
    let send = |studio: &mut Studio, kind: PointerKind, [x, y]: [f32; 2]| {
        let (button, buttons, keys) = (0, 1, 0);
        let pointer = Pointer {
            kind,
            x,
            y,
            button,
            buttons,
            keys,
        };
        studio.pointer(pointer).unwrap();
    };
    let stroke = |studio: &mut Studio, way: &[[f32; 2]]| {
        send(studio, PointerKind::Down, way[0]);
        way[1..]
            .iter()
            .for_each(|at| send(studio, PointerKind::Move, *at));
        send(studio, PointerKind::Up, way[way.len() - 1]);
    };
    let path = |studio: &Studio| {
        let id = studio.state()["selection"][0]
            .as_u64()
            .expect("a path is selected");
        let points = field(studio, "object", id, "path.points");
        let points: Value = parse::json::from_str(points.as_str().unwrap()).unwrap();
        (id, points, field(studio, "object", id, "path.closed"))
    };

    let corners = [[300.0, 200.0], [900.0, 200.0], [900.0, 600.0]];
    for at in corners {
        stroke(&mut studio, &[at]);
    }
    let (first, points, closed) = path(&studio);
    assert_eq!(
        (points.as_array().unwrap().len(), &closed),
        (3, &json!(false))
    );
    stroke(&mut studio, &[corners[0]]);
    assert_eq!(path(&studio), (first, points.clone(), json!(true)));

    // The last corner moves with the pointer, and undo puts it back in one step, also after a rest.
    send(&mut studio, PointerKind::Down, corners[2]);
    for at in [[850.0, 560.0], [700.0, 500.0]] {
        send(&mut studio, PointerKind::Move, at);
        studio.tick(2000.0);
    }
    send(&mut studio, PointerKind::Up, [700.0, 500.0]);
    let (_, moved, _) = path(&studio);
    assert_eq!(moved[0], points[0]);
    assert_ne!(moved[2], points[2]);
    run(&mut studio, json!({ "type": "undo" }));
    assert_eq!(path(&studio).1, points);

    // Without a selection a drag draws a new path, here a ring.
    run(&mut studio, json!({ "type": "select", "ids": [] }));
    let ring: Vec<[f32; 2]> = (0..=60)
        .map(|k| (std::f32::consts::TAU * k as f32 / 60.0).sin_cos())
        .map(|(sin, cos)| [600.0 + 90.0 * cos, 400.0 + 90.0 * sin])
        .collect();
    stroke(&mut studio, &ring);
    let (second, points, closed) = path(&studio);
    assert_ne!(first, second);
    assert_eq!(closed, json!(true));
    let count = points.as_array().unwrap().len();
    assert!((5..=40).contains(&count), "{count} points");
}
