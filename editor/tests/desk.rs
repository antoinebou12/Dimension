//! What the desk does around both spaces: the recording, groups, settings while it runs, kept scenes.

use editor::Studio;
use parse::json::{Value, json};

const FRAME: f32 = 1000.0 / 60.0;
type Places = Vec<(u64, [f64; 3])>;

fn run(studio: &mut Studio, command: Value) -> Value {
    let text = command.to_string();
    let result = studio
        .run_json(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    parse::json::from_str(&result).unwrap()
}

fn add(studio: &mut Studio, kind: &str, at: [f64; 3]) -> u64 {
    run(studio, json!({"type": "add", "kind": kind, "at": at}))["ids"][0]
        .as_u64()
        .unwrap()
}

fn open(space: &str) -> Studio {
    let mut studio = Studio::new();
    run(&mut studio, json!({"type": "new_scene", "space": space}));
    studio
}

/// Where everything is that can move, by id.
fn places(studio: &Studio) -> Places {
    let bodies = studio.bodies();
    let place = |b: &Value| {
        let at = |k: usize| b["position"][k].as_f64().expect("a finite number");
        (b["id"].as_u64().unwrap(), [at(0), at(1), at(2)])
    };
    let mut all: Places = bodies.as_array().unwrap().iter().map(place).collect();
    all.sort_by_key(|(id, _)| *id);
    all
}

fn same(a: &Places, b: &Places) -> bool {
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3);
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && near(a.1, b.1))
}

fn parents(studio: &Studio) -> Vec<(u64, Option<u64>)> {
    let state = studio.state();
    let nodes = state["tree"].as_array().unwrap().iter();
    nodes
        .map(|n| (n["id"].as_u64().unwrap(), n["parent"].as_u64()))
        .collect()
}

const KINDS: [(&str, [&str; 2]); 2] = [("3d", ["box", "sphere"]), ("2d", ["rectangle", "circle"])];

/// Plays, scrubs, goes on from the middle, edits, undoes and switches in a random order. A moment
/// that was seen live has to look the same whenever the recording shows it again.
#[test]
fn a_recording_stays_true_whatever_is_done_to_it() {
    for (seed, (space, kinds)) in (0..3u64).flat_map(|s| KINDS.map(|k| (s, k))) {
        let mut state = 0x9e37_79b9_7f4a_7c15 ^ (seed + 1).wrapping_mul(0x2545_f491_4f6c_dd1d);
        let mut random = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 20) % below
        };
        let mut studio = open(space);
        for k in 0..4 {
            let at = [k as f64 * 0.7 - 1.0, 1.0 + k as f64, 0.0];
            add(&mut studio, kinds[k % 2], at);
        }
        run(&mut studio, json!({"type": "play"}));
        // Moments of the present recording: time, and where everything was.
        let mut seen: Vec<(f64, Places)> = Vec::new();
        let mut log = Vec::new();
        let mut compared = 0;
        for turn in 0..160 {
            let timeline = studio.state()["timeline"].clone();
            let number = |key: &str| timeline[key].as_f64().unwrap();
            let (frames, replaying) = (number("frames") as u64, timeline["mode"] == "replay");
            let action = random(12);
            log.push(action);
            let about = format!("{space}, seed {seed}, turn {turn}, {log:?}");
            match action {
                0..=4 => {
                    run(&mut studio, json!({"type": "resume"}));
                    run(&mut studio, json!({"type": "play"}));
                    let from = studio.state()["timeline"]["time"].as_f64().unwrap();
                    seen.retain(|(time, _)| *time <= from + 1e-4);
                    for _ in 0..=random(20) {
                        studio.tick(FRAME);
                        let time = studio.stats()["time"].as_f64().unwrap();
                        seen.push((time, places(&studio)));
                    }
                }
                5 | 6 if frames > 0 => {
                    let time = number("start")
                        + (number("duration") - number("start")) * random(1000) as f64 / 1000.0;
                    run(&mut studio, json!({"type": "seek", "time": time}));
                    let now = studio.state()["timeline"].clone();
                    let shown = now["time"].as_f64().unwrap();
                    assert_eq!(studio.stats()["time"], now["time"], "{about}");
                    assert!((shown - time).abs() < 0.05, "{about}: {shown} for {time}");
                }
                7 if frames > 0 => {
                    let frame = random(frames);
                    run(&mut studio, json!({"type": "seek", "frame": frame}));
                    assert_eq!(studio.state()["timeline"]["frame"], frame, "{about}");
                }
                8 => {
                    // Looks change nothing about the past.
                    let id = parents(&studio).last().unwrap().0;
                    let on = random(2) == 0;
                    run(&mut studio, json!({"type": "show", "id": id, "value": on}));
                    let kept = studio.state()["timeline"].clone();
                    assert_eq!(kept["frames"], timeline["frames"], "{about}");
                    assert_eq!(kept["mode"], timeline["mode"], "{about}");
                }
                9 => {
                    let at = [random(5) as f64 - 2.0, 6.0, 0.0];
                    let from = number("time");
                    add(&mut studio, kinds[random(2) as usize], at);
                    seen.retain(|(time, _)| *time < from - 1e-4);
                }
                10 => {
                    // What fails leaves everything as it was, also the later part of a recording.
                    let wrong = json!({"type": "add", "kind": "unicorn"});
                    assert!(studio.run_json(&wrong.to_string()).is_err());
                    let kept = studio.state()["timeline"].clone();
                    assert_eq!(kept, timeline, "{about}");
                }
                11 => {
                    let other = if space == "3d" { "2d" } else { "3d" };
                    run(&mut studio, json!({"type": "space", "space": other}));
                    studio.tick(FRAME);
                    run(&mut studio, json!({"type": "space", "space": space}));
                    let kept = studio.state()["timeline"].clone();
                    assert_eq!(kept["frames"], timeline["frames"], "{about}");
                    assert_eq!(kept["mode"] == "replay", replaying, "{about}");
                }
                _ => {}
            }
            let timeline = studio.state()["timeline"].clone();
            let time = timeline["time"].as_f64().unwrap();
            if timeline["frames"].as_u64() == Some(0) {
                seen.clear();
            }
            if let Some((_, was)) = seen.iter().find(|(t, _)| (t - time).abs() < 1e-5) {
                assert!(
                    same(was, &places(&studio)),
                    "{about}: other places at {time}"
                );
                compared += usize::from(timeline["mode"] == "replay");
            }
            assert!(
                time <= timeline["duration"].as_f64().unwrap() + 1e-4,
                "{about}: {timeline}"
            );
        }
        assert!(compared > 10, "{space}: compared only {compared} moments");
    }
}

/// The switch works in the middle of a run, and what is off takes no memory.
#[test]
fn the_recording_can_be_switched_and_has_a_limit() {
    for (space, kinds) in KINDS {
        let mut studio = open(space);
        add(&mut studio, kinds[0], [0.0, 2.0, 0.0]);
        run(&mut studio, json!({"type": "timeline", "enabled": false}));
        run(&mut studio, json!({"type": "step", "count": 30}));
        let stats = studio.stats();
        assert_eq!(stats["recording_bytes"], 0, "{space}");
        assert_eq!(stats["frames"], 0, "{space}");
        let there = places(&studio);

        run(&mut studio, json!({"type": "timeline", "enabled": true}));
        run(&mut studio, json!({"type": "step", "count": 30}));
        assert_eq!(studio.stats()["steps"], 60, "{space}: it went on");
        run(&mut studio, json!({"type": "seek", "frame": 0}));
        assert!(same(&places(&studio), &there), "{space}: it begins here");
        let start = studio.state()["timeline"]["start"].as_f64().unwrap();
        assert!((start - 0.5).abs() < 0.02, "{space}: starts at {start}");
        let stats = studio.stats();
        let number = |key: &str| stats[key].as_f64().unwrap();
        assert!(
            0.0 < number("recording_bytes")
                && number("recording_bytes") < number("recording_limit")
        );
    }
}

#[test]
fn many_objects_are_grouped_moved_and_deleted_in_one_step() {
    for (space, kinds) in KINDS {
        let mut studio = open(space);
        let floor = parents(&studio).len();
        let ids: Vec<u64> = (0..30)
            .map(|k| {
                add(
                    &mut studio,
                    kinds[k % 2],
                    [(k % 6) as f64, (k / 6) as f64, 0.0],
                )
            })
            .collect();
        let before = places(&studio);
        let group = |studio: &mut Studio, ids: &[u64]| {
            run(studio, json!({"type": "group", "ids": ids}))["ids"][0].clone()
        };
        let inner = group(&mut studio, &ids[..10]).as_u64().unwrap();
        let outer = group(&mut studio, &[&[inner], &ids[10..20]].concat());
        let outer = outer.as_u64().unwrap();
        assert!(same(&places(&studio), &before), "{space}: nothing moves");
        let below = |studio: &Studio, parent: Option<u64>| {
            let all = parents(studio).into_iter();
            all.filter(|(_, p)| *p == parent).count()
        };
        assert_eq!(below(&studio, Some(inner)), 10, "{space}");
        assert_eq!(below(&studio, Some(outer)), 11, "{space}");

        // The rest goes in at once. A group does not go into itself.
        let rest = json!({"type": "reparent", "ids": ids[20..], "parent": inner});
        run(&mut studio, rest);
        assert_eq!(below(&studio, Some(inner)), 20, "{space}");
        let loops = json!({"type": "reparent", "ids": [ids[25], outer], "parent": inner});
        assert!(studio.run_json(&loops.to_string()).is_err(), "{space}");
        assert_eq!(below(&studio, Some(inner)), 20, "{space}");
        assert!(same(&places(&studio), &before), "{space}: nothing moves");

        run(&mut studio, json!({"type": "ungroup", "ids": [outer]}));
        assert_eq!(below(&studio, None), floor + 11, "{space}");
        run(
            &mut studio,
            json!({"type": "delete", "ids": [&[inner], &ids[10..20]].concat()}),
        );
        assert_eq!(parents(&studio).len(), floor, "{space}");
        run(&mut studio, json!({"type": "undo"}));
        assert_eq!(parents(&studio).len(), floor + 31, "{space}: one step");
        assert!(same(&places(&studio), &before), "{space}");
    }
}

/// Every setting of the world and of a body, while it runs: it acts at the next step, and the
/// simulation neither starts over nor jumps.
#[test]
fn settings_act_while_it_runs() {
    for (space, kinds) in KINDS {
        let mut studio = open(space);
        let ball = add(&mut studio, kinds[1], [0.0, 6.0, 0.0]);
        let still = add(&mut studio, kinds[0], [3.0, 1.0, 0.0]);
        run(&mut studio, json!({"type": "play"}));
        let height = |studio: &Studio, of: u64| {
            let all = places(studio);
            all.iter().find(|(id, _)| *id == of).map(|(_, at)| at[1])
        };
        let mut steps = 0;
        let mut go = |studio: &mut Studio, about: &str| {
            (0..6).for_each(|_| {
                studio.tick(FRAME);
            });
            let now = studio.stats()["steps"].as_u64().unwrap();
            assert!(now > steps, "{space}: {about} started over at {now}");
            steps = now;
        };
        go(&mut studio, "playing");
        let mut commands = Vec::new();
        for (tab, id) in [("world", None), ("physics", Some(ball as u32))] {
            let panel = studio.inspect(tab, id).unwrap();
            for field in panel["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["fields"].as_array().unwrap())
            {
                let set = |value: Value| json!({"type": "set", "id": field["id"], "path": field["path"], "value": value});
                match field["type"].as_str().unwrap() {
                    "slider" => {
                        let [low, high] = ["min", "max"].map(|k| field[k].as_f64().unwrap());
                        let v = field["value"].as_f64().unwrap();
                        let whole = field["step"].as_f64().is_some_and(|s| s >= 1.0);
                        let other = v + ((low + high) / 2.0 - v) * 0.2;
                        commands.push(set(json!(if whole { other.round() } else { other })));
                    }
                    "toggle" => commands.push(set(json!(!field["value"].as_bool().unwrap()))),
                    "choice" if field["path"] != "physics.motion" => {
                        let options = field["options"].as_array().unwrap().iter();
                        commands.extend(options.map(|o| set(o["value"].clone())));
                    }
                    "button" if tab == "world" => commands.push(field["command"].clone()),
                    _ => {}
                }
            }
        }
        assert!(commands.len() > 12, "{space}: {commands:?}");
        for mut command in commands {
            if command["id"].is_null() && command["type"] == "set" {
                command.as_object_mut().unwrap().remove("id");
            }
            let before = height(&studio, ball);
            run(&mut studio, command.clone());
            if let (Some(a), Some(b)) = (before, height(&studio, ball)) {
                assert!((a - b).abs() < 0.05, "{space}: {command} moved it");
            }
            go(&mut studio, &command.to_string());
        }

        // Gravity turned around lifts what lies, and what is fixed stays in the air.
        run(
            &mut studio,
            json!({"type": "set", "path": "world.gravity", "value": [0, 9.8, 0]}),
        );
        let low = height(&studio, still).unwrap();
        (0..10).for_each(|_| go(&mut studio, "gravity upwards"));
        assert!(
            height(&studio, still).unwrap() > low + 1.0,
            "{space}: it rises"
        );
        run(
            &mut studio,
            json!({"type": "set", "id": still, "path": "physics.motion", "value": "static"}),
        );
        go(&mut studio, "a fixed body");
        run(
            &mut studio,
            json!({"type": "set", "id": still, "path": "physics.motion", "value": "dynamic"}),
        );
        go(&mut studio, "a loose body");
    }
}

#[test]
fn a_chosen_quality_goes_along_to_another_solver() {
    let mut studio = open("3d");
    let field = |studio: &Studio, key: &str, wanted: &str| {
        let panel = studio.inspect("world", None).unwrap();
        let sections = panel["sections"].as_array().unwrap().iter();
        let mut fields = sections.flat_map(|s| s["fields"].as_array().unwrap());
        fields.find(|f| f[key] == wanted).unwrap().clone()
    };
    for label in ["Fast", "Balanced", "Precise"] {
        let command = field(&studio, "label", label)["command"].clone();
        run(&mut studio, command);
        for solver in ["xpbd", "avbd", "soft-step"] {
            let set = json!({"type": "set", "path": "world.solver", "value": solver});
            run(&mut studio, set);
            let command = field(&studio, "label", label)["command"].clone();
            for set in command["commands"].as_array().unwrap() {
                let path = set["path"].as_str().unwrap();
                let now = field(&studio, "path", path)["value"].as_f64();
                assert_eq!(now, set["value"].as_f64(), "{label}, {solver}: {path}");
            }
        }
    }
}

#[test]
fn bodies_without_collision_fall_through_the_floor() {
    for (space, kinds) in KINDS {
        let mut studio = open(space);
        let ids = [-3.0, 0.0, 3.0].map(|x| add(&mut studio, kinds[0], [x, 0.0, 0.0]));
        run(&mut studio, json!({"type": "play"}));
        let go = |studio: &mut Studio| {
            for _ in 0..90 {
                studio.tick(FRAME);
            }
        };
        go(&mut studio);
        let before = places(&studio);
        let off = if space == "2d" {
            json!(false)
        } else {
            json!("none")
        };
        let set =
            |id: u64| json!({"type": "set", "id": id, "path": "physics.collides", "value": off});
        run(
            &mut studio,
            json!({"type": "batch", "commands": [set(ids[0]), set(ids[1])]}),
        );
        go(&mut studio);
        for (old, new) in before.iter().zip(&places(&studio)) {
            let fell = old.1[1] - new.1[1];
            let stays = old.0 == ids[2];
            assert!(
                if stays { fell.abs() < 0.01 } else { fell > 5.0 },
                "{space}: {} fell {fell} m",
                old.0
            );
        }
    }
}

/// The page keeps the scene of each space, and brings both back.
#[test]
fn both_spaces_come_back_as_they_were_left() {
    let mut studio = open("2d");
    add(&mut studio, "circle", [0.0, 2.0, 0.0]);
    run(&mut studio, json!({"type": "new_scene", "space": "3d"}));
    add(&mut studio, "torus", [0.0, 2.0, 0.0]);
    let kept = ["3d", "2d"].map(|space| studio.document_of(space).unwrap());
    assert!(studio.document_of("4d").is_err());

    let mut later = Studio::new();
    for scene in &kept {
        later.restore(scene).unwrap();
    }
    assert_eq!(later.state()["space"], "3d", "the open space stays");
    assert_eq!(later.state()["can_undo"], false);
    assert_eq!(["3d", "2d"].map(|s| later.document_of(s).unwrap()), kept);
    assert!(later.restore("{\"space\": \"2d\", \"nodes\": 7}").is_err());
    assert_eq!(later.document_of("2d").unwrap(), kept[1]);
}

/// The camera takes over what the person sees, and its view and the free one go back and forth.
#[test]
fn the_camera_stands_where_the_view_is() {
    let mut studio = open("3d");
    studio.resize(1600.0, 900.0, 1.0);
    let ball = add(&mut studio, "sphere", [1.0, 0.0, 2.0]) as u32;
    let settle = |studio: &mut Studio| {
        (0..200).for_each(|_| {
            studio.tick(FRAME);
        })
    };
    run(&mut studio, json!({"type": "view", "name": "home"}));
    settle(&mut studio);
    studio.wheel(-300.0, 500.0, 300.0);
    settle(&mut studio);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 3.0;
    let free = studio.project(ball).unwrap();
    run(&mut studio, json!({"type": "camera_from_view"}));
    run(&mut studio, json!({"type": "view", "name": "camera"}));
    settle(&mut studio);
    assert_eq!(studio.state()["camera_view"], true);
    let seen = studio.project(ball).unwrap();
    assert!(near(seen, free), "{seen:?} is not {free:?}");

    // Flying on from there lets go of the camera, and the view comes back afterwards.
    run(&mut studio, json!({"type": "view", "name": "free"}));
    settle(&mut studio);
    assert_eq!(studio.state()["camera_view"], false);
    assert!(near(studio.project(ball).unwrap(), free));
    studio.set_flying(true);
    studio.fly([0.0, 0.0, 1.0]);
    assert!(!near(studio.project(ball).unwrap(), free), "it flies ahead");
    studio.set_flying(false);
    let cameras = studio.state()["tree"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "camera")
        .count();
    assert_eq!(cameras, 1, "it is one camera, also the second time");
}

#[test]
fn shapes_are_drawn_with_the_pointer() {
    use editor::viewport::{Pointer, PointerKind};
    let mut studio = open("2d");
    studio.resize(800.0, 600.0, 1.0);
    let send = |studio: &mut Studio, kind: PointerKind, [x, y]: [f32; 2]| {
        let (button, buttons) = (0, u32::from(kind != PointerKind::Up));
        let input = Pointer {
            kind,
            x,
            y,
            button,
            buttons,
            keys: 0,
        };
        studio.pointer(input).unwrap()
    };
    let drag = |studio: &mut Studio, way: &[[f32; 2]]| {
        send(studio, PointerKind::Down, way[0]);
        for p in way {
            send(studio, PointerKind::Move, *p);
        }
        send(studio, PointerKind::Up, way[way.len() - 1])
    };
    let bodies = |studio: &Studio| studio.bodies().as_array().unwrap().len();
    let option = |name: &str, value: &str| json!({ "type": "set", "path": format!("tool.draw.{name}"), "value": value });
    let before = bodies(&studio);
    run(&mut studio, json!({ "type": "tool", "name": "draw" }));

    // By hand, around a circle and a little too far.
    let circle: Vec<[f32; 2]> = (0..70)
        .map(|k| {
            let (sin, cos) = (k as f32 * 0.093).sin_cos();
            [300.0 + 80.0 * cos, 200.0 + 80.0 * sin]
        })
        .collect();
    drag(&mut studio, &circle);
    assert_eq!(bodies(&studio), before + 1);
    let state = studio.state();
    let drawn = state["selection"][0].as_u64().unwrap() as u32;

    // A click on nothing selects nothing, and four clicks and the first point make a polygon.
    drag(&mut studio, &[[600.0, 100.0]]);
    run(&mut studio, option("shape", "polygon"));
    run(&mut studio, option("material", "glass"));
    let corners = [
        [500.0, 100.0],
        [640.0, 100.0],
        [560.0, 160.0],
        [520.0, 260.0],
    ];
    for p in corners {
        drag(&mut studio, &[p]);
    }
    assert_eq!(studio.state()["sketching"], true);
    // Undo takes back the last point, not the last shape.
    run(&mut studio, json!({ "type": "undo" }));
    assert_eq!(bodies(&studio), before + 1);
    drag(&mut studio, &[[540.0, 300.0]]);
    drag(&mut studio, &[corners[0]]);
    assert_eq!(bodies(&studio), before + 2);
    let state = studio.state();
    let glass = state["selection"][0].as_u64().unwrap() as u32;
    let panel = studio.inspect("material", Some(glass)).unwrap();
    assert!(panel.to_string().contains("\"value\":\"glass\""), "{panel}");

    // A point of the selected outline moves with the pointer, in one step of undo.
    let wide = |studio: &Studio| studio.bounds(glass).unwrap()[1][0];
    let was = wide(&studio);
    drag(&mut studio, &[corners[1], [660.0, 90.0], [700.0, 80.0]]);
    assert!(wide(&studio) > 1.2 * was);
    run(&mut studio, json!({ "type": "undo" }));
    assert!((wide(&studio) - was).abs() < 1e-3);

    // One material for both, in one step.
    let both = json!([drawn, glass]);
    run(
        &mut studio,
        json!({ "type": "set_all", "ids": both, "path": "physics.material", "value": "ice" }),
    );
    for id in [drawn, glass] {
        let panel = studio.inspect("physics", Some(id)).unwrap().to_string();
        assert!(panel.contains("917"), "{panel}");
    }
    run(&mut studio, json!({ "type": "undo" }));
    let panel = studio.inspect("physics", Some(glass)).unwrap().to_string();
    assert!(panel.contains("2500"), "{panel}");

    // The tool belongs to the 2D space.
    run(&mut studio, json!({ "type": "space", "space": "3d" }));
    let error = studio.run_json(r#"{ "type": "tool", "name": "draw" }"#);
    assert!(error.unwrap_err().contains("2D"));
}

#[test]
fn mix_preset_keeps_links_inside_the_copy_and_undo_restores_the_scene() {
    for (space, name, other) in [
        ("2d", "cradle", "wrecking-ball"),
        ("3d", "wrecking-ball", "cradle"),
    ] {
        let mut studio = open(space);
        run(&mut studio, json!({"type":"load_preset","name":name}));
        let before = studio.document();
        let original: Value = parse::json::from_str(&before).unwrap();
        let result = run(
            &mut studio,
            json!({"type":"mix_preset","name":name,"offset":[12,2,3]}),
        );
        assert_eq!(studio.state()["selection"], result["ids"]);
        let after = studio.document();
        let mixed: Value = parse::json::from_str(&after).unwrap();
        let old = original["nodes"].as_array().unwrap();
        let all = mixed["nodes"].as_array().unwrap();
        assert_eq!(all.len(), 2 * old.len());
        assert_eq!(&all[..old.len()], old);
        let added = &all[old.len()..];
        let belongs = |id: &Value| added.iter().any(|n| n["id"] == *id);
        let mut links = 0;
        for (src, dst) in old.iter().zip(added) {
            assert!(!belongs(&src["id"]));
            if dst["parent"].as_u64().is_some() {
                assert!(belongs(&dst["parent"]));
            }
            for end in ["a", "b"] {
                let e = &dst["kind"][end];
                let id = if space == "2d" { &e["id"] } else { e };
                if id.as_u64().is_some() {
                    assert!(belongs(id));
                    links += 1;
                }
            }
        }
        assert!(links > 0, "{space}");
        let x = |node: &Value| node["transform"]["position"][0].as_f64().unwrap();
        assert!((x(&added[0]) - x(&old[0]) - 12.0).abs() < 1e-5);
        assert!(
            studio
                .run_json(&json!({"type":"mix_preset","name":other,"offset":[0,0,0]}).to_string())
                .is_err()
        );
        run(&mut studio, json!({"type":"undo"}));
        assert_eq!(studio.document(), before);
        run(&mut studio, json!({"type":"redo"}));
        assert_eq!(studio.document(), after);
    }
}
