use mathlib::models::{Change, Cooling, Epidemic, HaresAndLynxes, Pendulum};
use mathlib::ode::{OdeResult, bdf2, dormand_prince, euler, heun, implicit_euler, rk4};

const COFFEE: Cooling = Cooling {
    hot: 90.0,
    room: 20.0,
    cup: 1500.0,
    thermometer: 5.0,
};

fn end(path: &OdeResult) -> &[f64] {
    path.y.last().unwrap()
}

#[test]
fn the_error_shrinks_with_the_order_of_the_method() {
    let f = |t: f64, y: &[f64]| vec![-y[0] + t.sin()];
    let exact = |t: f64| 1.5 * (-t).exp() + 0.5 * (t.sin() - t.cos());
    let error = |path: OdeResult| (end(&path)[0] - exact(2.0)).abs();
    let start = [1.0];
    let run = |name: &str, n: usize| {
        let dt = 2.0 / n as f64;
        error(match name {
            "euler" => euler(f, &start, 0.0, dt, n),
            "heun" => heun(f, &start, 0.0, dt, n),
            "rk4" => rk4(f, &start, 0.0, dt, n),
            "implicit" => implicit_euler(f, &start, 0.0, dt, n).unwrap(),
            _ => bdf2(f, &start, 0.0, dt, n).unwrap(),
        })
    };
    for (name, order) in [
        ("euler", 1),
        ("heun", 2),
        ("rk4", 4),
        ("implicit", 1),
        ("bdf2", 2),
    ] {
        let ratio = run(name, 80) / run(name, 160);
        let expected = 2_f64.powi(order);
        assert!(
            (ratio / expected - 1.0).abs() < 0.1,
            "{name}: {ratio} for {expected}"
        );
    }
}

#[test]
fn implicit_methods_take_long_steps_through_a_stiff_problem() {
    let rate = |t: f64, y: &[f64]| COFFEE.rate(t, y);
    let start = COFFEE.start();
    let exact = COFFEE.exact(600.0).unwrap();
    // The thermometer settles within seconds, a step takes 20 s.
    assert!(end(&rk4(rate, &start, 0.0, 20.0, 30))[1].abs() > 1e6);
    for path in [
        implicit_euler(rate, &start, 0.0, 20.0, 30),
        bdf2(rate, &start, 0.0, 20.0, 30),
    ] {
        assert!((end(&path.unwrap())[1] - exact[1]).abs() < 0.3);
    }
}

#[test]
fn the_adaptive_method_keeps_its_tolerance() {
    let rate = |t: f64, y: &[f64]| COFFEE.rate(t, y);
    let fine = dormand_prince(rate, &COFFEE.start(), 0.0, 60.0, 1e-8, 10_000).unwrap();
    assert_eq!(fine.path.t.last(), Some(&60.0));
    for (&t, y) in fine.path.t.iter().zip(&fine.path.y) {
        assert!((y[1] - COFFEE.exact(t).unwrap()[1]).abs() < 1e-5);
    }
    let coarse = dormand_prince(rate, &COFFEE.start(), 0.0, 60.0, 1e-3, 10_000).unwrap();
    assert!(coarse.evaluations < fine.evaluations / 2);
    // y' = y² leaves all numbers behind at t = 1.
    assert!(dormand_prince(|_, y| vec![y[0] * y[0]], &[1.0], 0.0, 2.0, 1e-6, 500).is_err());
}

#[test]
fn quantities_that_must_stay_the_same_do() {
    let animals = HaresAndLynxes {
        births: 0.55,
        hunting: 0.028,
        deaths: 0.8,
        feeding: 0.024,
        start: [34.0, 6.0],
    };
    let path = rk4(|t, y| animals.rate(t, y), &animals.start(), 0.0, 0.02, 1000);
    let constant = |y: &[f64]| 0.024 * y[0] - 0.8 * y[0].ln() + 0.028 * y[1] - 0.55 * y[1].ln();
    assert!((constant(end(&path)) - constant(&animals.start())).abs() < 1e-6);

    // Small swings take 2π√(l/g), and Euler's method adds energy from nowhere.
    let pendulum = Pendulum {
        length: 1.0,
        angle: 0.01,
    };
    let period = std::f64::consts::TAU / 9.81_f64.sqrt();
    let rate = |t: f64, y: &[f64]| pendulum.rate(t, y);
    let swing = rk4(rate, &pendulum.start(), 0.0, period / 200.0, 200);
    assert!((end(&swing)[0] - 0.01).abs() < 1e-7);
    let wrong = euler(rate, &pendulum.start(), 0.0, period / 200.0, 200);
    let energy = |y: &[f64]| 0.5 * y[1] * y[1] + 9.81 * (1.0 - y[0].cos());
    assert!(energy(end(&wrong)) > 1.1 * energy(&pendulum.start()));
}

#[test]
fn an_epidemic_ends_at_the_final_size() {
    let flu = Epidemic {
        infected_by_one: 2.0,
        ill_days: 5.0,
        first: 1e-4,
    };
    let path = dormand_prince(|t, y| flu.rate(t, y), &flu.start(), 0.0, 400.0, 1e-9, 9999);
    let state = path.unwrap().path.y.pop().unwrap();
    assert!((state.iter().sum::<f64>() - 1.0).abs() < 1e-9 && state[1] < 1e-6);
    // Those who stay healthy: s = s₀·exp(-R·(1 - s)).
    let expected = 0.9999 * (-2.0 * (1.0 - state[0])).exp();
    assert!((state[0] - expected).abs() < 1e-6);
}
