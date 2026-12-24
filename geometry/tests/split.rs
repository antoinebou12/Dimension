//! Flat cuts, loose parts, and many cuts in a row.

use geometry::{
    csg_difference, loose_parts, split_by_plane, CsgCut, CsgOp, GeometryError, TriMesh,
};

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

fn near(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() <= tolerance, "{a} is not {b}");
}

/// Two meshes as one, without cutting anything.
fn both(a: &TriMesh, b: &TriMesh) -> TriMesh {
    let mut sum = a.clone();
    let start = sum.positions.len() as u32;
    sum.positions.extend(&b.positions);
    sum.indices
        .extend(b.indices.iter().map(|t| t.map(|v| v + start)));
    sum
}

#[test]
fn both_sides_stay_on_their_side() {
    let mut random = Random(1);
    let ring = TriMesh::torus(1.0, 0.4, 32, 16);
    for _ in 0..40 {
        // The length of the normal must not matter as long as the offset fits to it.
        let (n, offset) = (random.point(), 0.3 * random.next());
        let l = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        let [front, behind] = split_by_plane(&ring, n, offset * l).unwrap();
        near(front.volume() + behind.volume(), ring.volume(), 1e-4);
        assert!(front.is_closed() && behind.is_closed());
        let height = |p: &[f32; 3]| (0..3).map(|k| n[k] * p[k]).sum::<f32>() / l - offset;
        assert!(front.positions.iter().all(|p| height(p) > -1e-4));
        assert!(behind.positions.iter().all(|p| height(p) < 1e-4));
    }
}

#[test]
fn a_plane_that_misses_changes_nothing() {
    let cube = TriMesh::cuboid([1.0; 3]);
    // In front, behind, and exactly along one of the faces.
    for (offset, front) in [(-2.0, true), (2.0, false), (-1.0, true), (1.0, false)] {
        let [a, b] = split_by_plane(&cube, [0.0, 0.0, 1.0], offset).unwrap();
        let (full, empty) = if front { (a, b) } else { (b, a) };
        assert_eq!((full.num_triangles(), empty.num_triangles()), (12, 0));
    }
    // The same cut twice.
    let [top, _] = split_by_plane(&cube, [0.1, 1.0, 0.0], 0.2).unwrap();
    let [again, rest] = split_by_plane(&top, [0.1, 1.0, 0.0], 0.2).unwrap();
    assert_eq!(
        (again.num_triangles(), rest.num_triangles()),
        (top.num_triangles(), 0)
    );
}

#[test]
fn wrong_input_is_an_error() {
    let cube = TriMesh::cuboid([1.0; 3]);
    for normal in [[0.0; 3], [f32::NAN, 0.0, 1.0], [f32::INFINITY, 0.0, 0.0]] {
        let e = split_by_plane(&cube, normal, 0.0).unwrap_err();
        assert!(matches!(e, GeometryError::InvalidParameter(_)), "{e}");
    }
    assert!(split_by_plane(&cube, [1.0, 0.0, 0.0], f32::NAN).is_err());
    let empty = split_by_plane(&TriMesh::new(), [1.0, 0.0, 0.0], 0.0);
    assert!(matches!(empty, Err(GeometryError::EmptyInput)));
    let mut open = cube;
    open.indices.pop();
    let e = split_by_plane(&open, [1.0, 0.0, 0.0], 0.0).unwrap_err();
    assert!(matches!(e, GeometryError::NonManifold(_)), "{e}");
}

#[test]
fn many_planes_keep_the_volume() {
    for (mesh, name) in [
        (TriMesh::cuboid([1.0; 3]), "box"),
        (TriMesh::icosphere(1.0, 2), "ball"),
        (TriMesh::torus(1.0, 0.4, 32, 16), "ring"),
    ] {
        let mut random = Random(7);
        let volume = mesh.volume();
        let mut pieces = vec![mesh];
        for _ in 0..7 {
            let (n, offset) = (random.point(), 0.3 * random.next());
            pieces = pieces
                .iter()
                .flat_map(|p| split_by_plane(p, n, offset).unwrap())
                .flat_map(|side| loose_parts(&side))
                .collect();
        }
        assert!(pieces.len() > 20, "{name}: {} pieces", pieces.len());
        // Rounding can turn a crumb inside out, but only if it is hardly there.
        assert!(pieces.iter().all(|p| p.is_closed() && p.volume() > -1e-7));
        near(pieces.iter().map(TriMesh::volume).sum(), volume, 2e-4);
    }
}

#[test]
fn a_ball_that_cuts_fifty_times() {
    // A ball runs around a circle in a block, as in the milling tutorial of Solidean.
    let mut block = TriMesh::cuboid([0.5; 3]);
    let ball = TriMesh::icosphere(0.15, 1);
    let mut volume = block.volume();
    for i in 0..50 {
        let a = i as f32 / 50.0 * std::f32::consts::TAU;
        let tool = ball.map_positions(|[x, y, z]| [x + 0.3 * a.cos(), y + 0.5, z + 0.3 * a.sin()]);
        block = csg_difference(&block, &tool).unwrap();
        assert!(block.is_closed(), "cut {i}");
        let now = block.volume();
        assert!(now < volume, "cut {i}");
        volume = now;
    }
    // Half of a ring as thick as the ball: π² · 0.3 · 0.15². This ball has flat sides, so it
    // takes away a bit less.
    let ring = std::f32::consts::PI.powi(2) * 0.3 * 0.15 * 0.15;
    let part = (1.0 - volume) / ring;
    assert!((0.8..1.0).contains(&part), "{part}");
    assert_eq!(loose_parts(&block).len(), 1);
}

#[test]
fn a_cavity_stays_with_its_solid() {
    let at = |m: &TriMesh, x: f32| m.map_positions(|p| [p[0] + x, p[1], p[2]]);
    let hollow = csg_difference(&TriMesh::cuboid([1.0; 3]), &TriMesh::icosphere(0.6, 2)).unwrap();
    // Two hollow boxes, and a small ball that floats in one of the cavities.
    let small = TriMesh::icosphere(0.2, 2);
    let scene = both(&both(&small, &hollow), &at(&hollow, 5.0));
    let parts = loose_parts(&scene);
    assert_eq!(parts.len(), 3);
    for (part, volume) in parts
        .iter()
        .zip([&hollow, &hollow, &small].map(TriMesh::volume))
    {
        assert!(part.is_closed());
        near(part.volume(), volume, 1e-4);
    }
    assert!(loose_parts(&TriMesh::new()).is_empty());
}

#[test]
fn a_coarse_ball_that_leaves_thin_triangles() {
    // These two leave triangles without an area and tiny folds, which must not stop later cuts.
    for (radius, cuts) in [(0.15, 60), (0.25, 45)] {
        let mut block = TriMesh::cuboid([0.5; 3]);
        let ball = TriMesh::icosphere(radius, 1);
        for i in 0..cuts {
            let (z, x) = (i as f32 / 75.0 * std::f32::consts::TAU).sin_cos();
            let tool = ball.map_positions(|p| [p[0] + 0.3 * x, p[1] + 0.5, p[2] + 0.3 * z]);
            block = csg_difference(&block, &tool)
                .unwrap_or_else(|e| panic!("ball of {radius}, cut {i}: {e}"));
            assert!(block.is_closed(), "ball of {radius}, cut {i}");
        }
    }
}

#[test]
fn random_tools_keep_the_sum_of_the_volumes() {
    let mut random = Random(7);
    for scene in 0..12 {
        let mut solid = match scene % 4 {
            0 => TriMesh::cuboid([0.5; 3]),
            1 => TriMesh::icosphere(0.6, 2),
            2 => TriMesh::cylinder(0.5, 1.0, 24),
            _ => TriMesh::torus(0.5, 0.2, 24, 12),
        };
        for i in 0..15 {
            let size = random.point().map(|v| 0.05 + 0.25 * v.abs());
            let tool = match i % 3 {
                0 => TriMesh::icosphere(size[0], 1),
                1 => TriMesh::cuboid(size),
                _ => TriMesh::cylinder(size[0], 4.0 * size[1], 12),
            };
            // Every other one is on a coarse grid, so that many faces are in the same plane.
            let at = random.point().map(|v| 0.6 * v);
            let at = if i % 2 == 0 {
                at.map(|v| (4.0 * v).round() / 4.0)
            } else {
                at
            };
            let (s, c) = if i % 2 == 0 {
                (0.0, 1.0)
            } else {
                (3.0 * random.next()).sin_cos()
            };
            let tool = tool.map_positions(|[x, y, z]| {
                let (x, y) = (c * x - s * y, s * x + c * y);
                let (y, z) = (c * y - s * z, s * y + c * z);
                [x + at[0], y + at[1], z + at[2]]
            });
            let cut = CsgCut::new(&solid, &tool).unwrap_or_else(|e| panic!("{scene}, {i}: {e}"));
            let [all, common, rest] =
                [CsgOp::Union, CsgOp::Intersection, CsgOp::Difference].map(|op| cut.result(op));
            for mesh in [&all, &common, &rest] {
                assert_eq!(mesh.open_edges(), 0, "{scene}, {i}");
            }
            near(
                all.volume() + common.volume(),
                solid.volume() + tool.volume(),
                1e-4,
            );
            near(rest.volume() + common.volume(), solid.volume(), 1e-4);
            solid = if i % 4 == 0 { all } else { rest };
        }
    }
}
