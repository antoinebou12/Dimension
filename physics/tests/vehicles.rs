//! Cars, tanks and motorcycles with known answers.

use physics::{CollisionShape, Controls, PhysicsWorld, RigidBody, SolverKind, Vehicle};

const DT: f32 = 1.0 / 60.0;
const G: f32 = 9.81;

fn ground() -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.add_ground(0.0);
    w
}

fn drive(w: &mut PhysicsWorld, v: &mut Vehicle, controls: Controls, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        v.drive(w, controls, DT);
        w.step(DT);
    }
}

fn gas(throttle: f32) -> Controls {
    Controls {
        throttle,
        ..Controls::default()
    }
}

/// Height of the end of the vehicle's own y axis above its center.
fn upright(w: &PhysicsWorld, v: &Vehicle) -> f32 {
    let b = &w.state.rigid_bodies[v.body];
    b.to_world([0.0, 1.0, 0.0])[1] - b.x[1]
}

#[track_caller]
fn near(got: f32, want: f32, tolerance: f32) {
    assert!((got - want).abs() <= tolerance, "got {got}, want {want}");
}

type Build = fn(&mut PhysicsWorld, [f32; 3]) -> Vehicle;
const ALL: [(&str, Build, f32); 3] = [
    ("car", Vehicle::car, 1200.0),
    ("tank", Vehicle::tank, 9000.0),
    ("motorcycle", Vehicle::motorcycle, 260.0),
];

#[test]
fn every_vehicle_stands_still_on_its_springs() {
    for kind in SolverKind::ALL {
        for (name, build, mass) in ALL {
            let mut w = ground();
            w.state.config = physics::PhysicsConfig::default().with_solver(kind);
            let mut v = build(&mut w, [0.0, 0.8, 0.0]);
            drive(&mut w, &mut v, Controls::default(), 4.0);
            let start = w.state.rigid_bodies[v.body].x;
            let load: f32 = v.wheels.iter().map(|w| w.load).sum();
            near(load / (mass * G), 1.0, 0.01);
            assert!(upright(&w, &v) > 0.999, "{name} leans");
            drive(&mut w, &mut v, Controls::default(), 4.0);
            let end = w.state.rigid_bodies[v.body].x;
            for k in 0..3 {
                near(end[k], start[k], 0.01);
            }
        }
    }
}

#[test]
fn every_vehicle_drives_brakes_and_goes_back() {
    for (name, build, _) in ALL {
        let mut w = ground();
        let mut v = build(&mut w, [0.0, 0.8, 0.0]);
        drive(&mut w, &mut v, Controls::default(), 1.0);
        drive(&mut w, &mut v, gas(1.0), 5.0);
        let fast = v.speed(&w);
        assert!(fast > 8.0, "{name}: {fast} m/s");
        let x = w.state.rigid_bodies[v.body].x;
        assert!(
            x[0].abs() < 0.1 && x[2] > 15.0,
            "{name} left the line: {x:?}"
        );
        if name != "tank" {
            assert!(v.engine.gear > 1, "{name} never shifted");
        }
        let brake = Controls {
            brake: 1.0,
            ..Controls::default()
        };
        let before = w.state.rigid_bodies[v.body].x[2];
        let mut seconds = 0.0;
        while v.speed(&w) > 0.05 {
            drive(&mut w, &mut v, brake, DT);
            seconds += DT;
            assert!(seconds < 10.0, "{name} does not stop");
        }
        let way = w.state.rigid_bodies[v.body].x[2] - before;
        // It cannot stop earlier than its tires allow: v² / (2 μ g).
        let best = fast * fast / (2.0 * v.wheels[0].grip[0] * G);
        assert!(
            way > 0.95 * best && way < 4.0 * best,
            "{name}: {way} m, best {best} m"
        );
        assert!(upright(&w, &v) > 0.98, "{name} fell");
        drive(&mut w, &mut v, gas(-1.0), 3.0);
        assert!(v.speed(&w) < -2.0, "{name}: {} m/s", v.speed(&w));
    }
}

#[test]
fn a_car_turns_on_the_circle_of_its_wheels() {
    let mut w = ground();
    let mut car = Vehicle::car(&mut w, [0.0, 0.8, 0.0]);
    drive(&mut w, &mut car, Controls::default(), 1.0);
    let mut turned = 0.0;
    // Slowly to the left, at about 3 m/s.
    for _ in 0..600 {
        let throttle = if car.speed(&w) < 3.0 { 0.3 } else { 0.0 };
        let c = Controls {
            throttle,
            steer: -1.0,
            ..Controls::default()
        };
        drive(&mut w, &mut car, c, DT);
        turned = w.state.rigid_bodies[car.body].omega[1];
    }
    let radius = car.speed(&w) / turned;
    // The rear axle goes in a circle around the point where the lines of all axles meet. Wheel 0 is
    // the outer one, 0.8 m farther away. The center of mass is 1.25 m ahead of the rear axle.
    let rear = 2.5 / car.wheels[0].angle.tan() + car.wheels[0].mount[0];
    near(radius / rear.hypot(1.25), 1.0, 0.08);
    assert!(upright(&w, &car) > 0.99);
}

#[test]
fn a_tank_turns_on_the_spot() {
    let mut w = ground();
    let mut tank = Vehicle::tank(&mut w, [0.0, 0.8, 0.0]);
    drive(&mut w, &mut tank, Controls::default(), 1.0);
    let c = Controls {
        steer: 1.0,
        ..Controls::default()
    };
    drive(&mut w, &mut tank, c, 3.0);
    let b = &w.state.rigid_bodies[tank.body];
    // To the right is clockwise when seen from above.
    assert!(b.omega[1] < -0.3, "{:?}", b.omega);
    assert!(b.x[0].hypot(b.x[2]) < 0.6, "{:?}", b.x);
}

#[test]
fn a_motorcycle_leans_into_the_curve() {
    let mut w = ground();
    let mut bike = Vehicle::motorcycle(&mut w, [0.0, 0.8, 0.0]);
    drive(&mut w, &mut bike, gas(0.6), 4.0);
    let mut lean = 0.0;
    for i in 0..300 {
        let throttle = if bike.speed(&w) < 12.0 { 0.5 } else { 0.0 };
        let c = Controls {
            throttle,
            steer: 0.4,
            ..Controls::default()
        };
        drive(&mut w, &mut bike, c, DT);
        let b = &w.state.rigid_bodies[bike.body];
        lean = upright(&w, &bike).acos();
        assert!(lean < 1.0, "step {i}: it fell, {lean} rad");
        if i > 200 {
            // The lean balances the curve: tan = v ω / g.
            let want = (bike.speed(&w) * b.omega[1].abs() / G).atan();
            near(lean, want, 0.12);
        }
    }
    assert!(lean > 0.2, "{lean}");
    // To the right, its top goes to −x when it looks along z.
    let b = &w.state.rigid_bodies[bike.body];
    assert!(b.omega[1] < 0.0);
}

#[test]
fn a_car_climbs_a_ramp_pushes_boxes_and_crosses_bumps() {
    let mut w = ground();
    let (s, c) = 0.13_f32.sin_cos();
    let ramp = CollisionShape::Box {
        half_extents: [3.0, 0.5, 8.0],
    };
    // Leads up along z.
    w.add_body(RigidBody::kinematic([0.0, 0.0, 16.0], ramp).with_orientation([c, -s, 0.0, 0.0]));
    for z in [3.0, 4.0, 5.0] {
        w.add_box([0.0, 0.0, z], [2.0, 0.06, 0.15], 0.0);
    }
    let crate_ = w.add_box([0.0, 0.3, 6.5], [0.3; 3], 20.0);
    let mut car = Vehicle::car(&mut w, [0.0, 0.8, 0.0]);
    let mut highest = 0.0_f32;
    for _ in 0..360 {
        drive(&mut w, &mut car, gas(0.8), DT);
        let b = &w.state.rigid_bodies[car.body];
        highest = highest.max(b.x[1]);
        assert!(b.x.iter().all(|c| c.is_finite()));
    }
    assert!(highest > 2.0, "it got to {highest} m");
    assert!(w.state.rigid_bodies[crate_].x[2] > 7.0);
}
