//! Convex solids: building them, and their contacts.

use collision::vec3::{dot, len, sub};
use collision::{
    capsule_polyhedron, gjk_distance, obb_obb, polyhedron_half_space, polyhedron_polyhedron,
    sphere_polyhedron, Capsule, HalfSpace, Obb, PlacedPolyhedron, Polyhedron, Sphere,
};
use std::sync::Arc;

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

    fn turn(&mut self) -> [f32; 4] {
        let q: [f32; 4] = std::array::from_fn(|_| self.next());
        let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3);
        q.map(|v| v / l)
    }

    fn on_ball(&mut self) -> [f32; 3] {
        let p = self.point();
        p.map(|v| v / len(p).max(1e-3))
    }
}

/// What every solid must fulfill: closed, convex, and Euler's formula.
fn check(solid: &Polyhedron) {
    let mut sides = std::collections::HashSet::new();
    for face in solid.faces() {
        assert!((len(face.plane.normal) - 1.0).abs() < 1e-4);
        for v in solid.vertices() {
            assert!(face.plane.signed_distance(*v) < 1e-5);
        }
        for (k, &p) in face.corners.iter().enumerate() {
            let q = face.corners[(k + 1) % face.corners.len()];
            assert!(sides.insert((p, q)), "side twice");
        }
    }
    for (p, q) in &sides {
        assert!(sides.contains(&(*q, *p)), "open side");
    }
    let euler = solid.vertices().len() + solid.faces().count() - sides.len() / 2;
    assert_eq!(euler, 2);
}

#[test]
fn a_hull_contains_all_points() {
    let mut random = Random(1);
    for round in 0..40 {
        let points: Vec<_> = (0..12 + 10 * round).map(|_| random.point()).collect();
        let solid = Polyhedron::from_points(&points, 0.0, usize::MAX).unwrap();
        check(&solid);
        for face in solid.faces() {
            for p in &points {
                assert!(face.plane.signed_distance(*p) < 1e-4, "round {round}");
            }
        }
    }
}

#[test]
fn many_points_in_one_plane_make_one_face() {
    // A box with a fine grid of points on all sides.
    let mut points = Vec::new();
    let at = |i: i32| i as f32 / 5.0 - 1.0;
    for i in 0..=10 {
        for j in 0..=10 {
            for side in [-1.0, 1.0] {
                let (u, v) = (at(i), at(j));
                points.extend([[side, u, v], [u, side, v], [u, v, side]]);
            }
        }
    }
    let solid = Polyhedron::from_points(&points, 0.0, usize::MAX).unwrap();
    check(&solid);
    assert_eq!((solid.vertices().len(), solid.faces().count()), (8, 6));
}

#[test]
fn stopping_early_stays_close() {
    let mut random = Random(2);
    let points: Vec<_> = (0..3000).map(|_| random.on_ball()).collect();
    let exact = Polyhedron::from_points(&points, 0.0, usize::MAX).unwrap();
    let simple = Polyhedron::from_points(&points, 0.02, usize::MAX).unwrap();
    let small = Polyhedron::from_points(&points, 0.0, 32).unwrap();
    for solid in [&simple, &small] {
        check(solid);
    }
    assert!(simple.vertices().len() < 200, "{}", simple.vertices().len());
    assert_eq!(small.vertices().len(), 32);
    let volume = |s: &Polyhedron| s.mass_properties().volume;
    assert!(volume(&simple) > 0.95 * volume(&exact));
    assert!(volume(&small) > 0.7 * volume(&exact));
    assert!(volume(&small) < volume(&simple) && volume(&simple) < volume(&exact));
}

#[test]
fn flat_input_has_no_solid() {
    let flat: Vec<_> = (0..20).map(|i| [i as f32, (i * i) as f32, 0.0]).collect();
    assert!(Polyhedron::from_points(&flat, 0.0, 64).is_none());
    let line: Vec<_> = (0..20).map(|i| [i as f32; 3]).collect();
    assert!(Polyhedron::from_points(&line, 0.0, 64).is_none());
    assert!(Polyhedron::from_points(&[], 0.0, 64).is_none());
    assert!(Polyhedron::from_points(&[[1.0; 3]; 9], 0.0, 64).is_none());
}

#[test]
fn mass_of_a_box() {
    let [x, y, z] = [0.5_f32, 1.0, 1.5];
    let far = |p: &[f32; 3]| [p[0] + 10.0, p[1] - 4.0, p[2] + 7.0];
    let points: Vec<_> = Polyhedron::cuboid([x, y, z])
        .vertices()
        .iter()
        .map(far)
        .collect();
    let m = Polyhedron::from_points(&points, 0.0, 64)
        .unwrap()
        .mass_properties();
    assert!((m.volume - 6.0).abs() < 1e-4);
    assert!(len(sub(m.center, [10.0, -4.0, 7.0])) < 1e-4);
    let want = [y * y + z * z, x * x + z * z, x * x + y * y].map(|v| 6.0 / 3.0 * v);
    for i in 0..9 {
        let want = if i % 4 == 0 { want[i / 4] } else { 0.0 };
        assert!((m.inertia[i] - want).abs() < 1e-3, "{:?}", m.inertia);
    }
}

#[test]
fn boxes_and_solids_agree() {
    let mut random = Random(3);
    let (mut touching, mut patches) = (0, 0);
    for round in 0..2000 {
        let half = |r: &mut Random| r.point().map(|v| 0.6 + 0.3 * v);
        let a = Obb::from_quat([0.0; 3], half(&mut random), random.turn());
        let b = Obb::from_quat(
            random.point().map(|v| 1.4 * v),
            half(&mut random),
            random.turn(),
        );
        let solids = [&a, &b].map(PlacedPolyhedron::from_obb);
        let expected = obb_obb(&a, &b, 0.05);
        let found = polyhedron_polyhedron(&solids[0], &solids[1], 0.05);
        // Close to the margin, rounding may decide.
        let clear = expected.is_none_or(|m| m.depth() > -0.04);
        if clear && expected.is_none() && found.is_some_and(|m| m.depth() < -0.04) {
            continue;
        }
        if clear {
            assert_eq!(found.is_some(), expected.is_some(), "round {round}");
        }
        if let (Some(found), Some(expected)) = (found, expected) {
            touching += 1;
            patches += usize::from(found.points().len() > 1);
            let (one, two) = (found.depth(), expected.depth());
            assert!(
                (one - two).abs() < 0.03,
                "round {round}: {one} is not {two}"
            );
        }
    }
    assert!(touching > 800 && patches > 300, "{touching} {patches}");
}

#[test]
fn moving_out_by_the_depth_separates_two_solids() {
    let mut random = Random(4);
    let mut count = 0;
    for round in 0..400 {
        let solid = |r: &mut Random| {
            let points: Vec<_> = (0..30).map(|_| r.on_ball()).collect();
            Arc::new(Polyhedron::from_points(&points, 0.0, 64).unwrap())
        };
        let a = PlacedPolyhedron::new(solid(&mut random), [0.0; 3], random.turn());
        let at = random.on_ball().map(|v| 1.6 * v);
        let mut b = PlacedPolyhedron::new(solid(&mut random), at, random.turn());
        let Some(m) = polyhedron_polyhedron(&a, &b, 0.0) else {
            assert!(gjk_distance(&a, &b).distance > 0.0, "round {round}");
            continue;
        };
        count += 1;
        assert!(dot(m.normal, at) > 0.0, "the normal points from A to B");
        let push = m.depth() + 0.03;
        b.center = std::array::from_fn(|k| b.center[k] + push * m.normal[k]);
        assert!(gjk_distance(&a, &b).distance > 0.0, "round {round}");
    }
    assert!(count > 200, "{count}");
}

#[test]
fn round_shapes_and_the_floor() {
    let turned = [0.9_f32, 0.3, -0.2, 0.1];
    let l = turned.iter().map(|v| v * v).sum::<f32>().sqrt();
    let cube = Arc::new(Polyhedron::cuboid([0.5; 3]));
    let still = PlacedPolyhedron::new(cube.clone(), [0.0; 3], [1.0, 0.0, 0.0, 0.0]);

    let m = sphere_polyhedron(&Sphere::new([0.0, 0.9, 0.0], 0.5), &still, 0.0).unwrap();
    assert!((m.depth() - 0.1).abs() < 1e-4 && m.normal[1] < -0.999);

    let lying = Capsule::new([-1.0, 0.72, 0.0], [1.0, 0.72, 0.0], 0.25);
    let m = capsule_polyhedron(&lying, &still, 0.0).unwrap();
    assert_eq!(m.points().len(), 2);
    assert!((m.depth() - 0.03).abs() < 1e-4 && m.normal[1] < -0.999);
    assert!(m
        .points()
        .iter()
        .all(|p| (p.on_a[0].abs() - 0.5).abs() < 1e-4));

    let floor = HalfSpace::new([0.0, 1.0, 0.0], -0.49);
    let m = polyhedron_half_space(&still, &floor, 0.0).unwrap();
    assert_eq!(m.points().len(), 4);
    assert!((m.depth() - 0.01).abs() < 1e-5 && m.normal == [0.0, -1.0, 0.0]);

    let tilted = PlacedPolyhedron::new(cube, [1.0, 2.0, 3.0], turned.map(|v| v / l));
    let p = tilted.to_world([0.1, 0.8, -0.2]);
    let (distance, normal) = tilted.closest(p);
    assert!((distance - 0.3).abs() < 1e-4, "{distance}");
    assert!(dot(normal, sub(p, tilted.to_world([0.1, 0.5, -0.2]))) > 0.299);
    assert!((tilted.closest(tilted.to_world([0.1, 0.4, -0.2])).0 + 0.1).abs() < 1e-5);
    let down = sub(tilted.to_world([0.1, 0.5, -0.2]), p).map(|v| v / 0.3);
    assert!((tilted.ray_intersect(&p, &down).unwrap() - 0.3).abs() < 1e-4);
    assert!(tilted.ray_intersect(&p, &down.map(|v| -v)).is_none());
}

#[test]
fn both_sides_of_a_cut_make_the_whole_solid() {
    let mut seed = 5_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    for _ in 0..40 {
        let points: Vec<[f32; 3]> = (0..40).map(|_| [0; 3].map(|_| random())).collect();
        let mut solid = Polyhedron::from_points(&points, 0.0, usize::MAX).unwrap();
        for _ in 0..8 {
            let along = [0; 3].map(|_| random());
            let long = along.iter().map(|v| v * v).sum::<f32>().sqrt();
            let middle = solid.mass_properties().center;
            let normal = along.map(|v| v / long);
            let offset = (0..3).map(|k| normal[k] * middle[k]).sum::<f32>();
            let sides = [
                HalfSpace::new(normal, offset),
                HalfSpace::new(normal.map(|v| -v), -offset),
            ]
            .map(|plane| solid.cut(&plane).unwrap());
            let volumes = [&sides[0], &sides[1], &solid].map(|s| s.mass_properties().volume);
            assert!(
                (volumes[0] + volumes[1] - volumes[2]).abs() < 1e-3 * volumes[2],
                "{volumes:?}"
            );
            for side in &sides {
                // Closed, by Euler, and the hull of its own corners.
                let edges = side.faces().map(|f| f.corners.len()).sum::<usize>() / 2;
                assert_eq!(side.vertices().len() + side.faces().count(), edges + 2);
                let hull = Polyhedron::from_points(side.vertices(), 0.0, usize::MAX).unwrap();
                let [own, whole] = [side, &hull].map(|s| s.mass_properties().volume);
                assert!((own - whole).abs() < 1e-3 * whole, "{own} {whole}");
            }
            let [low, high] = sides;
            solid = if random() > 0.0 { low } else { high };
        }
    }
    let cube = Polyhedron::cuboid([1.0; 3]);
    assert!(cube.cut(&HalfSpace::new([0.0, 1.0, 0.0], -1.0)).is_none());
    assert_eq!(
        cube.cut(&HalfSpace::new([0.0, 1.0, 0.0], 1.0)),
        Some(cube.clone())
    );
    // Through four corners.
    let half = cube
        .cut(&HalfSpace::new([0.5_f32.sqrt(), 0.5_f32.sqrt(), 0.0], 0.0))
        .unwrap();
    assert_eq!((half.vertices().len(), half.faces().count()), (6, 5));
}

#[test]
fn the_closest_point_is_the_one_that_gjk_finds() {
    let mut seed = 11_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    for _ in 0..60 {
        let points: Vec<[f32; 3]> = (0..24).map(|_| [0; 3].map(|_| random())).collect();
        let solid = Arc::new(Polyhedron::from_points(&points, 0.0, 64).unwrap());
        let turn = [0; 4].map(|_| random());
        let long = turn.iter().map(|v| v * v).sum::<f32>().sqrt();
        let solid = PlacedPolyhedron::new(solid, [0.3, -2.0, 5.0], turn.map(|v| v / long));
        for _ in 0..50 {
            let p = [0, 1, 2].map(|k| solid.center[k] + 2.0 * random());
            let (distance, normal) = solid.closest(p);
            if distance <= 0.0 {
                continue;
            }
            let near = gjk_distance(&solid, &Sphere::new(p, 0.0));
            assert!((distance - near.distance).abs() < 1e-4, "{distance}");
            for k in 0..3 {
                let point = p[k] - distance * normal[k];
                assert!((point - near.on_a[k]).abs() < 2e-3, "{point}");
            }
        }
    }
}
