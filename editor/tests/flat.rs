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
