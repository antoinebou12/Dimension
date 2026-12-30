//! The world of entities, and its file format.

mod common;

use common::stage;
use exchange::ecs::*;
use exchange::stage::Shape;

/// The file in `docs/ecs-format.md`.
fn documented() -> String {
    let text = include_str!("../../docs/ecs-format.md").replace("\r\n", "\n");
    let (_, rest) = text.split_once("```json\n").unwrap();
    rest.split_once("```").unwrap().0.to_owned()
}

fn components_of_tables(world: &World) -> Vec<Vec<&str>> {
    let tables = world
        .tables()
        .iter()
        .filter(|table| !table.entities().is_empty());
    tables
        .map(|table| {
            table
                .parts()
                .iter()
                .map(|part| part.component.as_str())
                .collect()
        })
        .collect()
}

#[test]
fn rows_move_between_tables() {
    let mut world = World::new();
    let place = |x: f32| Transform {
        translation: [x, 0.0, 0.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    };
    let all: Vec<Entity> = (0..100).map(|_| world.spawn()).collect();
    for (i, &entity) in all.iter().enumerate() {
        world.insert(entity, place(i as f32)).unwrap();
        if i % 2 == 0 {
            let linear = [1.0, i as f32, 0.0];
            world.insert(entity, Velocity { linear }).unwrap();
        }
    }
    assert_eq!(
        components_of_tables(&world),
        [vec!["Transform"], vec!["Transform", "Velocity"]]
    );
    assert_eq!(world.advance(0.5), 50);

    for (i, &entity) in all.iter().enumerate() {
        if i % 3 == 0 {
            world.remove(entity, "Velocity");
        } else if i % 7 == 0 {
            assert!(world.despawn(entity) && !world.despawn(entity));
        }
    }
    for (i, &entity) in all.iter().enumerate() {
        let moved = i % 2 == 0;
        let gone = i % 3 != 0 && i % 7 == 0;
        let x = i as f32 + if moved { 0.5 } else { 0.0 };
        let expected = Transform {
            translation: [x, if moved { 0.5 * i as f32 } else { 0.0 }, 0.0],
            ..place(0.0)
        };
        assert_eq!(world.get(entity), (!gone).then_some(expected), "entity {i}");
        let velocity: Option<Velocity> = world.get(entity);
        assert_eq!(velocity.is_some(), moved && !gone && i % 3 != 0);
    }
    // The number of a dead entity is used again, and the old handle stays dead.
    let new = world.spawn();
    let old = all.iter().find(|old| old.index == new.index).unwrap();
    assert!(new.generation == 1 && world.get::<Transform>(*old).is_none());
    assert_eq!(
        world.len(),
        world.query(&[]).map(|t| t.entities().len()).sum::<usize>()
    );
    assert!(
        world
            .insert_cells(new, "Velocity", vec![Cell::F32(1.0)])
            .is_err()
    );
    assert!(world.insert(*old, place(0.0)).is_err());
}

#[test]
fn a_stage_survives_the_way_through_the_file() {
    let before = stage();
    let world = World::from_stage(&before).unwrap();
    let text = world.to_json();
    let after = World::from_json(&text).unwrap();
    assert_eq!(after.to_json(), text);
    assert!(after.to_stage().unwrap() == before);

    // Parents come first in a stage, whatever their numbers are.
    let mut world = World::from_stage(&before).unwrap();
    let [floor, child] = [0, 2].map(|index| world.at(index).unwrap());
    world.insert(floor, Parent { entity: child }).unwrap();
    let nodes = world.to_stage().unwrap().nodes;
    assert_eq!(nodes[2].name, "Floor, large");
    assert_eq!(nodes[2].parent, Some(1));
    let above = world.at(1).unwrap();
    world.insert(above, Parent { entity: floor }).unwrap();
    assert!(world.to_stage().is_err());
}

#[test]
fn the_documented_file_loads() {
    let text = documented();
    let mut world = World::from_json(&text).unwrap();
    assert_eq!(world.len(), 4);
    let stage = world.to_stage().unwrap();
    assert_eq!(stage.gravity, [0.0, -9.81, 0.0]);
    assert_eq!(stage.nodes[3].name, "Barrel");
    assert_eq!(
        stage.nodes[3].body.unwrap().shape,
        Shape::Capsule {
            radius: 0.3,
            half_height: 0.45
        }
    );
    assert!(!stage.nodes[2].visible && !stage.nodes[0].body.unwrap().dynamic);
    // What the writer makes of it is the same file, except for spaces.
    let same = |text: &str| -> parse::json::Value { parse::json::from_str(text).unwrap() };
    assert_eq!(same(&world.to_json()).to_string(), same(&text).to_string());

    world.advance(1.0);
    let boxed: Transform = world.get(world.at(1).unwrap()).unwrap();
    assert_eq!(boxed.translation, [0.0, 1.0, 0.0]);
}

#[test]
fn a_bad_file_is_an_error() {
    let text = documented();
    let changes = [
        ("ecs/v1", "ecs/v9", "format"),
        ("\"entities\": [1, 3]", "\"entities\": [1, 0]", "twice"),
        (
            "\"entities\": [1, 3]",
            "\"entities\": [1]",
            "values instead of",
        ),
        (
            "\"entities\": [2]",
            "\"entities\": [4000000000]",
            "below 1048576",
        ),
        ("\"mass\": [1, 12.5]", "\"mass\": [1, \"x\"]", "not a f32"),
        ("\"mass\": [1, 12.5]", "\"mass\": [1, 1e300]", "not a f32"),
        ("\"type\": \"bool\"", "\"type\": \"bit\"", "unknown type"),
        (
            "\"Velocity\", \"Visible\"]",
            "\"Speed\"]",
            "unknown component",
        ),
        (
            "\"RigidBody\": { \"dynamic\": [true]",
            "\"Color\": {}, \"RigidBody\": { \"dynamic\": [true]",
            "Color",
        ),
        ("\"resources\"", "\"resources", "line"),
    ];
    for (from, to, why) in changes {
        assert!(text.contains(from), "{from}");
        let error = World::from_json(&text.replacen(from, to, 1))
            .unwrap_err()
            .to_string();
        assert!(error.contains(why), "{error} does not tell about {why}");
    }
    // Cut anywhere, it is an error and never a panic.
    for end in (0..text.trim_end().len() - 1).filter(|&end| text.is_char_boundary(end)) {
        assert!(World::from_json(&text[..end]).is_err());
    }
    // Damage in the resources comes out when the world becomes a stage.
    let mut damaged = World::from_stage(&stage()).unwrap();
    let textures = damaged.resources.get_mut("textures").unwrap();
    textures[0]["png"] = "iVBORw0KGgo=".into();
    assert!(damaged.to_stage().is_err());
}
