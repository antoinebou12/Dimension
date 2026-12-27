use algorithms::optimization::descent::{Adam, Momentum, best_momentum, best_rate, descend};
use algorithms::optimization::landscape::Landscape;

/// Height after some steps on the valley, from (1, 1).
fn height(narrow: f64, steps: usize, mut step: impl FnMut(&mut [f64; 2], &[f64; 2])) -> f64 {
    let valley = Landscape::Valley { narrow };
    let mut place = [1.0, 1.0];
    for _ in 0..steps {
        let slope = valley.at(place).slope;
        step(&mut place, &slope);
    }
    valley.at(place).value
}

#[test]
fn the_limit_is_two_over_the_curvature() {
    let limit = 2.0 / 40.0;
    let run = |rate| height(40.0, 2000, |place, slope| descend(place, slope, rate));
    assert!(run(0.99 * limit) < 1e-8);
    assert!(run(1.01 * limit) > 1e8);
    // Exactly at the limit, it jumps from wall to wall forever.
    assert!((run(limit) - 20.0).abs() < 1e-6);
}

#[test]
fn the_best_rate_shrinks_as_promised() {
    let (rate, factor) = best_rate(1.0, 40.0);
    // On each axis, a step multiplies the distance by 1 − rate · curvature.
    let slowest = |rate: f64| {
        let mut place = [1.0, 1.0];
        let slope = Landscape::Valley { narrow: 40.0 }.at(place).slope;
        descend(&mut place, &slope, rate);
        place[0].abs().max(place[1].abs())
    };
    assert!((slowest(rate) - factor).abs() < 1e-12);
    for other in [0.5, 0.99, 1.01, 1.02] {
        assert!(slowest(rate * other) > factor);
    }
}

#[test]
fn momentum_is_faster_in_a_narrow_valley() {
    let (rate, factor) = best_rate(1.0, 100.0);
    let plain = height(100.0, 200, |place, slope| descend(place, slope, rate));
    let (rate, keep, with) = best_momentum(1.0, 100.0);
    assert!((with - 9.0 / 11.0).abs() < 1e-12 && with < factor);
    let mut ball = Momentum::new(2, keep);
    let heavy = height(100.0, 200, |place, slope| ball.step(place, slope, rate));
    assert!(plain > 1e-4 && heavy < 1e-25);
    // Without memory it is the plain method.
    let mut plain_ball = Momentum::new(2, 0.0);
    let same = height(100.0, 50, |place, slope| {
        plain_ball.step(place, slope, 0.01);
    });
    let descended = height(100.0, 50, |place, slope| descend(place, slope, 0.01));
    assert_eq!(same, descended);
}

#[test]
fn momentum_allows_longer_steps() {
    // The limit grows from 2 / L to (2 + 2 keep) / L.
    let run = |rate: f64| {
        let mut ball = Momentum::new(2, 0.8);
        height(40.0, 3000, |place, slope| ball.step(place, slope, rate))
    };
    assert!(run(0.98 * 3.6 / 40.0) < 1e-6);
    assert!(run(1.02 * 3.6 / 40.0) > 1e6);
}

#[test]
fn adam_steps_do_not_depend_on_the_size_of_the_slope() {
    let mut one = Adam::new(2);
    let mut place = [0.0, 0.0];
    // The first step has the length of the rate, by the formula of the paper.
    one.step(&mut place, &[1e-3, -1e3], 0.1);
    assert!((place[0] + 0.1).abs() < 1e-5 && (place[1] - 0.1).abs() < 1e-9);

    let run = |scale: f64| {
        let mut adam = Adam::new(2);
        let mut place = [2.0, -1.0];
        for _ in 0..100 {
            let slope = [scale * place[0], 50.0 * scale * place[1]];
            adam.step(&mut place, &slope, 0.05);
        }
        place
    };
    let (small, large) = (run(1.0), run(1000.0));
    assert!((small[0] - large[0]).abs() < 1e-6 && (small[1] - large[1]).abs() < 1e-6);
}

#[test]
fn adam_finds_the_bend_of_the_banana() {
    let mut adam = Adam::new(2);
    let mut place = [-1.3, 1.6];
    for _ in 0..4000 {
        let slope = Landscape::Banana.at(place).slope;
        adam.step(&mut place, &slope, 0.02);
    }
    assert!((place[0] - 1.0).abs() < 1e-3 && (place[1] - 1.0).abs() < 1e-3);
}
