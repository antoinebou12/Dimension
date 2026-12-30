//! B-splines against the recursive definition, exact circles and simple geometry.

use algorithms::shapes::b_spline::{Basis, Curve, MOST, Point, SplineError, Surface};
use algorithms::statistic::random::Pcg32;

/// The recursive definition by Cox and de Boor, which is slow but easy to check. 0/0 counts as 0.
fn hat(knots: &[f64], i: usize, degree: usize, t: f64, end: f64) -> f64 {
    if degree == 0 {
        // The end of the curve belongs to the gap before it.
        let holds = if t == end {
            knots[i + 1] == end
        } else {
            knots[i] <= t && t < knots[i + 1]
        };
        return f64::from(u8::from(holds && knots[i] < knots[i + 1]));
    }
    let part = |top: f64, bottom: f64| if bottom > 0.0 { top / bottom } else { 0.0 };
    part(t - knots[i], knots[i + degree] - knots[i]) * hat(knots, i, degree - 1, t, end)
        + part(
            knots[i + degree + 1] - t,
            knots[i + degree + 1] - knots[i + 1],
        ) * hat(knots, i + 1, degree - 1, t, end)
}

/// Many kinds of knots: clamped, even, and random ones with equal knots inside.
fn all_bases() -> Vec<Basis> {
    let mut random = Pcg32::new(4);
    let mut all = Vec::new();
    for degree in 1..=MOST {
        for points in degree + 1..degree + 8 {
            all.push(Basis::clamped(points, degree).unwrap());
            all.push(Basis::even(points, degree).unwrap());
            let mut knots: Vec<f64> = (0..points + degree + 1)
                .map(|_| f64::from(random.below(12)))
                .collect();
            knots.sort_by(f64::total_cmp);
            if let Ok(basis) = Basis::new(degree, knots) {
                all.push(basis);
            }
        }
    }
    all
}

fn places(basis: &Basis) -> Vec<f64> {
    let [start, end] = basis.domain();
    let mut places: Vec<f64> = (0..=40)
        .map(|i| start + (end - start) * f64::from(i) / 40.0)
        .collect();
    places.extend(
        basis
            .knots()
            .iter()
            .filter(|&&k| (start..=end).contains(&k)),
    );
    places
}

fn random_points(count: usize, random: &mut Pcg32) -> Vec<Point> {
    let mut number = || 2.0 * random.unit() - 1.0;
    (0..count)
        .map(|_| [number(), number(), number(), 1.2 + number()])
        .collect()
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn hats_follow_the_definition_and_add_up_to_one() {
    let bases = all_bases();
    // The random knots must include some that really repeat.
    let repeats = |b: &&Basis| {
        let inside = &b.knots()[b.degree() + 1..b.count()];
        inside.windows(2).any(|pair| pair[0] == pair[1])
    };
    assert!(bases.iter().filter(repeats).count() > 5);
    for basis in &bases {
        for t in places(basis) {
            let (first, values) = basis.values(t);
            for i in 0..basis.count() {
                let value = i
                    .checked_sub(first)
                    .and_then(|k| values.get(k))
                    .unwrap_or(&0.0);
                let truth = hat(basis.knots(), i, basis.degree(), t, basis.domain()[1]);
                assert!(
                    (value - truth).abs() < 1e-12,
                    "{basis:?} {t} {i}: {value} {truth}"
                );
                assert!(*value >= 0.0);
            }
            assert!((values.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn slopes_match_small_steps() {
    for basis in all_bases() {
        let [start, end] = basis.domain();
        let step = 1e-6 * (end - start);
        for i in 0..23 {
            let t = start + (end - start) * (f64::from(i) + 0.37) / 23.0;
            let (first, values, slopes) = basis.slopes(t);
            assert_eq!((first, values), basis.values(t));
            assert!(slopes.iter().sum::<f64>().abs() < 1e-9);
            let (before, after) = (basis.values(t - step), basis.values(t + step));
            if (before.0, after.0) != (first, first) {
                continue;
            }
            for (k, slope) in slopes.iter().enumerate() {
                let change = (after.1[k] - before.1[k]) / (2.0 * step);
                assert!(
                    (slope - change).abs() < 1e-4 * (1.0 + change.abs()),
                    "{slope} {change}"
                );
            }
        }
    }
}

#[test]
fn even_cubic_hats_weigh_one_four_one() {
    let basis = Basis::even(8, 3).unwrap();
    let (_, values) = basis.values(0.4);
    for (value, truth) in values.iter().zip([1.0, 4.0, 1.0, 0.0]) {
        assert!((value - truth / 6.0).abs() < 1e-12);
    }
}

#[test]
fn a_single_piece_is_a_bezier_curve() {
    let mut random = Pcg32::new(7);
    for degree in 1..=MOST {
        let points = random_points(degree + 1, &mut random);
        let curve =
            Curve::new(Basis::clamped(degree + 1, degree).unwrap(), points.clone()).unwrap();
        for i in 0..=20 {
            let t = f64::from(i) / 20.0;
            // De Casteljau: cut the corners again and again until one point is left.
            let mut work: Vec<Point> = points
                .iter()
                .map(|&[x, y, z, w]| [x * w, y * w, z * w, w])
                .collect();
            while work.len() > 1 {
                let next = work.windows(2);
                work = next
                    .map(|p| [0, 1, 2, 3].map(|k| (1.0 - t) * p[0][k] + t * p[1][k]))
                    .collect();
            }
            let [x, y, z, w] = work[0];
            assert!(distance(curve.at(t), [x / w, y / w, z / w]) < 1e-12);
        }
    }
}

#[test]
fn a_point_moves_only_its_own_part() {
    let mut random = Pcg32::new(3);
    let points = random_points(12, &mut random);
    let basis = Basis::clamped(12, 3).unwrap();
    let curve = Curve::new(basis.clone(), points.clone()).unwrap();
    for moved in 0..12 {
        let mut other = points.clone();
        other[moved][1] += 1.0;
        let other = Curve::new(basis.clone(), other).unwrap();
        let [from, to] = basis.reach(moved);
        assert!(to - from <= 4.0 / 9.0 + 1e-12);
        for i in 0..=500 {
            let t = f64::from(i) / 500.0;
            let same = curve.at(t) == other.at(t);
            let outside = t < from || t > to;
            assert!(!outside || same, "point {moved} moved the curve at {t}");
            let well_inside = t > from + 0.01 && t < to - 0.01;
            assert!(!well_inside || !same);
        }
    }
}

#[test]
fn weights_make_an_exact_circle() {
    let circle = Curve::circle();
    let off = |curve: &Curve| {
        (0..=1000)
            .map(|i| curve.at(f64::from(i) / 1000.0))
            .map(|[x, y, z]| (x.hypot(y) - 1.0).abs() + z.abs())
            .fold(0.0, f64::max)
    };
    assert!(off(&circle) < 1e-15);
    // Without weights, the middle of a quarter is at 3/4 of the corner of the square.
    assert!((off(&Curve::ring(1.0)) - (0.75 * 2.0_f64.sqrt() - 1.0)).abs() < 1e-9);
    // The slope of a circle has a right angle to the radius.
    for i in 0..100 {
        let t = f64::from(i) / 100.0;
        let ([x, y, _], [dx, dy, _]) = (circle.at(t), circle.slope(t));
        assert!((x * dx + y * dy).abs() < 1e-12);
        assert!(
            x * dy - y * dx > 4.0,
            "it goes around once, counterclockwise"
        );
    }
}

#[test]
fn turning_a_half_circle_gives_a_ball() {
    let half = |i: usize| {
        let [x, y, z, w] = Curve::circle().points()[i];
        // From the top down on the side of +x, so that the surface looks outwards.
        [y, x, z, w]
    };
    let knots = vec![0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0];
    let profile = Curve::new(Basis::new(2, knots).unwrap(), (0..5).map(half).collect()).unwrap();
    let ball = Surface::revolve(&profile, 0.5_f64.sqrt());
    assert_eq!(ball.points().len(), 45);
    for i in 0..=30 {
        for j in 0..=30 {
            let spot = ball.spot(f64::from(i) / 30.0, f64::from(j) / 30.0);
            assert!((distance(spot.at, [0.0; 3]) - 1.0).abs() < 1e-14);
            assert!(distance(spot.at, ball.at(f64::from(i) / 30.0, f64::from(j) / 30.0)) < 1e-15);
            if (1..30).contains(&i) {
                assert!(distance(spot.normal(), spot.at) < 1e-9, "{spot:?}");
            }
        }
    }
}

#[test]
fn new_knots_keep_the_curve() {
    let mut random = Pcg32::new(21);
    for basis in all_bases() {
        let points = random_points(basis.count(), &mut random);
        let before = Curve::new(basis, points).unwrap();
        let [start, end] = before.basis().domain();
        let mut after = before.clone();
        let mut added = 0;
        for _ in 0..12 {
            // Every second one is on a knot that exists.
            let inside = after.basis().knots()[after.basis().degree() + 1];
            let t = start + (end - start) * random.unit();
            added += usize::from(after.insert(t).is_ok());
            added += usize::from(after.insert(inside.clamp(start, end)).is_ok());
        }
        added += usize::from(after.insert(start).is_ok()) + usize::from(after.insert(end).is_ok());
        assert!(added >= 12);
        assert_eq!(after.points().len(), before.points().len() + added);
        for i in 0..=100 {
            let t = start + (end - start) * f64::from(i) / 100.0;
            assert!(distance(before.at(t), after.at(t)) < 1e-9);
        }
    }
}

#[test]
fn a_net_follows_moves_and_turns() {
    let mut random = Pcg32::new(9);
    let net = random_points(5 * 6, &mut random);
    let basis = [Basis::clamped(5, 3).unwrap(), Basis::even(6, 2).unwrap()];
    let surface = Surface::new(basis.clone(), net.clone()).unwrap();
    // A quarter turn, twice the size, and a shift.
    let change = |[x, y, z]: [f64; 3]| [2.0 * z + 1.0, 2.0 * y - 3.0, 0.5 - 2.0 * x];
    let moved = net.iter().map(|&[x, y, z, w]| {
        let [x, y, z] = change([x, y, z]);
        [x, y, z, w]
    });
    let changed = Surface::new(basis, moved.collect()).unwrap();
    for i in 0..=12 {
        for j in 0..=12 {
            let (u, v) = (f64::from(i) / 12.0, f64::from(j) / 12.0);
            assert!(distance(change(surface.at(u, v)), changed.at(u, v)) < 1e-12);
            // The surface is the mean of all points, weighted by how strong they pull.
            let mut mean = [0.0; 3];
            let mut sum = 0.0;
            for (k, point) in net.iter().enumerate() {
                let pull = surface.pull(k, u, v);
                assert!((0.0..=1.0).contains(&pull));
                sum += pull;
                mean = [0, 1, 2].map(|c| mean[c] + pull * point[c]);
            }
            assert!((sum - 1.0).abs() < 1e-12);
            assert!(distance(mean, surface.at(u, v)) < 1e-12);
        }
    }
}

#[test]
fn a_heavy_point_attracts_the_surface() {
    let mut net: Vec<Point> = (0..25)
        .map(|i| [f64::from(i % 5), 0.0, f64::from(i / 5), 1.0])
        .collect();
    net[12][1] = 1.0;
    let basis = Basis::clamped(5, 3).unwrap();
    let mut surface = Surface::new([basis.clone(), basis], net.clone()).unwrap();
    let mut last = surface.at(0.5, 0.5)[1];
    for weight in [2.0, 5.0, 50.0, 1e6] {
        net[12][3] = weight;
        surface.set_point(12, net[12]).unwrap();
        let height = surface.at(0.5, 0.5)[1];
        assert!(height > last && height < 1.0);
        last = height;
    }
    assert!(last > 0.9999);
}

#[test]
fn wrong_input_is_an_error() {
    assert_eq!(Basis::clamped(3, 3), Err(SplineError::Count));
    assert_eq!(Basis::clamped(9, 0), Err(SplineError::Degree));
    assert_eq!(Basis::even(20, MOST + 1), Err(SplineError::Degree));
    let knots = |knots: &[f64]| Basis::new(2, knots.to_vec()).map(|_| ());
    assert_eq!(knots(&[0.0, 0.0, 0.0, 1.0, 1.0]), Err(SplineError::Count));
    assert_eq!(
        knots(&[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]),
        Err(SplineError::Knots)
    );
    assert_eq!(
        knots(&[0.0, 0.0, 0.0, f64::NAN, 1.0, 1.0]),
        Err(SplineError::Knots)
    );
    // Three equal knots inside of a curve with the degree 2 would tear it.
    assert_eq!(
        knots(&[0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0]),
        Err(SplineError::Knots)
    );
    // No gap is left between the start and the end.
    assert_eq!(
        knots(&[0.0, 1.0, 3.0, 3.0, 4.0, 5.0]),
        Err(SplineError::Knots)
    );

    let basis = Basis::clamped(3, 2).unwrap();
    let curve = |last: Point| {
        Curve::new(
            basis.clone(),
            vec![[0.0, 0.0, 0.0, 1.0]; 2]
                .into_iter()
                .chain([last])
                .collect(),
        )
    };
    assert_eq!(curve([1.0, 0.0, 0.0, 0.0]), Err(SplineError::Point));
    assert_eq!(
        curve([f64::INFINITY, 0.0, 0.0, 1.0]),
        Err(SplineError::Point)
    );
    let mut good = curve([1.0, 0.0, 0.0, 1.0]).unwrap();
    assert_eq!(good.insert(1.5), Err(SplineError::Knots));
    assert_eq!(good.insert(f64::NAN), Err(SplineError::Knots));
    assert_eq!(good.insert(0.0), Err(SplineError::Knots));
    assert_eq!(good.points().len(), 3);
}

#[test]
fn a_corner_in_the_middle_only_where_there_is_room() {
    let random = &mut Pcg32::new(8);
    for degree in 1..=4 {
        for points in degree + 1..12 {
            let basis = Basis::with_corner(points, degree).unwrap();
            let middle = points / 2 + 1;
            let room = (degree + 1..points).contains(&middle) && middle + degree <= points;
            if !room {
                assert_eq!(basis, Basis::clamped(points, degree).unwrap());
                continue;
            }
            let net: Vec<Point> = (0..points)
                .map(|_| [random.unit(), random.unit(), random.unit(), 1.0])
                .collect();
            let corner = basis.knots()[middle];
            assert_eq!(
                basis.knots().iter().filter(|&&k| k == corner).count(),
                degree
            );
            let curve = Curve::new(basis, net.clone()).unwrap();
            let there = curve.at(corner);
            assert!((0..3).all(|k| (there[k] - net[points / 2][k]).abs() < 1e-12));
        }
    }
    assert!(Basis::with_corner(3, 3).is_err());
}
