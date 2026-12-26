use algorithms::fields::lines::*;

#[test]
fn contours_of_a_cone_are_circles() {
    let (width, center) = (41, 20.0);
    let at = |i: usize| ((i % width) as f64 - center).hypot((i / width) as f64 - center);
    let cone: Vec<f64> = (0..width * width).map(at).collect();
    let lines = contour(&cone, width, 12.3);
    let mut around = 0.0;
    for [x0, y0, x1, y1] in &lines {
        assert!(((x0 - center).hypot(y0 - center) - 12.3).abs() < 0.02);
        around += (x1 - x0).hypot(y1 - y0);
    }
    assert!((around / (std::f64::consts::TAU * 12.3) - 1.0).abs() < 0.01);
}

#[test]
fn every_kind_of_square_has_the_right_lines() {
    for corners in 0..16_u32 {
        let high = |i: u32| f64::from((corners >> i) & 1);
        // Tilt the saddles a bit, so that their middle is not exactly on the level.
        let values = [high(0) * 1.1, high(1), high(2), high(3) * 1.1];
        let lines = contour(&values, 2, 0.5);
        let expected = match corners {
            0 | 15 => 0,
            0b0110 | 0b1001 => 2,
            _ => 1,
        };
        assert_eq!(lines.len(), expected, "{corners:04b}");
    }
    // The high corners are connected if the middle is high, so the low ones are cut off.
    let cuts = |lines: Vec<[f64; 4]>, x: f64, y: f64| {
        let near = |l: &[f64; 4]| (0.5 * (l[0] + l[2]) - x).hypot(0.5 * (l[1] + l[3]) - y) < 0.5;
        lines.iter().filter(|l| near(l)).count()
    };
    assert_eq!(cuts(contour(&[9.0, 0.0, 0.0, 9.0], 2, 1.0), 1.0, 0.0), 1);
    assert_eq!(cuts(contour(&[2.0, 0.0, 0.0, 1.5], 2, 1.0), 0.0, 0.0), 1);
}

#[test]
fn lines_end_when_they_should() {
    let right = |_: [f64; 3]| [2.0, 0.0, 0.0];
    let line = trace(right, [0.0; 3], |p| (p[0] < 0.95).then_some(0.1), 100);
    assert_eq!(line.len(), 11);
    assert!((line[10][0] - 1.0).abs() < 1e-12);
    // Against the field, and never more steps than allowed.
    let back = trace(right, [0.0; 3], |_| Some(-0.1), 5);
    assert!(back.len() == 6 && back[5][0] < -0.49);
    // There is no direction in a field of zero.
    assert_eq!(trace(|_| [0.0; 3], [1.0; 3], |_| Some(0.1), 9), [[1.0; 3]]);
    assert!(contour(&[], 3, 0.0).is_empty());
}
