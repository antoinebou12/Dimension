use algorithms::images::fft2d::{C64, fft2d, filter_image_2d};

#[test]
fn fft2d_round_trip_matches_input() {
    let n = 16;
    let orig: Vec<f64> = (0..n * n)
        .map(|i| (i as f64 * 0.37).sin() * 0.5 + 0.5)
        .collect();
    let mut buf: Vec<C64> = orig.iter().map(|&re| C64 { re, im: 0.0 }).collect();
    fft2d(&mut buf, n, false);
    fft2d(&mut buf, n, true);
    for (a, b) in orig.iter().zip(&buf) {
        assert!((a - b.re).abs() < 1e-9 && b.im.abs() < 1e-9);
    }
}

#[test]
fn notch_filter_raises_psnr_on_noisy_stripes() {
    let unfiltered = filter_image_2d("noisy-stripes", 64, "lowpass", 32.0, 2.0);
    let notched = filter_image_2d("noisy-stripes", 64, "notch", 12.0, 3.0);
    assert!(
        notched.psnr_db > unfiltered.psnr_db + 2.0,
        "notch={} should beat unfiltered={}",
        notched.psnr_db,
        unfiltered.psnr_db
    );
    assert!(notched.energy_pct < 100.0 && notched.energy_pct > 50.0);
}
