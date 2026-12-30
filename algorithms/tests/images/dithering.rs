use algorithms::images::dithering::{
    ATKINSON, Color, Diffusion, FLOYD_STEINBERG, JARVIS, Method, Palette, Scene, dither, draw,
    error_from_afar, from_screen, on_ramp,
};

const INK: Palette = Palette::Levels(2);

fn mean(image: &[Color]) -> f32 {
    image.iter().flatten().sum::<f32>() / (3 * image.len()) as f32
}

#[test]
fn a_pixel_hands_its_error_to_four_neighbors() {
    let image = [[0.6; 3]; 9];
    let mut diffusion = Diffusion::new(&image, 3, &INK, FLOYD_STEINBERG, false);
    diffusion.next();
    let step = diffusion.next().expect("nine pixels");
    // The first pixel turned white, 0.4 too bright, so its neighbor wants 7/16 of that less.
    assert_eq!((step.at, step.chosen), ([1, 0], [0.0; 3]));
    assert!((step.wanted[0] - (0.6 - 0.4 * 7.0 / 16.0)).abs() < 1e-6);
    let error = 0.425;
    let after = [2, 3, 4, 5].map(|i| diffusion.image[i][0]);
    let from_first = [0.0, -0.4 * 5.0 / 16.0, -0.4 / 16.0, 0.0];
    for (i, weight) in [7.0, 3.0, 5.0, 1.0].into_iter().enumerate() {
        let wanted = 0.6 + from_first[i] + error * weight / 16.0;
        assert!((after[i] - wanted).abs() < 1e-6, "neighbor {i}: {after:?}");
    }
}

#[test]
fn error_diffusion_keeps_the_mean_brightness() {
    let (width, height) = (160, 120);
    for level in [0.03, 0.31, 0.5, 0.87] {
        let flat = vec![[level; 3]; width * height];
        for kernel in [FLOYD_STEINBERG, JARVIS] {
            let few = dither(&flat, width, &INK, Method::Diffusion(kernel));
            assert!((mean(&few) - level).abs() < 0.01, "{level} {}", mean(&few));
        }
    }
    let ball = draw(Scene::Ball, width, height);
    for palette in [INK, Palette::Levels(4)] {
        let few = dither(&ball, width, &palette, Method::Diffusion(FLOYD_STEINBERG));
        assert!((mean(&few) - mean(&ball)).abs() < 0.005);
    }
    // Atkinson drops a quarter of the error, so a dark gray turns black.
    let dark = vec![[0.03; 3]; width * height];
    assert!(mean(&dither(&dark, width, &INK, Method::Diffusion(ATKINSON))) < 0.01);
}

#[test]
fn thresholds_turn_on_exactly_the_right_number_of_pixels() {
    for part in [1, 7, 32, 50] {
        let flat = vec![[part as f32 / 64.0; 3]; 64 * 64];
        for method in [Method::Bayer(3), Method::BlueNoise] {
            let few = dither(&flat, 64, &INK, method);
            let white = few.iter().filter(|c| c[0] > 0.5).count();
            assert_eq!(white, 64 * part, "{method:?}");
        }
    }
}

#[test]
fn from_afar_every_method_beats_the_closest_color() {
    let greens = [[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]];
    let greens = greens.map(|c: [u8; 3]| c.map(|v| from_screen(f32::from(v) / 255.0)));
    for (scene, palette) in [
        (Scene::Ball, INK),
        (Scene::Ring, Palette::Levels(4)),
        (Scene::Sunset, Palette::Levels(3)),
        (Scene::Sunset, Palette::List(greens.to_vec())),
    ] {
        let mut image = draw(scene, 96, 72);
        if let Palette::List(ramp) = &palette {
            image = image.iter().map(|c| on_ramp(*c, ramp)).collect();
        }
        let error = |method| error_from_afar(&image, &dither(&image, 96, &palette, method), 96);
        let bands = error(Method::Closest);
        for method in [
            Method::Bayer(2),
            Method::Bayer(3),
            Method::BlueNoise,
            Method::GradientNoise(0),
            Method::Diffusion(FLOYD_STEINBERG),
            Method::Diffusion(JARVIS),
            Method::Diffusion(ATKINSON),
        ] {
            let dots = error(method);
            assert!(dots < bands, "{scene:?} {method:?}: {dots} and {bands}");
        }
    }
}

/// The ball is where the picture differs from its smooth background.
#[test]
fn the_ball_is_round_in_wide_and_tall_pictures() {
    for (width, height) in [(320, 120), (160, 120), (120, 120), (120, 320)] {
        let image = draw(Scene::Ball, width, height);
        let is_ball = |x: usize, y: usize| {
            let (u, v) = (
                (x as f32 + 0.5) / width as f32,
                (y as f32 + 0.5) / height as f32,
            );
            let back = 1.15 * (0.08 + 0.36 * u + 0.16 * (1.0 - v));
            v < 0.8 && (image[y * width + x][2] - from_screen(back)).abs() > 0.004
        };
        let extent = |hits: Vec<usize>| hits[hits.len() - 1] - hits[0] + 1;
        let middle = (0.4 * height as f32) as usize;
        let wide = extent((0..width).filter(|&x| is_ball(x, middle)).collect());
        let high = extent((0..height).filter(|&y| is_ball(width / 2, y)).collect());
        let wanted = 2.0 * 0.56 * width.min(height) as f32 / 2.2;
        assert!(
            wide.abs_diff(high) <= 1,
            "{width} × {height}: {wide} {high}"
        );
        assert!((wide as f32 - wanted).abs() < 2.0, "{wide} and {wanted}");
    }
}
