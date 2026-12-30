use algorithms::optimization::landscape::{Curve, Landscape, Local};
use algorithms::optimization::newton::{
    Visit, bfgs, flat_place, made_to_open, newton, opens_up, safe_newton,
};

const CURVES: [Curve; 3] = [Curve::Slide, Curve::Funnel, Curve::TwoValleys];
const LANDSCAPES: [Landscape; 5] = [
    Landscape::Valley { narrow: 25.0 },
    Landscape::Valley { narrow: 100.0 },
    Landscape::Banana,
    Landscape::FourValleys,
    Landscape::Hills,
];

/// Compares slope and curvature to small differences of the height and the slope.
fn check<const N: usize>(function: impl Fn([f64; N]) -> Local<N>, place: [f64; N]) {
    let at = function(place);
    let step = 1e-5;
    for i in 0..N {
        let shifted = |sign: f64| {
            let mut other = place;
            other[i] += sign * step;
            function(other)
        };
        let (more, less) = (shifted(1.0), shifted(-1.0));
        let slope = (more.value - less.value) / (2.0 * step);
        assert!((slope - at.slope[i]).abs() < 1e-4 * (1.0 + slope.abs()));
        for j in 0..N {
            let bend = (more.slope[j] - less.slope[j]) / (2.0 * step);
            assert!((bend - at.curvature[i][j]).abs() < 1e-4 * (1.0 + bend.abs()));
        }
    }
}

/// 21 × 21 places from (−5, −5) to (5, 5).
fn grid() -> impl Iterator<Item = [f64; 2]> {
    let line = || (0..21).map(|i| 0.5 * f64::from(i) - 5.0);
    line().flat_map(move |y| line().map(move |x| [x, y]))
}

fn end<const N: usize>(visits: &[Visit<N>]) -> &Visit<N> {
    visits.last().unwrap()
}

#[test]
fn slopes_and_curvatures_are_right() {
    for i in -20..=20 {
        for curve in CURVES {
            check(|x| curve.at(x), [0.2 * f64::from(i)]);
        }
    }
    for place in grid() {
        for landscape in LANDSCAPES {
            check(|x| landscape.at(x), place);
        }
    }
}

#[test]
fn each_jump_doubles_the_digits() {
    let truth = 2_f64.ln();
    for visits in [
        newton(&|x| Curve::Slide.at(x), [2.0], 30),
        safe_newton(&|x| Curve::Slide.at(x), [2.0], 30),
    ] {
        let errors: Vec<f64> = visits.iter().map(|v| (v.place[0] - truth).abs()).collect();
        for pair in errors.windows(2) {
            // Theory: the next error is e² f‴ / (2 f″) = e² / 2 close to the answer.
            if pair[0] < 0.1 {
                assert!(pair[1] < 0.6 * pair[0] * pair[0] + 1e-15, "{errors:?}");
            }
        }
        assert!(*errors.last().unwrap() < 1e-15 && errors.len() < 9);
    }
}

#[test]
fn the_plain_method_can_fly_away_or_climb() {
    // On √(1 + x²), a jump goes from x to −x³.
    let visits = newton(&|x| Curve::Funnel.at(x), [0.9], 3);
    assert!((visits[1].place[0] + 0.729).abs() < 1e-12);
    let away = newton(&|x| Curve::Funnel.at(x), [1.1], 6);
    assert!(end(&away).place[0].abs() > 1e6);
    assert!(end(&safe_newton(&|x| Curve::Funnel.at(x), [1.1], 30)).place[0].abs() < 1e-9);
    // Close to the hill of the two valleys, it runs up to the top.
    let hill = newton(&|x| Curve::TwoValleys.at(x), [0.3], 30);
    assert!(end(&hill).at.curvature[0][0] < 0.0 && end(&hill).at.slope[0].abs() < 1e-12);
    let valley = safe_newton(&|x| Curve::TwoValleys.at(x), [0.3], 30);
    assert!(end(&valley).at.curvature[0][0] > 0.0 && end(&valley).at.slope[0].abs() < 1e-12);
}

#[test]
fn the_safe_methods_find_a_valley_from_everywhere() {
    for landscape in LANDSCAPES {
        let function = |x| landscape.at(x);
        for start in grid() {
            for visits in [
                safe_newton(&function, start, 200),
                bfgs(&function, start, 200),
            ] {
                let heights = visits.iter().map(|v| v.at.value);
                let falls = heights
                    .clone()
                    .zip(heights.skip(1))
                    .all(|(a, b)| b <= a + 1e-12);
                assert!(falls, "{landscape:?} {start:?}");
                let last = end(&visits);
                let size = last.at.slope[0].hypot(last.at.slope[1]);
                assert!(size < 1e-6, "{landscape:?} {start:?}: {size}");
                // Only a start on the line to a pass can stop there.
                let bottom = opens_up(&last.at.curvature);
                assert!(bottom || visits.len() < 200, "{landscape:?} {start:?}");
            }
        }
    }
}

#[test]
fn a_bowl_needs_one_jump() {
    let valley = Landscape::Valley { narrow: 100.0 };
    let visits = newton(&|x| valley.at(x), [3.0, -2.0], 10);
    assert_eq!(visits.len(), 2);
    assert!(end(&visits).at.value < 1e-25);
    // BFGS has to learn the bowl first, and then it knows it.
    let learned = bfgs(&|x| valley.at(x), [3.0, -2.0], 100);
    let bowl = end(&learned).bowl;
    assert!(learned.len() < 20);
    assert!((bowl[0][0] - 1.0).abs() < 0.05 && (bowl[1][1] - 100.0).abs() < 1.0);
}

#[test]
fn four_valleys_have_the_known_places() {
    // Three digits are printed in many texts, and (3, 2) is exact.
    let valleys = [
        [3.0, 2.0],
        [-2.805_118, 3.131_313],
        [-3.779_310, -3.283_186],
        [3.584_428, -1.848_127],
    ];
    for [x, y] in valleys {
        let visits = safe_newton(&|p| Landscape::FourValleys.at(p), [x + 0.3, y - 0.2], 50);
        let last = end(&visits);
        assert!((last.place[0] - x).abs() < 1e-6 && (last.place[1] - y).abs() < 1e-6);
        assert!(last.at.value < 1e-20);
    }
}

#[test]
fn bowls_are_opened_only_if_they_must() {
    let good = [[2.0, 0.5], [0.5, 1.0]];
    assert!(opens_up(&good) && made_to_open(good) == good);
    for bad in [
        [[1.0, 0.0], [0.0, -3.0]],
        [[1.0, 2.0], [2.0, 1.0]],
        [[0.0, 0.0], [0.0, 0.0]],
        [[-1e9, 5.0], [5.0, -1e-9]],
    ] {
        assert!(!opens_up(&bad));
        let opened = made_to_open(bad);
        assert!(opens_up(&opened));
        // The same number is added on both axes.
        let added = [opened[0][0] - bad[0][0], opened[1][1] - bad[1][1]];
        assert!((added[0] - added[1]).abs() < 1e-6 * added[0].abs());
    }
    assert_eq!(flat_place([1.0, 1.0], [[1.0, 1.0], [1.0, 1.0]]), None);
}

#[test]
fn far_starts_stay_numbers() {
    for x in [-1e6, -800.0, 800.0, 1e6] {
        for curve in CURVES {
            for visits in [
                newton(&|p| curve.at(p), [x], 60),
                safe_newton(&|p| curve.at(p), [x], 60),
                bfgs(&|p| curve.at(p), [x], 60),
            ] {
                assert!(visits.iter().all(|v| v.place[0].is_finite()));
            }
        }
    }
}

/// The bowl of Newton's method has the height, the slope and the curvature of the function, so the
/// error next to it grows with the third power of the distance.
#[test]
fn the_bowl_touches_the_function() {
    let function = |place: [f64; 2]| Landscape::Hills.at(place);
    for visit in newton(&function, [1.0, -0.5], 5) {
        let error = |far: f64| {
            let place = [visit.place[0] + 0.6 * far, visit.place[1] - 0.8 * far];
            (visit.bowl_height(&place) - function(place).value).abs()
        };
        assert!(error(0.0) < 1e-15);
        assert!(error(1e-2) < 1e-4 && error(1e-3) < 1e-7 + 2e-3 * error(1e-2));
    }
}
