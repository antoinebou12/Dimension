//! Bodies on a height field.

use collision::HeightField;
use physics::{CollisionShape, PhysicsWorld, RigidBody};

const DT: f32 = 1.0 / 60.0;

fn dunes(x: f32, z: f32) -> f32 {
    0.35 * (1.1 * x).sin() * (0.9 * z).cos()
}

/// Smallest and largest gap between the ground and the corners of all boxes.
fn gaps(w: &PhysicsWorld, field: &HeightField, at: [f32; 3]) -> Vec<[f32; 2]> {
    let boxes = w.state.rigid_bodies.iter().skip(1);
    boxes
        .map(|b| {
            let (low, high) = b.aabb_min_max();
            let gap = b.x[1] - at[1] - field.height([b.x[0] - at[0], b.x[2] - at[2]]).unwrap();
            [gap, high[1] - low[1]]
        })
        .collect()
}

#[test]
fn bodies_of_every_shape_come_to_rest_on_dunes() {
    let field = HeightField::from_fn([49, 49], [0.25, 0.25], dunes).unwrap();
    let at = [2.0, 0.5, -1.0];
    let mut w = PhysicsWorld::new();
    w.add_terrain(at, field.clone());
    for i in 0..24 {
        let place = [
            at[0] + 1.3 * (i % 6) as f32 - 3.2,
            2.0,
            at[2] + 1.5 * (i / 6) as f32 - 2.2,
        ];
        match i % 3 {
            0 => w.add_box(place, [0.3, 0.2, 0.25], 40.0),
            1 => w.add_capsule(place, 0.18, 0.2, 30.0),
            _ => w.add_sphere(place, 0.22, 30.0),
        };
    }
    for body in &mut w.state.rigid_bodies {
        body.friction = 0.9;
    }
    // Long enough for a capsule that swings through a valley.
    for _ in 0..1500 {
        w.step(DT);
    }
    for (i, [gap, tall]) in gaps(&w, &field, at).into_iter().enumerate() {
        let speed = w.state.rigid_bodies[i + 1].v.map(f32::abs);
        assert!(
            speed.iter().all(|v| *v < 0.05),
            "body {i} moves with {speed:?}"
        );
        assert!(
            gap > 0.12 && gap < 0.5 * tall + 0.05,
            "body {i} is {gap} m above"
        );
    }
}

#[test]
fn a_plate_rests_on_a_peak_between_its_corners() {
    // A single peak of 0.4 m, wider than nothing but narrower than the plate.
    let peak = |x: f32, z: f32| if x == 0.0 && z == 0.0 { 0.4 } else { 0.0 };
    let field = HeightField::from_fn([9, 9], [0.5, 0.5], peak).unwrap();
    let mut w = PhysicsWorld::new();
    w.add_terrain([0.0; 3], field);
    let plate = w.add_box([0.0, 0.6, 0.0], [0.9, 0.05, 0.9], 100.0);
    for _ in 0..60 {
        w.step(DT);
    }
    let x = w.state.rigid_bodies[plate].x;
    assert!((x[1] - 0.45).abs() < 0.03, "the plate is at {x:?}");
}

#[test]
fn water_runs_through_a_gorge_and_over_the_edge_without_a_burst() {
    // Walls as steep as 75 degrees with ribs, and a slope that ends in the air.
    let gorge = |x: f32, z: f32| {
        let wall = (x.abs() - 0.35 - 0.08 * (9.0 * z).sin()).clamp(0.0, 0.4);
        3.5 * wall - 0.25 * z
    };
    let field = HeightField::from_fn([41, 41], [0.05, 0.05], gorge).unwrap();
    let mut w = PhysicsWorld::new();
    w.add_terrain([0.0; 3], field);
    w.add_ground(-1.5);
    w.add_fluid_box([0.0, 0.85, -0.5], [9, 13, 9], 0.06, 1000.0);
    // Of all drops together, and of the one with the most.
    let energy = |w: &PhysicsWorld| {
        let of = |p: &physics::Particle| {
            0.5 * p.v.iter().map(|v| v * v).sum::<f32>() + 9.81 * (p.x[1] + 1.5)
        };
        let drops = || w.state.particles.iter().map(of);
        (drops().sum::<f32>(), drops().fold(0.0, f32::max))
    };
    let start = energy(&w);
    for step in 0..150 {
        w.step(DT);
        let now = energy(&w);
        assert!(
            now.0 < 1.02 * start.0,
            "step {step}: {now:?} from {start:?}"
        );
        assert!(now.1 < 1.5 * start.1, "step {step}: {now:?} from {start:?}");
    }
    let fallen = w.state.particles.iter().filter(|p| p.x[1] < -1.3).count();
    assert!(fallen > 100, "only {fallen} drops ran over the edge");
}

#[test]
fn a_box_slides_over_flat_cells_as_over_a_floor() {
    let slide = |terrain: bool| {
        let mut w = PhysicsWorld::new();
        if terrain {
            let flat = HeightField::from_fn([81, 9], [0.25, 0.25], |_, _| 0.0).unwrap();
            w.add_terrain([0.0; 3], flat);
        } else {
            w.add_ground(0.0);
        }
        let shape = CollisionShape::Box {
            half_extents: [0.2; 3],
        };
        let mut cube = RigidBody::new([-5.0, 0.2, 0.0], 10.0, shape);
        cube.friction = 0.3;
        cube.v = [5.0, 0.0, 0.0];
        let cube = w.add_body(cube);
        (0..150).for_each(|_| w.step(DT));
        w.state.rigid_bodies[cube].x
    };
    let (ground, cells) = (slide(false), slide(true));
    assert!(
        (ground[0] - cells[0]).abs() < 0.02,
        "{ground:?} and {cells:?}"
    );
    assert!(
        (cells[1] - 0.2).abs() < 0.01 && cells[2].abs() < 0.01,
        "{cells:?}"
    );
}
