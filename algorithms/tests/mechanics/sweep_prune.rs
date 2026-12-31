use algorithms::mechanics::sweep_prune::{Rect, SweepPrune};

/// Boxes that are spread evenly over a field, at a time.
fn boxes(count: usize, wide: f64, time: f64) -> Vec<Rect> {
    let place = |i: usize, k: f64| {
        let i = i as f64;
        (k * i + 0.02 * time * (i + k).sin()).rem_euclid(1.0)
    };
    (0..count)
        .map(|i| {
            let low = [wide * place(i, 0.754_877), 10.0 * place(i, 0.569_84)];
            let high = [low[0] + 1.0, low[1] + 0.8];
            Rect { low, high }
        })
        .collect()
}

#[test]
fn finds_the_same_pairs_as_comparing_all() {
    let mut sweep = SweepPrune::default();
    for step in 0..30 {
        let boxes = boxes(120, 10.0, f64::from(step));
        let mut found = Vec::new();
        for stop in sweep.sweep(&boxes) {
            let pair = |i: usize| (i.min(stop.start), i.max(stop.start));
            found.extend(stop.found.into_iter().map(pair));
        }
        found.sort_unstable();
        let all: Vec<_> = (0..120)
            .flat_map(|i| (i + 1..120).map(move |j| (i, j)))
            .filter(|&(i, j)| boxes[i].overlaps(&boxes[j]))
            .collect();
        assert!(all.len() > 10);
        assert_eq!(found, all);
    }
}

#[test]
fn a_wide_field_and_a_known_order_save_work() {
    let checks = |wide: f64| -> usize {
        let stops = SweepPrune::default().sweep(&boxes(200, wide, 0.0));
        stops.iter().map(|s| s.open.len()).sum()
    };
    // Shadows of 1 m on 20 m meet in a tenth of all 19900 pairs. In a tower, they all do.
    assert!((1_500..2_300).contains(&checks(20.0)));
    assert_eq!(checks(0.1), 19_900);

    let mut sweep = SweepPrune::default();
    let mut swaps = |time: f64| {
        sweep.sweep(&boxes(200, 10.0, time));
        sweep.swaps
    };
    let first = swaps(0.0);
    assert_eq!(swaps(0.0), 0);
    let later = swaps(0.2);
    assert!((1..first / 20).contains(&later), "{later} of {first}");
}
