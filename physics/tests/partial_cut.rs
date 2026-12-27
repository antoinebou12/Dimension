//! Cuts that end inside of a soft body: nothing may be lost, the slit must close at its end, and
//! its two sides must not pass through each other.

use physics::{Blade, PhysicsWorld, SoftCutError, SoftSolverKind, TetMesh, TetPiece};
use std::collections::{HashMap, HashSet};

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A block around the origin with edges of length 1.
fn block() -> (Vec<V3>, TetMesh) {
    let (mut points, mesh) = TetMesh::cube(4, 4, 4, 0.25);
    points.iter_mut().flatten().for_each(|c| *c -= 0.5);
    (points, mesh)
}

fn unit(v: V3) -> V3 {
    let size = dot(v, v).sqrt();
    v.map(|c| c / size)
}

/// Blades in all directions that end somewhere in the middle, some with two or three ends.
fn blades() -> Vec<Blade> {
    let mut blades = vec![
        Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0, -1.0, 0.0], 0.0),
        Blade::new([1.0, 0.0, 0.0], 0.25).until([0.0, 0.0, 1.0], 0.1),
    ];
    for i in 0..40 {
        let t = 2.4 * i as f32;
        let normal = unit([t.cos(), 0.9 * (1.7 * t).sin(), t.sin()]);
        let down = unit(cross(normal, [0.3, (0.6 * t).cos(), 0.5]));
        let along = cross(normal, down);
        let mut blade = Blade::new(normal, 0.2 * (3.1 * t).sin()).until(down, 0.15 * t.cos());
        if i % 3 > 0 {
            blade = blade.until(along, 0.3);
        }
        if i % 3 > 1 {
            blade = blade.until(along.map(|c| -c), 0.2);
        }
        blades.push(blade);
    }
    blades
}

fn points_of(piece: &TetPiece, old: &[V3]) -> Vec<V3> {
    piece.vertices.iter().map(|v| v.mix(|i| old[i])).collect()
}

fn area(points: &[V3], faces: &[[usize; 3]]) -> f32 {
    let area = |[a, b, c]: &[usize; 3]| {
        let up = cross(sub(points[*b], points[*a]), sub(points[*c], points[*a]));
        0.5 * dot(up, up).sqrt()
    };
    faces.iter().map(area).sum()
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
fn a_partial_cut_keeps_the_body_whole() {
    let (points, mesh) = block();
    for blade in blades() {
        let pieces = mesh.split_by_blade(&points, &blade, 0.0);
        assert_eq!(pieces.len(), 1, "{blade:?}");
        let piece = &pieces[0];
        assert_closed(&piece.mesh);
        let now = points_of(piece, &points);
        let rest: f32 = piece.mesh.rest_volumes.iter().sum();
        assert!((rest - 1.0).abs() < 1e-4, "{rest}");
        assert!((piece.mesh.volume(&now) - 1.0).abs() < 1e-4);

        // The block is not deformed, so its rest pose must be the one it is in.
        let again = TetMesh::from_vertices_and_tets(&now, piece.mesh.tets.clone());
        for (a, b) in piece.mesh.rest_volumes.iter().zip(&again.rest_volumes) {
            assert!(*a > 0.0 && (a - b).abs() < 1e-6, "{a} {b}");
        }
        for (a, b) in piece.mesh.dm_inv.iter().zip(&again.dm_inv) {
            let size = b.iter().fold(0.0, |m: f32, c| m.max(c.abs()));
            let error = a.iter().zip(b).map(|(a, b)| (a - b).abs());
            assert!(error.fold(0.0, f32::max) < 1e-3 * size, "{a:?} {b:?}");
        }
    }
}

#[test]
fn both_sides_of_the_wound_cover_the_blade() {
    let (points, mesh) = block();
    // The rectangle under the blade: from the top down to the middle, and through the depth.
    let blade = Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0, -1.0, 0.0], 0.0);
    let pieces = mesh.split_by_blade(&points, &blade, 0.0);
    let [wound] = &pieces[0].wounds[..] else {
        panic!("one cut makes one wound");
    };
    let now = points_of(&pieces[0], &points);
    for side in &wound.sides {
        assert!((area(&now, side) - 0.5).abs() < 1e-5);
    }

    for blade in blades() {
        let pieces = mesh.split_by_blade(&points, &blade, 0.0);
        let now = points_of(&pieces[0], &points);
        let [ahead, behind] = &pieces[0].wounds[0].sides;
        assert!((area(&now, ahead) - area(&now, behind)).abs() < 1e-5);
        for &v in ahead.iter().chain(behind).flatten() {
            assert!(pieces[0].vertices[v].on_cut);
            // Close corners count as lying on the cut, up to a fifth of the longest edge.
            let limit = 0.2 * 0.25 * 3.0_f32.sqrt() + 1e-5;
            assert!((dot(blade.normal, now[v]) - blade.offset).abs() < limit);
            for &(direction, reach) in &blade.ends {
                assert!(dot(direction, now[v]) - reach < limit);
            }
        }
    }
}

#[test]
fn the_slit_closes_exactly_where_the_blade_ends() {
    let (points, mesh) = block();
    let blade = Blade::new([1.0, 0.0, 0.0], 0.05).until([0.0, -1.0, 0.0], 0.07);
    let piece = &mesh.split_by_blade(&points, &blade, 0.0)[0];
    let now = points_of(piece, &points);
    let [ahead, behind] = piece.wounds[0]
        .sides
        .each_ref()
        .map(|side| side.iter().flatten().copied().collect::<HashSet<_>>());
    let shared: Vec<usize> = ahead.intersection(&behind).copied().collect();
    assert!(shared.len() >= 5, "{shared:?}");
    for &v in &shared {
        assert!((now[v][1] + 0.07).abs() < 1e-5, "{:?}", now[v]);
    }
    for v in ahead.difference(&behind) {
        assert!(now[*v][1] > -0.07 + 1e-4);
        let twins = behind.iter().filter(|w| now[**w] == now[*v]);
        assert_eq!(twins.count(), 1, "each vertex above the end has one copy");
    }
}

#[test]
fn only_tetrahedra_near_the_blade_change() {
    let (points, mesh) = block();
    let blade = Blade::new([1.0, 0.0, 0.0], 0.05).until([0.0, -1.0, 0.0], -0.3);
    let piece = &mesh.split_by_blade(&points, &blade, 0.0)[0];
    // One layer of 1 x 1 x 4 cells with 6 tetrahedra each lies under the blade.
    let place = |tet: &[usize; 4], points: &[V3]| {
        let mut corners = tet.map(|v| points[v].map(f32::to_bits));
        corners.sort_unstable();
        corners
    };
    let old: HashSet<_> = mesh.tets.iter().map(|t| place(t, &points)).collect();
    let now = points_of(piece, &points);
    let kept = piece
        .mesh
        .tets
        .iter()
        .filter(|t| old.contains(&place(t, &now)));
    assert!(kept.count() >= mesh.tets.len() - 3 * 4 * 6);
}

#[test]
fn a_blade_without_an_end_cuts_like_a_plane() {
    let (points, mesh) = block();
    for blade in blades() {
        let blade = Blade::new(blade.normal, blade.offset);
        let pieces = mesh.split_by_blade(&points, &blade, 0.0);
        let expected = mesh.split_by_plane(&points, blade.normal, blade.offset, 0.0);
        assert_eq!(pieces.len(), expected.len());
        for (a, b) in pieces.iter().zip(&expected) {
            assert!(a.wounds.is_empty());
            assert_eq!(a.front, b.front);
            assert_closed(&a.mesh);
            let volume = |p: &TetPiece| p.mesh.rest_volumes.iter().sum::<f32>();
            assert!((volume(a) - volume(b)).abs() < 1e-4);
        }
    }
}

#[test]
fn a_blade_that_misses_cuts_nothing() {
    let (points, mesh) = block();
    let missing = [
        Blade::new([1.0, 0.0, 0.0], 0.9),
        // Its plane goes through the block, but it ends above it.
        Blade::new([1.0, 0.0, 0.0], 0.1).until([0.0, -1.0, 0.0], -0.6),
        // It only scratches the surface, less than a fifth of an edge deep.
        Blade::new([1.0, 0.0, 0.0], 0.1).until([0.0, -1.0, 0.0], -0.49),
    ];
    for blade in missing {
        assert!(mesh.split_by_blade(&points, &blade, 0.0).is_empty());
    }

    let mut world = PhysicsWorld::new();
    let body = world.add_soft_box([0.0; 3], [2, 2, 2], 0.25, 800.0, 3e4, 0.35);
    let before = world.state.soft_bodies[body].clone();
    let blade = Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0, -1.0, 0.0], -0.6);
    assert_eq!(world.cut_soft_body_with(body, &blade), Ok(vec![body]));
    assert_eq!(world.state.soft_bodies[body], before);
    let blind = Blade::new([1.0, 0.0, 0.0], 0.0).until([0.0; 3], 1.0);
    let error = world.cut_soft_body_with(body, &blind);
    assert_eq!(error, Err(SoftCutError::BadPlane));
}

/// A block on the ground.
fn resting_block(solver: SoftSolverKind) -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    world.state.config.soft_solver = solver;
    world.add_ground(0.0);
    let radius = 0.25 * 0.4;
    world.add_soft_box([0.0, 0.5 + radius, 0.0], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
    world.state.soft_bodies[0].damping = 4.0;
    world
}

fn saw(depth: f32) -> Blade {
    Blade::new([1.0, 0.0, 0.0], 0.03).until([0.0, -1.0, 0.0], depth - 1.1)
}

fn step(world: &mut PhysicsWorld, seconds: f32) {
    let dt = 1.0 / 60.0;
    for _ in 0..(seconds / dt) as usize {
        world.step(dt);
    }
}

#[test]
fn a_partial_cut_keeps_mass_and_momentum() {
    let mut world = PhysicsWorld::new();
    world.add_soft_box([0.0, 2.0, 0.0], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
    for p in &mut world.state.particles {
        p.v = [2.0 - p.x[2], -1.0, p.x[0]];
    }
    let sums = |world: &PhysicsWorld| {
        world.state.particles.iter().fold([0.0; 4], |sum, p| {
            let mass = 1.0 / p.inv_mass;
            let [x, y, z] = p.v.map(|c| c * mass);
            [sum[0] + mass, sum[1] + x, sum[2] + y, sum[3] + z]
        })
    };
    let before = sums(&world);
    let blade = Blade::new([1.0, 0.2, 0.0], 0.4).until([0.0, -1.0, 0.0], -2.0);
    assert_eq!(world.cut_soft_body_with(0, &blade), Ok(vec![0]));
    let after = sums(&world);
    for (a, b) in before.iter().zip(after) {
        assert!((a - b).abs() < 1e-3 * before[0], "{before:?} {after:?}");
    }
    let body = &world.state.soft_bodies[0];
    assert_eq!(body.num_vertices, world.state.particles.len());
    let wound: usize = body.wounds[0].sides.iter().map(Vec::len).sum();
    assert_eq!(
        body.cut_faces.len(),
        wound,
        "the wound is all of the new surface"
    );
}

#[test]
fn sawing_deeper_ends_in_two_pieces() {
    let mut world = resting_block(SoftSolverKind::Vbd);
    let mut open = 0.0;
    for depth in [0.3, 0.6, 0.85] {
        assert_eq!(world.cut_soft_body_with(0, &saw(depth)), Ok(vec![0]));
        let body = &world.state.soft_bodies[0];
        assert_closed(&body.mesh);
        let points: Vec<V3> = world.state.particles.iter().map(|p| p.x).collect();
        let sides = body.wounds.iter().map(|w| area(&points, &w.sides[0]));
        let now = sides.sum::<f32>();
        assert!(now > open + 0.1, "the wound grows from {open} to {now}");
        open = now;
    }
    assert_eq!(world.cut_soft_body_with(0, &saw(2.0)), Ok(vec![0, 1]));
    for body in &world.state.soft_bodies {
        assert!(body.wounds.is_empty(), "each piece has only one side");
        assert_closed(&body.mesh);
    }
}

/// How deep the vertices of each side of the wound are behind the closest triangle of the other.
fn overlap(world: &PhysicsWorld) -> f32 {
    let body = &world.state.soft_bodies[0];
    let x = |v: usize| world.state.particles[body.global_index(v)].x;
    let surface = body.mesh.surface();
    let mut deepest = 0.0_f32;
    for wound in &body.wounds {
        for (here, across) in [(0, 1), (1, 0)] {
            let across: HashSet<_> = wound.sides[across].iter().collect();
            let facing = surface.iter().filter(|face| {
                let mut key = **face;
                key.sort_unstable();
                across.contains(&key)
            });
            let facing: Vec<[usize; 3]> = facing.copied().collect();
            for &v in wound.sides[here].iter().flatten() {
                let heights = facing.iter().filter(|face| !face.contains(&v));
                let heights = heights.filter_map(|face| height_above(x(v), face.map(x)));
                let closest = heights.min_by(|a, b| a.abs().total_cmp(&b.abs()));
                deepest = deepest.max(-closest.unwrap_or(0.0));
            }
        }
    }
    deepest
}

/// Height of a point that is right above or below a triangle.
fn height_above(p: V3, [a, b, c]: [V3; 3]) -> Option<f32> {
    let up = unit(cross(sub(b, a), sub(c, a)));
    let mut edges = [(a, b), (b, c), (c, a)].into_iter();
    let inside = edges.all(|(from, to)| dot(cross(sub(to, from), sub(p, from)), up) >= 0.0);
    inside.then(|| dot(sub(p, a), up))
}

/// Cuts a block, then pushes both halves of its top toward each other or apart.
fn squeeze(solver: SoftSolverKind, push: f32, feels_itself: bool) -> PhysicsWorld {
    let mut world = resting_block(solver);
    world.state.soft_bodies[0].self_collision = feels_itself;
    step(&mut world, 0.5);
    world.cut_soft_body_with(0, &saw(0.6)).unwrap();
    for _ in 0..60 {
        for p in &mut world.state.particles {
            if p.x[1] > 0.7 {
                p.v[0] -= push * p.x[0].signum() / 60.0;
            }
        }
        world.step(1.0 / 60.0);
    }
    let finite = |v: V3| v.iter().all(|c| c.is_finite());
    assert!(world.state.particles.iter().all(|p| finite(p.x)));
    world
}

fn both_sides_block_each_other(solver: SoftSolverKind) {
    // With self-collision, places that were close from the start are skipped, but not these sides.
    for feels_itself in [false, true] {
        let pressed = overlap(&squeeze(solver, 8.0, feels_itself));
        assert!(pressed < 1e-3, "the sides overlap by {pressed}");
        let pulled = overlap(&squeeze(solver, -8.0, feels_itself));
        assert!(pulled < 1e-3);
    }
}

#[test]
fn both_sides_block_each_other_with_vbd() {
    both_sides_block_each_other(SoftSolverKind::Vbd);
}

#[test]
fn both_sides_block_each_other_with_xpbd() {
    both_sides_block_each_other(SoftSolverKind::Xpbd);
}

#[test]
fn both_sides_block_each_other_with_nedo() {
    both_sides_block_each_other(SoftSolverKind::Neural);
}

#[test]
fn a_cut_opens_when_it_is_pulled_and_closes_again() {
    let mut world = squeeze(SoftSolverKind::Vbd, -20.0, false);
    let gap = |world: &PhysicsWorld| {
        let body = &world.state.soft_bodies[0];
        let top = |side: usize| {
            let faces = body.wounds[0].sides[side].iter().flatten();
            let x = faces.map(|v| world.state.particles[body.global_index(*v)].x);
            let highest = x.max_by(|a, b| a[1].total_cmp(&b[1]));
            highest.map_or(0.0, |p| p[0])
        };
        top(0) - top(1)
    };
    let open = gap(&world);
    assert!(open > 0.05, "the wound opens by {open}");
    step(&mut world, 3.0);
    let closed = gap(&world);
    assert!(closed.abs() < 0.3 * open, "it closes again to {closed}");
}

#[test]
fn a_cut_does_not_make_a_resting_block_jump() {
    for solver in [
        SoftSolverKind::Vbd,
        SoftSolverKind::Xpbd,
        SoftSolverKind::Neural,
    ] {
        let mut world = PhysicsWorld::new();
        world.state.config.gravity = [0.0; 3];
        world.state.config.soft_solver = solver;
        world.add_soft_box([0.0; 3], [4, 4, 4], 0.25, 800.0, 3e4, 0.35);
        let blade = Blade::new([1.0, 0.3, 0.1], 0.03).until([0.0, -1.0, 0.2], 0.1);
        world.cut_soft_body_with(0, &blade).unwrap();
        for _ in 0..60 {
            world.step(1.0 / 60.0);
            // Rounding lets the lightest vertices tremble a little, but not the whole block.
            let speed = (2.0 * world.state.kinetic_energy() / 800.0).sqrt();
            assert!(speed < 0.02, "{solver:?}: the block moves with {speed}");
        }
    }
}
