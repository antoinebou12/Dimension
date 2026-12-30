//! Bodies made from meshes: mass, cutting them up, and piles of the pieces with every solver.

use collision::Polyhedron;
use physics::{CollisionShape, PhysicsConfig, PhysicsWorld, RigidBody, SolverKind};

const DT: f32 = 1.0 / 60.0;

type Mesh = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// Numbers from -1 to 1 that are the same in every run.
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }

    fn point(&mut self) -> [f32; 3] {
        [self.next(), self.next(), self.next()]
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn mesh(solid: &Polyhedron) -> Mesh {
    let fan = |f: collision::Face<'_>| {
        let c = f.corners.to_vec();
        (1..c.len() - 1).map(move |k| [c[0], c[k], c[k + 1]])
    };
    (
        solid.vertices().to_vec(),
        solid.faces().flat_map(fan).collect(),
    )
}

fn cuboid(half: [f32; 3]) -> Mesh {
    mesh(&Polyhedron::cuboid(half))
}

/// Cuts a convex solid along a plane.
fn halves(solid: &Polyhedron, n: [f32; 3], offset: f32) -> Vec<Polyhedron> {
    let height = |p: [f32; 3]| dot(n, p) - offset;
    let mut sides = [Vec::new(), Vec::new()];
    for p in solid.vertices() {
        sides[usize::from(height(*p) > 0.0)].push(*p);
    }
    for face in solid.faces() {
        for (k, &p) in face.corners.iter().enumerate() {
            let q = face.corners[(k + 1) % face.corners.len()];
            let [p, q] = [p, q].map(|v| solid.vertices()[v as usize]);
            let (hp, hq) = (height(p), height(q));
            if (hp > 0.0) != (hq > 0.0) {
                let t = hp / (hp - hq);
                let on: [f32; 3] = std::array::from_fn(|k| p[k] + t * (q[k] - p[k]));
                sides.iter_mut().for_each(|s| s.push(on));
            }
        }
    }
    let solid = |points: Vec<_>| Polyhedron::from_points(&points, 0.0, 200);
    sides.into_iter().filter_map(solid).collect()
}

fn world(kind: SolverKind) -> PhysicsWorld {
    let mut w = PhysicsWorld::new();
    w.state.config = PhysicsConfig::default().with_solver(kind);
    w.add_ground(0.0);
    w
}

fn run(w: &mut PhysicsWorld, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        w.step(DT);
    }
}

fn lowest(b: &RigidBody) -> f32 {
    b.aabb_min_max().0[1]
}

#[test]
fn a_mesh_has_the_mass_of_its_shape() {
    let half = [0.3, 0.5, 0.2];
    let (mut points, triangles) = cuboid(half);
    points.iter_mut().for_each(|p| p[0] += 4.0);
    let solid = RigidBody::from_mesh(&points, &triangles, 700.0).unwrap();
    let mass = 700.0 * 8.0 * half[0] * half[1] * half[2];
    let plain = RigidBody::new(
        [4.0, 0.0, 0.0],
        mass,
        CollisionShape::Box { half_extents: half },
    );
    assert!(length(sub(solid.x, plain.x)) < 1e-5);
    assert!((solid.inv_mass * mass - 1.0).abs() < 1e-5);
    for (a, b) in solid.inv_inertia.iter().zip(plain.inv_inertia) {
        assert!(
            (a - b).abs() < 1e-3 * plain.inv_inertia[0],
            "{a} is not {b}"
        );
    }
    let given = RigidBody::new([0.0; 3], mass, solid.shape.clone());
    for (a, b) in given.inv_inertia.iter().zip(solid.inv_inertia) {
        assert!((a - b).abs() < 1e-3 * plain.inv_inertia[0]);
    }
}

#[test]
fn what_is_no_solid_gives_no_body() {
    let (points, mut triangles) = cuboid([1.0; 3]);
    assert!(RigidBody::from_mesh(&points, &triangles, 0.0).is_none());
    assert!(RigidBody::from_mesh(&points, &triangles, f32::NAN).is_none());
    assert!(RigidBody::from_mesh(&points, &[], 1.0).is_none());
    assert!(RigidBody::from_mesh(&points, &[[0, 1, 99]], 1.0).is_none());
    assert!(RigidBody::from_mesh(&points, &[[0, 1, 2], [0, 2, 1]], 1.0).is_none());
    triangles.iter_mut().for_each(|t| t.swap(0, 1));
    assert!(RigidBody::from_mesh(&points, &triangles, 1.0).is_none());
}

#[test]
fn cutting_keeps_momentum_and_energy() {
    let block = Polyhedron::cuboid([0.5, 0.3, 0.4]);
    let (points, triangles) = mesh(&block);
    let turn = [0.8, 0.36, -0.48, 0.0];
    let whole = RigidBody::from_mesh(&points, &triangles, 500.0)
        .unwrap()
        .with_orientation(turn)
        .with_velocity([1.0, -2.0, 0.5], [3.0, 1.0, -4.0])
        .with_material(0.7, 0.2)
        .with_phase(3);
    let pieces: Vec<RigidBody> = halves(&block, [0.6, 0.8, 0.0], 0.07)
        .iter()
        .map(|half| {
            let (points, triangles) = mesh(half);
            whole.piece(&points, &triangles, 500.0).unwrap()
        })
        .collect();
    assert_eq!(pieces.len(), 2);

    let mass = |b: &RigidBody| 1.0 / b.inv_mass;
    let sum = |f: &dyn Fn(&RigidBody) -> f32| pieces.iter().map(f).sum::<f32>();
    assert!((sum(&mass) - mass(&whole)).abs() < 1e-3);
    assert!((sum(&RigidBody::kinetic_energy) / whole.kinetic_energy() - 1.0).abs() < 1e-4);
    for k in 0..3 {
        let momentum = sum(&|b| mass(b) * b.v[k]);
        assert!((momentum - mass(&whole) * whole.v[k]).abs() < 1e-2);
        let spin = sum(&|b| {
            let around = cross(sub(b.x, whole.x), b.v);
            b.angular_momentum()[k] + mass(b) * around[k]
        });
        // The arms of the pieces are measured from the old center, which moves along.
        assert!((spin - whole.angular_momentum()[k]).abs() < 1e-2, "{spin}");
    }
    assert!(
        pieces
            .iter()
            .all(|b| b.friction == 0.7 && b.restitution == 0.2 && b.phase == 3)
    );
}

fn a_solid_box_rests_like_a_box(kind: SolverKind) {
    let mut w = world(kind);
    let (points, triangles) = cuboid([0.5, 0.3, 0.4]);
    let solid = w.add_mesh(&points, &triangles, 1000.0).unwrap();
    w.state.rigid_bodies[solid].x = [0.0, 1.0, 0.0];
    let ball = w.add_sphere([0.05, 2.0, 0.0], 0.2, 5.0);
    let plain = w.add_box([0.0, 3.0, 0.0], [0.4, 0.1, 0.4], 5.0);
    w.state.rigid_bodies[ball].q = [0.0, 1.0, 0.0, 0.0];
    run(&mut w, 5.0);
    let [solid, ball, plain] = [solid, ball, plain].map(|i| &w.state.rigid_bodies[i]);
    assert!((solid.x[1] - 0.3).abs() < 3e-3, "{kind:?}: {:?}", solid.x);
    assert!(solid.sleeping, "{kind:?}: {:?}", solid.v);
    for other in [ball, plain] {
        assert!(lowest(other) > -5e-3, "{kind:?}: {:?}", other.x);
    }
}

fn a_tower_of_solids_stands(kind: SolverKind) {
    let mut w = world(kind);
    let (points, triangles) = cuboid([0.25; 3]);
    for i in 0..8 {
        let body = w.add_mesh(&points, &triangles, 400.0).unwrap();
        w.state.rigid_bodies[body].x = [0.01 * (i % 2) as f32, 0.25 + 0.5 * i as f32, 0.0];
    }
    run(&mut w, 8.0);
    for (i, b) in w.state.rigid_bodies.iter().skip(1).enumerate() {
        let height = 0.25 + 0.5 * i as f32;
        assert!((b.x[1] - height).abs() < 0.02, "{kind:?}, {i}: {:?}", b.x);
        assert!(
            b.x[0].abs() < 0.03 && b.x[2].abs() < 0.03,
            "{kind:?}, {i}: {:?}",
            b.x
        );
        assert!(b.sleeping, "{kind:?}, {i}: {:?} {:?}", b.v, b.omega);
    }
}

/// A block, cut by a few planes. All pieces touch their neighbors along whole faces.
fn a_cut_block_falls_apart_and_rests(kind: SolverKind) {
    let mut random = Random(5);
    let mut pieces = vec![Polyhedron::cuboid([0.5; 3])];
    for _ in 0..6 {
        let n = random.point();
        let n = n.map(|v| v / length(n));
        let offset = 0.25 * random.next();
        pieces = pieces.iter().flat_map(|p| halves(p, n, offset)).collect();
    }
    let mut w = world(kind);
    let mut volume = 0.0;
    for piece in &pieces {
        volume += piece.mass_properties().volume;
        let (mut points, triangles) = mesh(piece);
        points.iter_mut().for_each(|p| p[1] += 0.8);
        // Crumbs are left out, as in any program that uses this.
        if piece.mass_properties().volume > 1e-6 {
            w.add_mesh(&points, &triangles, 800.0).unwrap();
        }
    }
    assert!((volume - 1.0).abs() < 1e-3 && pieces.len() > 20, "{volume}");
    let count = w.state.rigid_bodies.len();
    let mut fastest = 0.0_f32;
    for _ in 0..(8.0 / DT) as usize {
        w.step(DT);
        for b in &w.state.rigid_bodies {
            fastest = fastest.max(length(b.v));
        }
    }
    // It falls 0.3 m, which gives 2.4 m/s. Small pieces may jump, but nothing may explode.
    assert!(fastest < 6.0, "{kind:?}: {fastest} m/s");
    let still = |b: &&RigidBody| length(b.v) < 0.05;
    let at_rest = w.state.rigid_bodies.iter().filter(still).count();
    assert!(
        at_rest + 2 >= count,
        "{kind:?}: only {at_rest} of {count} rest"
    );
    for b in w.state.rigid_bodies.iter().skip(1) {
        assert!(lowest(b) > -0.01, "{kind:?}: {:?}", b.x);
        assert!(length(b.x) < 4.0, "{kind:?}: {:?}", b.x);
    }
}

macro_rules! every_solver {
    ($($test:ident)*) => {$(
        mod $test {
            use super::*;
            #[test]
            fn soft_step() { super::$test(SolverKind::SoftStep); }
            #[test]
            fn avbd() { super::$test(SolverKind::Avbd); }
            #[test]
            fn xpbd() { super::$test(SolverKind::Xpbd); }
        }
    )*};
}

every_solver! {
    a_solid_box_rests_like_a_box
    a_tower_of_solids_stands
    a_cut_block_falls_apart_and_rests
}

#[test]
fn soft_bodies_lie_on_solids() {
    let mut w = world(SolverKind::Avbd);
    let (points, triangles) = cuboid([1.0, 0.25, 1.0]);
    let table = w.add_mesh(&points, &triangles, 1000.0).unwrap();
    w.state.rigid_bodies[table].x = [0.0, 0.25, 0.0];
    w.add_soft_box([0.0, 1.0, 0.0], [2, 2, 2], 0.2, 200.0, 3e4, 0.3);
    run(&mut w, 3.0);
    for p in &w.state.particles {
        assert!(p.x[1] > 0.49, "{:?}", p.x);
    }
    let hit = w.state.rigid_bodies[table].world_shape();
    let distance = hit
        .ray_intersect([0.0, 3.0, 0.0], [0.0, -1.0, 0.0])
        .unwrap();
    assert!((distance - 2.5).abs() < 0.01, "{distance}");
}

#[test]
fn a_ball_falls_through_a_gap_that_a_hull_would_close() {
    let cube = |at: [f32; 3], half: [f32; 3]| -> Vec<[f32; 3]> {
        let (points, _) = cuboid(half);
        let place = |p: &[f32; 3]| std::array::from_fn(|k| p[k] + at[k]);
        points.iter().map(place).collect()
    };
    let parts = [
        cube([-1.0, 0.0, 0.0], [0.5, 0.25, 1.0]),
        cube([1.0, 0.0, 0.0], [0.5, 0.25, 1.0]),
    ];
    let gate = physics::Compound::from_corners(&parts).unwrap();
    let mut w = world(SolverKind::SoftStep);
    let shape = CollisionShape::Compound(std::sync::Arc::new(gate));
    let gate = w.add_body(RigidBody::kinematic([0.0, 3.0, 0.0], shape.clone()));
    let falls = w.add_sphere([0.0, 4.0, 0.0], 0.3, 1.0);
    let stays = w.add_sphere([1.0, 4.0, 0.0], 0.3, 1.0);
    let loose = w.add_body(RigidBody::new([5.0, 1.0, 0.0], 2.0, shape));
    let start = w.snapshot();
    run(&mut w, 2.0);
    let end: Vec<_> = w.state.rigid_bodies.iter().map(|b| (b.x, b.q)).collect();
    assert!(end[falls].0[1] < 0.31, "{:?}", end[falls]);
    assert!((end[stays].0[1] - 3.55).abs() < 0.01, "{:?}", end[stays]);
    assert!((end[loose].0[1] - 0.25).abs() < 0.01, "{:?}", end[loose]);
    let islands = w.islands();
    assert_eq!(islands.of_body[gate], None);
    assert_eq!(islands.count, 3);

    w.restore(&start);
    run(&mut w, 2.0);
    assert!(w.state.rigid_bodies.iter().map(|b| (b.x, b.q)).eq(end));
}
