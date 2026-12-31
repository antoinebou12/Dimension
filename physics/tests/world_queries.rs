//! New shapes, sensors, events and questions about a world.

use collision::{Aabb, Motion};
use physics::{
    CollisionShape, Filter, Part, PhysicsConfig, PhysicsWorld, RigidBody, SolverKind, WorldShape,
};

const DT: f32 = 1.0 / 60.0;
const UPRIGHT: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

fn world(kind: SolverKind) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.state.config = PhysicsConfig::default().with_solver(kind);
    w
}

fn run(world: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        world.step(DT);
    }
}

fn hammer() -> RigidBody {
    let handle = CollisionShape::Cylinder {
        half_height: 0.4,
        bottom: 0.03,
        top: 0.03,
    };
    let head = CollisionShape::Box {
        half_extents: [0.15, 0.06, 0.06],
    };
    let parts = vec![
        Part::new(handle, [0.0, 0.4, 0.0]),
        Part::new(head, [0.0, 0.86, 0.0]),
    ];
    RigidBody::from_parts(parts, 1000.0).unwrap()
}

#[test]
fn new_shapes_come_to_rest_on_ground_and_mesh() {
    for kind in SolverKind::ALL {
        for on_mesh in [false, true] {
            let mut w = world(kind);
            if on_mesh {
                let corners = [
                    [-20.0, 0.0, -20.0],
                    [20.0, 0.0, -20.0],
                    [20.0, 0.0, 20.0],
                    [-20.0, 0.0, 20.0],
                ];
                w.add_ground_mesh(&corners, &[[0, 2, 1], [0, 3, 2]])
                    .unwrap();
            } else {
                w.add_ground(0.0);
            }
            let can = w.add_cylinder([0.0, 0.8, 0.0], [0.3, 0.3], 0.4, 1.0);
            let cone = w.add_cylinder([2.0, 0.8, 0.0], [0.4, 0.1], 0.4, 1.0);
            let low = {
                // The center of mass of the cut cone sits below the middle.
                let (a, b, h) = (0.4_f32, 0.1_f32, 0.8_f32);
                h / 4.0 * (a * a + 2.0 * a * b + 3.0 * b * b) / (a * a + a * b + b * b)
            };
            let pin = CollisionShape::TaperedCapsule {
                half_height: 0.3,
                bottom: 0.25,
                top: 0.1,
            };
            let pin = w.add_body(RigidBody::new([4.0, 0.5, 0.0], 1.0, pin).with_orientation([
                0.8_f32.cos(),
                0.0,
                0.0,
                0.8_f32.sin(),
            ]));
            let mut tool = hammer();
            tool.x = [6.0, 1.0, 0.0];
            let tool = w.add_body(tool);
            run(&mut w, 8.0);
            let b = &w.state.rigid_bodies;
            let label = format!("{kind:?}, mesh {on_mesh}");
            for (body, height) in [(can, 0.4), (cone, low)] {
                assert!(
                    (b[body].x[1] - height).abs() < 3e-3,
                    "{label}: {:?}, want {height}",
                    b[body].x
                );
            }
            for body in [can, cone, pin, tool] {
                let lowest = b[body].world_shape().aabb().unwrap().min[1];
                assert!(lowest.abs() < 6e-3, "{label}: body {body} at {lowest}");
                assert!(b[body].sleeping, "{label}: body {body} moves {:?}", b[body]);
            }
        }
    }
}

#[test]
fn a_lying_cylinder_rolls_straight() {
    let mut w = world(SolverKind::SoftStep);
    w.add_ground(0.0);
    let lying = [0.5_f32.sqrt(), 0.5_f32.sqrt(), 0.0, 0.0];
    let shape = CollisionShape::Cylinder {
        half_height: 0.5,
        bottom: 0.25,
        top: 0.25,
    };
    let mut roller = RigidBody::new([0.0, 0.25, 0.0], 1.0, shape).with_orientation(lying);
    roller.v = [2.0, 0.0, 0.0];
    roller.omega = [0.0, 0.0, -8.0];
    roller.rolling_friction = 0.0;
    let roller = w.add_body(roller);
    run(&mut w, 3.0);
    let b = &w.state.rigid_bodies[roller];
    assert!((b.x[0] - 6.0).abs() < 0.1 && b.x[2].abs() < 0.05, "{b:?}");
}

#[test]
fn sensors_notice_and_let_through() {
    for kind in SolverKind::ALL {
        let mut w = world(kind);
        let floor = w.add_ground(0.0);
        let gate = CollisionShape::Box {
            half_extents: [0.5, 0.2, 0.5],
        };
        let gate = w.add_body(RigidBody::kinematic([0.0, 1.5, 0.0], gate).as_sensor());
        let ball = w.add_sphere([0.0, 3.0, 0.0], 0.2, 1.0);
        let (mut entered, mut left, mut touched) = (Vec::new(), Vec::new(), Vec::new());
        let (mut slept, mut hits) = (Vec::new(), Vec::new());
        for step in 0..360 {
            w.step(DT);
            let e = &w.events;
            entered.extend(e.entered.iter().map(|p| (step, *p)));
            left.extend(e.left.iter().map(|p| (step, *p)));
            touched.extend(e.touched.iter().copied());
            slept.extend(e.slept.iter().copied());
            hits.extend(e.hits.iter().copied());
        }
        assert_eq!(entered.len(), 1, "{kind:?}: {entered:?}");
        assert_eq!(left.len(), 1, "{kind:?}: {left:?}");
        assert_eq!((entered[0].1, left[0].1), ((gate, ball), (gate, ball)));
        assert!(entered[0].0 < left[0].0);
        // It may hop a little before it stays.
        assert!(!touched.is_empty() && touched.iter().all(|p| *p == (floor, ball)));
        assert_eq!(hits.len(), 1, "{kind:?}");
        // It fell 2.8 m, and the sensor did not slow it down.
        assert!((hits[0].speed - (2.0_f32 * 9.81 * 2.8).sqrt()).abs() < 0.25);
        assert_eq!(slept, [ball], "{kind:?}");
        assert!(w.events.moved.is_empty() && w.events.touch(ball, floor));
    }
}

#[test]
fn rays_sweeps_and_overlaps_find_the_right_bodies() {
    let mut w = PhysicsWorld::new();
    let floor = w.add_ground(0.0);
    let cube = w.add_box([3.0, 1.0, 0.0], [0.5; 3], 1.0);
    let ball = w.add_sphere([6.0, 1.0, 0.0], 0.5, 1.0);
    (
        w.state.rigid_bodies[cube].groups,
        w.state.rigid_bodies[ball].groups,
    ) = (1, 2);

    let all = w.ray_cast_all([0.0, 1.0, 0.0], [10.0, 0.0, 0.0], Filter::default());
    assert_eq!(all.iter().map(|h| h.body).collect::<Vec<_>>(), [cube, ball]);
    assert_eq!(all[0].normal, [-1.0, 0.0, 0.0]);
    let only = |groups| Filter {
        groups,
        ..Filter::default()
    };
    let hit = w.ray_cast([0.0, 1.0, 0.0], [10.0, 0.0, 0.0], only(2));
    assert_eq!(hit.unwrap().body, ball);

    // A ball with a radius of 0.3 stops 0.3 m before the cube.
    let probe = CollisionShape::Sphere { radius: 0.3 };
    let start = ([0.0, 1.0, 0.0], UPRIGHT);
    let hit = w
        .shape_cast(&probe, start, [10.0, 0.0, 0.0], Filter::default())
        .unwrap();
    assert!(hit.body == cube && (hit.fraction - 0.22).abs() < 1e-3);
    let hit = w.shape_cast(&probe, start, [10.0, 0.0, 0.0], Filter::without(&[cube]));
    assert_eq!(hit.unwrap().body, ball);

    // A turning bar reaches the cube, although its center stays where it is.
    let bar = CollisionShape::Box {
        half_extents: [0.1, 0.1, 3.0],
    };
    let bar = WorldShape::new(&bar, [0.0, 1.0, 0.0], &UPRIGHT);
    let turn = |angle: f32| Motion {
        slide: [0.0; 3],
        turn: [0.0, angle, 0.0],
        center: [0.0, 1.0, 0.0],
    };
    let hit = w.sweep(&bar, &turn(1.5), Filter::default()).unwrap();
    assert_eq!(hit.body, cube);
    let angle = 1.5 * hit.fraction;
    // Its near corner reaches the edge of the cube.
    assert!((1.2..1.4).contains(&angle), "{angle}");
    assert!(w.sweep(&bar, &turn(1.0), Filter::default()).is_none());

    let ball_at = |x: [f32; 3], r| WorldShape::Sphere(collision::Sphere::new(x, r));
    let mut found = w.overlap(&ball_at([3.0, 0.4, 0.0], 0.5), Filter::default());
    found.sort_unstable();
    assert_eq!(found, [floor, cube]);
    let bounds = Aabb::new([2.0, 0.5, -1.0], [7.0, 1.5, 1.0]);
    assert_eq!(
        w.overlap_box(&bounds, Filter::default()),
        [floor, cube, ball]
    );
}

#[test]
fn an_explosion_pushes_only_what_is_near() {
    let mut w = PhysicsWorld::new();
    let close = w.add_box([1.0, 0.0, 0.0], [0.2; 3], 1.0);
    let far = w.add_box([9.0, 0.0, 0.0], [0.2; 3], 1.0);
    assert_eq!(w.explode([0.0; 3], 3.0, 10.0), 1);
    let v = w.state.rigid_bodies[close].v;
    assert!(v[0] > 5.0 && v[1].abs() < 1e-4);
    assert_eq!(w.state.rigid_bodies[far].v, [0.0; 3]);
}
