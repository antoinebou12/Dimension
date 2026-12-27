use algorithms::optimization::kelly::{
    Crowd, KellyError, Outcome, best_share, break_even_share, growth, kelly_share, several_bets,
    win_or_lose,
};

#[test]
fn numbers_of_thorp() {
    // Example 2.1 of the paper: a coin with 53 % at even odds.
    let coin = win_or_lose(0.53, 1.0);
    assert!((kelly_share(0.53, 1.0) - 0.06).abs() < 1e-12);
    assert!((growth(&coin, 0.06) - 0.001_801).abs() < 1e-6);
    // The paper prints .11973 for the share without growth. The exact root is .119712.
    let zero = break_even_share(&coin).unwrap().unwrap();
    assert!((zero - 0.119_712).abs() < 1e-6 && growth(&coin, zero).abs() < 1e-15);
}

#[test]
fn the_search_finds_what_the_formula_says() {
    for chance in [0.01, 0.2, 0.5, 0.51, 0.75, 0.99, 1.0] {
        for payout in [0.1, 0.5, 1.0, 3.0, 10.0] {
            let found = best_share(&win_or_lose(chance, payout)).unwrap();
            let formula = kelly_share(chance, payout);
            assert!(
                (found - formula).abs() < 1e-9,
                "{chance} {payout}: {found} is not {formula}"
            );
        }
    }
}

#[test]
fn no_other_share_grows_faster() {
    let bets = several_bets(0.55, 1.2, 6).unwrap();
    let wheel = [(0.1, 6.0), (0.35, 0.4), (0.25, -0.5), (0.3, -1.0)];
    let wheel = wheel.map(|(chance, gain)| Outcome { chance, gain });
    for outcomes in [&bets[..], &wheel[..]] {
        let best = best_share(outcomes).unwrap();
        let most = growth(outcomes, best);
        assert!(best > 0.0 && most > 0.0);
        for i in 0..1000 {
            assert!(growth(outcomes, f64::from(i) / 1000.0) <= most + 1e-15);
        }
    }
}

#[test]
fn more_bets_at_once_allow_more() {
    let peak = |count| {
        let bets = several_bets(0.6, 1.0, count).unwrap();
        let sum: f64 = bets.iter().map(|bet| bet.chance).sum();
        assert!((sum - 1.0).abs() < 1e-12);
        let share = best_share(&bets).unwrap();
        (share, growth(&bets, share))
    };
    // One bet at a time is the plain formula, and two bets have four outcomes.
    assert!((peak(1).0 - 0.2).abs() < 1e-9);
    let two = [(0.36, 1.0), (0.48, 0.0), (0.16, -1.0)];
    let two = two.map(|(chance, gain)| Outcome { chance, gain });
    assert!((best_share(&two).unwrap() - peak(2).0).abs() < 1e-9);
    for count in 1..20 {
        let [few, more] = [peak(count), peak(count + 1)];
        assert!(more.0 > few.0 && more.1 > few.1);
    }
}

#[test]
fn the_crowd_follows_the_growth_rate() {
    let shares = [0.1, 0.2, 0.4];
    let mut crowd = Crowd::new(0.6, 1.0, &shares, 4000, 3).unwrap();
    for _ in 0..400 {
        crowd.play();
    }
    for (group, &share) in shares.iter().enumerate() {
        let expected = 400.0 * growth(&win_or_lose(0.6, 1.0), share);
        assert!((crowd.quantile(group, 0.5) - expected).abs() < 0.4);
    }
    // Twice the Kelly share is about the share without growth: half of the players have less.
    assert!((crowd.below_start(2) - 0.5).abs() < 0.05);
    assert!(crowd.below_start(0) < crowd.below_start(1));
    // The average of the careful group is close to (1 + 0.1 · 0.2)^400.
    assert!((crowd.average(0) - 400.0 * 1.02_f64.ln()).abs() < 0.2);
}

#[test]
fn falls_are_as_likely_as_thorp_says() {
    // Formula 7.13 for many small bets: x^(2 / c − 1) with c = 1 for full and 1/2 for half Kelly.
    let share = kelly_share(0.52, 1.0);
    let mut crowd = Crowd::new(0.52, 1.0, &[share, 0.5 * share], 1500, 5).unwrap();
    for _ in 0..6000 {
        crowd.play();
    }
    assert!((crowd.fell_to(0, 0.5) - 0.5).abs() < 0.04);
    assert!((crowd.fell_to(1, 0.5) - 0.125).abs() < 0.03);
}

#[test]
fn the_extremes_stay_numbers() {
    for chance in [0.0, 0.01, 0.99, 1.0] {
        for payout in [0.1, 10.0] {
            let shares = [0.0, 0.5, 1.0];
            let mut crowd = Crowd::new(chance, payout, &shares, 50, 1).unwrap();
            for _ in 0..500 {
                crowd.play();
            }
            for (group, &share) in shares.iter().enumerate() {
                for value in [
                    crowd.quantile(group, 0.0),
                    crowd.quantile(group, 1.0),
                    crowd.average(group),
                    crowd.below_start(group),
                    crowd.fell_to(group, 0.5),
                ] {
                    // Minus infinity is the logarithm of no money at all.
                    assert!(!value.is_nan() && value < f64::INFINITY);
                    assert!(value.is_finite() || share == 1.0);
                }
            }
        }
    }
    // So many good bets at once that the best share is almost everything, but not all.
    let bets = several_bets(0.99, 0.1, 20).unwrap();
    let share = best_share(&bets).unwrap();
    assert!(share > 0.9 && share < 1.0 && growth(&bets, share) > 0.0);
    assert_eq!(growth(&win_or_lose(0.6, 1.0), 1.0), f64::NEG_INFINITY);
    assert_eq!(break_even_share(&win_or_lose(0.4, 1.0)), Ok(None));
}

#[test]
fn wrong_input_is_an_error() {
    let unfair = [Outcome {
        chance: 0.4,
        gain: 1.0,
    }];
    assert_eq!(best_share(&unfair), Err(KellyError::Chance));
    assert_eq!(best_share(&win_or_lose(0.5, -2.0)), Err(KellyError::Payout));
    assert!(several_bets(f64::NAN, 1.0, 2).is_err());
    assert!(several_bets(0.5, 0.0, 2).is_err());
    assert!(several_bets(0.5, 1.0, 0).is_err());
    assert!(Crowd::new(0.5, 1.0, &[1.1], 10, 1).is_err());
    assert!(Crowd::new(0.5, 1.0, &[0.1], 0, 1).is_err());
}
