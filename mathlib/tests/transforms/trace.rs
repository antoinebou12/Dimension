//! The recorded steps must be the steps of the transform, and lead to its result.

use mathlib::transforms::{
    Complex64, TransformsError, arrow_chain, dct2_forward, dct2_products,
    dwt_haar_multilevel_forward, fft_forward, fft_forward_real, fft_trace, fourier_arrows,
    haar_steps, winding,
};
use std::f64::consts::TAU;

/// Not smooth, not symmetric, and with an average that is not zero.
fn signal(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| 0.7 + (1.3 * i as f64).sin() + if i % 5 == 2 { 1.5 } else { 0.0 })
        .collect()
}

fn close(a: Complex64, b: Complex64) -> bool {
    (a - b).norm() < 1e-9
}

#[test]
fn the_steps_of_the_fft_replay_to_its_result() {
    for n in [1, 2, 8, 64] {
        let x: Vec<Complex64> = signal(n).into_iter().map(Complex64::from).collect();
        let trace = fft_trace(&x).unwrap();
        // n/2 butterflies in each of the log2(n) stages
        assert_eq!(trace.butterflies.len(), n / 2 * n.trailing_zeros() as usize);
        let mut now: Vec<_> = trace.order.iter().map(|&i| x[i]).collect();
        for step in &trace.butterflies {
            assert!(close(now[step.upper], step.a) && close(now[step.lower], step.b));
            let (sum, difference) = step.results();
            now[step.upper] = sum;
            now[step.lower] = difference;
        }
        let expected = fft_forward(&x).unwrap();
        for ((a, b), c) in now.iter().zip(&expected).zip(&trace.result) {
            assert!(close(*a, *b) && close(*b, *c));
        }
    }
}

#[test]
fn eight_samples_stand_in_the_known_order() {
    let trace = fft_trace(&[Complex64::ONE; 8]).unwrap();
    // The bits of each number, read backward.
    assert_eq!(trace.order, [0, 4, 2, 6, 1, 5, 3, 7]);
    let error = fft_trace(&[Complex64::ONE; 6]).unwrap_err();
    assert_eq!(error, TransformsError::LengthNotPowerOfTwo(6));
    assert_eq!(fft_trace(&[]).unwrap_err(), TransformsError::EmptyInput);
}

#[test]
fn arrows_of_two_waves_have_their_heights() {
    let n = 64;
    let x: Vec<f64> = (0..n)
        .map(|i| i as f64 / n as f64)
        .map(|t| 0.25 + 2.0 * (TAU * 3.0 * t).cos() + 0.5 * (TAU * 9.0 * t).sin())
        .collect();
    let arrows = fourier_arrows(&x).unwrap();
    assert_eq!(arrows.len(), 33);
    let top: Vec<_> = arrows[..3]
        .iter()
        .map(|a| (a.frequency, a.length))
        .collect();
    for ((frequency, length), known) in top.iter().zip([(3, 2.0), (9, 0.5), (0, 0.25)]) {
        assert_eq!(*frequency, known.0);
        assert!((length - known.1).abs() < 1e-12);
    }
    // A sine is a cosine that starts a quarter of a turn later.
    assert!((arrows[1].angle + TAU / 4.0).abs() < 1e-9);
    assert!(arrows[3].length < 1e-12);
}

#[test]
fn all_arrows_together_are_the_signal() {
    for n in [1, 2, 4, 32] {
        let x = signal(n);
        let arrows = fourier_arrows(&x).unwrap();
        assert_eq!(arrows.len(), n / 2 + 1);
        assert!(arrows.windows(2).all(|w| w[0].length >= w[1].length));
        for (i, expected) in x.iter().enumerate() {
            let chain = arrow_chain(&arrows, i as f64 / n as f64);
            assert!((chain.last().unwrap().re - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn winding_adds_up_to_the_spectrum() {
    let x = signal(16);
    let spectrum = fft_forward_real(&x).unwrap();
    for (k, expected) in spectrum.iter().enumerate() {
        let sum = winding(&x, k as f64)
            .into_iter()
            .fold(Complex64::ZERO, |a, b| a + b);
        assert!(close(sum, *expected), "frequency {k}");
    }
}

#[test]
fn products_add_up_to_the_cosine_coefficients() {
    let x = signal(8);
    for (k, expected) in dct2_forward(&x).unwrap().iter().enumerate() {
        let sum: f64 = dct2_products(&x, k).iter().sum();
        assert!((sum - expected).abs() < 1e-12, "coefficient {k}");
    }
    assert!(dct2_products(&x, 8).iter().all(|&p| p == 0.0));
}

#[test]
fn haar_steps_average_by_hand() {
    let steps = haar_steps(&[4.0, 2.0, 5.0, 9.0], 2);
    let numbers: Vec<_> = steps
        .iter()
        .map(|s| (s.level, s.left, s.right, s.average, s.difference))
        .collect();
    let known = [
        (1, 4.0, 2.0, 3.0, 1.0),
        (1, 5.0, 9.0, 7.0, -2.0),
        (2, 3.0, 7.0, 5.0, -2.0),
    ];
    assert_eq!(numbers.len(), known.len());
    for (a, b) in numbers.iter().zip(known) {
        assert_eq!(a.0, b.0);
        for (x, y) in [(a.1, b.1), (a.2, b.2), (a.3, b.3), (a.4, b.4)] {
            assert!((x - y).abs() < 1e-12, "{a:?} is not {b:?}");
        }
    }
}

#[test]
fn haar_steps_are_the_transform_in_another_scale() {
    let x = signal(32);
    let levels = 5;
    let transform = dwt_haar_multilevel_forward(&x, levels);
    let steps = haar_steps(&x, levels);
    assert_eq!(steps.len(), 31);
    for step in &steps {
        let scale = 2.0_f64.powf(step.level as f64 / 2.0);
        // The details of a level stand behind all coarser numbers.
        let place = (x.len() >> step.level) + step.index;
        assert!((scale * step.difference - transform[place]).abs() < 1e-9);
        assert!((step.average + step.difference - step.left).abs() < 1e-12);
        assert!((step.average - step.difference - step.right).abs() < 1e-12);
    }
    let average = x.iter().sum::<f64>() / x.len() as f64;
    assert!((steps.last().unwrap().average - average).abs() < 1e-12);
}
