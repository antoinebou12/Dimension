//! Bodies on a height field.

use collision::HeightField;
use physics::{Character, CollisionShape, Controls, PhysicsWorld, RigidBody, Vehicle};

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

#[test]
fn a_barrel_rolls_over_flat_cells_as_over_a_floor() {
    let roll = |terrain: bool| {
        let mut w = PhysicsWorld::new();
        if terrain {
            let flat = HeightField::from_fn([61, 13], [0.17, 0.23], |_, _| 0.0).unwrap();
            w.add_terrain([0.0; 3], flat);
        } else {
            w.add_ground(0.0);
        }
        let shape = CollisionShape::Cylinder {
            half_height: 0.4,
            bottom: 0.25,
            top: 0.25,
        };
        let mut barrel = RigidBody::new([-4.0, 0.25, 0.0], 30.0, shape);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        barrel.q = [half, half, 0.0, 0.0];
        barrel.v = [2.0, 0.0, 0.0];
        barrel.omega = [0.0, 0.0, -8.0];
        let barrel = w.add_body(barrel);
        (0..180).for_each(|_| w.step(DT));
        w.state.rigid_bodies[barrel].x
    };
    let (ground, cells) = (roll(false), roll(true));
    for k in 0..3 {
        assert!(
            (ground[k] - cells[k]).abs() < 0.02,
            "{ground:?} and {cells:?}"
        );
    }
}

#[test]
fn walkers_and_cars_follow_the_hills() {
    let hills = |x: f32, z: f32| 0.6 * (0.5 * x).sin() * (0.4 * z).cos();
    let field = HeightField::from_fn([81, 321], [0.25, 0.25], hills).unwrap();
    let mut w = PhysicsWorld::new();
    w.add_terrain([0.0; 3], field.clone());
    let high = |x: f32, z: f32| field.height([x, z]).unwrap();

    let mut walker = Character::new([-6.0, high(-6.0, 3.0) + 1.0, 3.0], 0.3, 0.5);
    let mut car = Vehicle::car(&mut w, [6.0, high(6.0, -14.0) + 1.0, -14.0]);
    let gas = Controls {
        throttle: 0.4,
        ..Controls::default()
    };
    let mut in_the_air = 0;
    for step in 0..360 {
        walker.walk(&mut w, [1.5, 0.0, 0.0], None, DT);
        car.drive(&mut w, gas, DT);
        w.step(DT);
        let [x, y, z] = walker.position;
        let feet = y - 0.8 - high(x, z);
        assert!(feet > -0.02 && feet < 0.25, "step {step}: feet at {feet}");
        in_the_air += usize::from(step > 30 && walker.ground.is_none());
        let [x, y, z] = w.state.rigid_bodies[car.body].x;
        let body = y - high(x, z);
        assert!(body > 0.2 && body < 1.6, "step {step}: car at {body}");
    }
    assert!(walker.position[0] > 1.0, "{:?}", walker.position);
    assert!(in_the_air < 10, "{in_the_air} steps without ground");
    assert!(w.state.rigid_bodies[car.body].x[2] > 0.0);
}
