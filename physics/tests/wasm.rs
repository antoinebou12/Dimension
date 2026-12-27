//! The JavaScript bindings, called from Rust. Run with `cargo test -p physics --features wasm`.

use collision::Polyhedron;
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
fn a_cut_jelly_reports_its_pieces() {
    let mut world = PhysicsWorld::new();
    let jelly = world
        .add_soft_box(&[0.0, 1.0, 0.0], &[3, 3, 3], 0.2, 500.0, 1e4, 0.3)
        .unwrap();
    world.set_soft_damping(jelly, 5.0).unwrap();
    assert_eq!(world.soft_cut_faces(jelly).unwrap(), [0; 6 * 2 * 9]);
    let whole = world.soft_volume(jelly).unwrap()[1];
    let pieces = world.cut_soft_body(jelly, &[1.0, 0.3, 0.0], 0.35).unwrap();
    assert_eq!(pieces, [0, 1]);
    let (mut volume, mut next) = (0.0, 0);
    for piece in pieces.into_iter().map(|i| i as usize) {
        let range = world.soft_range(piece).unwrap();
        assert_eq!(range[0], next);
        next += range[1];
        let surface = world.soft_surface(piece).unwrap();
        let cut = world.soft_cut_faces(piece).unwrap();
        assert_eq!(cut.len(), surface.len() / 3);
        assert!(cut.contains(&0) && cut.contains(&1));
        let corners = world.soft_tetrahedra(piece).unwrap();
        assert!(corners.iter().all(|i| (range[0]..next).contains(i)));
        volume += world.soft_volume(piece).unwrap()[1];
    }
    assert_eq!(world.particles().len(), 3 * next as usize);
    // A push of 1 m/s for the whole mass of the second piece.
    let mass = 500.0 * world.soft_volume(1).unwrap()[1];
    world.set_gravity(&[0.0; 3]).unwrap();
    let middle = |world: &PhysicsWorld| {
        let [first, count] = world.soft_range(1).unwrap()[..] else {
            panic!("two numbers");
        };
        let all = world.particles();
        (first..first + count)
            .map(|i| all[3 * i as usize])
            .sum::<f32>()
            / count as f32
    };
    let before = middle(&world);
    world.push_soft_body(1, &[mass, 0.0, 0.0]).unwrap();
    settle(&mut world, 30);
    let way = middle(&world) - before;
    assert!((0.4..0.7).contains(&way), "{way} m in half a second");
    assert!((volume - whole).abs() < 1e-4 * whole);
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

/// Corners and triangles of a box between two points, as JavaScript passes them.
fn block(low: [f32; 3], high: [f32; 3]) -> (Vec<f32>, Vec<u32>) {
    let solid = Polyhedron::cuboid(std::array::from_fn(|k| (high[k] - low[k]) / 2.0));
    let middle: [f32; 3] = std::array::from_fn(|k| (high[k] + low[k]) / 2.0);
    let positions = solid
        .vertices()
        .iter()
        .flat_map(|p| std::array::from_fn::<f32, 3, _>(|k| p[k] + middle[k]))
        .collect();
    let mut indices = Vec::new();
    for face in solid.faces() {
        let c = face.corners;
        for k in 1..c.len() - 1 {
            indices.extend([c[0], c[k], c[k + 1]]);
        }
    }
    (positions, indices)
}

#[test]
fn a_mesh_becomes_a_body_and_then_two_pieces() {
    let mut world = PhysicsWorld::new();
    let (positions, indices) = block([-1.0, 0.0, -0.5], [1.0, 1.0, 0.5]);
    let body = world.add_mesh(&positions, &indices, 100.0).unwrap();
    let at = |world: &PhysicsWorld, body: usize| {
        let t = world.transforms();
        [t[7 * body], t[7 * body + 1], t[7 * body + 2]]
    };
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    assert!(near(at(&world, body), [0.0, 0.5, 0.0]), "center of mass");
    // A box has 12 edges with two ends each.
    assert_eq!(world.solid_edges(body).len(), 12 * 6);

    // The pieces are given relative to the center of mass.
    let (positions, indices) = block([-1.0, -0.5, -0.5], [-0.5, 0.5, 0.5]);
    let small = world.add_piece(body, &positions, &indices, 100.0).unwrap();
    let (positions, indices) = block([-0.5, -0.5, -0.5], [1.0, 0.5, 0.5]);
    world
        .become_piece(body, &positions, &indices, 100.0)
        .unwrap();
    assert_eq!(world.body_count(), 2);
    assert!(near(at(&world, small), [-0.75, 0.5, 0.0]));
    assert!(near(at(&world, body), [0.25, 0.5, 0.0]));

    let ball = world.add_sphere(&[5.0, 0.0, 0.0], 0.5, 1.0).unwrap();
    assert!(world.solid_edges(ball).is_empty());
}

#[test]
fn soft_cells_build_a_letter_that_feels_itself() {
    let mut world = PhysicsWorld::new();
    // An L of three cells.
    let letter = world
        .add_soft_cells(
            &[0.0, 1.0, 0.0],
            &[2, 2, 1],
            &[1, 1, 1, 0],
            0.5,
            500.0,
            1e4,
            0.3,
        )
        .unwrap();
    assert_eq!(world.soft_range(letter).unwrap(), [0, 16]);
    assert_eq!(world.soft_tetrahedra(letter).unwrap().len(), 3 * 6 * 4);
    let first = &world.particles()[..3];
    assert_eq!(first, [-0.5, 0.5, -0.25]);
    world.set_soft_self_collision(letter, true).unwrap();
    settle(&mut world, 10);
}
