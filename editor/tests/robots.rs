//! Vehicles, their sensors, and the robots that draw maps.

use editor::command::Command;
use editor::solid::Solid;
use editor::space::Space;
use parse::json::{FromJson, Value, json};
use std::collections::HashSet;

fn open(scene: &str) -> Solid {
    let mut solid = Solid::new();
    solid.load_preset(scene).unwrap();
    solid
}

fn run(solid: &mut Solid, command: Value) -> Result<Value, String> {
    let command: Command = FromJson::from_json(command).unwrap();
    solid.edit(&command, &[])
}

fn set(solid: &mut Solid, id: u32, path: &str, value: Value) {
    solid.set(Some(id), path, &value).unwrap();
}

fn seconds(solid: &mut Solid, time: f32) {
    let steps = (time / solid.dt()).round() as usize;
    (0..steps).for_each(|_| solid.step());
}

fn named(solid: &Solid, name: &str) -> u32 {
    solid.tree().iter().find(|n| n.name == name).unwrap().id
}

fn at(solid: &Solid, id: u32) -> [f32; 3] {
    solid.placement(id).unwrap().0
}

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [0, 1, 2].map(|k| a[k] - b[k]);
    d.iter().map(|v| v * v).sum::<f32>().sqrt()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn map(solid: &Solid) -> Value {
    solid.maps().as_array().unwrap()[0].clone()
}

fn kind(solid: &Solid, id: u32) -> Value {
    let doc = solid.to_json();
    let nodes = doc["nodes"].as_array().unwrap();
    let node = nodes.iter().find(|n| n["id"] == id).unwrap();
    node["kind"].clone()
}

fn parent(solid: &Solid, id: u32) -> Option<u32> {
    solid.tree().iter().find(|n| n.id == id).unwrap().parent
}

#[test]
fn a_car_knows_where_it_is_although_its_wheels_do_not() {
    let mut solid = open("slam-city");
    let mut worst = [0.0f64; 2];
    for _ in 0..60 {
        seconds(&mut solid, 1.0);
        let now = map(&solid);
        for (worst, key) in worst.iter_mut().zip(["error", "wheel_error"]) {
            *worst = worst.max(number(&now[key]));
        }
    }
    let now = map(&solid);
    assert!(worst[0] < 0.2 && worst[1] > 2.0, "{worst:?}");
    assert!(number(&now["loops"]) >= 3.0, "{now:?}");

    // The picture of the map shows a wall where one is, and free floor in the street.
    let id = named(&solid, "SLAM");
    let picture = solid.map_picture(id);
    let [width, height] = [0, 1].map(|k| number(&now["size"][k]) as usize);
    assert_eq!(picture.len(), 4 * width * height);
    let light = |x: f64, z: f64| {
        let cell = number(&now["cell"]);
        let top = number(&now["corner"][1]) - height as f64 * cell;
        let column = ((x - number(&now["corner"][0])) / cell) as usize;
        let row = ((z - top) / cell) as usize;
        let at = 4 * (row * width + column);
        (picture[at], picture[at + 3])
    };
    let wall: Vec<_> = (-2..=2)
        .map(|k| light(3.0, 4.92 + 0.04 * f64::from(k)))
        .collect();
    assert!(wall.iter().any(|(l, a)| *l < 90 && *a > 150), "{wall:?}");
    let (street, sure) = light(3.0, 3.9);
    assert!(street > 180 && sure > 150, "{street} {sure}");

    // Who only trusts the wheels gets lost.
    let mut solid = open("slam-city");
    set(&mut solid, id, "slam.method", json!("wheels"));
    seconds(&mut solid, 40.0);
    let now = map(&solid);
    assert_eq!(now["error"], now["wheel_error"]);
    assert!(number(&now["error"]) > 1.0, "{now:?}");
}

#[test]
fn a_robot_finds_all_rooms_by_itself() {
    let mut solid = open("slam-rooms");
    let robot = named(&solid, "Robot");
    let rooms = [[-3.0, -2.0], [2.5, -1.5], [-3.0, 2.2], [3.6, 2.0]];
    let mut seen = [false; 4];
    for _ in 0..180 {
        seconds(&mut solid, 0.5);
        let [x, _, z] = at(&solid, robot);
        for (seen, room) in seen.iter_mut().zip(rooms) {
            *seen |= (x - room[0]).hypot(z - room[1]) < 1.2;
        }
    }
    assert_eq!(seen, [true; 4]);
    assert!(number(&map(&solid)["error"]) < 0.2);
}

#[test]
fn sensors_go_on_the_robot_and_ride_along() {
    let mut solid = Solid::new();
    let car = solid.add("car", Some([0.0; 3]), None).unwrap()[0];
    let [lidar, camera, slam] = ["lidar", "camera", "slam"].map(|kind| {
        let made = solid.add_to(&[car], kind, None, None).unwrap();
        assert_eq!(made.len(), 1, "{kind}");
        assert_eq!(parent(&solid, made[0]), Some(car), "{kind}");
        made[0]
    });
    assert!(at(&solid, lidar)[1] > at(&solid, car)[1] + 0.2);
    // The first scan is there before anything moves.
    assert_eq!(number(&map(&solid)["key_frames"]), 1.0);
    solid.add("wall", Some([6.0, 0.0, 0.0]), None).unwrap();
    let before = gap(at(&solid, car), at(&solid, lidar));
    let start = at(&solid, car);
    seconds(&mut solid, 2.0);
    assert!(gap(start, at(&solid, car)) > 1.0);
    assert!((gap(at(&solid, car), at(&solid, lidar)) - before).abs() < 1e-3);
    assert_eq!(number(&map(&solid)["sensor"]) as u32, lidar);

    // A camera that measures works as well, and without any sensor there is no map.
    set(&mut solid, camera, "camera.depth", json!(6.0));
    set(&mut solid, slam, "slam.sensor", json!("camera"));
    seconds(&mut solid, 1.0);
    assert_eq!(number(&map(&solid)["sensor"]) as u32, camera);
    run(
        &mut solid,
        json!({"type": "delete", "ids": [lidar, camera]}),
    )
    .unwrap();
    seconds(&mut solid, 0.5);
    assert_eq!(solid.maps(), json!([]));
    run(&mut solid, json!({"type": "delete", "ids": [car]})).unwrap();
    assert!(solid.tree().iter().all(|n| n.id != slam));

    // A brain alone brings a whole robot.
    let made = solid.add("slam", Some([2.0, 0.0, 2.0]), None).unwrap();
    assert_eq!(made.len(), 3);
    seconds(&mut solid, 0.5);
    assert_eq!(solid.maps().as_array().unwrap().len(), 1);
}

#[test]
fn an_arm_carries_sensors_too() {
    let mut solid = open("robot-arm");
    let tree = solid.tree();
    let arm = tree.iter().find(|n| n.kind == "robot").unwrap().id;
    let [camera, lidar] = ["camera", "lidar"].map(|kind| {
        let made = solid.add_to(&[arm], kind, None, None).unwrap()[0];
        assert_ne!(parent(&solid, made), None, "{kind}");
        made
    });
    let hand = parent(&solid, camera).unwrap();
    let away = |solid: &Solid, id| gap(at(solid, hand), at(solid, id));
    let look = |solid: &Solid| {
        let (from, to, _) = solid.camera_of(camera).unwrap();
        [from, to]
    };
    let (start, before) = (look(&solid), [camera, lidar].map(|id| away(&solid, id)));
    seconds(&mut solid, 3.0);
    let now = look(&solid);
    assert!(gap(start[0], now[0]) > 0.05 && gap(start[1], now[1]) > 0.05);
    // The point that it looks at stays as far ahead of it as it was.
    assert!((gap(now[0], now[1]) - gap(start[0], start[1])).abs() < 1e-3);
    for (id, before) in [camera, lidar].into_iter().zip(before) {
        assert!((away(&solid, id) - before).abs() < 1e-3, "{id}");
    }
}

#[test]
fn an_exported_car_keeps_its_paints_and_its_sensors() {
    let stage = open("slam-city").stage(None, &[]);
    let paints = |name: &str| {
        let shown = stage.nodes.iter().filter(|n| {
            let mesh = n.mesh.map(|m| stage.meshes[m].name.as_str());
            mesh == Some(name)
        });
        shown.map(|n| n.material.unwrap()).collect::<HashSet<_>>()
    };
    assert!(paints("Car").len() >= 3);
    assert_eq!(paints("LiDAR").len(), 1);
    assert_eq!(paints("Depth camera").len(), 1);
}

#[test]
fn everything_can_be_changed_while_it_drives() {
    let mut solid = open("slam-city");
    seconds(&mut solid, 5.0);
    let [car, lidar, slam] = ["Car", "LiDAR", "SLAM"].map(|name| named(&solid, name));
    let (there, starts) = (at(&solid, car), solid.restarts());
    for (id, path, value) in [
        (car, "vehicle.speed", json!(0.8)),
        (car, "vehicle.size", json!([1.0, 0.45, 0.55])),
        (lidar, "lidar.beams", json!(90)),
        (lidar, "lidar.channels", json!(4)),
        (lidar, "lidar.range", json!(6.0)),
        (slam, "slam.cell", json!(0.2)),
    ] {
        set(&mut solid, id, path, value.clone());
        let key = path.split('.').next_back().unwrap();
        assert_eq!(kind(&solid, id)[key], value);
        assert_eq!(solid.restarts(), starts, "{path}");
        assert!(gap(there, at(&solid, car)) < 0.1, "{path}");
    }
    seconds(&mut solid, 2.0);
    assert!((number(&map(&solid)["cell"]) - 0.2).abs() < 1e-6);
    assert!(solid.set(Some(car), "vehicle.path", &json!(lidar)).is_err());

    // Without its path the car stops.
    let street = named(&solid, "Street");
    run(&mut solid, json!({"type": "delete", "ids": [street]})).unwrap();
    assert_eq!(kind(&solid, car)["path"], Value::Null);
    seconds(&mut solid, 1.0);
    let there = at(&solid, car);
    seconds(&mut solid, 1.0);
    assert!(gap(there, at(&solid, car)) < 0.02);

    let mut again = Solid::new();
    again.load_json(&solid.to_json()).unwrap();
    assert!(again.document() == solid.document());
}

#[test]
fn an_older_moment_shows_the_map_of_that_moment() {
    let mut solid = open("slam-city");
    let id = named(&solid, "SLAM");
    seconds(&mut solid, 6.0);
    let pose = solid.capture();
    let state = |solid: &Solid| (map(solid), solid.map_picture(id), solid.map_lines(id));
    let then = state(&solid);
    seconds(&mut solid, 4.0);
    let later = state(&solid);
    assert!(then != later);
    solid.show(&pose);
    assert!(state(&solid) == then);
    solid.resume();
    assert!(state(&solid) == then);
    seconds(&mut solid, 4.0);
    assert!(state(&solid) == later);
}
