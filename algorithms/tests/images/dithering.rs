use algorithms::images::dithering::{DitherMethod, DitherScene, apply_dither, ign};

#[test]
fn ign_stays_in_unit_interval_and_varies_spatially() {
    let mut min_v = 1.0_f32;
    let mut max_v = 0.0_f32;
    for row in 0..16 {
        for col in 0..16 {
            let v = ign(col, row, 0.0);
            assert!((0.0..1.0).contains(&v));
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    assert!(max_v - min_v > 0.8);
}

#[test]
fn dither_methods_reduce_lowpass_error_below_threshold() {
    let base = apply_dither(
        DitherScene::SphereRamp,
        DitherMethod::Threshold,
        64,
        48,
        2,
        1.0,
        0.0,
    );
    assert_eq!(base.original_rgba.len(), 64 * 48 * 4);
    assert_eq!(base.dithered_rgba.len(), 64 * 48 * 4);

    for method in [
        DitherMethod::Bayer4,
        DitherMethod::Bayer8,
        DitherMethod::FloydSteinberg,
        DitherMethod::FractionalIgn,
        DitherMethod::BlueNoise,
    ] {
        let out = apply_dither(DitherScene::SphereRamp, method, 64, 48, 2, 1.0, 0.0);
        assert!(
            out.lowpass_error < base.lowpass_error,
            "{method:?} lowpass {} should beat threshold {}",
            out.lowpass_error,
            base.lowpass_error
        );
    }
}
