use algorithms::more_statistic::Pcg32;
use algorithms::rendering::rasterizer::*;

fn flat(x: f32, y: f32, depth: f32) -> Corner {
    let w = 1.0;
    Corner { x, y, depth, w }
}

/// A net of triangles over the whole picture. In every second round, all corners are pixel centers,
/// so many centers are exactly on a side.
#[test]
fn neighbors_leave_no_gap_and_share_no_pixel() {
    const SIDE: usize = 32;
    let mut random = Pcg32::new(1);
    for round in 0..40 {
        let mut place = |k: usize| match k {
            0 => 0.0,
            4 => SIDE as f32,
            _ if round % 2 == 0 => 8.0 * k as f32 - 2.5 + random.below(6) as f32,
            _ => 8.0 * k as f32 - 3.0 + 6.0 * random.unit_f32(),
        };
        let points: Vec<_> = (0..25).map(|i| [place(i % 5), place(i / 5)]).collect();
        let mut owners = [0; SIDE * SIDE];
        for square in (0..20).filter(|i| i % 5 < 4) {
            let [a, b, c, d] = [square, square + 1, square + 6, square + 5].map(|i| points[i]);
            // One runs clockwise and the other does not, because the order must not matter.
            for corners in [[a, b, c], [a, d, c]] {
                let Some(triangle) = Triangle::new(corners) else {
                    continue;
                };
                let [columns, rows] = triangle.pixels(SIDE, SIDE);
                for (x, y) in rows.flat_map(|y| columns.clone().map(move |x| (x, y))) {
                    let [cx, cy] = [x, y].map(|v| (2 * v as i64 + 1) * STEPS_PER_PIXEL / 2);
                    let values = triangle.edge_values(cx, cy);
                    owners[y * SIDE + x] += i32::from(triangle.owns(values));
                }
            }
        }
        assert!(owners.iter().all(|&n| n == 1), "round {round}: {owners:?}");
    }
}

#[test]
fn weights_give_the_place_back() {
    let mut random = Pcg32::new(2);
    for _ in 0..200 {
        let corners = [(); 3].map(|()| [(); 2].map(|()| random.below(1000) as f32 / 8.0));
        let Some(triangle) = Triangle::new(corners) else {
            continue;
        };
        let place = [random.below(32_000), random.below(32_000)].map(i64::from);
        let weights = triangle.weights(triangle.edge_values(place[0], place[1]));
        let size = weights.iter().fold(1.0_f32, |m, w| m.max(w.abs()));
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5 * size);
        for axis in 0..2 {
            let found = mix(weights, corners.map(|c| c[axis]));
            let exact = place[axis] as f32 / STEPS_PER_PIXEL as f32;
            assert!((found - exact).abs() < 1e-3 * size, "{found} {exact}");
        }
    }
}

/// Picks a point on a triangle in space, and looks what is at its place in the picture.
#[test]
fn perspective_correction_finds_the_point_on_the_surface() {
    let mut random = Pcg32::new(3);
    let mut checked = 0;
    for _ in 0..200 {
        let corners = [(); 3].map(|()| {
            let mut side = || 4.0 * random.unit_f32() - 2.0;
            [side(), side(), 4.0 + side()]
        });
        let parts = [(); 3].map(|()| random.unit_f32() + 0.01);
        let parts = parts.map(|p| p / parts.iter().sum::<f32>());
        let point = [0, 1, 2].map(|axis| mix(parts, corners.map(|c| c[axis])));
        let project = |p: [f32; 3]| [p[0] / p[2], p[1] / p[2]].map(|v| v * 1000.0);
        let picture = corners.map(project);
        let [a, b, c] = picture;
        // The corners snap to 1/256 pixel, which matters for triangles that look like a line.
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 50_000.0 {
            continue;
        }
        let triangle = Triangle::new(picture).unwrap();
        let [x, y] = project(point).map(|v| (v * STEPS_PER_PIXEL as f32).round() as i64);
        let weights = triangle.weights(triangle.edge_values(x, y));
        let found = with_perspective(weights, corners.map(|c| 1.0 / c[2]));
        let close = |i: usize| (found[i] - parts[i]).abs() < 2e-3;
        assert!((0..3).all(close), "{found:?} {parts:?}");
        checked += 1;
    }
    assert!(checked > 100, "{checked}");
}

#[test]
fn more_samples_measure_the_area_better() {
    let mut random = Pcg32::new(4);
    let triangles: Vec<[[f32; 2]; 3]> = (0..100)
        .map(|_| [(); 3].map(|()| [(); 2].map(|()| 16.0 * random.unit_f32())))
        .collect();
    let error = |samples| {
        let square = |p: &[[f32; 2]; 3]| {
            let mut canvas = Canvas::new(16, 16, samples, [0.0; 3]);
            canvas.draw(p.map(|[x, y]| flat(x, y, 0.0)), |_| [1.0; 3]);
            let covered: f32 = (0..256).map(|i| canvas.color(i % 16, i / 16)[0]).sum();
            let cross = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
            (covered - 0.5 * cross.abs()).powi(2)
        };
        (triangles.iter().map(square).sum::<f32>() / 100.0).sqrt()
    };
    let [one, four, eight] = [Samples::One, Samples::Four, Samples::Eight].map(error);
    assert!(
        one < 2.0 && four < 0.6 * one && eight < 0.8 * four,
        "{one} {four} {eight}"
    );
}

#[test]
fn the_closest_triangle_wins_in_any_order() {
    // Two triangles that go through each other.
    let first = [
        flat(0.0, 0.0, 0.1),
        flat(20.0, 2.0, 0.9),
        flat(3.0, 20.0, 0.4),
    ];
    let second = [
        flat(20.0, 20.0, 0.2),
        flat(0.0, 18.0, 0.8),
        flat(18.0, 0.0, 0.3),
    ];
    let draw = |order: [([Corner; 3], f32); 2]| -> Vec<_> {
        let mut canvas = Canvas::new(20, 20, Samples::Four, [0.0; 3]);
        for (corners, color) in order {
            canvas.draw(corners, |_| [color; 3]);
        }
        (0..400).map(|i| canvas.color(i % 20, i / 20)[0]).collect()
    };
    let picture = draw([(first, 1.0), (second, 2.0)]);
    assert_eq!(picture, draw([(second, 2.0), (first, 1.0)]));
    assert!(picture.contains(&1.0) && picture.contains(&2.0));
}

#[test]
fn strange_triangles_draw_nothing() {
    let line = [[0.0, 0.0], [4.0, 4.0], [8.0, 8.0]];
    assert_eq!(Triangle::new(line), None);
    for bad in [f32::NAN, f32::INFINITY, 1e9] {
        assert_eq!(Triangle::new([[0.0, 0.0], [bad, 1.0], [0.0, 5.0]]), None);
    }
    let mut canvas = Canvas::new(8, 8, Samples::One, [0.0; 3]);
    let is_all = |canvas: &Canvas, v: f32| (0..64).all(|i| canvas.color(i % 8, i / 8) == [v; 3]);
    let outside = [[-9.0, -9.0], [-1.0, -9.0], [-9.0, -1.0]];
    canvas.draw(outside.map(|[x, y]| flat(x, y, 0.0)), |_| [1.0; 3]);
    let mut behind = [[0.0, 0.0], [8.0, 0.0], [0.0, 8.0]].map(|[x, y]| flat(x, y, 0.0));
    behind[1].w = -1.0;
    canvas.draw(behind, |_| [1.0; 3]);
    assert!(is_all(&canvas, 0.0));
    assert_eq!(canvas.depth(3, 3), f32::INFINITY);
    // A triangle that is much larger than the picture covers all of it.
    let huge = [[-1e5, -1e5], [1e6, 0.0], [0.0, 1e6]];
    canvas.draw(huge.map(|[x, y]| flat(x, y, 0.0)), |_| [1.0; 3]);
    assert!(is_all(&canvas, 1.0));
    canvas.clear([0.5; 3]);
    assert!(is_all(&canvas, 0.5) && canvas.depth(0, 0) == f32::INFINITY);
}
