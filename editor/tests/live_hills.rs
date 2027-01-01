//! A live Hills edit keeps the running world and records a separate collider for replay.

use editor::command::{Brush, Command};
use editor::flat::Flat;
use editor::space::Space;
use physics::flat::World;
use std::sync::Arc;

fn dig(id: u32, x: f32, y: f32) -> Command {
    Command::Sculpt {
        id: Some(id),
        brush: Brush::Lower,
        points: vec![[x, y, 0.0]],
        radius: Some(1.5),
        amount: Some(0.25),
    }
}

fn touching(world: &World, a: usize, b: usize) -> bool {
    world
        .contacts()
        .iter()
        .any(|c| ((c.a, c.b) == (a, b) || (c.a, c.b) == (b, a)) && c.is_touching())
}

#[test]
fn wheel_loses_support_and_lands_while_the_scene_keeps_running() {
    let mut flat = Flat::new();
    flat.load_preset("hill-car").unwrap();
    let start = flat.capture();
    let ground = flat
        .document()
        .nodes
        .iter()
        .find(|n| n.name == "Hills")
        .unwrap()
        .id;
    let mut reference = (*start.base().world).clone();
    let slot = |name: &str| {
        let p = flat
            .bodies()
            .into_iter()
            .find(|b| b.name == name)
            .unwrap()
            .position;
        reference
            .bodies
            .iter()
            .position(|b| {
                (b.position.x - p[0]).abs() < 0.001 && (b.position.y - p[1]).abs() < 0.001
            })
            .unwrap()
    };
    let wheel = slot("Front wheel");
    let floor = reference
        .bodies
        .iter()
        .position(|b| b.bounds().min.x < -10.5 && b.bounds().max.x > 50.0)
        .unwrap();
    let dt = flat.dt();
    for _ in 0..100 {
        reference.step(dt);
        flat.step();
        if touching(&reference, floor, wheel) {
            break;
        }
    }
    assert!(touching(&reference, floor, wheel));
    let before = flat.capture();
    let restarts = flat.restarts();
    let old = flat.stage(Some(&[ground]), &[]).meshes.remove(0).positions;
    let p = reference.bodies[wheel].position;
    let brush = dig(ground, p.x, 0.0);
    flat.edit(&brush, &[ground]).unwrap();
    let after = flat.capture();
    let mut edited = (*after.base().world).clone();
    assert_eq!(edited.time, reference.time);
    assert_eq!(edited.bodies.len(), reference.bodies.len());
    let anchors = |w: &World| {
        w.joints
            .iter()
            .map(|j| (j.a, j.b, j.broken))
            .collect::<Vec<_>>()
    };
    assert_eq!(anchors(&edited), anchors(&reference));
    let mut moving_elsewhere = false;
    for (i, (a, b)) in reference.bodies.iter().zip(&edited.bodies).enumerate() {
        if i == floor {
            continue;
        }
        assert_eq!(
            (a.position, a.velocity, a.spin, a.angle),
            (b.position, b.velocity, b.spin, b.angle)
        );
        moving_elsewhere |= a.position.x > 0. && a.velocity.length() > 0.1;
    }
    assert!(moving_elsewhere);
    assert!(!touching(&edited, floor, wheel));
    let mut fell = false;
    let mut landed = false;
    for _ in 0..120 {
        flat.step();
        edited.step(dt);
        let now = flat
            .bodies()
            .into_iter()
            .find(|b| b.name == "Front wheel")
            .unwrap();
        assert!((now.position[1] - edited.bodies[wheel].position.y).abs() < 0.0001);
        fell |= now.position[1] < p.y - 0.025 && !touching(&edited, floor, wheel);
        landed |= fell && touching(&edited, floor, wheel);
    }
    assert!(landed);
    assert!(flat.stats().energy.is_finite());
    assert_eq!(flat.restarts(), restarts);
    let new = flat.stage(Some(&[ground]), &[]).meshes.remove(0).positions;
    assert_ne!(old, new);
    for point in edited.bodies[floor].geometry.shapes[0].outline() {
        assert!(new.iter().any(|v| v[0] == point.x && v[1] == point.y));
    }
    flat.show(&before);
    assert_eq!(flat.stage(Some(&[ground]), &[]).meshes[0].positions, old);
    assert!(flat.edit(&dig(ground, f32::NAN, 0.), &[ground]).is_err());
    assert!(Arc::ptr_eq(before.base(), flat.capture().base()));
    flat.show(&after);
    assert_eq!(flat.stage(Some(&[ground]), &[]).meshes[0].positions, new);
    flat.show(&before);
    flat.resume();
    flat.edit(&dig(ground, p.x + 0.5, 0.), &[ground]).unwrap();
    assert_ne!(flat.stage(Some(&[ground]), &[]).meshes[0].positions, new);
}

#[test]
fn harbor_water_survives_adding_and_excavating_a_bank() {
    let mut flat = Flat::new();
    flat.load_preset("harbor").unwrap();
    for _ in 0..8 {
        flat.step();
    }
    let restarts = flat.restarts();
    let count = flat.stats().particles;
    assert!(count > 0);
    let id = flat.add("hills", Some([50., 0., 0.]), None).unwrap()[0];
    let bank = flat.capture();
    let [x, y] = flat.document().node(id).unwrap().transform.position;
    flat.edit(&dig(id, x, y), &[id]).unwrap();
    let dug = flat.capture();
    let a = &bank.base().world;
    let b = &dug.base().world;
    assert!(a.time > 0.);
    assert_eq!(a.time, b.time);
    assert_eq!(a.grains.position, b.grains.position);
    assert_eq!(a.grains.velocity, b.grains.velocity);
    flat.step();
    assert_eq!(flat.stats().particles, count);
    assert_eq!(flat.restarts(), restarts);
}
