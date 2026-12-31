//! Behavior of the 3D space.

use editor::command::Command;
use editor::solid::Solid;
use editor::space::{Drawing, Grab, Space};
use parse::json::{FromJson, ToJson, Value, json};

fn add(solid: &mut Solid, kind: &str, at: [f32; 3]) -> u32 {
    solid.add(kind, Some(at), None).unwrap()[0]
}

fn run(solid: &mut Solid, command: Value) -> Result<Value, String> {
    let command: Command = FromJson::from_json(command).unwrap();
    solid.edit(&command, &[])
}

fn height(solid: &Solid, id: u32) -> f32 {
    solid.placement(id).unwrap().0[1]
}

fn steps(solid: &mut Solid, count: usize) {
    (0..count).for_each(|_| solid.step());
}

fn drawing(solid: &Solid) -> Drawing {
    let mut out = Drawing::default();
    solid.draw(&[], &mut out);
    out
}

#[test]
fn everything_in_the_menu_rests_where_it_is_put_and_moves() {
    for group in Solid::catalog().groups {
        for item in group.items {
            let mut solid = Solid::new();
            let at = [0.5, 0.0, -0.5];
            let made = solid
                .add(item.id, Some(at), None)
                .unwrap_or_else(|e| panic!("{}: {e}", item.id));
            assert!(!made.is_empty(), "{}", item.id);
            let [middle, half] = solid.bounds(Some(made[0])).unwrap();
            assert!(
                middle.iter().chain(&half).all(|v| v.is_finite()),
                "{}",
                item.id
            );
            let count = |out: &Drawing| out.items.len() + out.particles.len() + out.volumes.len();
            let things = count(&drawing(&solid));
            steps(&mut solid, 60);
            let after = drawing(&solid);
            assert_eq!(things, count(&after), "{}", item.id);
            assert!(solid.stats().energy.is_finite(), "{}", item.id);
            for item in &after.items {
                assert!(item.transform.iter().flatten().all(|v| v.is_finite()));
            }
        }
    }
}

#[test]
fn a_ball_rests_on_a_terrain_and_falls_into_a_ditch_below_it() {
    let mut solid = Solid::new();
    let land = add(&mut solid, "terrain", [0.0; 3]);
    let down = |solid: &Solid, x: f32, z: f32| {
        let hit = solid.pick([x, 50.0, z], [0.0, -1.0, 0.0]).unwrap();
        (hit.id, hit.point[1])
    };
    for name in [
        "mountains",
        "dunes",
        "volcano",
        "island",
        "canyon",
        "hills",
        "flat",
    ] {
        solid.set(Some(land), "shape.land", &json!(name)).unwrap();
        let [low, high] = solid.extent(land).unwrap();
        assert!(low[1].abs() < 0.02, "{name} starts at {}", low[1]);
        assert!(high[1] > 1.9, "{name} is only {} m high", high[1]);
    }
    let ball = add(&mut solid, "sphere", [1.0, 2.5, 1.0]);
    steps(&mut solid, 90);
    let before = height(&solid, ball);
    let level = down(&solid, 6.0, 1.0);
    assert_eq!(level.0, land);
    assert!((before - 0.5 - level.1).abs() < 0.03, "{before} {level:?}");

    let dig = json!({
        "type": "sculpt", "brush": "lower", "points": [[-3, 0, 1], [6, 0, 1]],
        "radius": 2.0, "amount": 1.5,
    });
    run(&mut solid, dig).unwrap();
    let ditch = down(&solid, 5.0, 1.0);
    assert!(
        (level.1 - ditch.1 - 1.5).abs() < 0.02,
        "{level:?} {ditch:?}"
    );
    assert!((level.1 - down(&solid, 1.0, 6.0).1).abs() < 1e-4);
    steps(&mut solid, 240);
    let after = height(&solid, ball);
    assert!((before - after - 1.5).abs() < 0.1, "{before} {after}");

    // A file and other settings keep the ditch.
    let mut other = Solid::new();
    other.load_json(&solid.document().to_json()).unwrap();
    other
        .set(Some(land), "shape.land", &json!("dunes"))
        .unwrap();
    other.set(Some(land), "shape.land", &json!("flat")).unwrap();
    assert!((down(&solid, 5.0, 1.5).1 - down(&other, 5.0, 1.5).1).abs() < 0.01);

    let heights = json!({ "type": "heights", "count": [2, 3], "heights": [0, 4, 0, 4, 2, 6] });
    run(&mut other, heights).unwrap();
    assert!((down(&other, -6.0, -3.0).1 - 1.96).abs() < 0.02);
}

#[test]
fn a_liquid_fills_the_room_between_walls_without_a_burst() {
    let mut solid = Solid::new();
    for x in [-0.6, 0.6] {
        let wall = add(&mut solid, "box", [x, 0.0, 0.0]);
        for (key, value) in [
            ("shape.size", json!([0.9, 3.0, 3.0])),
            ("physics.motion", json!("static")),
        ] {
            solid.set(Some(wall), key, &value).unwrap();
        }
    }
    let water = add(&mut solid, "water", [0.0; 3]);
    let mut top = 0.0_f32;
    for _ in 0..60 {
        solid.step();
        top = top.max(solid.extent(water).unwrap()[1][1]);
    }
    solid.reset();
    let start = solid.extent(water).unwrap()[1][1];
    assert!(top < start + 0.2, "it went up from {start} to {top}");
}

#[test]
fn a_ray_finds_what_is_drawn() {
    let mut solid = Solid::new();
    let boxed = add(&mut solid, "box", [0.0; 3]);
    let ball = add(&mut solid, "sphere", [3.0, 0.0, 0.0]);
    let hit = solid.pick([0.0, 5.0, 0.0], [0.0, -1.0, 0.0]).unwrap();
    assert_eq!(hit.id, boxed);
    assert!((hit.distance - 4.0).abs() < 1e-3 && hit.normal[1] > 0.99);
    let hit = solid.pick([3.0, 0.5, 5.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!(hit.id, ball);
    assert!((hit.distance - 4.5).abs() < 0.02);
}

#[test]
fn a_triangle_is_the_same_on_the_map_and_on_the_object() {
    let mut solid = Solid::new();
    let id = add(&mut solid, "box", [0.0; 3]);
    solid.set(Some(id), "uv.repeat", &json!(2.0)).unwrap();
    let above = |solid: &Solid| {
        let number = solid.face_under(id, [0.3, 5.0, 0.2], [0.0, -1.0, 0.0]);
        let face = solid.face(id, number.unwrap()).unwrap();
        assert!(face.world.iter().all(|p| (p[1] - 1.0).abs() < 1e-4));
        (number.unwrap(), solid.faces_on_map(id, face.inside()))
    };

    // The six sides of a box lie over each other.
    let (top, found) = above(&solid);
    assert!(found.contains(&top) && found.len() == 6, "{found:?}");

    // Laid out side by side, each place has one.
    solid.set(Some(id), "uv.method", &json!("charts")).unwrap();
    let (top, found) = above(&solid);
    assert_eq!(found, [top]);
    assert!(solid.faces_on_map(id, [-9.0, 0.5]).is_empty());
}

#[test]
fn an_edit_does_not_stop_the_simulation() {
    let mut solid = Solid::new();
    let low = add(&mut solid, "box", [0.0; 3]);
    let high = add(&mut solid, "sphere", [4.0, 3.0, 0.0]);
    steps(&mut solid, 20);
    let restarts = solid.restarts();
    let fallen = height(&solid, high);
    assert!(fallen < 3.4);

    solid
        .set(Some(low), "physics.friction", &json!(0.9))
        .unwrap();
    solid
        .set(None, "world.gravity", &json!([0.0, -1.0, 0.0]))
        .unwrap();
    solid
        .set(Some(high), "material.color", &json!("#ff0000"))
        .unwrap();
    solid
        .set(Some(low), "transform.position", &json!([-3.0, 2.0, 0.0]))
        .unwrap();
    add(&mut solid, "capsule", [8.0, 0.0, 0.0]);
    assert_eq!(restarts, solid.restarts());
    assert!((height(&solid, high) - fallen).abs() < 1e-4);
    assert!((height(&solid, low) - 2.0).abs() < 1e-4);
    solid.step();
    assert!(height(&solid, high) < fallen);

    solid.reset();
    assert!((height(&solid, high) - 3.5).abs() < 1e-4);
}

#[test]
fn a_grabbed_box_follows_the_pointer() {
    let mut solid = Solid::new();
    let id = add(&mut solid, "box", [0.0; 3]);
    solid.set_grab_stiffness(0.8);
    let from = [0.0, 1.0, 0.0];
    for _ in 0..120 {
        solid.grab(Some(Grab {
            id,
            from,
            to: [1.0, 3.0, 0.0],
        }));
        solid.step();
    }
    let top = height(&solid, id);
    assert!((top - 2.5).abs() < 0.3, "{top}");
}

#[test]
fn a_shown_pose_goes_on_as_the_first_run_did() {
    let mut solid = Solid::new();
    for k in 0..5 {
        add(&mut solid, "box", [0.1 * k as f32, 1.1 * k as f32, 0.0]);
    }
    add(&mut solid, "jelly", [3.0, 1.0, 0.0]);
    let mut poses = Vec::new();
    let place = |solid: &Solid| {
        (2..8)
            .filter_map(|id| solid.placement(id))
            .collect::<Vec<_>>()
    };
    let mut places = Vec::new();
    for _ in 0..90 {
        solid.step();
        poses.push(solid.capture());
        places.push(place(&solid));
    }
    solid.show(&poses[40]);
    assert_eq!(place(&solid), places[40]);
    solid.resume();
    assert_eq!(place(&solid), places[40]);
    steps(&mut solid, 49);
    assert_eq!(place(&solid), places[89]);
}

#[test]
fn a_file_brings_everything_back() {
    let mut solid = Solid::new();
    for (k, kind) in ["box", "gear", "door", "spring", "jelly", "spot", "water"]
        .iter()
        .enumerate()
    {
        add(&mut solid, kind, [3.0 * k as f32, 0.0, 0.0]);
    }
    let json = solid.to_json();
    let mut again = Solid::new();
    again.load_json(&json).unwrap();
    assert!(again.document() == solid.document());
    steps(&mut solid, 30);
    steps(&mut again, 30);
    assert_eq!(solid.placement(4), again.placement(4));
}

#[test]
fn deleting_an_end_removes_the_joint() {
    let mut solid = Solid::new();
    let a = add(&mut solid, "box", [0.0, 2.0, 0.0]);
    let b = add(&mut solid, "box", [1.2, 2.0, 0.0]);
    let joint = json!({ "type": "joint", "a": a, "b": b, "kind": "ball" });
    run(&mut solid, joint.clone()).unwrap();
    assert_eq!(solid.stats().joints, 1);
    run(&mut solid, json!({ "type": "delete", "ids": [b] })).unwrap();
    assert_eq!(solid.stats().joints, 0);
    assert!(
        run(&mut solid, joint)
            .unwrap_err()
            .contains("There is no object")
    );
    assert!(
        run(
            &mut solid,
            json!({ "type": "reparent", "id": a, "parent": a })
        )
        .is_err()
    );
}

/// Mass, momentum and spin about the origin of rigid objects.
fn motion(solid: &Solid, ids: &[u32]) -> [f64; 7] {
    let pose = solid.capture();
    let mut sum = [0.0; 7];
    for id in ids {
        let actor = pose.cast().actor(*id).unwrap();
        let (place, [v, _]) = pose.body(actor.parts[0].body).unwrap();
        let m = f64::from(actor.mass);
        let [x, v] = [place.at, v].map(|p| p.map(f64::from));
        sum[0] += m;
        for k in 0..3 {
            sum[1 + k] += m * v[k];
            sum[4 + k] += m * x[k];
        }
    }
    sum
}

fn ids(answer: &Value) -> Vec<u32> {
    FromJson::from_json(answer["ids"].clone()).unwrap()
}

#[test]
fn a_cut_keeps_mass_and_momentum() {
    for kind in [
        "box", "sphere", "gear", "torus", "table", "rounded", "prism", "platonic", "tube", "knot",
    ] {
        let mut solid = Solid::new();
        let id = add(&mut solid, kind, [0.0, 4.0, 0.0]);
        solid
            .set(Some(id), "physics.velocity", &json!([2.0, 1.0, 0.0]))
            .unwrap();
        solid
            .set(Some(id), "physics.spin", &json!([0.0, 90.0, 30.0]))
            .unwrap();
        steps(&mut solid, 10);
        let before = motion(&solid, &[id]);
        let middle = solid.bounds(Some(id)).unwrap()[0];
        let cut =
            json!({ "type": "cut", "origin": middle, "normal": [0.6, 0.8, 0.1], "ids": [id] });
        let restarts = solid.restarts();
        let answer = run(&mut solid, cut).unwrap();
        assert_eq!(answer["complete"], 1, "{kind}: {answer}");
        assert_eq!(restarts, solid.restarts());
        let pieces = ids(&answer);
        assert!(
            pieces.len() >= 2 && pieces.contains(&id),
            "{kind}: {answer}"
        );
        let after = motion(&solid, &pieces);
        for (a, b) in before.iter().zip(&after) {
            assert!(
                (a - b).abs() < 1e-3 * before[0].max(1.0) * 5.0,
                "{kind}: {before:?} {after:?}"
            );
        }
        steps(&mut solid, 120);
        assert!(solid.stats().energy.is_finite());
        solid.reset();
        assert_eq!(solid.stats().bodies, 1 + pieces.len());
    }
}

#[test]
fn two_partial_cuts_that_meet_separate_a_body() {
    let mut solid = Solid::new();
    let id = add(&mut solid, "box", [0.0; 3]);
    let cut = |into: [f32; 3]| {
        json!({ "type": "cut", "origin": [0.1, 0.5, 0.0], "normal": [1.0, 0.0, 0.0],
                "into": into, "depth": 0.6, "kerf": 0.02, "ids": [id] })
    };
    let answer = run(&mut solid, cut([0.0, -1.0, 0.0])).unwrap();
    assert_eq!(
        (&answer["partial"], &answer["pieces"]),
        (&json!(1), &json!(1)),
        "{answer}"
    );
    assert_eq!(solid.stats().bodies, 2);
    // The slit is open: a ray falls into it as far as the blade went.
    let hit = solid.pick([0.1, 3.0, 0.0], [0.0, -1.0, 0.0]).unwrap();
    assert!((hit.distance - 2.6).abs() < 0.01, "{hit:?}");
    steps(&mut solid, 60);
    assert!((height(&solid, id) - 0.5).abs() < 0.02);
    let answer = run(&mut solid, cut([0.0, 1.0, 0.0])).unwrap();
    assert_eq!(ids(&answer).len(), 2, "{answer}");
    assert_eq!(solid.stats().bodies, 3);
}

#[test]
fn soft_bodies_ropes_and_springs_are_cut_too() {
    let mut solid = Solid::new();
    let jelly = add(&mut solid, "jelly", [0.0; 3]);
    let cloth = add(&mut solid, "cloth", [4.0, 0.0, 0.0]);
    let rope = add(&mut solid, "rope", [8.0, 0.5, 0.0]);
    let spring = add(&mut solid, "spring", [10.0, 0.5, 0.0]);
    steps(&mut solid, 30);
    let count = solid.stats();
    let blade = |x: f32, y: f32, normal: [f32; 3], depth: f32| json!({ "type": "cut", "origin": [x, y, 0.0], "normal": normal, "depth": depth });
    let run_on = |solid: &mut Solid, id: u32, mut command: Value| {
        command["ids"] = json!([id]);
        run(solid, command).unwrap()
    };
    let place = height(&solid, jelly);
    let answer = run_on(&mut solid, jelly, blade(0.05, 0.3, [1.0, 0.0, 0.0], 0.5));
    assert_eq!(
        (&answer["soft"], ids(&answer).len()),
        (&json!(1), 1),
        "{answer}"
    );
    assert!((height(&solid, jelly) - place).abs() < 0.05);
    let answer = run_on(&mut solid, jelly, blade(0.05, 0.3, [1.0, 0.0, 0.0], 1.0));
    assert_eq!(ids(&answer).len(), 2, "{answer}");
    let answer = run_on(&mut solid, cloth, blade(4.03, 0.0, [1.0, 0.0, 0.0], 1.0));
    assert_eq!(ids(&answer).len(), 2, "{answer}");
    let answer = run_on(&mut solid, rope, blade(8.0, 1.4, [0.0, 1.0, 0.0], 1.0));
    assert_eq!(answer["joints"], 1, "{answer}");
    let answer = run_on(&mut solid, spring, blade(10.0, 1.2, [0.0, 1.0, 0.0], 1.0));
    assert_eq!(answer["springs"], 1, "{answer}");
    let after = solid.stats();
    assert_eq!(
        (after.soft_bodies, after.joints),
        (count.soft_bodies + 2, count.joints - 2)
    );
    steps(&mut solid, 60);
    assert!(solid.stats().energy.is_finite());
    solid.reset();
    steps(&mut solid, 60);
    assert!(solid.stats().energy.is_finite());
    let nothing = blade(50.0, 0.0, [1.0, 0.0, 0.0], 1.0);
    assert!(
        run(&mut solid, nothing)
            .unwrap_err()
            .contains("touches nothing")
    );
}

#[test]
fn mesh_tools_make_closed_meshes() {
    let mut solid = Solid::new();
    let a = add(&mut solid, "box", [0.0; 3]);
    let b = add(&mut solid, "sphere", [0.4, 0.5, 0.0]);
    let answer = run(
        &mut solid,
        json!({ "type": "boolean", "a": a, "b": b, "op": "subtract" }),
    )
    .unwrap();
    assert_eq!(ids(&answer), [a], "{answer}");
    for tool in ["subdivide", "smooth", "decimate", "remesh"] {
        let answer = run(&mut solid, json!({ "type": tool, "id": a }));
        assert!(answer.is_ok(), "{tool}: {answer:?}");
        let facts = solid.inspect("mesh", &[a]).unwrap().to_json();
        let facts = facts["sections"][0]["fields"].as_array().unwrap();
        let closed = facts.iter().find(|f| f["label"] == "Closed").unwrap();
        assert_eq!(closed["value"], "yes", "{tool}");
    }
    let answer = run(
        &mut solid,
        json!({ "type": "fracture", "id": a, "pieces": 9, "seed": 3 }),
    )
    .unwrap();
    assert!(ids(&answer).len() >= 9, "{answer}");
    let ball = add(&mut solid, "torus", [4.0, 0.0, 0.0]);
    run(&mut solid, json!({ "type": "tetrahedralize", "id": ball })).unwrap();
    assert_eq!(solid.stats().soft_bodies, 1);
    steps(&mut solid, 30);
    assert!(solid.stats().energy.is_finite());
}

#[test]
fn a_wall_that_breaks_stops_a_ball_less_and_keeps_the_momentum() {
    let after = |breaks: bool| {
        let mut solid = Solid::new();
        solid
            .set(None, "world.gravity", &json!([0.0, 0.0, 0.0]))
            .unwrap();
        let ball = add(&mut solid, "sphere", [-3.0, 10.0, 0.0]);
        let wall = add(&mut solid, "box", [0.0, 9.0, 0.0]);
        for (id, path, value) in [
            (ball, "physics.mass", json!(2.0)),
            (ball, "physics.velocity", json!([20.0, 0.0, 0.0])),
            (wall, "transform.scale", json!([0.3, 3.0, 3.0])),
            (wall, "transform.position", json!([0.0, 10.0, 0.0])),
            (wall, "physics.mass", json!(6.0)),
            (wall, "physics.breaks", json!(breaks)),
            (wall, "physics.strength", json!(1.0)),
        ] {
            solid.set(Some(id), path, &value).unwrap();
        }
        let others: Vec<u32> = solid.tree().iter().map(|n| n.id).collect();
        steps(&mut solid, 24);
        let tree = solid.tree();
        let mut all = vec![ball];
        all.extend(tree.iter().map(|n| n.id).filter(|id| !others.contains(id)));
        if !breaks {
            all.push(wall);
        }
        (motion(&solid, &[ball])[1], motion(&solid, &all), all.len())
    };
    let ((slow, whole, _), (fast, broken, count)) = (after(false), after(true));
    assert!(count > 6, "{count} bodies");
    assert!(fast > slow + 5.0, "{fast} {slow}");
    for sum in [whole, broken] {
        assert!((sum[0] - 8.0).abs() < 1e-3, "{sum:?}");
        assert!((sum[1] - 40.0).abs() < 0.2, "{sum:?}");
        assert!(sum[2].abs() < 0.2 && sum[3].abs() < 0.2, "{sum:?}");
    }
}

/// A box on a path keeps its speed whatever it hits, and what it hits has to give way.
#[test]
fn a_body_follows_a_path_and_pushes_what_is_in_its_way() {
    let mut solid = Solid::new();
    let drawn = json!({ "type": "path", "points": [[-4, 0, 2], [0, 0, 2], [4, 0, 2]] });
    let path = ids(&run(&mut solid, drawn).unwrap())[0];
    let pusher = add(&mut solid, "box", [-4.0, 0.0, -3.0]);
    let crate_id = add(&mut solid, "box", [0.0, 0.0, 2.0]);
    for (key, value) in [
        ("path", json!(path)),
        ("speed", json!(2.0)),
        ("back", json!(false)),
    ] {
        solid
            .set(Some(pusher), &format!("follow.{key}"), &value)
            .unwrap();
    }
    let place = |solid: &Solid, id: u32| solid.placement(id).unwrap().0;
    let start = place(&solid, pusher);
    assert!(
        (start[0] + 4.0).abs() < 1e-3 && (start[1] - 0.5).abs() < 1e-3,
        "{start:?}"
    );

    let count = (1.5 / solid.dt()).round() as usize;
    steps(&mut solid, count);
    assert!((place(&solid, pusher)[0] + 1.0).abs() < 0.05);
    let pose = solid.capture();
    steps(&mut solid, count);
    let [there, pushed] = [pusher, crate_id].map(|id| place(&solid, id));
    assert!((there[0] - 2.0).abs() < 0.05, "{there:?}");
    assert!(
        pushed[0] - there[0] > 0.98,
        "{pushed:?} is not in front of {there:?}"
    );

    // Going back in time and on again ends at the same place.
    solid.show(&pose);
    solid.resume();
    steps(&mut solid, count);
    assert!((place(&solid, pusher)[0] - there[0]).abs() < 1e-4);

    // It stops at the end, and without the path it is free.
    steps(&mut solid, 2 * count);
    assert!((place(&solid, pusher)[0] - 4.0).abs() < 1e-2);
    run(&mut solid, json!({ "type": "delete", "ids": [path] })).unwrap();
    let node = solid.document().to_json()["nodes"].to_string();
    assert!(!node.contains("\"follow\":{\"path\":1"), "{node}");
}
