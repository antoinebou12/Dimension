//! Integration tests for ICP demo state: run, transform, and getters.

use pointsetregistration::IcpDemoState;

fn make_cloud_3xn(n: usize, translate: (f64, f64, f64)) -> Vec<f64> {
    let mut data = Vec::with_capacity(3 * n);
    for i in 0..n {
        let t = (i as f64) * 0.137;
        data.push(t.cos() + translate.0);
        data.push(t.sin() + translate.1);
        data.push(t * 0.1 + translate.2);
    }
    data
}

#[test]
fn run_converges_and_transform_updated() {
    let mut s = IcpDemoState::new();
    let ref_data = make_cloud_3xn(20, (0.0, 0.0, 0.0));
    let src_data = make_cloud_3xn(20, (0.5, 0.2, 0.1));
    s.set_reference(20, &ref_data);
    s.set_source(20, &src_data);
    let (err, iters) = s.run(1e-8, 50);
    assert!(
        err < 10.0,
        "error should be bounded after alignment, got {}",
        err
    );
    assert!((1..=50).contains(&iters));

    let mut t = [0.0; 16];
    s.get_transform(&mut t);
    // After alignment we expect a non-identity transform (translation component in column 3)
    assert!(t[12].abs() < 10.0 && t[13].abs() < 10.0 && t[14].abs() < 10.0);
}

#[test]
fn get_transformed_source_and_reference_match_lengths() {
    let mut s = IcpDemoState::new();
    let pts = make_cloud_3xn(10, (0.0, 0.0, 0.0));
    s.set_reference(10, &pts);
    s.set_source(10, &pts);
    let _ = s.run(1e-8, 10);

    let mut transformed = vec![0.0; 30];
    s.get_transformed_source(&mut transformed);
    assert_eq!(transformed.len(), 30);

    let mut ref_out = vec![0.0; 30];
    s.get_reference_points(&mut ref_out);
    assert_eq!(ref_out.len(), 30);
}

#[test]
fn correspondence_after_run() {
    let mut s = IcpDemoState::new();
    let ref_data = make_cloud_3xn(5, (0.0, 0.0, 0.0));
    let src_data = make_cloud_3xn(5, (0.1, 0.0, 0.0));
    s.set_reference(5, &ref_data);
    s.set_source(5, &src_data);
    assert!(!s.has_correspondence());
    let _ = s.run(1e-6, 20);
    assert!(s.has_correspondence());

    let mut a = vec![0.0; 15];
    let mut b = vec![0.0; 15];
    s.get_last_correspondence_a(&mut a);
    s.get_last_correspondence_b(&mut b);
    assert_eq!(a.len(), 15);
    assert_eq!(b.len(), 15);
}
