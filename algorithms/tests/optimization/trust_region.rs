use algorithms::optimization::landscape::{Landscape, Local};
use algorithms::optimization::newton::{newton, opens_up};
use algorithms::optimization::trust_region::{
    End, Visit, best_step, cauchy, change, dogleg, downhill, trust_region,
};

type Table = [[f64; 2]; 2];

const LANDSCAPES: [Landscape; 6] = [
    Landscape::Valley { narrow: 50.0 },
    Landscape::Banana,
    Landscape::Rosenbrock,
    Landscape::FourValleys,
    Landscape::Hills,
    Landscape::Pass,
];

/// Slopes and bowls of different kinds: round, narrow, turned, a saddle and a peak.
fn questions() -> impl Iterator<Item = ([f64; 2], Table)> {
    let bowls = [
        [[1.0, 0.0], [0.0, 1.0]],
        [[1.0, 0.0], [0.0, 30.0]],
        [[3.0, 1.4], [1.4, 1.0]],
        [[2.0, 3.0], [3.0, -1.0]],
        [[-1.0, 0.0], [0.0, 4.0]],
        [[-2.0, 0.5], [0.5, -1.0]],
    ];
    let slopes = [
        [1.0, 0.3],
        [-0.2, 2.0],
        [0.0, 1.0],
        [1e-9, -1.0],
        [0.0, 0.0],
    ];
    bowls
        .into_iter()
        .flat_map(move |bowl| slopes.into_iter().map(move |slope| (slope, bowl)))
}

fn size([x, y]: [f64; 2]) -> f64 {
    x.hypot(y)
}

/// The lowest place of the bowl in the circle, by trying a fine net of angles and distances and
/// then a finer one around the best.
fn by_trying(slope: [f64; 2], bowl: Table, radius: f64) -> f64 {
    let place = |angle: f64, far: f64| [far * angle.cos(), far * angle.sin()];
    let height = |angle, far| change(&slope, &bowl, &place(angle, far));
    let (mut best, mut middle) = (0.0, [0.0, 0.5 * radius]);
    let mut wide = [std::f64::consts::PI, 0.5 * radius];
    for _ in 0..24 {
        let around = middle;
        for i in -40..=40 {
            for j in -40..=40 {
                let angle = around[0] + wide[0] * f64::from(i) / 40.0;
                let far = (around[1] + wide[1] * f64::from(j) / 40.0).clamp(0.0, radius);
                let there = height(angle, far);
                if there < best {
                    (best, middle) = (there, [angle, far]);
                }
            }
        }
        wide = wide.map(|w| w / 3.0);
    }
    best
}

#[test]
fn nothing_in_the_circle_is_lower_than_the_best_step() {
    for (slope, bowl) in questions() {
        for radius in [0.05, 0.4, 1.0, 3.0] {
            let (step, added) = best_step(&slope, &bowl, radius);
            let found = change(&slope, &bowl, &step);
            let tried = by_trying(slope, bowl, radius);
            let about = 1e-7 * (1.0 + tried.abs());
            assert!(size(step) <= radius * (1.0 + 1e-12));
            assert!(
                (found - tried).abs() < about,
                "{slope:?} {bowl:?} {radius}: {found} {tried}"
            );
            // The conditions of the book: with the added curvature, the place is flat, and
            // curvature is only added if the step ends on the circle.
            for (row, s) in bowl.iter().zip(slope) {
                let i = usize::from(std::ptr::eq(row, &bowl[1]));
                let flat = row[0] * step[0] + row[1] * step[1] + added * step[i] + s;
                assert!(flat.abs() < 1e-6, "{slope:?} {bowl:?} {radius}: {flat}");
            }
            assert!(added == 0.0 || size(slope) == 0.0 || size(step) > radius * (1.0 - 1e-5));
        }
    }
}

#[test]
fn the_dogleg_is_the_lowest_place_on_its_path() {
    let mut worst: f64 = 1.0;
    for (slope, bowl) in questions().filter(|(_, bowl)| opens_up(bowl)) {
        let Some(corner) = downhill(&slope, &bowl) else {
            continue;
        };
        let jump = dogleg(&slope, &bowl, 1e9).unwrap();
        // The path from here over the corner to the jump, in 20,000 small pieces.
        let path = |t: f64| {
            let from = |a: [f64; 2], b: [f64; 2], t: f64| [0, 1].map(|i| a[i] + t * (b[i] - a[i]));
            if t < 1.0 {
                from([0.0; 2], corner, t)
            } else {
                from(corner, jump, t - 1.0)
            }
        };
        let places: Vec<[f64; 2]> = (0..=20_000).map(|i| path(f64::from(i) / 1e4)).collect();
        for pair in places.windows(2) {
            assert!(size(pair[1]) >= size(pair[0]) - 1e-12);
            let [before, after] = [0, 1].map(|i| change(&slope, &bowl, &pair[i]));
            assert!(after <= before + 1e-12);
        }
        for radius in [0.05, 0.4, 1.0, 3.0] {
            let gain = |step: [f64; 2]| -change(&slope, &bowl, &step);
            let found = gain(dogleg(&slope, &bowl, radius).unwrap());
            let inside = places
                .iter()
                .filter(|p| size(**p) <= radius)
                .map(|p| gain(*p));
            assert!((found - inside.fold(0.0, f64::max)).abs() < 1e-3);
            let best = gain(best_step(&slope, &bowl, radius).0);
            assert!(gain(cauchy(&slope, &bowl, radius)) <= found + 1e-12 && found <= best + 1e-9);
            worst = worst.min(found / best);
        }
    }
    // On these questions, the bend always gets most of what is possible.
    assert!(worst > 0.6, "{worst}");
}

#[test]
fn the_cauchy_point_is_the_lowest_place_straight_downhill() {
    for (slope, bowl) in questions().filter(|(slope, _)| size(*slope) > 0.0) {
        for radius in [0.05, 1.0, 3.0] {
            let step = cauchy(&slope, &bowl, radius);
            let unit = slope.map(|s| -s / size(slope));
            let heights = (0..=4000).map(|i| {
                let far = radius * f64::from(i) / 4000.0;
                change(&slope, &bowl, &unit.map(|u| far * u))
            });
            let lowest = heights.fold(0.0, f64::min);
            let found = change(&slope, &bowl, &step);
            assert!(found <= lowest + 1e-12 && found > lowest - 1e-4 * (1.0 + lowest.abs()));
        }
    }
}

fn walk(landscape: Landscape, start: [f64; 2]) -> Vec<Visit<2>> {
    trust_region(&|x| landscape.at(x), start, 1.0, 100.0, 300)
}

#[test]
fn it_ends_in_a_known_valley_from_everywhere() {
    let line = || (0..21).map(|i| 0.5 * f64::from(i) - 5.0);
    for landscape in LANDSCAPES {
        for start in line().flat_map(|y| line().map(move |x| [x, y])) {
            let visits = walk(landscape, start);
            let last = visits.last().unwrap();
            let far = landscape.distance(last.place);
            assert!(far < 1e-7, "{landscape:?} {start:?}: {far}");
            assert!(
                last.end == End::Arrived && visits.len() < 80,
                "{landscape:?} {start:?}"
            );
            for pair in visits.windows(2) {
                assert!(
                    pair[0].step == [0.0; 2] || size(pair[0].step) <= pair[0].radius * 1.000_001
                );
                assert!(pair[1].at.value <= pair[0].at.value + 1e-12);
                assert!(pair[0].taken || pair[1].place == pair[0].place);
                assert!(pair[0].taken || pair[1].radius <= 0.25 * pair[0].radius * 1.000_001);
            }
        }
    }
}

#[test]
fn the_circle_follows_the_ratio() {
    let visits = walk(Landscape::Rosenbrock, [-1.2, 1.0]);
    assert!(visits.iter().any(|v| !v.taken));
    for pair in visits.windows(2) {
        let [now, next] = [pair[0], pair[1]];
        let edge = now.end != End::Jump;
        let expected = match now.ratio {
            r if r < 0.25 => 0.25 * size(now.step),
            r if r > 0.75 && edge => 2.0 * now.radius,
            _ => now.radius,
        };
        assert!((next.radius - expected).abs() < 1e-12);
    }
}

#[test]
fn close_to_the_answer_the_digits_double() {
    for (landscape, start) in [
        (Landscape::Rosenbrock, [-1.2, 1.0]),
        (Landscape::Pass, [0.1, 0.4]),
        (Landscape::FourValleys, [0.0, 0.0]),
    ] {
        let visits = walk(landscape, start);
        let errors: Vec<f64> = visits.iter().map(|v| landscape.distance(v.place)).collect();
        let mut seen = 0;
        for pair in errors.windows(2) {
            // Order 2 means that the next error is about a constant times the square of this one.
            if pair[0] < 1e-2 && pair[0] > 1e-7 {
                assert!(pair[1] < 30.0 * pair[0] * pair[0], "{errors:?}");
                seen += 1;
            }
        }
        assert!(seen >= 1, "{errors:?}");
        assert!(
            visits
                .iter()
                .rev()
                .skip(1)
                .take(2)
                .all(|v| v.end == End::Jump)
        );
    }
}

#[test]
fn it_leaves_a_pass_where_newton_stays() {
    let pass = |x| Landscape::Pass.at(x);
    for start in [[0.0, 0.0], [0.0, 1.0], [0.3, 0.6], [-0.4, -0.2]] {
        let plain = newton(&pass, start, 50);
        assert!(size(plain.last().unwrap().place) < 1e-9);
        let visits = walk(Landscape::Pass, start);
        assert!(Landscape::Pass.distance(visits.last().unwrap().place) < 1e-9);
        assert!(visits.iter().any(|v| v.end == End::Pass));
    }
}

/// Six numbers: `Σ (xᵢ² − i)² / 4 + (Σ xᵢ)² / 10`, which has passes and hills too.
fn many(x: [f64; 6]) -> Local<6> {
    let sum: f64 = x.iter().sum();
    let mut local = Local {
        value: 0.1 * sum * sum,
        slope: [0.2 * sum; 6],
        curvature: [[0.2; 6]; 6],
    };
    for (i, v) in x.into_iter().enumerate() {
        let off = v * v - i as f64;
        local.value += 0.25 * off * off;
        local.slope[i] += v * off;
        local.curvature[i][i] += 3.0 * v * v - i as f64;
    }
    local
}

#[test]
fn more_numbers_work_too() {
    for start in [[0.0; 6], [0.1; 6], [3.0, -2.0, 0.0, 1.0, 0.0, -4.0]] {
        let visits = trust_region(&many, start, 1.0, 100.0, 300);
        let last = visits.last().unwrap();
        assert_eq!(last.end, End::Arrived);
        assert!(last.at.slope.iter().all(|s| s.abs() < 1e-9));
        // Without a slope and with a bowl that opens, it is a lowest point.
        assert!(opens_up(&last.at.curvature), "{:?}", last.place);
        assert!(visits.len() < 60);
    }
}

#[test]
fn numbers_that_are_too_large_make_the_circle_small() {
    let wall = |[x]: [f64; 1]| {
        // Defined only for positive numbers: x − ln x.
        Local {
            value: x - x.ln(),
            slope: [1.0 - 1.0 / x],
            curvature: [[1.0 / (x * x)]],
        }
    };
    let visits = trust_region(&wall, [5.0], 100.0, 100.0, 60);
    assert!((visits.last().unwrap().place[0] - 1.0).abs() < 1e-9);
    assert!(!visits[0].taken);
}
