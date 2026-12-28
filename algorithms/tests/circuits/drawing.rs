use algorithms::circuits::drawing::*;
use algorithms::more_statistic::Pcg32;
use std::f64::consts::{PI, TAU};

const VIEWS: [View; 4] = [View::FRONT, View::TOP, View::RIGHT, View::LEFT];

fn cuboid(x: f64, y: f64, z: f64) -> Solid {
    Solid::extrude(&[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]], &[], z).unwrap()
}

/// 40 wide, 25 high and 30 deep, with a step at x = 15 and y = 10.
fn step() -> Solid {
    let profile = [
        [0., 0.],
        [40., 0.],
        [40., 10.],
        [15., 10.],
        [15., 25.],
        [0., 25.],
    ];
    Solid::extrude(&profile, &[], 30.0).unwrap()
}

/// 60 × 40 × 10, with a round hole of radius 8 around (20, 15) as a polygon with 24 corners.
fn plate() -> Solid {
    let hole: Vec<_> = (0..24)
        .map(|i| (TAU * f64::from(i) / 24.0).sin_cos())
        .map(|(sin, cos)| [20.0 + 8.0 * cos, 15.0 + 8.0 * sin])
        .collect();
    let outline = [[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
    Solid::extrude(&outline, &[&hole], 10.0).unwrap()
}

/// Lines with rounded ends, the smaller end first, in a fixed order.
fn tidy(lines: &[Line], hidden: bool) -> Vec<[f64; 4]> {
    let mut all: Vec<_> = lines
        .iter()
        .filter(|line| line.hidden == hidden)
        .map(|line| {
            let [mut a, mut b] =
                [line.from, line.to].map(|p| p.map(|x| (1e6 * x).round() / 1e6 + 0.0));
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            [a[0], a[1], b[0], b[1]]
        })
        .collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

fn length(lines: &[Line]) -> f64 {
    lines
        .iter()
        .map(|l| (l.to[0] - l.from[0]).hypot(l.to[1] - l.from[1]))
        .sum()
}

#[test]
fn a_cube_is_a_square_without_hidden_lines() {
    let cube = cuboid(2.0, 2.0, 2.0);
    for view in VIEWS {
        let lines = cube.look(view).lines();
        assert_eq!(lines.len(), 4);
        assert!(lines.iter().all(|line| !line.hidden));
        assert!((length(&lines) - 8.0).abs() < 1e-9);
    }
    // From a corner, three of the twelve edges are behind the cube.
    let picture = cube.look(View::around(0.6, 0.4));
    let lines = picture.lines();
    assert_eq!(tidy(&lines, false).len(), 9);
    assert_eq!(tidy(&lines, true).len(), 3);
}

#[test]
fn a_step_hides_its_corner_from_one_side_only() {
    let step = step();
    assert_eq!(step.look(View::FRONT).lines().len(), 6);
    // The step is a line from the right and from above.
    let right = step.look(View::RIGHT).lines();
    assert_eq!(tidy(&right, true), Vec::<[f64; 4]>::new());
    assert!(tidy(&right, false).contains(&[-30.0, 10.0, 0.0, 10.0]));
    // From the left, the tall part is in front of it.
    let left = step.look(View::LEFT).lines();
    assert_eq!(tidy(&left, true), [[0.0, 10.0, 30.0, 10.0]]);
    assert_eq!(tidy(&left, false).len(), 4);
}

#[test]
fn a_round_hole_has_two_hidden_outlines_and_no_smooth_edges() {
    let plate = plate();
    let front = plate.look(View::FRONT).lines();
    assert!(front.iter().all(|line| !line.hidden));
    let around = 2.0 * 24.0 * 8.0 * (PI / 24.0).sin();
    assert!((length(&front) - 200.0 - around).abs() < 1e-9);
    let top = plate.look(View::TOP).lines();
    assert_eq!(
        tidy(&top, true),
        [[12.0, -10.0, 12.0, 0.0], [28.0, -10.0, 28.0, 0.0]]
    );
    assert_eq!(tidy(&top, false).len(), 4);
}

/// How far a ray from a point to the viewer goes until it hits a face.
fn distance(solid: &Solid, view: View, point: Point, face: usize) -> Option<f64> {
    let normal = solid.normal(face);
    let border = solid.border(face);
    let corners = |step: &[u32; 2]| step.map(|id| solid.points()[id as usize]);
    let dot = |a: Point, b: Point| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let steep = dot(normal, view.toward());
    let away = dot(normal, corners(&border[0])[0]) - dot(normal, point);
    // Count how often the border turns around the point.
    let [x, y, _] = view.project(point);
    let turns: f64 = border
        .iter()
        .map(|step| {
            let [a, b] = corners(step).map(|p| view.project(p));
            let turn = (b[1] - y).atan2(b[0] - x) - (a[1] - y).atan2(a[0] - x);
            (turn + PI).rem_euclid(TAU) - PI
        })
        .sum();
    (steep.abs() > 1e-9 && turns.abs() > PI).then_some(away / steep)
}

#[test]
fn every_piece_of_an_edge_agrees_with_a_ray_to_the_viewer() {
    let mut random = Pcg32::new(1);
    for solid in [step(), plate(), cuboid(3.0, 1.0, 2.0)] {
        for _ in 0..40 {
            let view = View::around(TAU * random.unit(), 3.0 * random.unit() - 1.5);
            let picture = solid.look(view);
            for edge in solid.edges().iter().filter(|edge| picture.draws(edge)) {
                let hidden = picture.hidden(edge);
                let [a, b] = edge.ends.map(|end| solid.points()[end as usize]);
                let at = random.unit();
                // Close to a cut, rounding decides.
                if hidden.iter().flatten().any(|cut| (cut - at).abs() < 1e-4) {
                    continue;
                }
                let covered = hidden.iter().any(|s| s[0] < at && at < s[1]);
                let point = [0, 1, 2].map(|k| a[k] + at * (b[k] - a[k]));
                let hit = (0..solid.faces())
                    .filter_map(|face| distance(&solid, view, point, face))
                    .any(|distance| distance > 1e-6);
                assert_eq!(covered, hit);
            }
        }
    }
}

#[test]
fn the_face_painted_last_is_the_closest() {
    let mut random = Pcg32::new(2);
    let mut hits = 0;
    for solid in [step(), plate()] {
        for _ in 0..40 {
            let view = View::around(TAU * random.unit(), 3.0 * random.unit() - 1.5);
            let order = solid.look(view).painting_order();
            for _ in 0..20 {
                let point = [40.0, 30.0, 10.0].map(|size| size * random.unit());
                let painted = order
                    .iter()
                    .filter_map(|&face| distance(&solid, view, point, face));
                let distances: Vec<_> = painted.collect();
                let closest = distances.iter().copied().fold(f64::MIN, f64::max);
                if let Some(last) = distances.last() {
                    assert!(closest - last < 1e-6);
                    hits += 1;
                }
            }
        }
    }
    assert!(hits > 1000);
}

#[test]
fn visible_and_hidden_pieces_keep_the_length_of_the_edges() {
    let solid = step();
    let picture = solid.look(View::around(0.7, 0.5));
    let edges: f64 = solid
        .edges()
        .iter()
        .map(|edge| {
            let [a, b] = edge
                .ends
                .map(|end| View::around(0.7, 0.5).project(solid.points()[end as usize]));
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum();
    // In a general view, no edge lies on top of another one.
    let error = length(&picture.lines()) - edges;
    assert!(error.abs() < 1e-6, "{error}");
}

#[test]
fn both_projections_put_the_views_at_their_places() {
    let third = step().sheet(Projection::ThirdAngle, 10.0);
    assert_eq!(third.extent, [40.0, 25.0, 30.0]);
    assert_eq!(
        (third.front.corner, third.front.size),
        ([0.0, 0.0], [40.0, 25.0])
    );
    assert_eq!(
        (third.top.corner, third.top.size),
        ([0.0, 35.0], [40.0, 30.0])
    );
    assert_eq!(
        (third.side.corner, third.side.size),
        ([50.0, 0.0], [30.0, 25.0])
    );
    assert_eq!(third.side.view, View::RIGHT);

    let first = step().sheet(Projection::FirstAngle, 10.0);
    assert_eq!(first.top.corner, [0.0, -40.0]);
    assert_eq!(
        (first.side.corner, first.side.view),
        ([50.0, 0.0], View::LEFT)
    );
    // The step is at the same x in the front view and in the top view, and at the same height in
    // the side view.
    for sheet in [&third, &first] {
        let has = |placed: &Placed, line| tidy(&placed.lines, false).contains(&line);
        assert!(has(&sheet.front, [15.0, 10.0, 15.0, 25.0]));
        let bottom = sheet.top.corner[1];
        assert!(has(&sheet.top, [15.0, bottom, 15.0, bottom + 30.0]));
        let side = tidy(&sheet.side.lines, sheet.side.view == View::LEFT);
        assert!(side.contains(&[50.0, 10.0, 80.0, 10.0]));
    }
}

#[test]
fn faces_with_a_gap_or_a_bend_are_an_error() {
    let square = |z: f64| vec![[0.0, 0.0, z], [1.0, 0.0, z], [1.0, 1.0, z], [0.0, 1.0, z]];
    assert_eq!(
        Solid::new(&[vec![square(0.0)]]),
        Err(SolidError::Open { face: 0 })
    );
    let mut bent = square(0.0);
    bent[2][2] = 0.1;
    assert_eq!(
        Solid::new(&[vec![bent]]),
        Err(SolidError::NotFlat { face: 0 })
    );
    assert_eq!(Solid::new(&[vec![]]), Err(SolidError::NotFlat { face: 0 }));
    let flat = Solid::extrude(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], &[], 0.0);
    assert!(flat.is_err());
    // The direction of the outline does not matter.
    let turned = Solid::extrude(&[[0.0, 1.0], [1.0, 0.0], [0.0, 0.0]], &[], 1.0).unwrap();
    assert_eq!((turned.faces(), turned.edges().len()), (5, 9));
}
