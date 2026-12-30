//! Curves through points, and the points that a line drawn by hand needs.

use geometry::path::{thin, Curve, Route};

const BENDS: [[f32; 3]; 4] = [[0.0; 3], [2.0, 0.0, 0.0], [2.0, 1.0, 3.0], [-1.0, 0.0, 3.0]];

fn gap(a: [f32; 3], b: [f32; 3]) -> f32 {
    let squares = [0, 1, 2].map(|k| (a[k] - b[k]).powi(2));
    squares.iter().sum::<f32>().sqrt()
}

#[test]
fn a_smooth_curve_passes_through_its_points() {
    for closed in [false, true] {
        let route = Route::new(&BENDS, Curve::Smooth, closed);
        for p in BENDS {
            let gap = gap(route.at(route.nearest(p)), p);
            assert!(gap < 1e-3, "{p:?}, closed {closed}: {gap}");
        }
        let straight = Route::new(&BENDS, Curve::Straight, closed);
        assert!(route.length() > straight.length());
    }
}

#[test]
fn the_way_along_a_path_has_an_even_speed() {
    let points = [[0.0; 3], [0.5, 0.0, 0.0], [4.0, 0.0, 1.0], [4.0, 0.0, 6.0]];
    for curve in [Curve::Straight, Curve::Smooth, Curve::Loose] {
        let route = Route::new(&points, curve, false);
        let steps = 200;
        let step = route.length() / steps as f32;
        let mut slow = 0;
        for k in 1..steps {
            let [a, b] = [k, k + 1].map(|k| route.at(k as f32 * step));
            let ratio = gap(a, b) / step;
            assert!(ratio < 1.001, "{curve:?}, step {k}: {ratio}");
            slow += usize::from(ratio < 0.97);
        }
        // Only a step across a sharp corner is shorter than its way.
        let corners = if curve == Curve::Straight { 2 } else { 0 };
        assert!(slow <= corners, "{curve:?}: {slow}");
    }
}

#[test]
fn paths_of_few_points_do_no_harm() {
    for count in 0..3 {
        for closed in [false, true] {
            let points = &BENDS[..count];
            let route = Route::new(points, Curve::Smooth, closed);
            assert!(!route.is_closed());
            let numbers = [route.at(0.7), route.direction(0.7)];
            assert!(numbers.iter().flatten().all(|v| v.is_finite()));
            assert_eq!(thin(points, 0.1).len(), count);
        }
    }
}

#[test]
fn thinning_keeps_the_error_with_few_points() {
    let spiral: Vec<[f32; 3]> = (0..=600)
        .map(|k| k as f32 / 100.0)
        .map(|t| [(1.0 + t) * t.cos(), 0.2 * t, (1.0 + t) * t.sin()])
        .collect();
    let mut before = spiral.len();
    for error in [0.001, 0.01, 0.1] {
        let kept = thin(&spiral, error);
        assert_eq!((kept[0], kept[kept.len() - 1]), (0, 600));
        assert!(2 * kept.len() < before, "{} points at {error}", kept.len());
        before = kept.len();
        let points: Vec<[f32; 3]> = kept.iter().map(|k| spiral[*k]).collect();
        let route = Route::new(&points, Curve::Straight, false);
        for p in &spiral {
            let gap = gap(route.at(route.nearest(*p)), *p);
            assert!(gap <= 1.001 * error, "{gap} instead of {error}");
        }
    }
}
