//! Cylinders, tapered capsules, shape casts and triangle meshes, checked against slower ways to
//! get the same answer.

use collision::vec3::{add, dot, len, mul_add, normalize_or, scale, sub};
use collision::{
    gjk_distance, patch_contact, shape_cast, sweep, sweep_half_space, Aabb, Capsule, Cylinder,
    HalfSpace, Manifold, Motion, Obb, Patch, PlacedMesh, Polyhedron, RoundMass, Sphere, Support,
    TaperedCapsule, TriangleMesh,
};
use std::sync::Arc;

const ID: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Directions that are spread evenly over a unit ball.
fn directions(n: usize) -> impl Iterator<Item = [f32; 3]> {
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
        let r = (1.0 - y * y).sqrt();
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        [r * cos, y, r * sin]
    })
}

fn cylinders() -> [Cylinder; 3] {
    [
        Cylinder::new([0.0; 3], [0.0, 1.0, 0.0], 0.5, 0.5),
        Cylinder::new([0.3, -0.2, 0.1], [1.0, 0.8, -0.4], 0.6, 0.2),
        Cylinder::new([0.0, -1.0, 0.0], [0.5, 1.0, 0.0], 0.1, 0.7),
    ]
}

fn capsules() -> [TaperedCapsule; 3] {
    [
        TaperedCapsule::new([0.0; 3], [0.0, 1.0, 0.0], 0.4, 0.4),
        TaperedCapsule::new([0.3, -0.2, 0.1], [1.0, 0.8, -0.4], 0.5, 0.2),
        TaperedCapsule::new([0.0; 3], [0.0, 0.2, 0.0], 0.2, 0.7),
    ]
}

/// The distance formula, GJK and the ray must all agree on where the surface is.
fn check_surface(
    shape: &impl Support,
    closest: impl Fn([f32; 3]) -> (f32, [f32; 3]),
    ray: impl Fn([f32; 3], [f32; 3]) -> Option<f32>,
    slack: f32,
) {
    let middle = [0.4, 0.2, 0.0];
    for d in directions(300) {
        let p = mul_add(middle, d, 3.0);
        let (distance, normal) = closest(p);
        let gjk = gjk_distance(shape, &Sphere::new(p, 0.0)).distance;
        assert!(
            (distance - gjk).abs() < slack,
            "{distance} vs {gjk} at {p:?}"
        );
        assert!((len(normal) - 1.0).abs() < 1e-4);
        let surface = mul_add(p, normal, -distance);
        assert!(closest(surface).0.abs() < 1e-4, "{:?}", closest(surface));
        // A ray straight to that point arrives there. Exactly on a rim it could also slip past.
        let aim = mul_add(surface, sub(middle, surface), 1e-3);
        let to = normalize_or(sub(aim, p), scale(normal, -1.0));
        let t = ray(p, to).expect("the ray must hit");
        assert!((t - distance).abs() < 5e-3, "{t} vs {distance}");
        assert!(ray(p, normal).is_none(), "a ray that leaves cannot hit");
    }
}

#[test]
fn round_solids_agree_with_gjk_and_with_rays() {
    for c in cylinders() {
        // Edges are rounded by up to 5 % for contacts, which moves a corner by less than that.
        let slack = 0.05 * c.radius_a.max(c.radius_b);
        check_surface(&c, |p| c.closest(p), |o, d| c.ray_intersect(&o, &d), slack);
    }
    for c in capsules() {
        check_surface(&c, |p| c.closest(p), |o, d| c.ray_intersect(&o, &d), 1e-4);
    }
}

#[test]
fn mass_of_round_solids_matches_a_hull_of_many_points() {
    for (ra, rb) in [(0.5, 0.5), (0.6, 0.3), (0.2, 0.7)] {
        let c = TaperedCapsule::new([0.0; 3], [0.0, 1.2, 0.0], ra, rb);
        let points: Vec<[f32; 3]> = directions(600)
            .map(|d| mul_add(c.support(d), d, c.margin()))
            .collect();
        let p = Polyhedron::from_points(&points, 0.0, 600)
            .unwrap()
            .mass_properties();
        let mass: RoundMass = c.mass();
        // The hull is inside the round solid, so all of it is a little too small.
        let near = |a: f32, b: f32| (a - b).abs() < 0.03 * a.abs().max(b.abs()).max(0.01);
        assert!(near(p.volume, mass.volume), "{} {}", p.volume, mass.volume);
        assert!(
            near(p.center[1], mass.center),
            "{:?} {}",
            p.center,
            mass.center
        );
        assert!(near(p.inertia[4], mass.along), "{:?} {mass:?}", p.inertia);
        assert!(near(p.inertia[0], mass.across), "{:?} {mass:?}", p.inertia);
    }
    // A cylinder has closed formulas: V = π r² h, I = m r² / 2 and m (3 r² + h²) / 12.
    let m = Cylinder::new([0.0; 3], [0.0, 2.0, 0.0], 0.5, 0.5).mass();
    let v = std::f32::consts::PI * 0.5;
    assert!((m.volume - v).abs() < 1e-5 && (m.center - 1.0).abs() < 1e-6);
    assert!((m.along - v * 0.125).abs() < 1e-5);
    assert!((m.across - v * (0.75 + 4.0) / 12.0).abs() < 1e-5);
    // A cone has its center at a quarter of its height.
    let cone = Cylinder::new([0.0; 3], [0.0, 2.0, 0.0], 0.5, 0.0).mass();
    assert!((cone.center - 0.5).abs() < 1e-6 && (cone.volume - v / 3.0).abs() < 1e-5);
}

fn count(m: Option<Manifold>) -> usize {
    m.map_or(0, |m| m.points().len())
}

#[test]
fn patches_have_as_many_points_as_the_shapes_need() {
    let table = Obb::new([0.0, -0.5, 0.0], [3.0, 0.5, 3.0], ID);
    let standing = Cylinder::new([0.0, -0.005, 0.0], [0.0, 1.0, 0.0], 0.4, 0.4);
    let lying = Cylinder::new([-0.5, 0.395, 0.0], [0.5, 0.395, 0.0], 0.4, 0.4);
    assert_eq!(count(patch_contact(&standing, &table, 0.0)), 4);
    assert_eq!(count(patch_contact(&lying, &table, 0.0)), 2);
    assert_eq!(count(patch_contact(&table, &standing, 0.0)), 4);
    let beside = Cylinder::new([-0.5, 0.395, 0.795], [0.5, 0.395, 0.795], 0.4, 0.4);
    let m = patch_contact(&lying, &beside, 0.0).unwrap();
    assert_eq!(m.points().len(), 2);
    assert!(
        (m.normal[2] - 1.0).abs() < 1e-3 && (m.depth() - 0.005).abs() < 1e-3,
        "{m:?}"
    );
    // A tapered capsule lies on the line where both of its balls touch the table.
    let club = TaperedCapsule::new([-0.5, 0.295, 0.0], [0.5, 0.095, 0.0], 0.3, 0.1);
    let m = patch_contact(&club, &table, 0.01).unwrap();
    assert_eq!(m.points().len(), 2);
    assert!(m.normal[1] < -0.999 && (m.depth() - 0.005).abs() < 1e-3);
}

/// A shape that has moved.
struct Moved<'a>(&'a dyn Patch, [f32; 3]);

impl Support for Moved<'_> {
    fn support(&self, d: [f32; 3]) -> [f32; 3] {
        add(self.0.support(d), self.1)
    }
    fn margin(&self) -> f32 {
        self.0.margin()
    }
}

#[test]
fn a_cast_stops_where_small_steps_would() {
    let targets: [&dyn Patch; 4] = [
        &Obb::from_quat([3.0, 0.2, 0.0], [0.5, 1.0, 0.7], [0.9, 0.1, 0.3, 0.2]),
        &Sphere::new([3.0, 0.5, 0.2], 0.8),
        &cylinders()[1],
        &capsules()[1],
    ];
    let shapes: [&dyn Patch; 3] = [
        &Sphere::new([-2.0, 0.0, 0.0], 0.3),
        &Capsule::new([-2.0, -0.4, 0.0], [-2.2, 0.5, 0.3], 0.2),
        &Obb::from_quat([-2.0, 0.1, 0.0], [0.3, 0.2, 0.4], [0.8, 0.0, 0.5, 0.2]),
    ];
    const STEPS: usize = 400;
    let (mut hits, mut misses) = (0, 0);
    for target in targets {
        for shape in shapes {
            for d in directions(20) {
                // Toward the target or a little past it.
                let aim = mul_add(target.support([0.0; 3]), d, 1.5);
                let motion = scale(sub(aim, [-2.0, 0.0, 0.0]), 1.5);
                let gap = |f: f32| gjk_distance(&Moved(shape, scale(motion, f)), &target).distance;
                let hit = shape_cast(&shape, &target, motion);
                let mut steps = (0..=STEPS).map(|i| i as f32 / STEPS as f32);
                match (hit, steps.find(|f| gap(*f) <= 1e-4)) {
                    (Some(hit), Some(f)) => {
                        let early = f - hit.fraction;
                        assert!(early.abs() < 1.1 / STEPS as f32, "{hit:?} {f}");
                        assert!(dot(hit.normal, motion) < 0.0);
                        hits += 1;
                    }
                    // Small steps can jump over a corner that is only brushed.
                    (Some(hit), None) => assert!(gap(hit.fraction) < 1e-3),
                    (None, Some(f)) => panic!("missed a hit at {f}"),
                    (None, None) => misses += 1,
                }
            }
        }
    }
    assert!(hits > 50 && misses > 50, "{hits} hits, {misses} misses");
}

#[test]
fn a_turning_sweep_stops_where_small_steps_would() {
    let plank = Obb::new([0.0; 3], [1.2, 0.1, 0.3], ID);
    let targets: [&dyn Patch; 3] = [
        &Sphere::new([0.4, 1.0, 0.1], 0.3),
        &Obb::from_quat([-0.8, -1.1, 0.0], [0.4, 0.3, 0.5], [0.9, 0.2, 0.3, 0.1]),
        &cylinders()[2],
    ];
    let floor = HalfSpace::new([0.0, 1.0, 0.0], -1.3);
    let (mut hits, mut misses) = (0, 0);
    for d in directions(60) {
        let motion = Motion {
            slide: scale([d[1], d[2], d[0]], 1.5),
            turn: scale(d, 3.0),
            center: [0.3, 0.0, 0.0],
        };
        let corner = |i: usize| {
            [0, 1, 2].map(|k| [1.2, 0.1, 0.3][k] * if i >> k & 1 == 1 { 1.0 } else { -1.0 })
        };
        let corners =
            |f: f32| -> Vec<[f32; 3]> { (0..8).map(|i| motion.place(corner(i), f)).collect() };
        let steps = || (0..=2000).map(|i| i as f32 / 2000.0);
        let gap = |t: &dyn Patch, f: f32| {
            gjk_distance(&collision::ConvexHull::new(&corners(f)), &t).distance
        };
        let height = |f: f32| {
            let all = corners(f).into_iter().map(|p| floor.signed_distance(p));
            all.fold(f32::INFINITY, f32::min)
        };
        let mut check =
            |hit: Option<f32>, slow: Option<f32>, gap: &dyn Fn(f32) -> f32| match (hit, slow) {
                (Some(hit), Some(slow)) => {
                    assert!((slow - hit).abs() < 1e-3, "{hit} {slow}");
                    hits += 1;
                }
                (Some(hit), None) => assert!(gap(hit) < 2e-3, "{hit} is {} apart", gap(hit)),
                (None, Some(slow)) => panic!("missed a hit at {slow}"),
                (None, None) => misses += 1,
            };
        for t in targets {
            let slow = steps().find(|f| gap(t, *f) <= 1e-4);
            check(sweep(&plank, &motion, &t).map(|h| h.fraction), slow, &|f| {
                gap(t, f)
            });
        }
        let slow = steps().find(|f| height(*f) <= 1e-4);
        check(
            sweep_half_space(&plank, &motion, &floor).map(|h| h.fraction),
            slow,
            &height,
        );
    }
    assert!(hits > 50 && misses > 20, "{hits} hits, {misses} misses");
}

/// A square of `n`×`n` cells with the given heights.
fn sheet(n: usize, cell: f32, height: impl Fn(f32, f32) -> f32) -> TriangleMesh {
    let at = |i: usize| (i as f32 - 0.5 * n as f32) * cell;
    let corners = (0..=n).flat_map(|z| (0..=n).map(move |x| (x, z)));
    let positions = corners.map(|(x, z)| [at(x), height(at(x), at(z)), at(z)]);
    let index = |x: usize, z: usize| (z * (n + 1) + x) as u32;
    let mut triangles = Vec::new();
    for z in 0..n {
        for x in 0..n {
            let [a, b] = [index(x, z), index(x + 1, z)];
            let [c, d] = [index(x, z + 1), index(x + 1, z + 1)];
            triangles.extend([[a, c, b], [b, c, d]]);
        }
    }
    TriangleMesh::new(positions.collect(), triangles).unwrap()
}

fn place(mesh: TriangleMesh) -> PlacedMesh {
    PlacedMesh::new(Arc::new(mesh), [0.0; 3], [1.0, 0.0, 0.0, 0.0])
}

fn contacts(mesh: &PlacedMesh, shape: &impl Patch, bounds: &Aabb) -> Vec<Manifold> {
    let mut all = Vec::new();
    mesh.contacts(shape, bounds, 0.01, &mut |m| all.push(*m));
    all
}

#[test]
fn nothing_stumbles_over_the_edges_inside_a_flat_mesh() {
    let floor = place(sheet(20, 0.25, |_, _| 0.0));
    for i in 0..400 {
        let x = -1.5 + 3.0 * i as f32 / 400.0;
        let at = [x, 0.29, 0.37 * x];
        let ball = Sphere::new(at, 0.3);
        let pill = Capsule::new(add(at, [0.0, 0.0, -0.4]), add(at, [0.2, 0.0, 0.4]), 0.3);
        let cube = Obb::from_quat(at, [0.3; 3], [0.9, 0.0, 0.3, 0.0]);
        let can = Cylinder::new(sub(at, [0.0, 0.3, 0.0]), add(at, [0.0, 0.3, 0.0]), 0.4, 0.4);
        for (found, needed) in [
            (contacts(&floor, &ball, &ball.aabb()), 1),
            (contacts(&floor, &pill, &pill.aabb()), 2),
            (contacts(&floor, &cube, &cube.aabb()), 4),
            (contacts(&floor, &can, &can.aabb()), 4),
        ] {
            assert_eq!(found.len(), 1, "one floor, one direction: {found:?}");
            assert!(found[0].normal[1] < -0.9999, "{:?}", found[0].normal);
            assert!(
                (found[0].depth() - 0.01).abs() < 2e-3,
                "{}",
                found[0].depth()
            );
            assert!(found[0].points().len() >= needed, "{found:?}");
        }
    }
}

#[test]
fn a_mesh_has_ridges_valleys_and_an_outside() {
    // Two slopes that meet at x = 0. Only the ridge can be touched sideways, the valley cannot.
    let roof = sheet(8, 0.5, |x, _| -x.abs());
    let valley = sheet(8, 0.5, |x, _| x.abs());
    let sharp = |m: &TriangleMesh| {
        let edges = (0..m.triangles().len()).flat_map(|i| (0..3).map(move |k| (i, k)));
        let middle = edges.filter(|(i, k)| {
            let t = m.triangles()[*i];
            [t[*k], t[(k + 1) % 3]]
                .iter()
                .all(|v| m.positions()[*v as usize][0].abs() < 1e-6)
        });
        middle.filter(|(i, k)| m.is_active(*i, *k)).count()
    };
    assert_eq!((sharp(&roof), sharp(&valley)), (16, 0));

    let roof = place(roof);
    let ball = Sphere::new([0.0, 0.295, 0.1], 0.3);
    let found = contacts(&roof, &ball, &ball.aabb());
    assert!(found.iter().any(|m| m.normal[1] < -0.999), "{found:?}");
    let ball = Sphere::new([0.0, 0.3 * 2_f32.sqrt() - 0.005, 0.1], 0.3);
    let found = contacts(&place(valley), &ball, &ball.aabb());
    assert_eq!(found.len(), 2, "it rests on both sides: {found:?}");

    let (d, n) = roof.closest([1.0, 1.0, 0.0]);
    assert!((d - 2_f32.sqrt()).abs() < 1e-4 && (n[0] - n[1]).abs() < 1e-4);
    assert!(roof.closest([0.0, -1.0, 0.1]).0 < 0.0);
    let (up, down) = ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]);
    assert!(roof.ray_intersect(&[0.2, -3.0, 0.1], &up).is_none());
    assert!((roof.ray_intersect(&[0.2, 3.0, 0.1], &down).unwrap().0 - 3.2).abs() < 1e-5);
    let ball = Sphere::new([1.0, 3.0, 0.1], 0.3);
    let hit = roof.cast(&ball, &ball.aabb(), [0.0, -5.0, 0.0]).unwrap();
    let expected = (4.0 - 0.3 * 2_f32.sqrt()) / 5.0;
    assert!((hit.fraction - expected).abs() < 1e-3, "{hit:?}");
    assert!(dot(hit.normal, normalize_or([1.0, 1.0, 0.0], up)) > 0.999);
}
