use algorithms::fields::blending::blend;

#[test]
fn a_patch_keeps_its_details_and_gets_the_new_brightness() {
    let (width, height) = (40, 30);
    let (mut picture, mut patch, mut mask) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..width * height {
        let (x, y) = ((i % width) as f64, (i / width) as f64);
        let detail = 5.0 * (0.9 * x).sin() * (0.7 * y).cos();
        // The same details in a slope, and in the dark.
        picture.push(100.0 + 2.0 * x - y + detail);
        patch.push(20.0 + detail);
        mask.push((x - 20.0).hypot(y - 15.0) < 9.0);
    }
    let before = picture.clone();
    for (p, inside) in picture.iter_mut().zip(&mask) {
        if *inside {
            *p = 0.0;
        }
    }
    let iterations = blend(&mut picture, &patch, width, &mask);
    // A slope has no curvature, so the solver finds exactly the picture that was there.
    let error = picture.iter().zip(&before).map(|(a, b)| (a - b).abs());
    assert!(error.fold(0.0, f64::max) < 0.01);
    assert!(iterations < 100, "{iterations}");
}

#[test]
fn an_empty_mask_changes_nothing() {
    let mut picture = [1.0, 2.0, 3.0, 4.0];
    assert_eq!(blend(&mut picture, &[0.0; 4], 2, &[false; 4]), 0);
    assert_eq!(picture, [1.0, 2.0, 3.0, 4.0]);
}
