//! Saving and loading a world.

use render::{
    world_from_bytes, world_to_bytes, CurvePoint, EntityId, Primitive, Primitive2D, Primitive3D,
    Transform, World,
};

/// Written with bincode 1, before the format had its own code. It has one entity of each kind.
const OLD_FILE: &[u8] = include_bytes!("fixtures/world.bin");

fn point(x: f32) -> CurvePoint {
    CurvePoint([x, x + 0.25, -x])
}

#[test]
fn reads_and_writes_the_files_of_older_versions() {
    let world = world_from_bytes(OLD_FILE).unwrap();
    assert_eq!(world_to_bytes(&world), OLD_FILE);

    let id = EntityId;
    assert_eq!(world.root_entity(), id(0));
    assert_eq!(world.children(id(0)), [1, 4, 5].map(id));
    assert_eq!(world.children(id(1)), [id(2)]);
    assert_eq!(world.parent(id(3)), None);

    let node = |i| world.get(id(i)).unwrap();
    assert_eq!(
        node(1).primitive,
        Some(Primitive::TwoD(Primitive2D::Ellipse))
    );
    assert_eq!(node(1).transform.position, [1.0, -2.5, 3.0]);
    assert_eq!(node(1).transform.scale, [2.0, 0.5, 1.0]);
    let turn = node(1).transform.rotation_quat.unwrap();
    assert!((turn.w - 0.983_347_5).abs() < 1e-6 && (turn.z - 0.034_270_8).abs() < 1e-6);
    assert_eq!(
        node(2).primitive,
        Some(Primitive::ThreeD(Primitive3D::Capsule))
    );
    assert_eq!(node(2).transform.rotation, [0.1, 0.2, 0.3]);
    assert_eq!(node(2).color, [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(node(2).material.as_deref(), Some("größe"));
    let control_points = [4.0, 5.0, 6.0, 7.0].map(point);
    let spline = Primitive3D::BSpline { control_points };
    assert_eq!(node(4).primitive, Some(Primitive::ThreeD(spline)));
    assert!(!node(4).active && node(5).active);
    let [p0, p1, m0, m1] = [0.0, 1.0, 2.0, 3.0].map(point);
    let hermite = Primitive3D::Hermite { p0, p1, m0, m1 };
    assert_eq!(node(5).primitive, Some(Primitive::ThreeD(hermite)));
}

#[test]
fn a_loaded_world_goes_on_where_it_stopped() {
    let mut world = World::new();
    let root = world.root_entity();
    let arm = world.spawn(root);
    let hand = world.spawn(arm);
    let shapes = [
        Primitive::TwoD(Primitive2D::Triangle),
        Primitive::ThreeD(Primitive3D::LineSegment {
            start: point(1.0),
            end: point(2.0),
        }),
    ];
    for (entity, shape) in [arm, hand].into_iter().zip(shapes) {
        world.set_primitive(entity, shape);
        world.set_transform(entity, Transform::default());
    }

    let mut loaded = world_from_bytes(&world_to_bytes(&world)).unwrap();
    assert_eq!(loaded.entities_dfs(), [root, arm, hand]);
    assert_eq!(loaded.get(hand).unwrap().primitive, Some(shapes[1]));
    let finger = loaded.spawn(hand);
    assert_eq!(loaded.entities_dfs(), [root, arm, hand, finger]);
}

#[test]
fn damaged_files_give_an_error() {
    for end in 0..OLD_FILE.len() {
        assert!(world_from_bytes(&OLD_FILE[..end]).is_err(), "{end} bytes");
    }
    // A changed byte can give a different world, but it still has to be a tree.
    for i in 0..OLD_FILE.len() {
        for change in [1, 0x80, 0xff] {
            let mut file = OLD_FILE.to_vec();
            file[i] ^= change;
            if let Ok(world) = world_from_bytes(&file) {
                assert!(world.entities_dfs().len() <= 6);
                assert_eq!(world_to_bytes(&world), file);
            }
        }
    }
}
