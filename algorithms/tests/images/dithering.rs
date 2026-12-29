use algorithms::images::dithering::{
    DitherMethod, DitherScene, apply_dither, ign, render_dither_scene,
};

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

/// The width and the height of an object in pixels: from the first to the last pixel of it in the
/// row and in the column through its middle.
fn extent(picture: &[[f32; 3]], [w, h]: [usize; 2], [col, row]: [usize; 2]) -> [f32; 2] {
    let from_first_to_last = |pixels: Vec<usize>| {
        let is_object = |&i: &usize| picture[i][0] > 0.0;
        let first = pixels.iter().position(is_object);
        let last = pixels.iter().rposition(is_object);
        first.zip(last).map_or(0.0, |(a, b)| (b - a + 1) as f32)
    };
    [
        from_first_to_last((0..w).map(|x| row * w + x).collect()),
        from_first_to_last((0..h).map(|y| y * w + col).collect()),
    ]
}

/// 1 where a picture differs from its background, so only the object is left.
fn difference(a: &[[f32; 3]], b: impl Fn(usize) -> [f32; 3]) -> Vec<[f32; 3]> {
    let changed = |i: usize, p: &[f32; 3]| f32::from(u8::from((p[0] - b(i)[0]).abs() > 0.005));
    let row = a.iter().enumerate();
    row.map(|(i, p)| [changed(i, p); 3]).collect()
}

/// A sphere must be as wide as it is high in pixels, whatever the shape of the picture is.
#[test]
fn round_things_are_round_in_wide_and_tall_pictures() {
    for [w, h] in [[320_usize, 120_usize], [160, 120], [120, 120], [120, 320]] {
        // The background of both scenes only depends on the place, so it can be taken away.
        let place = |i: usize| {
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            (x / w as f32, y / h as f32)
        };
        let sphere = render_dither_scene(DitherScene::SphereRamp, w, h);
        let object = difference(&sphere, |i| {
            let (u, v) = place(i);
            // Below is the ramp, which is not part of the object.
            if v > 0.8 {
                [u; 3]
            } else {
                [(0.08 + 0.36 * u + 0.16 * (1.0 - v)) * 0.9; 3]
            }
        });
        let [across, down] = extent(&object, [w, h], [w / 2, 2 * h / 5]);
        assert!((across - down).abs() <= 1.0, "{w} x {h}: {across} {down}");
        let exact = 2.0 * 0.56 / 2.2 * w.min(h) as f32;
        assert!((across - exact).abs() <= 2.0, "{across} instead of {exact}");
    }
}
