use algorithms::shapes::scatter::{anywhere, circle, far_apart, grid, heaps};
use algorithms::statistic::Pcg32;

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn all_points_are_in_the_square() {
    let random = &mut Pcg32::new(7);
    for count in [0, 1, 2, 7, 100] {
        let kinds = [
            anywhere(count, random),
            far_apart(count, random),
            heaps(count, random),
            grid(count),
            circle(count),
        ];
        for points in kinds {
            assert_eq!(points.len(), count);
            let inside = |p: &[f64; 2]| p.iter().all(|x| x.abs() <= 1.0 + 1e-12);
            assert!(points.iter().all(inside));
        }
    }
}

#[test]
fn a_grid_and_a_circle_are_regular() {
    let square = grid(25);
    assert_eq!(
        (square[0], square[4], square[24]),
        ([-1.0; 2], [1.0, -1.0], [1.0; 2])
    );
    assert_eq!(square[12], [0.0, 0.0]);
    let round = circle(12);
    let side = distance(round[0], round[1]);
    for i in 0..12 {
        assert!((distance(round[i], round[(i + 1) % 12]) - side).abs() < 1e-12);
        assert!((distance(round[i], [0.0; 2]) - 1.0).abs() < 1e-12);
    }
}

#[test]
fn heaps_are_denser_in_the_middle() {
    let points = heaps(3000, &mut Pcg32::new(2));
    let first: Vec<_> = points.iter().step_by(3).collect();
    let near = |far: f64| {
        first
            .iter()
            .filter(|p| distance(***p, [-0.6, -0.45]) < far)
            .count()
    };
    assert_eq!(near(0.4), 1000);
    // Half of the radius has a quarter of the area, but half of the points.
    assert!((450..550).contains(&near(0.2)), "{}", near(0.2));
}
