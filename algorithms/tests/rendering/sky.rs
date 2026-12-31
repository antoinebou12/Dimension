use algorithms::rendering::sky::*;
use algorithms::statistic::Pcg32;

fn near(a: f32, b: f32, part: f32) -> bool {
    (a - b).abs() <= part * b.abs().max(1e-3)
}

#[test]
fn hdr_files_keep_the_light() {
    let sky = Sky::preset("sunset", 128).unwrap();
    let back = Sky::read_hdr(&sky.write_hdr()).unwrap();
    assert_eq!((back.width, back.height), (128, 64));
    for (a, b) in sky.rgb.chunks(3).zip(back.rgb.chunks(3)) {
        let most = a[0].max(a[1]).max(a[2]);
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() <= most / 128.0, "{a:?} {b:?}");
        }
    }
    // The flat encoding: one pixel of red 1 and one of blue 4.
    let mut flat = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 2\n".to_vec();
    flat.extend([128, 0, 0, 129, 0, 0, 128, 131]);
    let flat = Sky::read_hdr(&flat).unwrap();
    assert!(near(flat.rgb[0], 1.0, 0.01) && near(flat.rgb[5], 4.0, 0.01));

    let bytes = sky.write_hdr();
    assert!(Sky::read_hdr(b"GIF89a").is_err());
    assert!(Sky::read_hdr(&bytes[..bytes.len() / 2]).is_err());
}

#[test]
fn random_directions_by_brightness_give_the_exact_light() {
    for id in ["day", "workshop"] {
        let sky = Sky::preset(id, 128).unwrap();
        let sampler = SkySampler::new(&sky);
        let mut random = Pcg32::new(2);
        let count = 40_000;
        let (mut light, mut whole, mut differ) = (0.0_f64, 0.0_f64, 0);
        for _ in 0..count {
            let (d, chance) = sampler.sample([random.unit_f32(), random.unit_f32()]);
            differ += u32::from(!near(sampler.chance(d), chance, 1e-4));
            light += f64::from(sky.look(d)[1] * d[1].max(0.0) / chance);
            whole += 1.0 / f64::from(chance);
        }
        // Rounding moves a direction on the border of two pixels into the other one.
        assert!(differ <= 4, "{id}: {differ} chances differ");
        let exact = sky.irradiance([0.0, 1.0, 0.0])[1];
        let light = (light / f64::from(count)) as f32;
        assert!(near(light, exact, 0.02), "{id}: {light} instead of {exact}");
        // All directions together are the whole sphere.
        let whole = (whole / f64::from(count)) as f32 / (4.0 * std::f32::consts::PI);
        assert!(near(whole, 1.0, 0.1), "{id}: {whole}");
    }
}

#[test]
fn nine_numbers_are_enough_for_soft_light() {
    let sky = Sky::preset("overcast", 128).unwrap();
    let harmonics = sky.harmonics();
    for d in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.6, 0.0, -0.8]] {
        let (short, exact) = (irradiance_from(&harmonics, d, 3), sky.irradiance(d));
        assert!(near(short[1], exact[1], 0.05), "{d:?}: {short:?} {exact:?}");
    }
}

#[test]
fn only_skies_with_a_disk_have_a_sun() {
    for (id, _) in PRESETS {
        let sky = Sky::preset(id, 256).unwrap();
        assert!(sky.rgb.iter().all(|v| v.is_finite() && *v >= 0.0), "{id}");
        let sun = ["day", "sunset", "night"].contains(id);
        assert_eq!(sky.brightest().is_some(), sun, "{id}");
    }
    let day = Sky::preset("day", 1024).unwrap();
    let (sun, _) = day.brightest().unwrap();
    let beside = day.look([-sun[0], sun[1], -sun[2]]);
    assert!(day.look(sun)[1] > 5000.0 * beside[1]);
    assert!(Sky::preset("moonbase", 256).is_none());
}

#[test]
fn clouds_leave_room_for_the_sun() {
    const WIDTH: usize = 512;
    for id in ["day", "sunset", "night"] {
        let mut painter = SkyPainter::new(id, 64).unwrap();
        painter.restart_backdrop(WIDTH);
        assert!(painter.paint(usize::MAX), "{id}");
        let sky = painter.backdrop().unwrap();
        let left = sky.cover.unwrap().left;
        let [u, v] = place_of(painter.disk().unwrap().direction);
        let row = (v * (WIDTH / 2) as f32) as usize;
        let sun = left[row * WIDTH + (u * WIDTH as f32) as usize];
        assert!(sun > 200, "{id}: only {sun} of 255 of the sun is left");
        if id == "day" {
            // Between 6 and 60 degrees above the horizon.
            let seen = &left[WIDTH * WIDTH / 12..WIDTH * WIDTH * 7 / 30];
            let hidden: f32 = seen.iter().map(|v| 1.0 - f32::from(*v) / 255.0).sum();
            let share = hidden / seen.len() as f32;
            assert!((0.15..0.42).contains(&share), "clouds hide {share}");
        }
    }
}
