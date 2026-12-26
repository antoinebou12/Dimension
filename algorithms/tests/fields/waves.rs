use algorithms::fields::waves::*;
use std::f64::consts::{FRAC_PI_4, TAU};

/// Runs a tank where some cells go up and down with a wavelength in cells.
fn shake(tank: &mut Tank, cells: &[(usize, usize)], reach: f32, wavelength: f32, steps: usize) {
    for i in 0..steps {
        let phase = i as f32 * reach / wavelength;
        for &(x, y) in cells {
            tank.push(x, y, (std::f32::consts::TAU * phase).cos());
        }
        tank.step();
    }
}

#[test]
fn a_step_that_is_too_long_is_refused() {
    assert_eq!(Tank::new(9, 9, 0.9).err(), Some(WrongStep(0.9)));
    assert!(Tank::new(9, 9, 0.0).is_err());
    assert!(Tank::new(9, 9, f32::NAN).is_err());
    // The longest allowed step stays calm, also with the shortest wave that the grid has.
    let mut tank = Tank::new(60, 60, MAX_STEP).unwrap();
    for i in 0..60 * 60 {
        tank.push(i % 60, i / 60, if i % 2 == 0 { 0.1 } else { -0.1 });
    }
    (0..1000).for_each(|_| tank.step());
    assert!(tank.heights().iter().all(|h| h.abs() < 1.0));
}

#[test]
fn beaches_swallow_waves_and_walls_send_them_back() {
    let (width, height, reach) = (240, 180, 0.6);
    let source = [(120, 90)];
    let energy = |tank: &Tank| tank.heights().iter().map(|h| h * h).sum::<f32>();
    let run = |wall: bool| {
        let mut tank = Tank::new(width, height, reach).unwrap();
        for i in 0..width.max(height) {
            for (x, y) in [(i, 50), (i, 130), (50, i), (190, i)] {
                if wall && x < width && y < height {
                    tank.set_speed(x, y, 0.0);
                }
            }
        }
        shake(&mut tank, &source, reach, 12.0, 100);
        let start = energy(&tank);
        (0..500).for_each(|_| tank.step());
        energy(&tank) / start
    };
    let (open, closed) = (run(false), run(true));
    assert!(open < 2e-3, "{open}");
    assert!(closed > 0.3, "{closed}");
}

#[test]
fn two_sources_are_bright_where_the_formula_says() {
    let (width, height, reach) = (260, 240, 0.8);
    let (wavelength, spacing) = (14.0, 40);
    let mut tank = Tank::new(width, height, reach).unwrap();
    let sources = [(40, 120 - spacing / 2), (40, 120 + spacing / 2)];
    shake(&mut tank, &sources, reach, wavelength, 420);

    // Mean of the square of the height along a line at the right, over ten periods.
    let screen = 200;
    let mut bright = vec![0.0_f32; height];
    for i in 420..420 + (10.0 * wavelength / reach) as usize {
        let phase = std::f32::consts::TAU * i as f32 * reach / wavelength;
        sources
            .iter()
            .for_each(|&(x, y)| tank.push(x, y, phase.cos()));
        tank.step();
        for (y, sum) in bright.iter_mut().enumerate() {
            *sum += tank.height_at(screen, y).powi(2);
        }
    }
    let most = bright.iter().copied().fold(0.0, f32::max);
    let found = peaks(&bright, 0.3 * most);
    let expected = bright_places(160.0, spacing as f64, f64::from(wavelength));
    // The middle, and the first maximum on both sides.
    for wanted in [120.0 - expected[1], 120.0, 120.0 + expected[1]] {
        let error = found.iter().map(|y| (f64::from(*y) - wanted).abs());
        let nearest = error.fold(f64::INFINITY, f64::min);
        assert!(nearest < 2.0, "{wanted} is not in {found:?}");
    }
}

#[test]
fn a_slower_place_bends_waves_like_snell() {
    let (width, height, reach) = (260, 200, 0.8_f32);
    let mut tank = Tank::new(width, height, reach).unwrap();
    // The border leans by 45 degrees. Behind it, waves are 0.6 times as fast.
    for y in 0..height {
        for x in 0..width {
            if x as f32 - y as f32 > 20.0 {
                tank.set_speed(x, y, 0.6);
            }
        }
    }
    let line: Vec<_> = (0..height).map(|y| (26, y)).collect();
    shake(&mut tank, &line, reach, 16.0, 420);
    let mut flow = [0.0_f64; 2];
    for i in 420..420 + (6.0 * 16.0 / reach) as usize {
        let phase = std::f32::consts::TAU * i as f32 * reach / 16.0;
        line.iter().for_each(|&(x, y)| tank.push(x, y, phase.cos()));
        tank.step();
        let now = tank.flow([150, 90], [180, 110]);
        flow = [flow[0] + f64::from(now[0]), flow[1] + f64::from(now[1])];
    }
    // Straight on, the wave would keep 45 degrees to the border. It turns by the difference.
    let expected = FRAC_PI_4 - refracted_angle(FRAC_PI_4, 1.0, 0.6).unwrap();
    let found = (-flow[1]).atan2(flow[0]);
    assert!((found - expected).abs() < 0.03, "{found} {expected}");
    assert_eq!(refracted_angle(1.0, 0.6, 1.0), None);
}

#[test]
fn a_string_moves_like_the_sum_of_its_modes() {
    let pieces = 120;
    let mut string = TightString::pluck(pieces, 0.3, 1.0);
    let start = string.modes(200);
    // A pluck in the middle of a mode with 10 arcs does not move that mode at all.
    let formula = |n: f64| 2.0 * (n * 0.3 * TAU / 2.0).sin() / (n * n * 0.21 * 9.869_604_401);
    for n in [1, 2, 3, 10] {
        assert!((start[n - 1] - formula(n as f64)).abs() < 1e-3, "mode {n}");
    }
    (0..77).for_each(|_| string.step());
    for (i, height) in string.heights().iter().enumerate() {
        let part = |n: usize| {
            let turns = (n * 77) as f64 / (2 * pieces) as f64;
            let sine = (TAU * (n * i) as f64 / (2 * pieces) as f64).sin();
            start[n - 1] * (TAU * turns).cos() * sine
        };
        let sum: f64 = (1..pieces).map(part).sum();
        assert!((sum - height).abs() < 1e-9);
    }
    // One mode only goes up and down in its own shape.
    let mut mode = TightString::mode(pieces, 3, 0.5);
    (0..40).for_each(|_| mode.step());
    assert!((mode.modes(3)[2] + 0.5).abs() < 1e-12);
}

#[test]
fn small_helpers_find_peaks_and_wavelengths() {
    let wave = |i: usize| (0.31 * i as f32 + 0.4).sin();
    let values: Vec<f32> = (0..200).map(wave).collect();
    let found = wavelength(&values).unwrap();
    assert!((found - std::f32::consts::TAU / 0.31).abs() < 0.01);
    let top = peaks(&values, 0.5)[0];
    assert!((0.31 * top + 0.4 - std::f32::consts::FRAC_PI_2).abs() < 0.01);
    assert_eq!(wavelength(&[0.0; 9]), None);
    assert_eq!(wavelength(&[]), None);
    assert!(peaks(&[1.0, 2.0], 0.0).is_empty());
    assert_eq!(doppler_wavelength(2.0, 0.5, 1.0), 1.0);
    assert_eq!(doppler_wavelength(2.0, -0.5, 1.0), 3.0);
}
