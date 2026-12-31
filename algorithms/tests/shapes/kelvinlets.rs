use algorithms::shapes::kelvinlets::Brush::*;

#[test]
fn grab_matches_the_handle_and_fades_with_distance() {
    let brush = Grab([0.0, 2.0, 0.0]);
    assert_eq!(brush.displacement([0.0; 3], 1.0), [0.0, 2.0, 0.0]);
    let at_radius = brush.displacement([1.0, 0.0, 0.0], 1.0);
    assert!((at_radius[1] - 1.5 / 2_f32.sqrt()).abs() < 1e-6);
    assert_eq!(at_radius, brush.displacement([3.0, 0.0, 0.0], 3.0));
    assert!(brush.displacement([100.0, 0.0, 0.0], 1.0)[1] < 0.02);
}

#[test]
fn twist_is_tangential_and_pinch_has_opposite_strains() {
    let d = Twist([0.0, 0.0, 1.0]).displacement([1.0, 2.0, 3.0], 2.0);
    assert!(d[0] < 0.0 && d[0] + 2.0 * d[1] == 0.0 && d[2] == 0.0);
    let d = Pinch(0.5).displacement([0.001, 0.001, 0.0], 1.0);
    assert!((d[0] - 0.0005).abs() < 1e-8 && d[1] == -d[0]);
}

#[test]
fn infinitesimal_brush_fields_preserve_volume() {
    for brush in [Grab([1.0, 2.0, 3.0]), Twist([1.0, 0.0, 0.0]), Pinch(1.0)] {
        let mut divergence = 0.0;
        for axis in 0..3 {
            let at = |h| {
                let mut p = [0.8, -0.3, 0.5];
                p[axis] += h;
                brush.displacement(p, 1.0)[axis]
            };
            divergence += (at(0.001_f32) - at(-0.001_f32)) / 0.002;
        }
        assert!(divergence.abs() < 0.001, "{brush:?} {divergence}");
    }
}
