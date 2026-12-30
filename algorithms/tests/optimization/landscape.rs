use algorithms::optimization::landscape::Landscape;
use algorithms::optimization::newton::opens_up;

const LANDSCAPES: [Landscape; 7] = [
    Landscape::Valley { narrow: 25.0 },
    Landscape::Banana,
    Landscape::Rosenbrock,
    Landscape::FourValleys,
    Landscape::Hills,
    Landscape::Pass,
    Landscape::Trap,
];

#[test]
fn slopes_and_curvatures_agree_with_small_differences() {
    let step = 1e-5;
    // These places are not on the line x = 0, where the curvature of the trap jumps.
    let line = || (0..10).map(|i| 0.83 * f64::from(i) - 3.7);
    for landscape in LANDSCAPES {
        for [x, y] in line().flat_map(|y| line().map(move |x| [x, y])) {
            let at = landscape.at([x, y]);
            for i in 0..2 {
                let side = |sign: f64| {
                    let mut other = [x, y];
                    other[i] += sign * step;
                    landscape.at(other)
                };
                let (more, less) = (side(1.0), side(-1.0));
                let slope = (more.value - less.value) / (2.0 * step);
                assert!((slope - at.slope[i]).abs() < 1e-5 * (1.0 + slope.abs()));
                for j in 0..2 {
                    let bend = (more.slope[j] - less.slope[j]) / (2.0 * step);
                    assert!((bend - at.curvature[i][j]).abs() < 1e-5 * (1.0 + bend.abs()));
                }
            }
        }
    }
}

#[test]
fn the_known_valleys_are_the_lowest_places_around() {
    for landscape in LANDSCAPES {
        for &place in landscape.valleys() {
            let at = landscape.at(place);
            assert!(at.slope.iter().all(|s| s.abs() < 1e-12), "{landscape:?}");
            assert!(opens_up(&at.curvature), "{landscape:?}");
            assert_eq!(landscape.distance(place), 0.0);
        }
    }
    // Nothing on a fine net is lower than the deepest one.
    for landscape in LANDSCAPES {
        let heights = landscape.valleys().iter().map(|&p| landscape.at(p).value);
        let deepest = heights.fold(f64::INFINITY, f64::min);
        for i in -250..=250 {
            for j in -250..=250 {
                let place = [0.02 * f64::from(i), 0.02 * f64::from(j)];
                assert!(
                    landscape.at(place).value >= deepest - 1e-12,
                    "{landscape:?}"
                );
            }
        }
    }
}
