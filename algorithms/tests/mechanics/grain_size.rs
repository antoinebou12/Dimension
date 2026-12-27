use algorithms::mechanics::dem::Hopper;
use algorithms::mechanics::grain_size::*;

const FRAME: f64 = 1.0 / 60.0;

#[test]
fn large_grains_rise_in_a_shaken_box() {
    let mut shaken = ShakenBox::new(0.008, 2.25, 1).unwrap();
    assert!(shaken.climb() < 0.1);
    for _ in 0..(12.0 / FRAME) as usize {
        shaken.advance(FRAME);
    }
    assert!(shaken.climb() > 0.5, "{}", shaken.climb());
}

#[test]
fn a_box_that_hardly_shakes_mixes_nothing() {
    let mut shaken = ShakenBox::new(0.008, 2.25, 1).unwrap();
    shaken.shaking = 0.5;
    for _ in 0..(3.0 / FRAME) as usize {
        shaken.advance(FRAME);
    }
    assert!(shaken.climb() < 0.1);
}

#[test]
fn no_setting_of_the_page_throws_grains_out() {
    for ratio in [1.0, 3.0] {
        for wall in [0.0, 0.8] {
            let mut shaken = ShakenBox::new(0.007, ratio, 3).unwrap();
            shaken.shaking = 4.0;
            shaken.inside.set_wall_friction(wall);
            let mut deepest: f64 = 0.0;
            for _ in 0..(1.5 / FRAME) as usize {
                shaken.advance(FRAME);
                deepest = deepest.max(shaken.inside.deepest());
            }
            // Hard hits press deep into this soft rubber, but no grain gets through another one.
            assert!(deepest < 0.8, "overlap of {deepest} radii");
            let (half, high) = (0.5 * ShakenBox::WIDTH, ShakenBox::HEIGHT);
            for g in &shaken.inside.grains {
                assert!(g.place[0].abs() < half && g.place[1] > 0.0 && g.place[1] < high);
            }
        }
    }
}

#[test]
fn a_filled_box_measures_its_density() {
    let mut filled = FilledBox::new(0.012, 2.0, 0.0, 1).unwrap();
    while !filled.is_done() {
        filled.advance(FRAME);
    }
    // Circles of almost one size cover 0.82 if they lie at random and 0.907 in the best pattern.
    let density = filled.density();
    assert!((0.82..0.91).contains(&density), "{density}");
}

#[test]
fn the_ideal_mixture_has_its_peak_where_all_gaps_are_full() {
    let alone = 0.88;
    let peak = (1.0 - alone) / (2.0 - alone);
    let [left, top, right] = [-0.02, 0.0, 0.02].map(|d| best_density(alone, peak + d));
    assert!(left < top && right < top);
    // The gaps are full: 0.88 of the area is large grains and 0.88 of the rest are small ones.
    assert!((top - (alone + (1.0 - alone) * alone)).abs() < 1e-12);
    assert!((best_density(alone, 0.0) - alone).abs() < 1e-12);
    assert!((best_density(alone, 1.0) - alone).abs() < 1e-12);
}

#[test]
fn the_fit_finds_a_law_that_is_there() {
    let law = Beverloo {
        factor: 0.9,
        border: 1.3,
    };
    let mut runs = Vec::new();
    for hole in [0.05, 0.08, 0.1] {
        for grain in [0.005, 0.01, 0.015] {
            runs.push([hole, grain, law.flow(hole, grain)]);
        }
    }
    let found = Beverloo::fit(&runs).unwrap();
    assert!((found.factor - 0.9).abs() < 1e-9 && (found.border - 1.3).abs() < 1e-9);
    // One size and one hole do not tell where the border is.
    assert_eq!(Beverloo::fit(&runs[..1]), None);
    // The wider hole for larger grains lets just as much through.
    let wider = law.hole_for(0.08, 0.001, 0.012);
    assert!((law.flow(wider, 0.012) / law.flow(0.08, 0.001) - 1.0).abs() < 1e-9);
}

#[test]
fn the_stored_runs_follow_the_law() {
    let law = Beverloo::fit(&FLOWS).unwrap();
    for [hole, grain, flow] in FLOWS {
        let error = law.flow(hole, grain) / flow - 1.0;
        assert!(error.abs() < 0.05, "{hole} {grain}: {error}");
    }
    // The page tells these numbers.
    assert!((law.factor - 1.03).abs() < 0.005 && (law.border - 1.82).abs() < 0.005);
    let flow = |size: f64| FLOWS.iter().find(|f| f[0] == 0.08 && f[1] == size);
    let (fine, coarse) = (flow(0.006).unwrap()[2], flow(0.013).unwrap()[2]);
    assert!((1.0 - coarse / fine - 0.29).abs() < 0.005);
}

#[test]
fn half_the_size_is_eight_times_the_work_in_the_plane() {
    let work = |grain| Work::plane(Hopper::RUBBER, grain, 0.1).unwrap();
    let [fine, coarse] = [work(0.005), work(0.01)];
    assert!((fine.grains / coarse.grains - 4.0).abs() < 1e-9);
    assert!((fine.steps / coarse.steps - 2.0).abs() < 1e-9);
    let space = |grain| Work::space(Hopper::RUBBER, grain, 0.1).unwrap().moves();
    assert!((space(0.005) / space(0.01) - 16.0).abs() < 1e-9);
}

/// Makes the numbers of `FLOWS` and `DENSITIES` again. Takes many minutes, so it only runs when it
/// is asked to: `cargo test --release --test mechanics -- --ignored stored_runs --nocapture`.
#[test]
#[ignore = "takes many minutes"]
fn the_stored_runs_can_be_made_again() {
    for [hole, grain, stored] in FLOWS {
        let flow = measure_flow(hole, grain).unwrap();
        println!("[{hole}, {grain}, {flow:.4}],");
        assert!((flow / stored - 1.0).abs() < 0.01);
    }
    for [ratio, share, stored] in DENSITIES {
        let density = measure_density(ratio, share).unwrap();
        println!("[{ratio}, {share}, {density:.4}],");
        assert!((density - stored).abs() < 0.001);
    }
}
