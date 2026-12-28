//! The two helpers that the other modules share.

use algorithms::linear::{Singular, solve_in_place};
use algorithms::more_statistic::Pcg32;

#[test]
fn the_generator_gives_the_published_numbers() {
    // First outputs of the reference implementation after pcg32_srandom(42, 54).
    let mut random = Pcg32::with_stream(42, 54);
    let expected = [
        0xa15c_02b7,
        0x7b47_f409,
        0xba1d_3330,
        0x83d2_f293,
        0xbfa4_784b,
        0xcbed_606e,
    ];
    assert_eq!(expected.map(|_: u32| random.next_u32()), expected);
}

#[test]
fn random_numbers_are_spread_evenly() {
    let mut random = Pcg32::new(3);
    let mut counts = [0_u32; 6];
    for _ in 0..60_000 {
        counts[random.below(6) as usize] += 1;
    }
    // The standard deviation of each count is about 91.
    assert!(
        counts.iter().all(|c| c.abs_diff(10_000) < 460),
        "{counts:?}"
    );
    let mean = (0..10_000).map(|_| random.unit()).sum::<f64>() / 10_000.0;
    assert!((mean - 0.5).abs() < 0.015, "{mean}");
    let sorted: Vec<_> = (0..100).collect();
    let mut order = sorted.clone();
    random.shuffle(&mut order);
    assert_ne!(order, sorted);
    order.sort_unstable();
    assert_eq!(order, sorted);
}

#[test]
fn the_solver_handles_zero_pivots_and_reports_what_is_missing() {
    let mut random = Pcg32::new(4);
    for n in 1..20 {
        let a: Vec<f64> = (0..n * n).map(|_| random.unit() - 0.5).collect();
        let x: Vec<f64> = (0..n).map(|i| i as f64 - 3.0).collect();
        let mut b: Vec<f64> = (0..n)
            .map(|i| (0..n).map(|k| a[i * n + k] * x[k]).sum())
            .collect();
        solve_in_place(&mut a.clone(), &mut b).unwrap();
        assert!(b.iter().zip(&x).all(|(b, x)| (b - x).abs() < 1e-8), "{n}");
    }
    let mut b = [2.0, 1.0];
    solve_in_place(&mut [0.0, 1.0, 1.0, 0.0], &mut b).unwrap();
    assert_eq!(b, [1.0, 2.0]);
    let twice = solve_in_place(&mut [1.0, 2.0, 2.0, 4.0], &mut [1.0, 2.0]);
    assert_eq!(twice, Err(Singular { column: 1 }));
    assert_eq!(solve_in_place(&mut [], &mut []), Ok(()));
}
