use algorithms::clustering::kmeans::cell_2d;
use algorithms::shapes::delaunay::{
    Triangulation, above_bowl, area_and_middle, circle, even_out, good_order,
};
use algorithms::shapes::predicates::{in_circle, turn};
use algorithms::statistic::random::Pcg32;
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

type Points = Vec<[f64; 2]>;

fn scattered(count: usize, seed: u64) -> Points {
    let mut random = Pcg32::new(seed);
    let mut unit = || random.unit();
    (0..count).map(|_| [unit(), unit()]).collect()
}

fn grid(columns: usize, rows: usize, step: f64) -> Points {
    let cell = |i: usize| [(i % columns) as f64 * step, (i / columns) as f64 * step];
    (0..columns * rows).map(cell).collect()
}

fn on_a_circle(count: usize) -> Points {
    let angle = |i| TAU * f64::from(i) / count as f64;
    (0..count as u32)
        .map(|i| angle(i).sin_cos().into())
        .collect()
}

/// Point sets that break careless programs.
fn nasty() -> Vec<(&'static str, Points)> {
    let twice = |points: Points| [points.clone(), points].concat();
    let line = |i: i32| [0.1 * f64::from(i), 0.3 * f64::from(i)];
    let mut with_middle = on_a_circle(64);
    with_middle.push([0.0, 0.0]);
    let mut almost_a_line: Points = (0..40).map(line).collect();
    almost_a_line.push([2.0, 6.0 + 1e-12]);
    // A row and a column. In a bad order, each new point has to replace many triangles.
    let cross = (0..50).map(|i| 0.03 * f64::from(i) - 0.7);
    let cross = cross
        .flat_map(|x| [[x, 0.0], [2.0 + 0.001 * x, x]])
        .collect();
    let clusters = scattered(300, 5).into_iter().enumerate();
    let clusters = clusters.map(|(i, p)| {
        let far = [0.0, 1e6, -3e9][i % 3];
        [far + 1e-3 * p[0], 1e-3 * p[1] - far]
    });
    vec![
        ("grid", grid(17, 13, 1.0)),
        ("grid with rounded numbers", grid(12, 12, 0.1)),
        ("circle", on_a_circle(100)),
        ("circle with its middle", with_middle),
        ("grid twice", twice(grid(7, 7, 0.1))),
        ("one place", vec![[0.3, -0.7]; 9]),
        ("two places", twice(vec![[1.0, 2.0], [3.0, 4.0]])),
        ("line", (-20..20).map(line).collect()),
        ("line twice", twice((0..30).map(line).collect())),
        ("almost a line", almost_a_line),
        ("cross", cross),
        ("clusters", clusters.collect()),
        (
            "huge",
            scattered(50, 6)
                .iter()
                .map(|p| p.map(|x| 1e60 * x))
                .collect(),
        ),
        ("tiny", grid(6, 6, 1e-60)),
        ("triangle", vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
        ("two points", vec![[0.0, 0.0], [1.0, 0.0]]),
        ("one point", vec![[0.0, -0.0]]),
        ("nothing", Vec::new()),
    ]
}

/// The hull with a method that has nothing to do with triangles (Andrew, 1979).
fn hull(points: &[[f64; 2]]) -> Points {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    sorted.dedup();
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut out: Points = Vec::new();
        for p in points {
            while out.len() > 1 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut sorted.iter().copied());
    out.extend(half(&mut sorted.iter().rev().copied()));
    out
}

/// Checks everything that has to be true for triangles between points. `rule` also asks for empty
/// circles.
fn check(name: &str, triangulation: &Triangulation, rule: bool) {
    let points = triangulation.points();
    let triangles: Vec<_> = triangulation.triangles().collect();
    let places: BTreeSet<_> = points
        .iter()
        .map(|p| p.map(|x| (x + 0.0).to_bits()))
        .collect();
    let wanted = hull(points);
    if wanted.len() < 3 {
        assert!(triangles.is_empty(), "{name}");
        return;
    }
    // Each triangle turns left, and each side belongs to one triangle in each direction.
    let mut sides = HashMap::new();
    let mut used = BTreeSet::new();
    for &t in &triangles {
        let [a, b, c] = t.map(|i| points[i]);
        assert!(turn(a, b, c) > 0.0, "{name}");
        for k in 0..3 {
            assert!(
                sides
                    .insert((t[k], t[(k + 1) % 3]), t[(k + 2) % 3])
                    .is_none(),
                "{name}"
            );
            used.insert(points[t[k]].map(|x| (x + 0.0).to_bits()));
        }
    }
    assert_eq!(used, places, "{name}");
    let border = sides
        .keys()
        .filter(|&&(a, b)| !sides.contains_key(&(b, a)))
        .count();
    let edges = (sides.len() + border) / 2;
    // Euler: points − edges + triangles is 1 for a shape without holes.
    assert_eq!(places.len() + triangles.len(), edges + 1, "{name}");
    assert_eq!(triangles.len(), 2 * places.len() - 2 - border, "{name}");
    assert_eq!(edges, 3 * places.len() - 3 - border, "{name}");
    let ring = triangulation.hull();
    assert_eq!(ring.len(), border, "{name}");
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        assert!(
            sides.contains_key(&(a, b)) && !sides.contains_key(&(b, a)),
            "{name}"
        );
    }
    let area = |corners: &[[f64; 2]]| area_and_middle(corners).map_or(0.0, |(area, _)| area);
    let sum: f64 = triangles.iter().map(|t| area(&t.map(|i| points[i]))).sum();
    let whole = area(&wanted);
    let size = points.as_flattened().iter();
    let size = size.fold(0.0, |m: f64, x| m.max(x.abs()));
    assert!(
        (sum - whole).abs() <= 1e-13 * size * size,
        "{name}: {sum}, {whole}"
    );
    if !rule {
        return;
    }
    // If no two neighbors break the rule, then no triangle does (Delaunay, 1934).
    for (&(a, b), &c) in &sides {
        if let Some(&d) = sides.get(&(b, a)) {
            let [a, b, c, d] = [a, b, c, d].map(|i| points[i]);
            assert!(in_circle(a, b, c, d) <= 0.0, "{name}");
        }
    }
    // The same question directly, as long as there are few points.
    if triangles.len() * points.len() < 10_000 {
        for t in &triangles {
            let [a, b, c] = t.map(|i| points[i]);
            assert!(
                points.iter().all(|&p| in_circle(a, b, c, p) <= 0.0),
                "{name}"
            );
        }
    }
}

#[test]
fn no_circle_has_a_point_inside() {
    for (name, points) in nasty() {
        check(name, &Triangulation::new(&points).unwrap(), true);
        // And in the order in which they come.
        let mut one_by_one = Triangulation::default();
        for &p in &points {
            let at = one_by_one.insert(p).unwrap();
            let first = points.iter().position(|&q| q == p).unwrap();
            assert_eq!(at, first, "{name}");
        }
        check(name, &one_by_one, true);
    }
    for count in 0..60 {
        let points = scattered(count, count as u64);
        check("scattered", &Triangulation::new(&points).unwrap(), true);
        // On a coarse grid, many points are the same, on one line or on one circle.
        let coarse: Points = points
            .iter()
            .map(|p| p.map(|x| (6.0 * x).floor()))
            .collect();
        check("coarse", &Triangulation::new(&coarse).unwrap(), true);
    }
    check(
        "many",
        &Triangulation::new(&scattered(10_000, 1)).unwrap(),
        true,
    );
}

#[test]
fn every_step_keeps_the_rule() {
    let mut triangulation = Triangulation::default();
    for p in scattered(80, 11).into_iter().chain(grid(6, 6, 0.2)) {
        // The triangles that go are the ones with a circle around the point.
        let before: BTreeSet<_> = triangulation.triangles().collect();
        let gone: BTreeSet<_> = triangulation.around(p).into_iter().collect();
        let way = triangulation.way_to(p);
        triangulation.insert(p).unwrap();
        check("step", &triangulation, true);
        let after: BTreeSet<_> = triangulation.triangles().collect();
        let new = triangulation.points().len() - 1;
        assert!(before.difference(&after).eq(gone.iter()));
        assert!(after.difference(&before).all(|t| t.contains(&new)));
        // A point inside of the hull is in the last triangle of the way.
        let inside = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| triangulation.points()[i]);
            turn(a, b, p) >= 0.0 && turn(b, c, p) >= 0.0 && turn(c, a, p) >= 0.0
        };
        assert_eq!(way.last().is_some_and(inside), before.iter().any(inside));
    }
}

/// Triangles on the way to a point, and triangles that each point replaces, on average.
fn work(points: &[[f64; 2]], order: impl Iterator<Item = usize>) -> [f64; 2] {
    let mut triangulation = Triangulation::default();
    let mut sum = [0, 0];
    for (turn, i) in order.enumerate() {
        // `around` looks at all triangles, which would take too long for every point.
        if turn % 16 == 0 {
            sum[0] += triangulation.way_to(points[i]).len();
            sum[1] += triangulation.around(points[i]).len();
        }
        triangulation.insert(points[i]).unwrap();
    }
    sum.map(|n| 16.0 * n as f64 / points.len() as f64)
}

#[test]
fn a_point_costs_the_same_however_many_there_are() {
    let in_good_order = |points: &Points| {
        let order = good_order(points);
        assert_eq!(order.iter().collect::<BTreeSet<_>>().len(), points.len());
        work(points, order.into_iter().map(|i| i as usize))
    };
    let row = |i: u32| [[f64::from(i), 0.0], [2000.0, f64::from(i) - 500.0]];
    let row_and_column: Points = (0..1000).flat_map(row).collect();
    let [small, large, hard] =
        [&scattered(400, 2), &scattered(8000, 2), &row_and_column].map(in_good_order);
    println!("{small:?} {large:?} {hard:?}");
    for [way, gone] in [small, large, hard] {
        assert!(way < 5.0 && gone < 8.0, "{way} {gone}");
    }
    // From left to right, the points of the row and the column cost much more.
    let mut order: Vec<_> = (0..2000).collect();
    order.sort_by(|&a, &b| row_and_column[a].partial_cmp(&row_and_column[b]).unwrap());
    let [_, gone] = work(&row_and_column, order.into_iter());
    println!("{gone}");
    assert!(gone > 50.0, "{gone}");
}

/// The volume between the bowl z = x² + y² and the triangles between the points on it.
fn volume(triangulation: &Triangulation) -> f64 {
    let corners = |t: [usize; 3]| t.map(|i| triangulation.points()[i]);
    triangulation
        .triangles()
        .map(|t| above_bowl(corners(t)))
        .sum()
}

#[test]
fn the_volume_above_the_bowl_is_the_integral() {
    let far = |[x, y]: [f64; 2]| x * x + y * y;
    let corners = [[-0.3, 0.2], [1.1, 0.4], [0.5, 1.7]];
    let [a, b, c] = corners;
    let area = 0.5 * turn(a, b, c);
    // Middles of small triangles. Half of them stand on their tip.
    let n = 400;
    let mut mean = 0.0;
    for i in 0..n {
        for j in 0..n - i {
            for third in [1.0, 2.0] {
                let [u, v] = [i, j].map(|k| (f64::from(k) + third / 3.0) / f64::from(n));
                if u + v < 1.0 {
                    let weights = [1.0 - u - v, u, v];
                    let mix = |k: usize| (0..3).map(|i| weights[i] * corners[i][k]).sum();
                    let sheet: f64 = (0..3).map(|i| weights[i] * far(corners[i])).sum();
                    mean += (sheet - far([mix(0), mix(1)])) / f64::from(n * n);
                }
            }
        }
    }
    let found = above_bowl(corners);
    assert!((found - area * mean).abs() < 1e-4 * found, "{found}");
}

#[test]
fn flips_lead_to_the_same_triangles_and_never_make_the_smallest_angle_smaller() {
    let mut sets = nasty();
    sets.extend((3..40).map(|n| ("scattered", scattered(n, 100 + n as u64))));
    for (name, points) in sets {
        let mut triangulation = Triangulation::from_left_to_right(&points).unwrap();
        check(name, &triangulation, false);
        let mut angle = triangulation.smallest_angle().unwrap_or(0.0);
        let mut above = volume(&triangulation);
        // The areas of triangles that are almost a line are only rounding.
        let far = |p: &[f64; 2]| (p[0] - points[0][0]).hypot(p[1] - points[0][1]);
        let rounding = 1e-14 * points.iter().map(far).fold(0.0, f64::max).powi(4);
        let mut flips = 0;
        while let Some([a, _, c, _]) = triangulation.flip_next() {
            let new = triangulation
                .triangles()
                .filter(|t| t.contains(&a) && t.contains(&c));
            assert_eq!(new.count(), 2, "{name}");
            let next = triangulation.smallest_angle().unwrap();
            assert!(next >= angle * (1.0 - 1e-12), "{name}: {angle} {next}");
            angle = next;
            let less = volume(&triangulation);
            let most = above * (1.0 + 1e-12) + rounding;
            assert!(less <= most, "{name}: {above} {less}");
            above = less;
            flips += 1;
        }
        // At most one flip for each pair of points.
        assert!(2 * flips <= points.len() * points.len(), "{name}: {flips}");
        check(name, &triangulation, true);
        if name == "scattered" {
            let sorted = |t: &Triangulation| -> BTreeSet<_> {
                let turned = |[a, b, c]: [usize; 3]| [[a, b, c], [b, c, a], [c, a, b]];
                t.triangles().map(|t| turned(t).into_iter().min()).collect()
            };
            let direct = Triangulation::new(&points).unwrap();
            assert_eq!(sorted(&triangulation), sorted(&direct));
        }
    }
}

#[test]
fn cells_are_what_a_search_through_all_points_finds() {
    let (low, high) = ([-0.5, -0.25], [1.5, 1.25]);
    let mut sets = vec![
        ("scattered", scattered(150, 21)),
        ("grid", grid(9, 9, 0.125)),
        ("circle", on_a_circle(12)),
        ("line", (0..9).map(|i| [0.1 * f64::from(i), 0.2]).collect()),
        ("two", vec![[0.0, 0.0], [1.0, 1.0]]),
        ("one", vec![[0.4, 0.4]]),
    ];
    let twice = [scattered(20, 3), scattered(20, 3)].concat();
    sets.push(("twice", twice));
    for (name, points) in sets {
        let cells = Triangulation::new(&points).unwrap().cells(low, high);
        assert_eq!(cells.len(), points.len());
        let mut sum = 0.0;
        for (i, cell) in cells.iter().enumerate() {
            let (area, middle) = area_and_middle(cell).unwrap_or_default();
            let slow = cell_2d(points.as_flattened(), i, low, high);
            let (slow_area, slow_middle) = area_and_middle(&slow).unwrap_or_default();
            assert!(
                (area - slow_area).abs() < 1e-12,
                "{name} {i}: {area} {slow_area}"
            );
            if area > 1e-9 {
                let far = (middle[0] - slow_middle[0]).hypot(middle[1] - slow_middle[1]);
                assert!(far < 1e-9, "{name} {i}");
            }
            sum += area;
        }
        // Together they fill the rectangle, twice if each point is there twice.
        let copies = if name == "twice" { 2.0 } else { 1.0 };
        assert!((sum - copies * 3.0).abs() < 1e-9, "{name}: {sum}");
    }
}

#[test]
fn corners_of_cells_are_middles_of_circles() {
    let points = scattered(60, 4);
    let triangulation = Triangulation::new(&points).unwrap();
    let cells = triangulation.cells([-99.0; 2], [99.0; 2]);
    for t in triangulation.triangles() {
        let (middle, radius) = circle(t.map(|i| points[i]));
        if middle.iter().any(|x| x.abs() > 90.0) {
            continue;
        }
        for i in t {
            let far = |p: &[f64; 2]| (p[0] - middle[0]).hypot(p[1] - middle[1]);
            let nearest = cells[i].iter().map(far).fold(f64::INFINITY, f64::min);
            assert!(nearest < 1e-7 * (1.0 + radius), "{nearest}");
            assert!((far(&points[i]) - radius).abs() < 1e-9 * (1.0 + radius));
        }
    }
}

/// The mean squared distance from all places of the square to their nearest point.
fn spread(points: &[[f64; 2]]) -> f64 {
    let cells = Triangulation::new(points)
        .unwrap()
        .cells([0.0; 2], [1.0; 2]);
    let mut sum = 0.0;
    for (cell, p) in cells.iter().zip(points) {
        for pair in 1..cell.len() - 1 {
            let [a, b, c] = [0, pair, pair + 1].map(|i| [cell[i][0] - p[0], cell[i][1] - p[1]]);
            let area = 0.5 * turn(a, b, c);
            // The integral of a square over a triangle: its corners and its middle.
            let square = |q: [f64; 2]| q[0] * q[0] + q[1] * q[1];
            let whole = [a[0] + b[0] + c[0], a[1] + b[1] + c[1]];
            sum += area / 12.0 * (square(a) + square(b) + square(c) + square(whole));
        }
    }
    sum
}

#[test]
fn evening_out_brings_every_place_closer_to_a_point() {
    let mut points = scattered(100, 9);
    let areas = |points: &[[f64; 2]]| -> Vec<f64> {
        let cells = Triangulation::new(points)
            .unwrap()
            .cells([0.0; 2], [1.0; 2]);
        let areas = cells.iter().map(|cell| area_and_middle(cell).unwrap().0);
        areas.collect()
    };
    let ratio = |areas: Vec<f64>| {
        areas.iter().fold(0.0, |m: f64, &a| m.max(a))
            / areas.iter().fold(1.0, |m: f64, &a| m.min(a))
    };
    let first = ratio(areas(&points));
    let mut before = spread(&points);
    for _ in 0..60 {
        points = even_out(&points, [0.0; 2], [1.0; 2]).unwrap();
        let now = spread(&points);
        assert!(now <= before, "{before} {now}");
        before = now;
    }
    let last = ratio(areas(&points));
    assert!(first > 20.0 && last < 2.0, "{first} {last}");
    // The best that is possible are regular hexagons: 5 / (18 √3 n).
    let best = 5.0 / (18.0 * 3_f64.sqrt() * 100.0);
    assert!(before > best && before < 1.1 * best, "{before} {best}");
}

#[test]
fn numbers_that_cannot_be_computed_are_an_error() {
    for x in [f64::NAN, f64::INFINITY, 1e70, -1e70, 1e-70, 5e-324] {
        assert!(Triangulation::new(&[[0.0, 0.0], [1.0, x]]).is_err());
        assert!(Triangulation::from_left_to_right(&[[x, 0.0]]).is_err());
        let mut triangulation = Triangulation::default();
        assert!(triangulation.insert([x, 1.0]).is_err());
        assert!(triangulation.points().is_empty());
    }
}
