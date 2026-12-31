//! The 2D space through the trait that the desk uses.

use editor::command::Command;
use editor::flat::Flat;
use editor::space::{Drawing, Grab, Space};
use parse::json::{FromJson, Value, json};

fn load(name: &str) -> Flat {
    let mut space = Flat::new();
    space.load_preset(name).unwrap();
    space
}

fn run(space: &mut Flat, command: Value) -> Result<Value, String> {
    let command: Command = FromJson::from_json(command).unwrap();
    space.edit(&command, &[])
}

fn steps(space: &mut Flat, count: usize) {
    (0..count).for_each(|_| space.step());
}

fn place(space: &Flat, id: u32) -> [f32; 3] {
    space.placement(id).unwrap().0
}

fn id_of(space: &Flat, name: &str) -> u32 {
    space.tree().iter().find(|n| n.name == name).unwrap().id
}

#[test]
fn every_scene_and_object_works() {
    let catalog = Flat::catalog();
    assert!(catalog.presets.len() >= 8);
    for preset in &catalog.presets {
        let mut space = load(preset.id);
        let mut again = Flat::new();
        again.load_json(&space.to_json()).unwrap();
        assert!(
            again.document() == space.document(),
            "{} changes in a file",
            preset.id
        );

        let start = space.capture();
        steps(&mut space, 90);
        steps(&mut again, 90);
        let stats = space.stats();
        assert_eq!(stats.solver, "soft-step", "{}", preset.id);
        assert_eq!(stats, again.stats(), "{} is not deterministic", preset.id);
        let [_, half] = space.bounds(None).unwrap();
        assert!(
            half[0] < 60.0 && half[1] < 60.0,
            "{} flies apart: {half:?}",
            preset.id
        );

        let mut drawing = Drawing::default();
        space.draw(&[], &mut drawing);
        let finite = |v: &render::studio::OverlayVertex| v.position.iter().all(|p| p.is_finite());
        assert!(drawing.triangles_on_top.len() > 300, "{}", preset.id);
        assert!(
            drawing.triangles_on_top.len() % 3 == 0 && drawing.triangles_on_top.iter().all(finite)
        );

        let end = space.capture();
        let stage = space.stage(None, &[(0.0, &start), (1.5, &end)]);
        exchange::write_glb(&stage).unwrap_or_else(|e| panic!("{}: {e}", preset.id));
    }

    let mut space = Flat::new();
    for item in catalog.groups.iter().flat_map(|g| &g.items) {
        let ids = space
            .add(item.id, None, None)
            .unwrap_or_else(|e| panic!("{}: {e}", item.id));
        assert!(!ids.is_empty(), "{}", item.id);
        // All that the inspector shows can be set to what it shows.
        for tab in space.tabs(&ids) {
            let panel = space.inspect(tab.id, &ids).unwrap();
            for field in panel.sections.iter().flat_map(|s| &s.fields) {
                if !["info", "button"].contains(&field.kind) {
                    space
                        .set(field.id, &field.path, &field.value)
                        .unwrap_or_else(|e| panic!("{}: {e}", item.id));
                }
            }
        }
    }
    steps(&mut space, 30);
    assert_eq!(space.stats().solver, "soft-step");
}

#[test]
fn cuts_change_the_document_and_keep_the_recording() {
    let mut space = Flat::new();
    let bar = space.add("rectangle", Some([0.0; 3]), Some("Bar")).unwrap()[0];
    space
        .set(Some(bar), "shape.size", &json!([2.0, 1.0]))
        .unwrap();
    space
        .set(Some(bar), "transform.position", &json!([0.0, 3.0]))
        .unwrap();
    let before = space.document().clone();
    steps(&mut space, 10);
    let (whole, restarts) = (space.capture(), space.restarts());
    let falling = place(&space, bar);

    let slit = json!({ "type": "cut", "from": [0.6, 5.0], "to": [0.6, 0.0], "depth": 0.5 });
    let done = run(&mut space, slit).unwrap();
    assert_eq!(
        (&done["partial"], &done["complete"]),
        (&json!(1), &json!(0))
    );
    let done = run(
        &mut space,
        json!({ "type": "cut", "from": [0.0, 5.0], "to": [0.0, 0.5] }),
    )
    .unwrap();
    assert_eq!((&done["complete"], &done["pieces"]), (&json!(1), &json!(2)));
    let other = done["ids"][1].as_u64().unwrap() as u32;
    assert_eq!(space.restarts(), restarts, "a cut keeps the recording");
    steps(&mut space, 10);
    let halves = space.capture();

    space.show(&whole);
    assert_eq!(place(&space, bar), falling);
    space.show(&halves);
    space.resume();
    steps(&mut space, 1);
    assert_eq!(space.stats().bodies, 2);

    // A reset starts with both pieces, side by side where the bar was.
    space.reset();
    let (a, b) = (place(&space, bar), place(&space, other));
    assert!(
        ((a[0] - b[0]).abs() - 1.0).abs() < 0.05 && (a[1] - 3.0).abs() < 0.05,
        "{a:?} {b:?}"
    );
    space.set_document(before);
    assert_eq!(space.stats().bodies, 1);

    // Going on from a frame before the cut brings the whole bar back.
    space.show(&whole);
    space.resume();
    steps(&mut space, 1);
    assert_eq!(space.stats().bodies, 1);
}

#[test]
fn changes_apply_to_the_running_simulation() {
    let mut space = load("2d-playground");
    let block = id_of(&space, "Block");
    steps(&mut space, 30);
    let (restarts, at) = (space.restarts(), place(&space, block));
    space
        .set(Some(block), "physics.friction", &json!(0.2))
        .unwrap();
    space
        .set(Some(block), "material.color", &json!("#ff0000"))
        .unwrap();
    space
        .set(None, "world.gravity", &json!([0.0, -3.0]))
        .unwrap();
    space.set(None, "name", &json!("Lab")).unwrap();
    assert_eq!((space.restarts(), place(&space, block)), (restarts, at));
    space
        .set(Some(block), "shape.size", &json!([1.0, 0.5]))
        .unwrap();
    assert!(space.restarts() > restarts);

    let error = space
        .set(Some(block), "physics.friction", &json!(9))
        .unwrap_err();
    assert_eq!(error, "physics.friction: 9 is not between 0 and 2");
    assert!(space.set(Some(999), "name", &json!("x")).is_err());
    assert!(space.add("dragon", None, None).is_err());
    assert!(run(&mut space, json!({ "type": "tetrahedralize" })).is_err());

    // A pull lifts the body that a ray hits.
    let block = id_of(&space, "Pendulum bob");
    let [x, y, _] = place(&space, block);
    let hit = space.pick([x, y, 10.0], [0.0, 0.0, -1.0]).unwrap();
    assert_eq!((hit.id, hit.point), (block, [x, y, 0.0]));
    space.grab(Some(Grab {
        id: block,
        from: hit.point,
        to: [x, y + 3.0, 0.0],
    }));
    steps(&mut space, 40);
    assert!(place(&space, block)[1] > y + 0.5);
    space.grab(None);
}

fn area_of(space: &Flat, id: u32) -> f32 {
    let node = space.document().node(id).unwrap();
    let panel = space.inspect("physics", &[id]).unwrap();
    let mut fields = panel.sections.iter().flat_map(|s| &s.fields);
    let mass = fields.find(|f| f.path == "physics.mass").unwrap();
    mass.value.as_f64().unwrap() as f32 / node.physics.density
}

#[test]
fn a_drawn_outline_is_a_body_that_can_change_while_everything_runs() {
    let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.01;
    let mut space = Flat::new();
    // A bay that opens to the right, and a round hole in its back.
    let bay = json!([
        [0, 0],
        [3, 0],
        [3, 1],
        [1, 1],
        [1, 3],
        [3, 3],
        [3, 4],
        [0, 4]
    ]);
    let hole = json!([
        [0.8, 2, 0, 0.1657],
        [0.5, 2.3, -0.1657, 0],
        [0.2, 2, 0, -0.1657],
        [0.5, 1.7, 0.1657, 0]
    ]);
    let draw = json!({ "type": "draw", "points": bay, "holes": [hole], "material": "wood" });
    let done = run(&mut space, draw).unwrap();
    let id = done["ids"][0].as_u64().unwrap() as u32;
    let full = 8.0 - std::f32::consts::PI * 0.09;
    assert!(near(area_of(&space, id), full), "{}", area_of(&space, id));
    assert_eq!(space.document().node(id).unwrap().physics.density, 650.0);
    steps(&mut space, 20);
    let (fallen, restarts) = (place(&space, id), space.restarts());

    // A drawn circle and rectangle stay what they are.
    let circle = json!({ "type": "draw", "points": [
        [7, 5, 0, 0.5523], [6, 6, -0.5523, 0], [5, 5, 0, -0.5523], [6, 4, 0.5523, 0]] });
    let other = run(&mut space, circle).unwrap()["ids"][0].as_u64().unwrap() as u32;
    let kind = json!(space.document().node(other).unwrap().kind);
    assert_eq!(kind["type"], "circle", "{kind}");

    // Its outline changes in place, and a hole takes a piece away. Nothing starts again.
    let square = json!([[5, 6], [7, 6], [7, 8], [5, 8]]);
    run(
        &mut space,
        json!({ "type": "draw", "points": square, "id": other }),
    )
    .unwrap();
    assert!(near(area_of(&space, other), 4.0));
    let window = json!([[5.5, 6.5], [6.5, 6.5], [6.5, 7.5], [5.5, 7.5]]);
    let done = run(
        &mut space,
        json!({ "type": "draw", "points": window, "cut": true }),
    )
    .unwrap();
    assert_eq!(done["cut"], 1, "{done}");
    assert!(near(area_of(&space, other), 3.0));
    assert_eq!(space.outline(other).len(), 2);
    assert_eq!(space.restarts(), restarts);
    assert_eq!(place(&space, id), fallen);
    steps(&mut space, 200);
    assert_eq!(space.stats().bodies, 2);

    let before = space.document().clone();
    let bow = json!([[0, 0], [2, 2], [2, 0], [0, 3]]);
    let error = run(&mut space, json!({ "type": "draw", "points": bow })).unwrap_err();
    assert!(error.contains("cross"), "{error}");
    assert!(*space.document() == before);
}

#[test]
fn a_hit_breaks_glass_and_not_steel() {
    let mut space = load("materials");
    let before = space.document().clone();
    let whole = space.capture();
    let glass = id_of(&space, "Glass");
    let start = area_of(&space, glass);
    steps(&mut space, 150);
    let pieces = |space: &Flat, name: &str| {
        let bodies = space.bodies();
        bodies.iter().filter(|b| b.name == name).count()
    };
    for name in ["Glass", "Ice", "Paper"] {
        let count = pieces(&space, name);
        assert!(count > 3, "{name} is in {count} pieces");
    }
    for name in ["Steel", "Stone", "Wood", "Rubber", "Foam"] {
        assert_eq!(pieces(&space, name), 1, "{name}");
    }
    let end = area_of(&space, glass);
    assert!(
        (end / start - 1.0).abs() < 0.01,
        "{start} m², then {end} m²"
    );
    assert!(*space.document() == before, "the document keeps the whole");

    // Going back in time makes it whole again, and going on brings the pieces back.
    let broken = space.capture();
    space.show(&whole);
    assert_eq!(pieces(&space, "Glass"), 1);
    space.show(&broken);
    space.resume();
    let count = pieces(&space, "Glass");

    // A cut needs the pieces in the document, so there each of them is an object now.
    let [x, y, _] = place(&space, glass);
    let cut = json!({ "type": "cut", "from": [x - 0.02, y + 3.0], "to": [x + 0.02, y - 3.0] });
    run(&mut space, cut).unwrap();
    let nodes = space.tree();
    let shards = nodes.iter().filter(|n| n.name.starts_with("Glass")).count();
    assert!(shards >= count, "{shards} of {count}");
    steps(&mut space, 30);
    space.reset();
    assert_eq!(space.stats().bodies, space.bodies().len());
}
