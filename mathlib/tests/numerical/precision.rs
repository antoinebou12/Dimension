use mathlib::precision::{EarthDrop, FrameClock, gap_f32, gap_f64, rim};
use mathlib::{kahan_sum, naive_sum, pairwise_sum};

#[test]
fn gaps_grow_with_the_number() {
    assert_eq!(gap_f32(1.0), 2_f32.powi(-23));
    assert_eq!(gap_f64(1.0), 2_f64.powi(-52));
    // From 2²⁴ on, f32 cannot count: 16777216 + 1 is 16777216.
    assert_eq!(gap_f32(16_777_216.0), 2.0);
    let worst = |distance| {
        let points = rim(distance, 0.3, 0.1, 40, true);
        let radii = points.iter().map(|[x, y]| (x.hypot(*y) - 0.3).abs());
        radii.fold(0.0, f64::max)
    };
    assert!(worst(10.0) < 1e-5 && worst(5e6) > 0.1);
}

#[test]
fn careful_sums_keep_the_small_numbers() {
    let values = vec![0.1_f32; 1_000_000];
    let error = |sum: f32| (f64::from(sum) - 1e5).abs();
    assert!(error(naive_sum(&values)) > 900.0);
    assert!(error(pairwise_sum(&values)) < 0.1);
    assert!(error(kahan_sum(&values)) < 0.01);
}

#[test]
fn a_clock_in_f32_runs_wrong_after_days() {
    let mut clock = FrameClock::new(60);
    let mut hours = |h: u32| {
        (0..h).for_each(|_| clock.advance(3600 * 60));
        (clock.seconds(), clock.single(), clock.corrected())
    };
    let (right, single, corrected) = hours(73);
    assert!((f64::from(single) - right).abs() > 100.0);
    assert!((f64::from(corrected) - right).abs() < 0.1);
    // A frame is rounded up to 1/32 s, and from 2¹⁹ s on it is too short to change the clock.
    let (_, single, _) = hours(80);
    assert_eq!(single, 524_288.0);
}

#[test]
fn a_better_formula_beats_more_bits() {
    let drop = EarthDrop::new(1000.0);
    assert!((drop.double - 0.0785).abs() < 1e-4);
    assert!((f64::from(drop.single) - drop.double).abs() > 0.05);
    assert!((f64::from(drop.rewritten) - drop.double).abs() < 1e-6);
}
