//! Soft bodies that fold onto themselves.

use physics::{PhysicsWorld, SoftSolverKind, TetMesh};

const SPACING: f32 = 0.1;

const SOLVERS: [SoftSolverKind; 3] = [
    SoftSolverKind::Vbd,
    SoftSolverKind::Xpbd,
    SoftSolverKind::Neural,
];

/// A soft S that stands on the floor: three levels, joined on the right and then on the left.
fn letter(self_collision: bool, solver: SoftSolverKind) -> PhysicsWorld {
    let (mut points, mesh) = TetMesh::cells([6, 9, 2], SPACING, |[x, y, _]| match y {
        0 | 4 | 8 => true,
        1..=3 => x == 5,
        _ => x == 0,
    });
    for p in &mut points {
        p[1] += 0.05;
    }
    let mut world = PhysicsWorld::new();
    world.state.config.soft_solver = solver;
    world.add_ground(0.0);
    let body = world.add_soft_mesh(&points, mesh, 0.36 * SPACING, 1000.0, 1.5e4, 0.3);
    world.state.soft_bodies[body].self_collision = self_collision;
    world.state.soft_bodies[body].damping = 5.0;
    world
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn volume(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> f32 {
    let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
    u[0] * (v[1] * w[2] - v[2] * w[1])
        + u[1] * (v[2] * w[0] - v[0] * w[2])
        + u[2] * (v[0] * w[1] - v[1] * w[0])
}

/// How many vertices of the body are deep inside of its own tetrahedra.
fn vertices_inside(world: &PhysicsWorld) -> usize {
    let body = &world.state.soft_bodies[0];
    let at = |v: usize| world.state.particles[body.global_index(v)].x;
    let inside = |v: &usize| {
        let p = at(*v);
        body.mesh.tets.iter().any(|tet| {
            let [a, b, c, d] = tet.map(at);
            let whole = volume(a, b, c, d);
            let parts = [
                volume(p, b, c, d),
                volume(a, p, c, d),
                volume(a, b, p, d),
                volume(a, b, c, p),
            ];
            !tet.contains(v) && parts.iter().all(|part| part / whole > 0.05)
        })
    };
    (0..body.num_vertices).filter(inside).count()
}

#[test]
fn a_soft_letter_folds_onto_itself_and_not_through_itself() {
    for solver in SOLVERS {
        let most = |self_collision| {
            let mut world = letter(self_collision, solver);
            let mut most = 0;
            for step in 0..180 {
                world.step(1.0 / 60.0);
                if step % 10 == 9 {
                    most = most.max(vertices_inside(&world));
                }
            }
            let particles = &world.state.particles;
            assert!(particles.iter().all(|p| p.x.iter().all(|c| c.abs() < 3.0)));
            most
        };
        let (with, without) = (most(true), most(false));
        assert!(
            without > 10,
            "{solver:?}: the letter does not fold, {without}"
        );
        assert!(with * 10 < without, "{solver:?}: {with} of {without}");
    }
}

#[test]
fn a_block_never_feels_itself() {
    // It is pressed together, so many vertices come close to other sides of the block.
    let run = |self_collision| {
        let mut world = PhysicsWorld::new();
        world.add_ground(0.0);
        let block = world.add_soft_box([0.0, 0.2, 0.0], [4, 2, 4], 0.1, 1000.0, 1e4, 0.3);
        world.state.soft_bodies[block].self_collision = self_collision;
        world.add_box([0.0, 0.5, 0.0], [0.25, 0.1, 0.25], 20.0);
        (0..90).for_each(|_| world.step(1.0 / 60.0));
        // The load presses the block together, but does not fall off.
        let height = world.state.rigid_bodies[1].x[1];
        assert!((0.30..0.37).contains(&height), "{height}");
        world
            .state
            .particles
            .iter()
            .map(|p| p.x)
            .collect::<Vec<_>>()
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn a_fold_keeps_the_momentum() {
    let mut world = letter(true, SoftSolverKind::Vbd);
    world.state.config.gravity = [0.0; 3];
    world.state.soft_bodies[0].damping = 0.0;
    // The ends of the S fly towards its middle.
    for p in &mut world.state.particles {
        p.v[1] = -6.0 * (p.x[1] - 0.5);
    }
    let momentum = |world: &PhysicsWorld| {
        let mut sum = [0.0; 3];
        for p in &world.state.particles {
            for (sum, v) in sum.iter_mut().zip(p.v) {
                *sum += v / p.inv_mass;
            }
        }
        sum
    };
    let start = momentum(&world);
    let mass: f32 = world.state.particles.iter().map(|p| 1.0 / p.inv_mass).sum();
    for _ in 0..30 {
        world.step(1.0 / 60.0);
    }
    for (now, before) in momentum(&world).into_iter().zip(start) {
        assert!((now - before).abs() < 0.02 * mass, "{now} {before} {mass}");
    }
}

#[test]
fn the_rest_shape_comes_back_from_the_edges() {
    let (points, mesh) = TetMesh::cells([5, 4, 3], 0.25, |[x, y, z]| (x + y + z) % 5 != 1);
    let found = mesh.rest_positions(points.len());
    assert_eq!(found.len(), points.len());
    for part in 0.. {
        let of_part = |i: &usize| found[*i].1 == part;
        let Some(first) = (0..points.len()).find(of_part) else {
            assert!(part > 0);
            break;
        };
        for i in (0..points.len()).filter(of_part) {
            let expected = sub(points[i], points[first]);
            for (a, b) in found[i].0.into_iter().zip(expected) {
                assert!((a - b).abs() < 1e-5, "{:?} {expected:?}", found[i]);
            }
        }
    }
}

#[test]
fn a_full_grid_of_cells_is_a_cube() {
    let (points, mesh) = TetMesh::cube(3, 2, 4, 0.5);
    let (same, cells) = TetMesh::cells([3, 2, 4], 0.5, |_| true);
    assert_eq!((points, mesh), (same, cells));
    // One cell in the corner has its own eight vertices only.
    let (points, mesh) = TetMesh::cells([3, 2, 4], 0.5, |cell| cell == [2, 1, 3]);
    assert_eq!((points.len(), mesh.num_tets()), (8, 6));
    assert_eq!(points[0], [1.0, 0.5, 1.5]);
}

#[test]
fn the_pieces_of_a_cut_still_feel_themselves() {
    let mut world = letter(true, SoftSolverKind::Vbd);
    let pieces = world.cut_soft_body(0, [0.0, 1.0, 0.0], 0.5).unwrap();
    assert!(pieces.len() > 1);
    let bodies = &world.state.soft_bodies;
    assert!(bodies.iter().all(|body| body.self_collision));
}
