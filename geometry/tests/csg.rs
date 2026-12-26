//! Union, intersection and difference of closed meshes.

mod common;

use common::{assert_near, moved};
use geometry::{
    csg_difference, csg_intersection, csg_union, CsgCut, CsgOp, GeometryError, TriMesh,
};
use std::f32::consts::PI;

fn cube() -> TriMesh {
    TriMesh::cuboid([0.5; 3])
}

/// Checks the three results against each other. All must be closed, and their volumes must add up.
fn check(name: &str, a: &TriMesh, b: &TriMesh, both: f32, tolerance: f32) {
    let (va, vb) = (a.volume(), b.volume());
    for (op, result, want) in [
        ("union", csg_union(a, b), va + vb - both),
        ("intersection", csg_intersection(a, b), both),
        ("difference", csg_difference(a, b), va - both),
        ("other difference", csg_difference(b, a), vb - both),
    ] {
        let mesh = result.unwrap_or_else(|e| panic!("{name}, {op}: {e}"));
        assert_eq!(mesh.open_edges(), 0, "{name}, {op}");
        assert_near(&format!("{name}, {op}"), mesh.volume(), want, tolerance);
    }
}

#[test]
fn two_boxes_that_overlap_at_a_corner() {
    check(
        "corner",
        &cube(),
        &moved(&cube(), [0.4, 0.3, 0.2]),
        0.6 * 0.7 * 0.8,
        1e-4,
    );
}

#[test]
fn a_ball_in_the_side_of_a_box() {
    // Half of the ball is inside, because its middle is on the face of the box.
    let ball = TriMesh::icosphere(0.3, 3);
    check(
        "half ball",
        &cube(),
        &moved(&ball, [0.5, 0.013, 0.021]),
        0.5 * ball.volume(),
        3e-4,
    );
}

#[test]
fn a_ball_on_a_corner_of_the_box() {
    let ball = TriMesh::icosphere(0.5, 4);
    check(
        "eighth",
        &cube(),
        &moved(&ball, [0.5; 3]),
        ball.volume() / 8.0,
        2e-3,
    );
}

#[test]
fn a_hole_drilled_through_a_box() {
    let drill = TriMesh::cylinder(0.2, 2.0, 64);
    let area = drill.volume() / 4.0;
    check("drill", &cube(), &drill, area, 1e-4);
    // The hole adds its wall and removes two disks.
    let result = csg_difference(&cube(), &drill).unwrap();
    assert_near(
        "surface",
        result.area(),
        6.0 + 2.0 * PI * 0.2 - 2.0 * PI * 0.04,
        5e-3,
    );
}

#[test]
fn two_rings_through_each_other() {
    let ring = TriMesh::torus(1.0, 0.3, 120, 60);
    let turned = ring.map_positions(|[x, y, z]| [x, -z, y]);
    // Like two links of a chain, without touching.
    check("chain", &ring, &moved(&turned, [1.0, 0.0, 0.0]), 0.0, 1e-3);
    let crossing = moved(&turned, [0.5, 0.0, 0.0]);
    let both = csg_intersection(&ring, &crossing).unwrap().volume();
    // Count points that are in both rings, from the formula of a ring.
    let ring_at = |x: f32, y: f32, z: f32| (x.hypot(z) - 1.0).hypot(y) < 0.3;
    let step = 0.01;
    let mut count = 0;
    for i in -140..200 {
        for j in -40..40 {
            for k in -40..40 {
                let [x, y, z] = [i, j, k].map(|v| (v as f32 + 0.5) * step);
                count += usize::from(ring_at(x, y, z) && ring_at(x - 0.5, z, -y));
            }
        }
    }
    assert_near(
        "rings, counted",
        both,
        count as f32 * step.powi(3),
        0.02 * both,
    );
    check("rings", &ring, &crossing, both, 1e-3);
}

#[test]
fn faces_in_the_same_plane() {
    check(
        "same height",
        &cube(),
        &moved(&cube(), [0.5, 0.0, 0.0]),
        0.5,
        1e-4,
    );
    check(
        "side by side",
        &cube(),
        &moved(&cube(), [1.0, 0.0, 0.0]),
        0.0,
        1e-4,
    );
    check(
        "small one inside a corner",
        &cube(),
        &moved(&TriMesh::cuboid([0.25; 3]), [0.25; 3]),
        0.125,
        1e-4,
    );
    check("the same box twice", &cube(), &cube(), 1.0, 1e-4);
    let ball = TriMesh::icosphere(0.5, 2);
    check("the same ball twice", &ball, &ball, ball.volume(), 1e-4);
}

#[test]
fn one_inside_the_other_and_far_apart() {
    let small = TriMesh::icosphere(0.2, 2);
    check("inside", &cube(), &small, small.volume(), 1e-5);
    check("apart", &cube(), &moved(&small, [5.0, 0.0, 0.0]), 0.0, 1e-5);
    assert_eq!(
        csg_intersection(&cube(), &moved(&small, [5.0, 0.0, 0.0]))
            .unwrap()
            .num_triangles(),
        0
    );
}

#[test]
fn results_can_be_cut_again() {
    let mut shape =
        csg_intersection(&TriMesh::cuboid([0.5; 3]), &TriMesh::icosphere(0.65, 3)).unwrap();
    let before = shape.volume();
    for turn in 0..3 {
        let drill = TriMesh::cylinder(0.25, 1.0, 24).map_positions(|[x, y, z]| match turn {
            0 => [x, y, z],
            1 => [y, z, x],
            _ => [z, x, y],
        });
        shape = csg_difference(&shape, &drill).unwrap();
        assert_eq!(shape.open_edges(), 0, "cut {turn}");
    }
    assert!(shape.volume() > 0.3 * before && shape.volume() < 0.7 * before);
}

#[test]
fn size_and_direction_of_the_faces_do_not_matter() {
    for size in [1e-3, 1.0, 1e3] {
        let big = |m: &TriMesh| m.map_positions(|p| p.map(|v| v * size));
        let (a, b) = (big(&cube()), big(&moved(&cube(), [0.4, 0.3, 0.2])));
        let v = csg_intersection(&a, &b).unwrap().volume() / size.powi(3);
        assert_near(&format!("size {size}"), v, 0.336, 1e-3);
    }
    let mut inside_out = moved(&cube(), [0.4, 0.3, 0.2]);
    for t in &mut inside_out.indices {
        t.swap(1, 2);
    }
    let v = csg_intersection(&cube(), &inside_out).unwrap().volume();
    assert_near("inside out", v, 0.336, 1e-4);
}

#[test]
fn open_and_empty_meshes_are_errors() {
    let mut open = cube();
    open.indices.pop();
    assert!(matches!(
        csg_union(&cube(), &open),
        Err(GeometryError::NonManifold(_))
    ));
    assert!(matches!(
        csg_union(&TriMesh::new(), &cube()),
        Err(GeometryError::EmptyInput)
    ));
}

/// Cuts a piece out and glues it back, again and again. Rounding leaves faces that almost lie in
/// one plane, which is the hardest case. A cut may give up, but it must never return a hole.
#[test]
fn a_result_is_closed_or_an_error() {
    let mut glued = [0; 6];
    for turn in 0..40 {
        let (sin, cos) = (0.02 * turn as f32).sin_cos();
        let mut tool = cube();
        for p in &mut tool.positions {
            let [x, y, z] = *p;
            *p = [cos * x - sin * z + 0.5, y + 0.75, sin * x + cos * z + 0.25];
        }
        let mut block = TriMesh::cuboid([1.0; 3]);
        for count in &mut glued {
            let Ok(cut) = CsgCut::new(&block, &tool) else {
                break;
            };
            let [rest, piece] = [CsgOp::Difference, CsgOp::Intersection].map(|op| cut.result(op));
            assert_eq!(rest.open_edges() + piece.open_edges(), 0, "turn {turn}");
            let Ok(whole) = csg_union(&rest, &piece) else {
                break;
            };
            assert_eq!(whole.open_edges(), 0, "turn {turn}");
            assert_near(&format!("turn {turn}"), whole.volume(), 8.0, 1e-3);
            block = whole;
            *count += 1;
        }
    }
    assert!(glued[0] >= 36, "{glued:?}");
}
