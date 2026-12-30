//! The cut through a mesh and the areas inside of loops.

use algorithms::shapes::slicing::parts::Part;
use algorithms::shapes::slicing::regions::{Loop, area, covered, distance, grow, sides, winding};
use algorithms::shapes::slicing::{Mesh, SliceError, cut, outline, outlines};
use algorithms::statistic::Pcg32;
use std::f64::consts::PI;

fn near(a: f64, b: f64, error: f64) {
    assert!((a - b).abs() <= error, "{a} is not {b}");
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Loop {
    vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
}

/// Area of a polygon with equal sides and its corners on a circle.
fn round_area(radius: f64, corners: usize) -> f64 {
    0.5 * corners as f64 * radius * radius * (2.0 * PI / corners as f64).sin()
}

#[test]
fn a_box_a_cylinder_and_a_tube_have_the_area_of_their_formula() {
    let block = Mesh::blocks(&[0.0, 20.0], &[0.0, 10.0], &[0.0, 6.0], |_| true);
    let cylinder = Mesh::revolve(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]], 64);
    let tube = Mesh::revolve(&[[7.0, 0.0], [10.0, 0.0], [10.0, 6.0], [7.0, 6.0]], 64);
    let ring = round_area(10.0, 64) - round_area(7.0, 64);
    for (mesh, loops, expected) in [
        (&block, 1, 200.0),
        (&cylinder, 1, round_area(10.0, 64)),
        (&tube, 2, ring),
    ] {
        near(mesh.volume(), 6.0 * expected, 1e-9);
        for z in [0.1, 3.0, 5.9] {
            let found = outline(mesh, z);
            assert!(found.open.is_empty());
            assert_eq!(found.closed.len(), loops);
            near(area(&found.closed), expected, 1e-9);
        }
    }
    // Around the part counterclockwise, around the hole clockwise.
    let mut signs: Vec<_> = outline(&tube, 3.0)
        .closed
        .iter()
        .map(|l| area(std::slice::from_ref(l)))
        .collect();
    signs.sort_by(f64::total_cmp);
    near(signs[0], -round_area(7.0, 64), 1e-9);
    near(signs[1], round_area(10.0, 64), 1e-9);
}

#[test]
fn all_loops_close_and_the_layers_add_up_to_the_volume() {
    for (name, part) in Part::ALL {
        for degrees in [0.0, 13.0, 45.0, 90.0, 137.0, 180.0] {
            let mesh = part.mesh().tilted(degrees);
            let layers = outlines(&mesh, 0.1).unwrap();
            let volume: f64 = layers.iter().map(|loops| 0.1 * area(loops)).sum();
            near(volume / mesh.volume(), 1.0, 0.01);
            assert!(mesh.volume() > 1000.0, "{name}");
        }
    }
}

#[test]
fn a_plane_through_corners_is_no_special_case() {
    // Four of the six corners of an octahedron lie exactly in this plane.
    let points = vec![
        [1.0, 0.0, 1.0],
        [0.0, 1.0, 1.0],
        [-1.0, 0.0, 1.0],
        [0.0, -1.0, 1.0],
        [0.0, 0.0, 2.0],
        [0.0, 0.0, 0.0],
    ];
    let triangles = (0..4)
        .flat_map(|i| [[i, (i + 1) % 4, 4], [(i + 1) % 4, i, 5]])
        .collect();
    let mesh = Mesh { points, triangles };
    near(mesh.volume(), 4.0 / 3.0, 1e-12);
    let found = outline(&mesh, 1.0);
    assert!(found.open.is_empty());
    near(area(&found.closed), 2.0, 1e-12);
    // At the tips, nothing is left.
    assert!(outline(&mesh, 2.0).closed.is_empty());
    assert!(outline(&mesh, 0.0).closed.is_empty());
}

#[test]
fn a_missing_triangle_is_reported() {
    let mut mesh = Part::Pot.mesh();
    let gone = cut(&mesh, 15.0)[3].triangle;
    mesh.triangles.remove(gone);
    let found = outline(&mesh, 15.0);
    assert_eq!((found.closed.len(), found.open.len()), (1, 1));
    assert!(matches!(outlines(&mesh, 1.0), Err(SliceError::Open { .. })));
    assert!(outlines(&Part::Pot.mesh(), 0.0).is_err());
    assert!(outlines(&Mesh::default(), 0.2).is_err());
}

#[test]
fn moving_the_sides_gives_the_area_of_the_formula() {
    let square = rectangle([0.0, 20.0], [0.0, 10.0]);
    for by in [-4.0, -1.5, 0.0, 0.7, 3.0] {
        let expected = (20.0 + 2.0 * by) * (10.0 + 2.0 * by);
        near(
            area(&grow(std::slice::from_ref(&square), by)),
            expected,
            1e-6,
        );
    }
    assert!(grow(&[square], -5.1).is_empty());

    // The sides of a polygon around a circle stay at the same distance from its middle.
    let circle = outline(
        &Mesh::revolve(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]], 48),
        2.0,
    )
    .closed;
    let step = PI / 48.0;
    for by in [-9.0, -2.5, 2.5] {
        let middle = 10.0 * step.cos() + by;
        near(
            area(&grow(&circle, by)),
            48.0 * step.tan() * middle * middle,
            1e-6,
        );
    }
    assert!(grow(&circle, -10.0).is_empty());
}

#[test]
fn a_wall_around_a_hole_moves_into_the_part() {
    let mut hole = rectangle([4.0, 8.0], [4.0, 8.0]);
    hole.reverse();
    let frame = [rectangle([0.0, 12.0], [0.0, 12.0]), hole];
    near(area(&grow(&frame, -1.0)), 100.0 - 36.0, 1e-6);
    near(area(&grow(&frame, 1.0)), 196.0 - 4.0, 1e-6);
    // From here on, both borders meet, or the hole is gone.
    assert!(grow(&frame, -2.01).is_empty());
    assert_eq!(grow(&frame, 2.01).len(), 1);
}

#[test]
fn a_narrow_bridge_breaks_and_leaves_two_areas() {
    let dumbbell = vec![
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 4.0],
        [20.0, 4.0],
        [20.0, 0.0],
        [30.0, 0.0],
        [30.0, 10.0],
        [20.0, 10.0],
        [20.0, 6.0],
        [10.0, 6.0],
        [10.0, 10.0],
        [0.0, 10.0],
    ];
    assert_eq!(grow(std::slice::from_ref(&dumbbell), -0.9).len(), 1);
    let halves = grow(&[dumbbell], -1.5);
    assert_eq!(halves.len(), 2);
    near(area(&halves), 2.0 * 49.0, 1e-6);
}

/// A loop that may cross itself.
fn scribble(random: &mut Pcg32, corners: usize) -> Loop {
    (0..corners)
        .map(|_| [10.0 * random.unit(), 10.0 * random.unit()])
        .collect()
}

/// A loop around a middle that does not cross itself.
fn star(random: &mut Pcg32, corners: usize) -> Loop {
    (0..corners)
        .map(|i| {
            let angle = 2.0 * PI * i as f64 / corners as f64;
            let far = 3.0 + 6.0 * random.unit();
            [far * angle.cos(), far * angle.sin()]
        })
        .collect()
}

#[test]
fn the_border_of_a_scribble_has_the_same_inside() {
    let mut random = Pcg32::new(7);
    for _ in 0..150 {
        let loops = [scribble(&mut random, 9), scribble(&mut random, 5)];
        let border = covered(&loops);
        for _ in 0..200 {
            let place = [12.0 * random.unit() - 1.0, 12.0 * random.unit() - 1.0];
            let number = winding(&border, place);
            assert_eq!(
                number,
                i32::from(winding(&loops, place) > 0),
                "{place:?} in {loops:?}"
            );
        }
    }
}

/// Distance from a place to the nearest side.
fn to_border(loops: &[Loop], p: [f64; 2]) -> f64 {
    sides(loops)
        .map(|[a, b]| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
            let t = t.clamp(0.0, 1.0);
            distance(p, [a[0] + t * d[0], a[1] + t * d[1]])
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn moved_sides_keep_their_distance_from_the_old_border() {
    let mut random = Pcg32::new(11);
    for round in 0..400 {
        let shape = [star(&mut random, 12)];
        let by = 0.2 + 1.8 * random.unit();
        let (small, large) = (grow(&shape, -by), grow(&shape, by));
        for _ in 0..100 {
            let place = [20.0 * random.unit() - 10.0, 20.0 * random.unit() - 10.0];
            let inside = winding(&shape, place) > 0;
            let far = to_border(&shape, place);
            // A sharp corner reaches at most twice as far as the sides next to it.
            let (surely, maybe) = (far > 2.0 * by, far >= by - 1e-6);
            let (in_small, in_large) = (winding(&small, place) > 0, winding(&large, place) > 0);
            assert!(!in_small || (inside && maybe), "round {round}, {place:?}");
            assert!(in_small || !(inside && surely), "round {round}, {place:?}");
            assert!(
                in_large || !(inside || far < by),
                "round {round}, {place:?}"
            );
            assert!(!in_large || inside || !surely, "round {round}, {place:?}");
        }
    }
}
