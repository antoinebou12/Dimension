use algorithms::sound::noise_colors::{COLORS, Color, Dice, bands, noise, slope, spectrum};

#[test]
fn each_color_has_its_slope() {
    for (color, truth) in COLORS.into_iter().zip([-6.0, -3.0, 0.0, 3.0, 6.0]) {
        for seed in [1, 2] {
            let found = slope(&noise(color, 1 << 16, seed));
            assert!((found - truth).abs() < 0.35, "{color:?}: {found}");
        }
    }
}

#[test]
fn samples_have_the_mean_zero_and_the_size_one() {
    for color in COLORS {
        let samples = noise(color, 20_000, 3);
        let mean = |f: fn(f64) -> f64| samples.iter().map(|&x| f(x)).sum::<f64>() / 20_000.0;
        assert!(mean(|x| x).abs() < 1e-9 && (mean(|x| x * x) - 1.0).abs() < 1e-9);
        assert_eq!(samples, noise(color, 20_000, 3));
        assert_ne!(samples, noise(color, 20_000, 4));
    }
    assert!(noise(Color::Pink, 0, 1).is_empty());
}

#[test]
fn never_more_than_one_die_rolls() {
    let mut dice = Dice::new(5, 1);
    let mut rolls = [0; 5];
    for step in 1..=64 {
        let before = dice.values().to_vec();
        let rolled = dice.roll();
        let changed: Vec<usize> = (0..5).filter(|&i| before[i] != dice.values()[i]).collect();
        assert_eq!(
            changed,
            rolled.into_iter().collect::<Vec<_>>(),
            "at step {step}"
        );
        rolled.into_iter().for_each(|die| rolls[die] += 1);
    }
    assert_eq!(rolls, [32, 16, 8, 4, 2]);
}

#[test]
fn the_sum_of_the_dice_stays_exact() {
    let mut dice = Dice::new(12, 9);
    for _ in 0..100_000 {
        let sample = dice.next_sample();
        assert!((sample - dice.values().iter().sum::<f64>()).abs() <= 1.0 + 1e-9);
    }
}

#[test]
fn the_spectrum_finds_a_tone_and_keeps_the_power() {
    // 32 waves in 1024 samples, with the mean square 0.5.
    let tone: Vec<f64> = (0..8192)
        .map(|i| (std::f64::consts::TAU * f64::from(i) * 32.0 / 1024.0).sin())
        .collect();
    let power = spectrum(&tone, 1024);
    assert_eq!(power.len(), 513);
    let strongest = (0..513).max_by(|&a, &b| power[a].total_cmp(&power[b]));
    assert_eq!(strongest, Some(32));
    assert!((power.iter().sum::<f64>() - 0.5).abs() < 1e-9);
    assert!(power[40..].iter().all(|p| *p < 1e-20));
    // For noise, the sum is the mean square, too.
    let sum = spectrum(&noise(Color::White, 1 << 16, 5), 2048)
        .iter()
        .sum::<f64>();
    assert!((sum - 1.0).abs() < 0.02, "{sum}");
}

#[test]
fn the_spectrum_matches_the_slow_definition() {
    let samples = noise(Color::Pink, 64, 2);
    for (k, power) in spectrum(&samples, 64).iter().enumerate() {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, x) in samples.iter().enumerate() {
            let turn = std::f64::consts::TAU * i as f64 / 64.0;
            let faded = x * (0.5 - 0.5 * turn.cos());
            re += faded * (k as f64 * turn).cos();
            im += faded * (k as f64 * turn).sin();
        }
        let both = if k == 0 || k == 32 { 1.0 } else { 2.0 };
        let truth = both * (re * re + im * im) / (0.375 * 64.0 * 64.0);
        assert!((power - truth).abs() < 1e-12);
    }
}

#[test]
fn bands_cover_the_octaves_in_order() {
    let points = bands(&vec![1.0; 2049], 0.01, 0.16);
    assert_eq!(points.len(), 32);
    assert!(points.windows(2).all(|p| p[0][0] < p[1][0]));
    assert!(
        points
            .iter()
            .all(|p| p[1] == 0.0 && (0.01..0.16).contains(&p[0]))
    );
    // Very low bands without a single number are left out.
    assert!(bands(&[1.0; 9], 0.001, 0.5).len() < 20);
}
