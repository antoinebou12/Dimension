//! Magnetic attraction, repulsion and replay in Studio.

use editor::Studio;
use parse::json::{Value, json};

fn run(studio: &mut Studio, command: Value) -> Value {
    let text = command.to_string();
    let result = studio
        .run_json(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    parse::json::from_str(&result).unwrap()
}

fn open() -> Studio {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    studio
}

/// Adds an object at a place of its own, with some properties.
fn add(studio: &mut Studio, kind: &str, at: [f64; 3], set: Value) -> u64 {
    let made = run(studio, json!({"type": "add", "kind": kind}));
    let id = made["ids"][0].as_u64().unwrap();
    put(studio, id, "transform.position", json!(at));
    for (path, value) in set.as_object().unwrap() {
        put(studio, id, path, value.clone());
    }
    id
}

fn put(studio: &mut Studio, id: u64, path: &str, value: Value) {
    let id = (id > 0).then_some(id);
    run(
        studio,
        json!({"type": "set", "id": id, "path": path, "value": value}),
    );
}

fn step(studio: &mut Studio, count: u32) {
    run(studio, json!({"type": "step", "count": count}));
}

fn at(studio: &Studio, id: u64) -> [f64; 3] {
    let bodies = studio.bodies();
    let mut bodies = bodies.as_array().unwrap().iter();
    let body = bodies.find(|b| b["id"] == id).unwrap();
    [0, 1, 2].map(|k| body["position"][k].as_f64().expect("a finite number"))
}

/// The same scene in a new studio, from a file.
fn reopened(studio: &Studio) -> Studio {
    let mut other = Studio::new();
    let file = studio.document();
    other
        .import_file("copy.dimension.json", file.as_bytes())
        .unwrap();
    assert_eq!(other.document(), file);
    other
}

/// Goes back to the middle of the recording and on from there. The end has to be the same.
fn replays(studio: &mut Studio, id: u64, from: u32) {
    let (end, state) = (at(studio, id), studio.state());
    let frames = state["timeline"]["frames"].as_u64().unwrap() as u32;
    run(studio, json!({"type": "seek", "frame": from}));
    run(studio, json!({"type": "resume"}));
    step(studio, frames - 1 - from);
    let again = at(studio, id);
    for k in 0..3 {
        assert!((end[k] - again[k]).abs() < 1e-4, "{end:?} {again:?}");
    }
}

#[test]
fn a_magnet_holds_iron_as_firmly_as_it_says_and_lets_go() {
    let mut studio = open();
    let plate = json!({"shape.size": [1.0, 0.2, 1.0], "physics.motion": "static",
        "physics.magnet": "iron"});
    add(&mut studio, "box", [0.0, 2.0, 0.0], plate);
    // It hangs below the plate. 150 N hold 10 kg, but not 20 kg.
    let magnet = json!({"shape.size": [0.2, 0.2, 0.2], "physics.mass": 10.0,
        "physics.magnet": "magnet", "physics.pull": 150.0});
    let magnet = add(&mut studio, "box", [0.0, 1.8, 0.0], magnet);
    step(&mut studio, 120);
    assert!((at(&studio, magnet)[1] - 1.8).abs() < 0.01);
    replays(&mut studio, magnet, 40);
    let mut held = reopened(&studio);
    put(&mut studio, magnet, "physics.mass", json!(20.0));
    step(&mut studio, 90);
    assert!(at(&studio, magnet)[1] < 0.3);

    // Undo brings the lighter one back, and it lets go when it is no magnet any more.
    run(&mut studio, json!({"type": "undo"}));
    run(&mut studio, json!({"type": "reset"}));
    step(&mut studio, 60);
    assert!((at(&studio, magnet)[1] - 1.8).abs() < 0.01);
    put(&mut studio, magnet, "physics.magnet", json!("none"));
    step(&mut studio, 90);
    assert!(at(&studio, magnet)[1] < 0.3);

    step(&mut held, 60);
    assert!((at(&held, magnet)[1] - 1.8).abs() < 0.01);
}

#[test]
fn equal_poles_push_and_opposite_poles_pull() {
    let gap = |north: &str| {
        let mut studio = open();
        put(&mut studio, 0, "world.gravity", json!([0, 0, 0]));
        let set = |north: &str| {
            json!({"shape.size": [0.2, 0.2, 0.2], "physics.mass": 1.0,
                "physics.magnet": "magnet", "physics.pull": 200.0, "physics.north": north})
        };
        let a = add(&mut studio, "box", [-0.25, 1.0, 0.0], set("right"));
        let b = add(&mut studio, "box", [0.25, 1.0, 0.0], set(north));
        step(&mut studio, 60);
        let (a, b) = (at(&studio, a), at(&studio, b));
        // What one does to the other comes back, so the middle stays.
        assert!((a[0] + b[0]).abs() < 0.01, "{a:?} {b:?}");
        b[0] - a[0]
    };
    let (pull, push) = (gap("right"), gap("left"));
    assert!((pull - 0.2).abs() < 0.01, "{pull}");
    assert!(push > 0.7, "{push}");
}
