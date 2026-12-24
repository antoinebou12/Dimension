//! Serialization tests (feature `serde`).

#![cfg(feature = "serde")]

use physics::{
    CollisionShape, Particle, PhysicsState, PhysicsWorld, RigidBody,
    serialization::{from_bytes, from_json, to_bytes, to_json},
};

#[test]
fn round_trip_json() {
    let state = PhysicsState::with_particles(vec![
        Particle::new([1.0, 2.0, 3.0], 1.0),
        Particle::kinematic([0.0, 0.0, 0.0]),
    ]);
    let json = to_json(&state).expect("serialize");
    let restored: PhysicsState = from_json(&json).expect("deserialize");
    assert_eq!(restored.particles.len(), state.particles.len());
    assert!((restored.particles[0].x[0] - state.particles[0].x[0]).abs() < 1e-6);
}

#[test]
fn round_trip_bytes() {
    let state = PhysicsState::with_particles(vec![Particle::new([0.0, 1.0, 0.0], 0.5)]);
    let bytes = to_bytes(&state).expect("serialize");
    let restored = from_bytes(&bytes).expect("deserialize");
    assert_eq!(restored.num_particles(), 1);
    assert_eq!(restored.particles[0].inv_mass, 0.5);
}

#[test]
fn a_body_from_a_mesh_goes_on_the_same_after_loading() {
    let solid = collision::Polyhedron::cuboid([0.5, 0.3, 0.4]);
    let triangles: Vec<[u32; 3]> = solid
        .faces()
        .flat_map(|f| {
            let c = f.corners.to_vec();
            (1..c.len() - 1).map(move |k| [c[0], c[k], c[k + 1]])
        })
        .collect();
    let mut world = PhysicsWorld::new();
    world.add_ground(0.0);
    let mut body = RigidBody::from_mesh(solid.vertices(), &triangles, 1.0).unwrap();
    body.x = [0.0, 1.0, 0.0];
    body.omega = [1.0, 0.5, 0.0];
    let body = world.add_body(body);
    let mut loaded = PhysicsWorld::new();
    loaded.state = from_json(&to_json(&world.state).unwrap()).unwrap();
    assert!(matches!(
        loaded.state.rigid_bodies[body].shape,
        CollisionShape::Polyhedron(_)
    ));
    for _ in 0..60 {
        world.step(1.0 / 60.0);
        loaded.step(1.0 / 60.0);
    }
    let [a, b] = [&world, &loaded].map(|w| w.state.rigid_bodies[body].x);
    assert_eq!(a, b);
}
