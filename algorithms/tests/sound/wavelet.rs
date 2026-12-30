use algorithms::sound::filters::{centered_filter, windowed_sinc};
use algorithms::sound::sampling::{signal_to_noise, sine};
use algorithms::sound::wavelet::*;
use algorithms::statistic::Pcg32;

const RATE: f64 = 16_000.0;
const COUNT: usize = 1 << 15;
const BOTH: [Wavelet; 2] = [Wavelet::Haar, Wavelet::Daubechies4];

fn random_sound(count: usize) -> Vec<f64> {
    let mut random = Pcg32::new(5);
    (0..count).map(|_| 2.0 * random.unit() - 1.0).collect()
}

fn with_hiss(clean: &[f64], deviation: f64) -> Vec<f64> {
    let mut sound = clean.to_vec();
    add_hiss(&mut sound, deviation, &mut Pcg32::new(3));
    sound
}

#[test]
fn the_way_back_gives_the_same_sound() {
    for count in [2, 4, 48, 1024] {
        let sound = random_sound(count);
        for wavelet in BOTH {
            for levels in 0..=count.trailing_zeros() as usize {
                let back = Levels::new(&sound, wavelet, levels).unwrap().sound();
                let near = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-13;
                assert!(
                    sound.iter().zip(&back).all(near),
                    "{wavelet:?} {count} {levels}"
                );
            }
        }
    }
    assert_eq!(Levels::new(&[0.0; 12], Wavelet::Haar, 3), Err(BadLength));
    assert_eq!(Levels::new(&[], Wavelet::Haar, 0), Err(BadLength));
}

/// Parseval: the sum of the squares stays the same.
#[test]
fn the_energy_stays() {
    let sound = random_sound(4096);
    let energy = |values: &[f64]| values.iter().map(|x| x * x).sum::<f64>();
    for wavelet in BOTH {
        let parts = Levels::new(&sound, wavelet, 7).unwrap();
        let split: f64 = (1..=7).map(|level| energy(parts.details(level))).sum();
        let total = energy(&sound);
        assert!((split + energy(parts.rough()) - total).abs() < 1e-10 * total);
    }
}

/// 1,500 Hz lies in level 3, which has the tones from 1,000 to 2,000 Hz.
#[test]
fn a_tone_is_loudest_in_its_level() {
    assert_eq!(Levels::tones(3, RATE), 1000.0..2000.0);
    let tone = sine(1500.0, RATE, 4096);
    for wavelet in BOTH {
        let picture = Levels::new(&tone, wavelet, 6).unwrap().scalogram(8);
        let rows: Vec<f64> = picture.chunks(8).map(|row| row.iter().sum()).collect();
        let loudest = (0..6).max_by(|&a, &b| rows[a].total_cmp(&rows[b]));
        assert_eq!(loudest, Some(2), "{wavelet:?} {rows:?}");
    }
}

#[test]
fn the_limit_fits_to_the_hiss_and_removes_it() {
    let parts = |clean: &[f64]| Levels::new(&with_hiss(clean, 0.1), Wavelet::Daubechies4, 6);
    let measured = parts(&sticks(RATE, COUNT)).unwrap().hiss();
    assert!((measured / 0.1 - 1.0).abs() < 0.05, "{measured}");
    let mut only_hiss = parts(&vec![0.0; COUNT]).unwrap();
    let limit = only_hiss.limit();
    assert!(only_hiss.clean(Rule::Hard, limit) <= 5);
}

/// The low-pass filter gets its best corner, so the comparison is fair. Clicks are a case for
/// wavelets, and a melody is a case for the filter.
#[test]
fn wavelets_win_for_clicks_and_the_low_pass_filter_wins_for_a_melody() {
    let ratios = |clean: &[f64], levels: usize| {
        let noisy = with_hiss(clean, 0.05);
        let mut parts = Levels::new(&noisy, Wavelet::Daubechies4, levels).unwrap();
        let limit = parts.limit();
        parts.clean(Rule::Hard, limit);
        let filtered = |corner: f64| {
            let factors = windowed_sinc(corner, RATE, 101);
            signal_to_noise(clean, &centered_filter(&factors, &noisy))
        };
        let corners = [300.0, 500.0, 700.0, 1000.0, 1500.0, 2500.0, 3500.0, 5000.0];
        let best = corners.into_iter().map(filtered).fold(f64::MIN, f64::max);
        let after = signal_to_noise(clean, &parts.sound());
        (signal_to_noise(clean, &noisy), after, best)
    };
    let (before, wavelet, filter) = ratios(&sticks(RATE, COUNT), 6);
    assert!(
        wavelet > before + 9.0 && wavelet > filter + 3.0,
        "{before} {wavelet} {filter}"
    );
    let (before, wavelet, filter) = ratios(&melody(RATE, COUNT), 3);
    assert!(
        wavelet > before + 5.0 && filter > wavelet + 2.0,
        "{before} {wavelet} {filter}"
    );
}

#[test]
fn crackles_disappear_with_the_opposite_rule() {
    let clean = melody(RATE, COUNT);
    let mut noisy = clean.clone();
    add_crackles(&mut noisy, 60, 0.9, &mut Pcg32::new(4));
    let mut parts = Levels::new(&noisy, Wavelet::Daubechies4, 2).unwrap();
    parts.clean(Rule::Peaks, 0.06);
    let (before, after) = (
        signal_to_noise(&clean, &noisy),
        signal_to_noise(&clean, &parts.sound()),
    );
    assert!(after > before + 4.0, "{before} {after}");
}
