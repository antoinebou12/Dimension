use algorithms::more_statistic::Pcg32;
use algorithms::sound::filters::*;
use algorithms::sound::sampling::sine;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

const RATE: f64 = 48_000.0;

/// |a s² + b s + c| for s = iw.
fn size([a, b, c]: [f64; 3], w: f64) -> f64 {
    (c - a * w * w).hypot(b * w)
}

#[test]
fn biquads_copy_the_analog_filters_of_the_cookbook() {
    let mut random = Pcg32::new(1);
    for _ in 0..200 {
        let corner = 50.0 + 20_000.0 * random.unit();
        let q = 0.3 + 9.0 * random.unit();
        let decibels = 40.0 * random.unit() - 20.0;
        let a = 10_f64.powf(decibels / 40.0);
        let below = [1.0, 1.0 / q, 1.0];
        let filters = [
            (Biquad::low_pass(corner, RATE, q), [0.0, 0.0, 1.0], below),
            (Biquad::high_pass(corner, RATE, q), [1.0, 0.0, 0.0], below),
            (
                Biquad::band_pass(corner, RATE, q),
                [0.0, 1.0 / q, 0.0],
                below,
            ),
            (
                Biquad::peak(corner, RATE, q, decibels),
                [1.0, a / q, 1.0],
                [1.0, 1.0 / (a * q), 1.0],
            ),
        ];
        for (filter, above, below) in filters {
            for _ in 0..5 {
                let tone = 23_900.0 * random.unit();
                // The bilinear transform bends the frequencies like this.
                let w = (PI * tone / RATE).tan() / (PI * corner / RATE).tan();
                let wanted = size(above, w) / size(below, w);
                assert!((filter.gain(tone, RATE) - wanted).abs() < 1e-8 * (1.0 + wanted));
            }
            assert!(filter.poles().iter().all(|p| p.0.hypot(p.1) < 1.0));
        }
    }
}

#[test]
fn known_points_of_the_curves() {
    let low = Biquad::low_pass(1000.0, RATE, FRAC_1_SQRT_2);
    assert!((low.gain(0.0, RATE) - 1.0).abs() < 1e-12);
    assert!((low.gain(1000.0, RATE) - FRAC_1_SQRT_2).abs() < 1e-12);
    assert!(low.gain(24_000.0, RATE) < 1e-12);
    // Two poles make every octave four times quieter, which is 12 dB.
    assert!((low.gain(2000.0, RATE) / low.gain(4000.0, RATE) - 4.0).abs() < 0.3);
    assert!(low.zeros().iter().all(|z| (z.0 + 1.0).hypot(z.1) < 1e-6));
    let loud = Biquad::peak(3000.0, RATE, 2.0, 12.0);
    assert!((20.0 * loud.gain(3000.0, RATE).log10() - 12.0).abs() < 1e-9);
}

#[test]
fn a_filtered_tone_has_the_height_of_the_curve() {
    let filter = Biquad::band_pass(2000.0, RATE, 3.0);
    let taps = windowed_sinc(2000.0, RATE, 101);
    for tone in [500.0, 1900.0, 2500.0] {
        let input = sine(tone, RATE, 9600);
        let mut output = input.clone();
        // In two pieces, to see that the memory connects them.
        let mut memory = [0.0; 2];
        let (first, second) = output.split_at_mut(777);
        filter.filter(first, &mut memory);
        filter.filter(second, &mut memory);
        // The mean square of a sine wave is half of its squared height. 4800 samples are whole
        // periods of all three tones.
        let height = |x: &[f64]| (x[4800..].iter().map(|x| x * x).sum::<f64>() / 2400.0).sqrt();
        assert!((height(&output) - filter.gain(tone, RATE)).abs() < 1e-9);
        let finite = height(&finite_filter(&taps, &input));
        assert!((finite - finite_gain(&taps, tone, RATE)).abs() < 1e-9);
    }
}

#[test]
fn poles_and_zeros_explain_the_curve() {
    let filter = Biquad::peak(5000.0, RATE, 1.3, -9.0);
    for tone in [100.0, 5000.0, 15_000.0] {
        // The gain is the distance to the zeros, divided by the distance to the poles.
        let (sin, cos) = (TAU * tone / RATE).sin_cos();
        let distance = |p: &(f64, f64)| (cos - p.0).hypot(sin - p.1);
        let to_zeros: f64 = filter.zeros().iter().map(distance).product();
        let to_poles: f64 = filter.poles().iter().map(distance).product();
        let wanted = filter.b[0] * to_zeros / to_poles;
        assert!((filter.gain(tone, RATE) - wanted).abs() < 1e-12);
    }
}

#[test]
fn a_windowed_sinc_passes_low_tones_and_stops_high_ones() {
    let taps = windowed_sinc(6000.0, RATE, 201);
    let reversed: Vec<f64> = taps.iter().rev().copied().collect();
    let same = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-15;
    assert!(taps.iter().zip(&reversed).all(same));
    let decibels = |tone| 20.0 * finite_gain(&taps, tone, RATE).log10();
    // The corner is 5.5 · rate / taps wide, and half of the height lies in its middle.
    let half = 0.5 * 5.5 * RATE / 201.0;
    assert!((0..100).all(|i| decibels(f64::from(i) / 100.0 * (6000.0 - half)).abs() < 0.01));
    assert!((decibels(6000.0) + 6.02).abs() < 0.05);
    let above = |i: u32| 6000.0 + 1.05 * half + 172.0 * f64::from(i);
    assert!((0..100).all(|i| decibels(above(i)) < -74.0));
}
