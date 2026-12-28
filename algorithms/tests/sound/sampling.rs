use algorithms::more_statistic::Pcg32;
use algorithms::sound::sampling::*;

#[test]
fn a_tone_and_its_alias_have_the_same_samples() {
    let mut random = Pcg32::new(1);
    for _ in 0..100 {
        let rate = 1000.0 + 7000.0 * random.unit();
        let frequency = 4.0 * rate * random.unit();
        let heard = alias(frequency, rate);
        assert!(heard.abs() <= 0.5 * rate);
        let pairs = sine(frequency, rate, 50)
            .into_iter()
            .zip(sine(heard, rate, 50));
        assert!(pairs.into_iter().all(|(a, b)| (a - b).abs() < 1e-10));
    }
}

#[test]
fn every_bit_removes_six_decibels_of_noise() {
    // The tone does not fit to the rate, so that the samples visit all heights.
    let signal = sine(441.123, 48_000.0, 100_000);
    for bits in 6..=16 {
        let copy: Vec<f64> = signal.iter().map(|&x| quantize(x, bits)).collect();
        let rule = 6.02 * f64::from(bits) + 1.76;
        assert!((signal_to_noise(&signal, &copy) - rule).abs() < 0.3);
    }
    assert_eq!(signal_to_noise(&signal, &signal), f64::INFINITY);
}

#[test]
fn quantized_values_are_one_of_the_steps() {
    let mut random = Pcg32::new(2);
    for bits in 1..=8 {
        let step = 2.0 / f64::from(1 << bits);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..20_000 {
            let value = 2.0 * random.unit() - 1.0;
            let rounded = quantize(value, bits);
            assert!((value - rounded).abs() <= 0.5 * step + 1e-12);
            seen.insert(rounded.to_bits());
        }
        assert_eq!(seen.len(), 1 << bits);
    }
    assert_eq!((quantize(1.0, 1), quantize(-1.0, 1)), (0.5, -0.5));
}
