//! Cutting soft bodies: nothing may be lost, the pieces must be whole, and they must stay calm.

use physics::{
    Particle, PhysicsWorld, PinConstraint, SoftBody, SoftCutError, SoftSolverKind, TetMesh,
    TetPiece,
};
use std::collections::HashMap;

const SOLVERS: [SoftSolverKind; 3] = [
    SoftSolverKind::Vbd,
    SoftSolverKind::Xpbd,
    SoftSolverKind::Neural,
];

/// Planes in all directions, some of them exactly through vertices.
fn planes() -> Vec<([f32; 3], f32)> {
    let mut planes = vec![
        ([1.0, 0.0, 0.0], 0.0),
        ([0.0, 1.0, 0.0], 0.25),
        ([1.0, 1.0, 0.0], 0.0),
        ([1.0, 1.0, 1.0], 0.0),
        ([1.0, 1.0, 1.0], 0.25),
    ];
    for i in 0..60 {
        let t = 2.4 * i as f32;
        let normal = [t.cos(), 0.9 * (1.7 * t).sin(), t.sin()];
        planes.push((normal, 0.45 * (3.1 * t).sin()));
    }
    for (n, _) in &mut planes {
        let size = dot(*n, *n).sqrt();
        *n = n.map(|c| c / size);
    }
    planes
}

/// Vertices of a block around the origin that is turned, bent and squeezed.
fn bent_block() -> (Vec<[f32; 3]>, TetMesh) {
    let (mut points, mesh) = TetMesh::cube(4, 4, 4, 0.25);
    for p in &mut points {
        let [x, y, z] = p.map(|c| c - 0.5);
        let (sin, cos) = (0.8 * y).sin_cos();
        *p = [cos * x - sin * z, 0.9 * y + 0.1 * x * x, sin * x + cos * z];
    }
    (points, mesh)
}

fn points_of(piece: &TetPiece, old: &[[f32; 3]]) -> Vec<[f32; 3]> {
    piece.vertices.iter().map(|v| v.mix(|i| old[i])).collect()
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Every edge of the surface must be used equally often in both directions.
fn assert_closed(mesh: &TetMesh) {
    let mut edges: HashMap<[usize; 2], i32> = HashMap::new();
    for [a, b, c] in mesh.surface() {
        for [i, j] in [[a, b], [b, c], [c, a]] {
            *edges.entry([i.min(j), i.max(j)]).or_default() += if i < j { 1 } else { -1 };
        }
    }
    assert!(edges.values().all(|n| *n == 0), "the surface has a hole");
}

#[test]
fn a_cut_loses_no_volume_and_leaves_no_crack() {
    let (points, mesh) = bent_block();
    let rest: f32 = mesh.rest_volumes.iter().sum();
    let now = mesh.volume(&points);
    let mut cuts = 0;
    for (normal, offset) in planes() {
        let pieces = mesh.split_by_plane(&points, normal, offset, 0.0);
        cuts += usize::from(pieces.len() > 1);
        let mut volumes = [0.0; 2];
        for piece in &pieces {
            assert_closed(&piece.mesh);
            volumes[0] += piece.mesh.rest_volumes.iter().sum::<f32>();
            let points = points_of(piece, &points);
            volumes[1] += piece.mesh.volume(&points);
            for (tet, inverse) in piece.mesh.tets.iter().zip(&piece.mesh.dm_inv) {
                let one = TetMesh {
                    tets: vec![*tet],
                    dm_inv: vec![*inverse],
                    rest_volumes: vec![0.0],
                };
                assert!(one.volume(&points) > 0.0, "a tetrahedron is inside out");
            }
        }
        assert!((volumes[0] / rest - 1.0).abs() < 1e-4, "{volumes:?}");
        assert!((volumes[1] / now - 1.0).abs() < 1e-4, "{volumes:?}");
    }
    assert!(cuts > 55, "only {cuts} planes hit the block");
}

#[test]
fn the_pieces_lie_on_their_side_of_the_plane() {
    let (points, mesh) = bent_block();
    for (normal, offset) in planes() {
        for piece in mesh.split_by_plane(&points, normal, offset, 0.0) {
            let side = if piece.front { 1.0 } else { -1.0 };
            for (p, vertex) in points_of(&piece, &points).iter().zip(&piece.vertices) {
                let height = side * (dot(normal, *p) - offset);
                // The cut may run through a corner that is up to a fifth of an edge away.
                let limit = if vertex.on_cut { -0.12 } else { 0.0 };
                assert!(height >= limit, "{height} for {normal:?}, {offset}");
            }
        }
    }
}

#[test]
fn no_piece_gets_much_thinner_than_the_mesh() {
    let (points, mesh) = bent_block();
    let least = mesh.rest_volumes.iter().copied().fold(f32::MAX, f32::min);
    for (normal, offset) in planes() {
        for piece in mesh.split_by_plane(&points, normal, offset, 0.0) {
            for volume in piece.mesh.rest_volumes {
                assert!(volume > 0.2_f32.powi(3) * least, "{volume} of {least}");
            }
        }
    }
}

/// A block that spins and falls.
fn moving_block() -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0, 2.0, 0.0], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
    for p in &mut world.state.particles {
        p.v = [2.0 - p.x[2], -1.0, p.x[0]];
    }
    world
}

fn mass(world: &PhysicsWorld) -> f32 {
    let particles = world.state.particles.iter();
    particles.map(|p| 1.0 / p.inv_mass).sum()
}

#[test]
fn a_cut_keeps_mass_and_momentum() {
    let whole = moving_block();
    for (normal, offset) in planes() {
        let mut world = moving_block();
        world
            .cut_soft_body(0, normal, offset + 2.0 * normal[1])
            .unwrap();
        assert!((mass(&world) / mass(&whole) - 1.0).abs() < 1e-4);
        let (a, b) = (world.state.linear_momentum(), whole.state.linear_momentum());
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-3 * mass(&whole), "{a:?}, {b:?}");
        }
        let energy = world.state.kinetic_energy() / whole.state.kinetic_energy();
        assert!((energy - 1.0).abs() < 0.02, "{energy}");
    }
}

#[test]
fn a_resting_piece_does_not_jump() {
    for solver in SOLVERS {
        let mut world = PhysicsWorld::new();
        world.state.config.gravity = [0.0; 3];
        world.state.config.soft_solver = solver;
        world.add_soft_box([0.0; 3], [5, 5, 5], 0.2, 800.0, 3e4, 0.35);
        world.cut_soft_body(0, [0.3, 1.0, 0.1], 0.03).unwrap();
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        // The sides move apart until their vertices no longer overlap, and that is all.
        let speed = (2.0 * world.state.kinetic_energy() / mass(&world)).sqrt();
        assert!(speed < 0.15, "{solver:?}: {speed} m/s");
    }
}

#[test]
fn pieces_fall_and_come_to_rest_with_vbd() {
    pieces_fall_and_come_to_rest(SoftSolverKind::Vbd);
}

#[test]
fn pieces_fall_and_come_to_rest_with_xpbd() {
    pieces_fall_and_come_to_rest(SoftSolverKind::Xpbd);
}

#[test]
fn pieces_fall_and_come_to_rest_with_nedo() {
    pieces_fall_and_come_to_rest(SoftSolverKind::Neural);
}

fn pieces_fall_and_come_to_rest(solver: SoftSolverKind) {
    let mut world = PhysicsWorld::new();
    world.state.config.soft_solver = solver;
    world.add_ground(0.0);
    world.add_soft_box([0.0, 0.7, 0.0], [5, 5, 5], 0.2, 800.0, 6e4, 0.35);
    world.state.soft_bodies[0].damping = 10.0;
    let mut pieces = 1;
    for (i, (normal, offset)) in planes().into_iter().skip(5).take(6).enumerate() {
        for index in 0..pieces {
            let middle = 0.3 * offset + 0.7 * normal[1];
            world.cut_soft_body(index, normal, middle).unwrap();
        }
        pieces = world.state.soft_bodies.len();
        for step in 0..20 {
            world.step(1.0 / 60.0);
            // Vertices weigh a few grams and may flick, but no whole piece may jump.
            let fastest = fastest_body(&world);
            assert!(fastest < 6.0, "{solver:?}, cut {i}, {step}: {fastest} m/s");
        }
    }
    assert!(pieces > 10, "{pieces}");
    // In a few of 100 starts, a piece slips off the pile after 4 s. That is fine if it then lies still.
    let mut calm = 0;
    for step in 0..480 {
        world.step(1.0 / 60.0);
        let speed = (2.0 * world.state.kinetic_energy() / mass(&world)).sqrt();
        calm = if speed < 0.2 { calm + 1 } else { 0 };
        if step >= 240 && calm >= 60 {
            break;
        }
    }
    assert!(calm >= 60, "{solver:?} did not lie still for a second");
    let lowest = world.state.particles.iter().map(|p| p.x[1]);
    assert!(lowest.fold(f32::MAX, f32::min) > -0.02);
    let points: Vec<[f32; 3]> = world.state.particles.iter().map(|p| p.x).collect();
    // Small pieces that carry large ones get squeezed. XPBD spreads a load slowly, so it
    // gives in more than the others.
    let least = if solver == SoftSolverKind::Xpbd {
        0.6
    } else {
        0.8
    };
    let (mut volume, mut rest_volume) = (0.0, 0.0);
    for body in &world.state.soft_bodies {
        let own = &points[body.particle_offset..body.particle_offset + body.num_vertices];
        let rest: f32 = body.mesh.rest_volumes.iter().sum();
        let now = body.mesh.volume(own);
        let share = now / rest;
        assert!(
            (least..1.1).contains(&share),
            "{solver:?}: a piece at {share}"
        );
        volume += now;
        rest_volume += rest;
    }
    let share = volume / rest_volume;
    assert!((0.92..1.01).contains(&share), "{solver:?}: all at {share}");
}

fn fastest_body(world: &PhysicsWorld) -> f32 {
    let speeds = world.state.soft_bodies.iter().map(|body| {
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let (mut momentum, mut mass) = ([0.0; 3], 0.0);
        for p in &world.state.particles[range] {
            mass += 1.0 / p.inv_mass;
            momentum = std::array::from_fn(|k| momentum[k] + p.v[k] / p.inv_mass);
        }
        dot(momentum, momentum).sqrt() / mass
    });
    // `max` would skip NaN.
    speeds.fold(0.0, |a, b| if b > a || b.is_nan() { b } else { a })
}

#[test]
fn crumbs_stay_attached() {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
    // This plane only takes off a corner that is smaller than the vertices that collide.
    assert_eq!(world.cut_soft_body(0, [1.0; 3], 1.35), Ok(vec![0]));
    assert_eq!(world.cut_soft_body(0, [1.0; 3], 0.9), Ok(vec![0, 1]));
}

#[test]
fn damping_calms_a_body_but_not_its_flight() {
    let run = |damping: f32| {
        let mut world = moving_block();
        world.state.config.gravity = [0.0; 3];
        world.state.soft_bodies[0].damping = damping;
        // Squeezed, so it starts to swing.
        for p in &mut world.state.particles {
            p.x[1] = 2.0 + 0.8 * (p.x[1] - 2.0);
        }
        let before = world.state.linear_momentum();
        for _ in 0..60 {
            world.step(1.0 / 60.0);
        }
        let after = world.state.linear_momentum();
        for k in 0..3 {
            assert!((after[k] - before[k]).abs() < 1e-2 * mass(&world));
        }
        world.state.kinetic_energy()
    };
    assert!(run(20.0) < run(0.0));
}

#[test]
fn fixed_vertices_stay_fixed() {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0; 3], [6, 2, 2], 0.2, 1000.0, 1e5, 0.35);
    for p in &mut world.state.particles {
        if p.x[0] < -0.59 {
            p.inv_mass = 0.0;
        }
    }
    let pieces = world.cut_soft_body(0, [0.1, 1.0, 0.0], 0.03).unwrap();
    assert_eq!(pieces.len(), 2);
    for _ in 0..60 {
        world.step(1.0 / 60.0);
    }
    for body in &world.state.soft_bodies {
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let own = world.state.particles[range].iter();
        let held: Vec<_> = own.filter(|p| p.is_kinematic()).collect();
        assert!(held.len() >= 6, "{}", held.len());
        assert!(held.iter().all(|p| (p.x[0] + 0.6).abs() < 1e-6));
    }
}

#[test]
fn everything_behind_the_body_keeps_its_particles() {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0; 3], [3, 3, 3], 0.2, 1000.0, 1e4, 0.35);
    let other = world.add_soft_box([5.0, 0.0, 0.0], [2, 2, 2], 0.2, 1000.0, 1e4, 0.35);
    let water = world.add_fluid_box([0.0, 0.0, 9.0], [4, 4, 4], 0.1, 1000.0);
    let place =
        |world: &PhysicsWorld, body: &SoftBody| world.state.particles[body.particle_offset].x;
    let before = place(&world, &world.state.soft_bodies[other]);
    let pieces = world.cut_soft_body(0, [0.0, 1.0, 0.0], 0.05).unwrap();
    assert_eq!(pieces, [0, 2]);
    assert_eq!(place(&world, &world.state.soft_bodies[other]), before);
    let drops = world.state.fluids[water].range();
    assert_eq!(drops.end, world.state.particles.len());
    assert!(world.state.particles[drops].iter().all(|p| p.x[2] > 8.0));
    world.step(1.0 / 60.0);
}

#[test]
fn a_plane_that_misses_changes_nothing() {
    let mut world = moving_block();
    let before = world.state.particles.clone();
    assert_eq!(world.cut_soft_body(0, [0.0, 1.0, 0.0], 9.0), Ok(vec![0]));
    assert_eq!(world.state.particles, before);
}

#[test]
fn bad_requests_are_errors() {
    let mut world = moving_block();
    let up = [0.0, 1.0, 0.0];
    assert_eq!(
        world.cut_soft_body(1, up, 2.0),
        Err(SoftCutError::NoSuchBody)
    );
    for (normal, offset) in [([0.0; 3], 0.0), ([f32::NAN; 3], 0.0), (up, f32::INFINITY)] {
        let result = world.cut_soft_body(0, normal, offset);
        assert_eq!(result, Err(SoftCutError::BadPlane));
    }
    let pin = PinConstraint::new(3, [0.0; 3]);
    world.integrator.add_particle_constraint(Box::new(pin));
    let before = world.state.particles.clone();
    let result = world.cut_soft_body(0, up, 2.0);
    assert_eq!(result, Err(SoftCutError::Constrained));
    assert_eq!(world.state.particles, before);
}

#[test]
fn cut_faces_are_the_ones_inside() {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
    assert!(world.state.soft_bodies[0].cut_faces.is_empty());
    for (normal, offset) in planes().into_iter().take(12) {
        for index in 0..world.state.soft_bodies.len() {
            world.cut_soft_body(index, normal, offset).unwrap();
        }
    }
    assert!(world.state.soft_bodies.len() > 20);
    let (mut outside, mut inside) = (0.0, 0.0);
    for body in &world.state.soft_bodies {
        for mut face in body.mesh.surface() {
            face.sort_unstable();
            let [a, b, c] = face.map(|i| world.state.particles[body.global_index(i)].x);
            // The block reaches from -0.5 to 0.5, and nothing has moved.
            let on_side = |k: usize, at: f32| [a, b, c].iter().all(|p| (p[k] - at).abs() < 1e-5);
            let old = (0..3).any(|k| on_side(k, 0.5) || on_side(k, -0.5));
            assert_eq!(body.cut_faces.contains(&face), !old, "{a:?} {b:?} {c:?}");
            let [u, v] = [b, c].map(|p| [0, 1, 2].map(|k| p[k] - a[k]));
            let across = dot(u, u) * dot(v, v) - dot(u, v).powi(2);
            *(if old { &mut outside } else { &mut inside }) += 0.5 * across.max(0.0).sqrt();
        }
    }
    assert!((outside - 6.0).abs() < 1e-3, "{outside}");
    assert!(inside > 6.0, "{inside}");
}

#[test]
fn a_cut_through_a_held_sheet_does_not_tear_it_apart() {
    let (cells, side, thick) = (8, 0.14, 0.01);
    let (cube, mesh) = TetMesh::cube(cells, 1, cells, side);
    let flat: Vec<[f32; 3]> = cube
        .iter()
        .map(|p| [p[0], p[1] * thick / side, p[2]])
        .collect();
    let mesh = TetMesh::from_vertices_and_tets(&flat, mesh.tets);
    let mut world = PhysicsWorld::new();
    let sheet = world.add_soft_mesh(&flat, mesh, 0.5 * thick, 400.0, 6e4, 0.35);
    for p in world.state.particles.iter_mut().filter(|p| p.x[2] < 0.01) {
        *p = Particle::kinematic(p.x).with_radius(p.radius);
    }
    let pieces = world
        .cut_soft_body(sheet, [1.0, 0.0, 0.0], 3.5 * side)
        .unwrap();
    assert_eq!(pieces.len(), 2);
    for _ in 0..120 {
        world.step(1.0 / 60.0);
    }
    let long = side * cells as f32;
    let inside = |x: f32| (-0.5 * long..1.5 * long).contains(&x);
    assert!(
        world.state.particles.iter().all(|p| inside(p.x[0])),
        "a piece flew away"
    );
}
