use algorithms::more_statistic::Pcg32;
use algorithms::optimization::minimax::{
    GameError, Learner, Match, answers_to_column, answers_to_row, draw, solve,
};

const ROCK_PAPER_SCISSORS: [f64; 9] = [0.0, -1.0, 1.0, 1.0, 0.0, -1.0, -1.0, 1.0, 0.0];

fn close(a: &[f64], b: &[f64], error: f64) {
    assert_eq!(a.len(), b.len());
    let far = a.iter().zip(b).any(|(x, y)| (x - y).abs() > error);
    assert!(!far, "{a:?} is not {b:?}");
}

/// No answer of the column player pays less than the value, and none of the row player gets more.
fn check(payoffs: &[f64], columns: usize) -> f64 {
    let game = solve(payoffs, columns).unwrap();
    let size = payoffs.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
    for mix in [&game.row, &game.column] {
        assert!((mix.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(mix.iter().all(|part| (0.0..=1.0).contains(part)));
    }
    for answer in answers_to_row(payoffs, columns, &game.row) {
        assert!(answer >= game.value - 1e-9 * size, "{payoffs:?} {game:?}");
    }
    for answer in answers_to_column(payoffs, columns, &game.column) {
        assert!(answer <= game.value + 1e-9 * size, "{payoffs:?} {game:?}");
    }
    game.value
}

#[test]
fn games_with_a_known_answer() {
    let game = solve(&ROCK_PAPER_SCISSORS, 3).unwrap();
    assert!(game.value.abs() < 1e-12);
    close(&game.row, &[1.0 / 3.0; 3], 1e-12);
    close(&game.column, &[1.0 / 3.0; 3], 1e-12);

    // Two actions each, without a pure answer: the formulas of the books.
    let [a, b, c, d] = [3.0, -1.0, -2.0, 4.0];
    let game = solve(&[a, b, c, d], 2).unwrap();
    let sum = a - b - c + d;
    assert!((game.value - (a * d - b * c) / sum).abs() < 1e-12);
    close(&game.row, &[(d - c) / sum, (a - b) / sum], 1e-12);
    close(&game.column, &[(d - b) / sum, (a - c) / sum], 1e-12);

    // The 1 is the lowest of its row and the highest of its column, so both always play it.
    let game = solve(&[1.0, 2.0, 5.0, 0.0, -3.0, 9.0], 3).unwrap();
    assert!((game.value - 1.0).abs() < 1e-12);
    close(&game.row, &[1.0, 0.0], 1e-12);
    close(&game.column, &[1.0, 0.0, 0.0], 1e-12);
}

#[test]
fn no_pure_answer_does_better() {
    let mut random = Pcg32::new(9);
    for round in 0..400 {
        let (rows, columns) = (1 + random.below(6) as usize, 1 + random.below(6) as usize);
        // Small whole numbers give many ties, which are the hard cases.
        let payoffs: Vec<f64> = (0..rows * columns)
            .map(|_| match round % 3 {
                0 => f64::from(random.below(5)) - 2.0,
                1 => 1e6 * (random.unit() - 0.5),
                _ => random.unit() - 0.5,
            })
            .collect();
        let value = check(&payoffs, columns);
        // If the players change sides, the value changes its sign.
        let turned: Vec<f64> = (0..columns)
            .flat_map(|column| (0..rows).map(move |row| (row, column)))
            .map(|(row, column)| -payoffs[row * columns + column])
            .collect();
        assert!((check(&turned, rows) + value).abs() < 1e-3);
    }
    assert_eq!(check(&[7.0; 6], 3), 7.0);
}

#[test]
fn learners_come_close_to_the_best_mix() {
    for (payoffs, columns) in [
        (&ROCK_PAPER_SCISSORS[..], 3),
        (&[3.0, -1.0, -2.0, 4.0][..], 2),
        (&[0.0, -1.0, 2.0, 1.0, 0.0, -1.0, -2.0, 1.0, 0.0][..], 3),
    ] {
        let game = solve(payoffs, columns).unwrap();
        let mut players = Match::new(payoffs, columns, 5).unwrap();
        let mut gaps = Vec::new();
        for round in 1..=100_000 {
            players.play();
            if round % 1000 == 0 {
                gaps.push(players.gap());
            }
        }
        assert!(gaps.iter().all(|gap| *gap >= 0.0));
        assert!(gaps[99] < 0.05, "{gaps:?}");
        assert!((players.earned() - game.value).abs() < 0.05);
        close(&players.players()[0].average(), &game.row, 0.05);
        close(&players.players()[1].average(), &game.column, 0.05);
    }
}

#[test]
fn a_learner_beats_someone_who_always_does_the_same() {
    let mut random = Pcg32::new(1);
    let mut learner = Learner::new(3);
    let mut won = 0.0;
    for _ in 0..200 {
        let action = draw(&learner.mix(), &mut random);
        // The other one always takes rock. Paper wins.
        let earned = [0.0, 1.0, -1.0];
        won += earned[action];
        learner.learn(action, &earned);
    }
    assert!(won > 190.0);
    assert!((learner.mix()[1] - 1.0).abs() < 1e-12);
}

#[test]
fn drawing_follows_the_mix() {
    let mut random = Pcg32::new(3);
    let mut counts = [0; 3];
    for _ in 0..30_000 {
        counts[draw(&[0.2, 0.0, 0.8], &mut random)] += 1;
    }
    assert_eq!(counts[1], 0);
    assert!((f64::from(counts[0]) / 30_000.0 - 0.2).abs() < 0.01);
    assert_eq!(draw(&[0.0, 0.0], &mut random), 0);
}

#[test]
fn wrong_input_is_an_error() {
    assert_eq!(solve(&[], 3), Err(GameError::Size));
    assert_eq!(solve(&[1.0; 4], 0), Err(GameError::Size));
    assert_eq!(solve(&[1.0; 5], 2), Err(GameError::Size));
    assert_eq!(solve(&[1.0, f64::INFINITY], 2), Err(GameError::Value));
    assert!(Match::new(&[f64::NAN], 1, 1).is_err());
}
