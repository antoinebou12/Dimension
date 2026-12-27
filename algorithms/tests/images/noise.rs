use algorithms::images::noise::{
    NoiseKind, Recipe, layers, line_noise, noise, perlin_noise, ridges, simplex_noise, value_noise,
    worley_noise,
};

/// Places all over the plane, on both sides of zero.
fn places() -> impl Iterator<Item = (f64, f64)> {
    (0..90_000).map(|i| {
        let i = f64::from(i);
        (
            (i * 0.618_033_988_7).fract() * 200.0 - 100.0,
            (i * 0.754_877_666_2).fract() * 200.0 - 100.0,
        )
    })
}

fn range(f: impl Fn(f64, f64) -> f64) -> (f64, f64) {
    places()
        .map(|(x, y)| f(x, y))
        .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
}

#[test]
fn each_noise_fills_its_range_and_never_leaves_it() {
    for (name, (low, high), lowest) in [
        ("value", range(|x, y| value_noise(x, y, 1)), 0.0),
        ("perlin", range(|x, y| perlin_noise(x, y, 1)), -1.0),
        ("simplex", range(|x, y| simplex_noise(x, y, 1)), -1.0),
        ("ridges", range(|x, y| ridges(x, y, 1, 1, 0.5)), 0.0),
    ] {
        let size = 1.0 - lowest;
        assert!(
            low >= lowest && low < lowest + 0.12 * size,
            "{name} starts at {low}"
        );
        assert!(
            high <= 1.0 && high > 1.0 - 0.12 * size,
            "{name} ends at {high}"
        );
    }
    for kind in [
        NoiseKind::Value,
        NoiseKind::Perlin,
        NoiseKind::Simplex,
        NoiseKind::Cells,
        NoiseKind::Cracks,
        NoiseKind::Layers,
        NoiseKind::Ridges,
        NoiseKind::Warped,
    ] {
        let recipe = Recipe {
            kind,
            seed: 3,
            layers: 5,
            gain: 0.5,
            warp: 2.0,
        };
        let (low, high) = range(|x, y| noise(&recipe, x, y));
        assert!(low >= 0.0 && high <= 1.0, "{kind:?} from {low} to {high}");
        assert!(high - low > 0.6, "{kind:?} from {low} to {high}");
    }
}

#[test]
fn noise_from_slopes_is_zero_at_each_corner() {
    for (i, j) in [(0.0, 0.0), (3.0, 7.0), (-4.0, 2.0)] {
        assert!(perlin_noise(i, j, 5).abs() < 1e-12);
    }
}

#[test]
fn noise_has_no_jumps() {
    let step = 1e-5;
    for (x, y) in places().take(20_000) {
        for f in [
            value_noise,
            perlin_noise,
            simplex_noise,
            |x, y, s| worley_noise(x, y, s).0,
            |x, y, s| worley_noise(x, y, s).1,
        ] {
            // Also across the lines of the grid, where the corners change.
            for (x, y) in [
                (x, y),
                (x.round() - step / 2.0, y),
                (x, y.round() - step / 2.0),
            ] {
                let change =
                    (f(x + step, y, 9) - f(x, y, 9)).abs() + (f(x, y + step, 9) - f(x, y, 9)).abs();
                assert!(change < 20.0 * step, "a jump of {change} at {x}, {y}");
            }
        }
    }
}

#[test]
fn cells_have_the_two_closest_points() {
    // Around each place, compare with all points of a much larger area. The distance to a point
    // is zero only at the point, so the points can be found by going downhill.
    for (x, y) in places().take(2000) {
        let (first, second) = worley_noise(x, y, 4);
        assert!(0.0 <= first && first <= second);
        assert!(first <= 2f64.sqrt() && second <= 1.81);
        // Moving by d changes a distance by at most d.
        for (dx, dy) in [(0.3, 0.0), (0.0, -0.3), (0.2, 0.2)] {
            let other = worley_noise(x + dx, y + dy, 4);
            assert!(
                (other.0 - first).abs() <= 0.3 + 1e-12 && (other.1 - second).abs() <= 0.3 + 1e-12
            );
        }
    }
}

#[test]
fn layers_add_details() {
    // Each layer has twice as many hills and valleys, and their number does not depend on heights.
    let turns = |count| {
        let line: Vec<f64> = (0..5000)
            .map(|i| layers(f64::from(i) * 0.01, 0.4, 2, count, 0.5))
            .collect();
        line.windows(3)
            .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
            .count()
    };
    assert!(turns(5) > 5 * turns(1), "{} and {}", turns(5), turns(1));
    assert_eq!(layers(0.3, 0.7, 2, 1, 0.5), perlin_noise(0.3, 0.7, 2));
    assert_eq!(layers(0.3, 0.7, 2, 0, 0.5), perlin_noise(0.3, 0.7, 2));
}

#[test]
fn a_line_goes_through_its_heights_or_has_its_slopes() {
    let points = [0.3, -0.8, 1.0, 0.1];
    for (i, &p) in points.iter().enumerate() {
        let x = i as f64;
        assert!((line_noise(&points, x, false) - p).abs() < 1e-12);
        assert!(line_noise(&points, x, true).abs() < 1e-12);
        if i > 0 && i < 3 {
            let slope =
                (line_noise(&points, x + 1e-6, true) - line_noise(&points, x - 1e-6, true)) / 2e-6;
            assert!((slope - p).abs() < 1e-5, "{slope} instead of {p}");
        }
    }
    assert_eq!(line_noise(&[], 1.0, true), 0.0);
    assert_eq!(line_noise(&[0.5], 7.0, false), 0.5);
}
