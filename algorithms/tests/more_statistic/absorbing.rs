use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::absorbing::*;
use algorithms::more_statistic::markov::MarkovChain;

#[test]
fn the_board_game_takes_as_long_as_published() {
    // Althoen, King and Schilling, "How Long Is a Game of Snakes and Ladders?", 1993: 39.2 moves.
    let game = Absorbing::new(&board_game(100, 6, &LADDERS_AND_SNAKES)).unwrap();
    assert_eq!(game.ends(), [100]);
    assert!((game.steps(0) - 39.2).abs() < 0.05, "{}", game.steps(0));
}

#[test]
fn the_distribution_has_the_mean_and_the_spread_of_the_equations() {
    for (chain, from) in [
        (board_game(100, 6, &LADDERS_AND_SNAKES), 0),
        (betting(12, 0.45), 4),
        (board_game(1, 6, &[]), 0),
    ] {
        let game = Absorbing::new(&chain).unwrap();
        let arrives = arrivals(&chain, from, 3000);
        let mean_of = |f: &dyn Fn(f64) -> f64| -> f64 {
            let terms = arrives.iter().enumerate();
            terms.map(|(n, chance)| chance * f(n as f64)).sum()
        };
        assert!((mean_of(&|_| 1.0) - 1.0).abs() < 1e-10);
        let mean = mean_of(&|n| n);
        assert!((mean - game.steps(from)).abs() < 1e-7);
        let spread = mean_of(&|n| (n - mean).powi(2)).sqrt();
        assert!((spread - game.spread(from)).abs() < 1e-6);
    }
}

#[test]
fn a_bet_follows_the_formulas_of_huygens() {
    for win in [0.5, 0.48, 0.7] {
        let goal = 20;
        let game = Absorbing::new(&betting(goal, win)).unwrap();
        assert_eq!(game.ends(), [0, goal]);
        let n = goal as f64;
        for coins in 0..=goal {
            let i = coins as f64;
            let odds: f64 = (1.0 - win) / win;
            let (rich, steps) = if win == 0.5 {
                (i / n, i * (n - i))
            } else {
                let rich = (1.0 - odds.powf(i)) / (1.0 - odds.powf(n));
                (rich, (i - n * rich) / (1.0 - 2.0 * win))
            };
            assert!((game.reaches(coins)[1] - rich).abs() < 1e-10);
            assert!((game.reaches(coins).iter().sum::<f64>() - 1.0).abs() < 1e-10);
            assert!((game.steps(coins) - steps).abs() < 1e-8);
        }
    }
}

#[test]
fn played_games_agree_with_the_equations() {
    let chain = board_game(100, 6, &LADDERS_AND_SNAKES);
    let game = Absorbing::new(&chain).unwrap();
    let mut random = Pcg32::new(5);
    let games = 20_000;
    let mut moves = 0_u32;
    for _ in 0..games {
        let mut square = 0;
        while square != 100 {
            square = chain.jump(square, &mut random);
            moves += 1;
        }
    }
    let mean = f64::from(moves) / f64::from(games);
    // Five standard errors of the mean.
    let error = game.spread(0) / f64::from(games).sqrt();
    assert!((mean - game.steps(0)).abs() < 5.0 * error, "{mean}");
}

#[test]
fn a_walk_without_an_end_is_an_error() {
    // From state 1, one can only go to 2 and back.
    let chain = MarkovChain::new(3, vec![1., 0., 0., 0., 0., 1., 0., 1., 0.]).unwrap();
    let error = Absorbing::new(&chain).unwrap_err();
    assert_eq!(error, NoEnd { state: 1 });
    assert_eq!(error.to_string(), "a walk from state 1 never ends");
    // A chain that has nothing but ends.
    let still = MarkovChain::new(2, vec![1., 0., 0., 1.]).unwrap();
    let still = Absorbing::new(&still).unwrap();
    assert_eq!((still.steps(1), still.spread(1)), (0.0, 0.0));
    assert_eq!(still.reaches(1), [0.0, 1.0]);
}
