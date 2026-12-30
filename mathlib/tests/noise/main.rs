//! Integration tests for noise (perlin, fbm, wave) and height maps.

mod height_map;

use mathlib::noise::{fbm_2d_parts, perlin_2d_steps, perlin_arrow};
use mathlib::{fbm_2d, perlin_2d, wave_2d, wave_2d_params};

#[test]
fn perlin_2d_deterministic() {
    let a = perlin_2d(1.0, 2.0);
    let b = perlin_2d(1.0, 2.0);
    assert!((a - b).abs() < 1e-10);
    let a = perlin_2d(0.5, 0.5);
    let b = perlin_2d(0.5, 0.5);
    assert!((a - b).abs() < 1e-10);
}

#[test]
fn perlin_is_zero_at_corners_and_rises_along_the_arrow() {
    let turned = |i: i32, j: i32| match (i, j) {
        (3, 5) => [0.6, 0.8],
        _ => perlin_arrow(i, j),
    };
    let noise = |x: f64, y: f64| perlin_2d_steps(x, y, turned).value;
    let h = 1e-4;
    for (i, j) in (-2..6).flat_map(|i| (-2..7).map(move |j| (i, j))) {
        let (x, y) = (f64::from(i), f64::from(j));
        assert_eq!(noise(x, y), 0.0);
        let [a, b] = turned(i, j);
        assert!((noise(x + h, y) - noise(x - h, y) - 2.0 * h * a).abs() < 1e-9);
        assert!((noise(x, y + h) - noise(x, y - h) - 2.0 * h * b).abs() < 1e-9);
    }
}

#[test]
fn perlin_2d_stays_in_its_range() {
    let places = (0..600).flat_map(|i| (0..600).map(move |j| (i, j)));
    let values = places.map(|(i, j)| perlin_2d(f64::from(i) * 0.093, f64::from(j) * 0.087));
    let highest = values.map(f64::abs).fold(0.0, f64::max);
    assert!((0.5..0.536).contains(&highest), "{highest}");
}

#[test]
fn wave_2d_deterministic() {
    let a = wave_2d(0.3, 0.7);
    let b = wave_2d(0.3, 0.7);
    assert!((a - b).abs() < 1e-10);
}

#[test]
fn wave_2d_in_range() {
    assert!((0.0..=1.0).contains(&wave_2d(0.0, 0.0)));
    assert!((0.0..=1.0).contains(&wave_2d(0.5, 0.5)));
    assert!((0.0..=1.0).contains(&wave_2d(1.0, 1.0)));
}

#[test]
fn wave_2d_params_in_range() {
    assert!((0.0..=1.0).contains(&wave_2d_params(0.0, 0.0, 1.0, 2.0)));
}

#[test]
fn fbm_2d_deterministic() {
    let a = fbm_2d(1.0, 2.0, 4, 2.0, 0.5, perlin_2d);
    let b = fbm_2d(1.0, 2.0, 4, 2.0, 0.5, perlin_2d);
    assert!((a - b).abs() < 1e-10);
}

#[test]
fn fbm_is_the_sum_of_its_parts() {
    for (x, y) in [(0.3, 1.7), (12.4, -3.9), (5.0, 2.0)] {
        let parts = fbm_2d_parts(x, y, 6, 2.03, 0.5, perlin_2d);
        let whole = fbm_2d(x, y, 6, 2.03, 0.5, perlin_2d);
        assert_eq!(parts.len(), 6);
        assert!((parts.iter().sum::<f64>() - whole).abs() < 1e-15);
    }
}

#[test]
fn layers_that_are_exactly_twice_as_fine_are_all_zero_at_the_corners() {
    let highest = |lacunarity: f64| {
        let corners = (1..9).flat_map(|i| (1..9).map(move |j| (f64::from(i), f64::from(j))));
        corners
            .map(|(x, y)| fbm_2d(x, y, 6, lacunarity, 0.5, perlin_2d).abs())
            .fold(0.0, f64::max)
    };
    assert_eq!(highest(2.0), 0.0);
    assert!(highest(2.03) > 0.1);
}
