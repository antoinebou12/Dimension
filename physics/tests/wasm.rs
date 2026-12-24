//! The JavaScript bindings, called from Rust. Run with `cargo test -p physics --features wasm`.

use physics::wasm::PhysicsWorld;

const DT: f32 = 1.0 / 60.0;

fn settle(world: &mut PhysicsWorld, steps: usize) {
    for _ in 0..steps {
        world.step(DT).unwrap();
    }
}

#[test]
fn arrays_have_the_documented_layout() {
    let mut world = PhysicsWorld::new();
    world.add_ground(0.0);
    let ball = world.add_sphere(&[0.0, 0.5, 0.0], 0.5, 1.0).unwrap();
    let pill = world.add_capsule(&[3.0, 1.0, 0.0], 0.3, 0.4, 1.0).unwrap();
    let crate_ = world
        .add_box(&[-3.0, 0.2, 0.0], &[0.1, 0.2, 0.3], 2.0)
        .unwrap();
    assert_eq!((ball, pill, crate_, world.body_count()), (1, 2, 3, 4));

    settle(&mut world, 1);
    let transforms = world.transforms();
    assert_eq!(transforms.len(), 4 * 7);
    assert!((transforms[7 * ball + 1] - 0.5).abs() < 0.01);
    assert!(
        (transforms[7 * ball + 3] - 1.0).abs() < 1e-3,
        "w comes first"
    );
    assert_eq!(
        world.shapes()[4..],
        [1.0, 0.5, 0.0, 0.0, 2.0, 0.3, 0.4, 0.0, 3.0, 0.1, 0.2, 0.3]
    );
    assert_eq!(world.velocities().len(), 4 * 6);
    assert_eq!(world.sleeping().len(), 4);

    let contacts = world.contacts();
    assert_eq!(contacts.len() % 7, 0);
    assert!(
        contacts
            .as_chunks::<7>()
            .0
            .iter()
            .all(|c| c[4].abs() > 0.99),
        "all normals are vertical"
    );
}

#[test]
fn every_solver_can_be_selected_by_name() {
    for solver in ["soft-step", "xpbd", "avbd"] {
        let mut world = PhysicsWorld::new();
        world.set_solver(solver).unwrap();
        assert_eq!(world.solver(), solver);
        world.add_ground(0.0);
        for i in 0..4 {
            world
                .add_box(&[0.0, 0.5 + i as f32, 0.0], &[0.5; 3], 1.0)
                .unwrap();
        }
        settle(&mut world, 180);
        let top = world.transforms()[7 * 4 + 1];
        assert!((top - 3.5).abs() < 0.05, "{solver}: {top}");
    }
    for solver in ["vbd", "xpbd", "neural"] {
        let mut world = PhysicsWorld::new();
        world.set_soft_solver(solver).unwrap();
        assert_eq!(world.soft_solver(), solver);
    }
}

#[test]
fn soft_bodies_and_fluids_report_their_particles() {
    let mut world = PhysicsWorld::new();
    let jelly = world
        .add_soft_box(&[0.0, 1.0, 0.0], &[2, 2, 2], 0.2, 500.0, 1e4, 0.3)
        .unwrap();
    let water = world
        .add_fluid_box(&[3.0, 1.0, 0.0], &[3, 4, 5], 0.1, 1000.0)
        .unwrap();
    assert_eq!(world.soft_range(jelly).unwrap(), [0, 27]);
    assert_eq!(world.fluid_range(water).unwrap(), [27, 60]);
    assert_eq!(world.fluid_densities(water).unwrap().len(), 60);
    let particles = world.particles();
    assert_eq!(particles.len(), 3 * 87);

    // Every surface triangle looks away from the middle of the block.
    let surface = world.soft_surface(jelly).unwrap();
    assert_eq!(surface.len(), 3 * 6 * 2 * 4);
    let at = |i: u32| std::array::from_fn::<f32, 3, _>(|k| particles[3 * i as usize + k]);
    for t in surface.as_chunks::<3>().0 {
        let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
        let u: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f32; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let out = n[0] * a[0] + n[1] * (a[1] - 1.0) + n[2] * a[2];
        assert!(out > 0.0);
    }
}

#[test]
fn a_dragged_body_follows_the_pointer() {
    let mut world = PhysicsWorld::new();
    world.add_ground(0.0);
    let crate_ = world.add_box(&[0.0, 0.5, 0.0], &[0.5; 3], 5.0).unwrap();
    let grabbed = world.to_local(crate_, &[0.5, 0.5, 0.0]).unwrap();
    for _ in 0..240 {
        world
            .drag(crate_, &grabbed, &[1.5, 2.0, 0.0], 10.0)
            .unwrap();
        world.step(DT).unwrap();
    }
    let t = world.transforms();
    let x = &t[7 * crate_..7 * crate_ + 3];
    let distance = ((x[0] - 1.5).powi(2) + (x[1] - 2.0).powi(2)).sqrt();
    assert!(distance < 1.0, "center {x:?} should hang near the pointer");
}

#[test]
fn rays_find_the_first_body() {
    let mut world = PhysicsWorld::new();
    world.add_sphere(&[0.0, 0.0, -5.0], 1.0, 1.0).unwrap();
    world.add_sphere(&[0.0, 0.0, -9.0], 1.0, 1.0).unwrap();
    let hit = world.raycast(&[0.0; 3], &[0.0, 0.0, -1.0]).unwrap();
    assert_eq!(hit[0], 0.0);
    assert!((hit[1] - 4.0).abs() < 1e-4);
    assert!(
        world
            .raycast(&[0.0; 3], &[0.0, 1.0, 0.0])
            .unwrap()
            .is_empty()
    );
}
