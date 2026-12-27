use algorithms::learning::cart_pole::{CartPole, State};

const CARTS: [CartPole; 3] = [
    CartPole::CLASSIC,
    CartPole {
        cart: 0.5,
        pole: 0.5,
        half_length: 0.2,
    },
    CartPole {
        cart: 3.0,
        pole: 0.05,
        half_length: 1.5,
    },
];

fn states() -> impl Iterator<Item = (State, f64)> {
    (0..200).map(|i| {
        let t = f64::from(i);
        let state = [
            t.sin(),
            3.0 * (1.7 * t).sin(),
            4.0 * (2.3 * t).cos(),
            5.0 * (3.1 * t).sin(),
        ];
        (state, 10.0 * (0.9 * t).cos())
    })
}

#[test]
fn both_laws_of_newton_hold() {
    // Equations 4, 11 and 14 of Florian without friction: the force moves the cart and the middle
    // of the pole, and gravity turns the pole.
    for cart in CARTS {
        let (m, l) = (cart.pole, cart.half_length);
        for (state, force) in states() {
            let [_, pull, _, spin] = cart.change(state, force);
            let (sin, cos) = state[2].sin_cos();
            let hinge = m * (pull + l * (spin * cos - state[3] * state[3] * sin));
            assert!((force - hinge - cart.cart * pull).abs() < 1e-9);
            let turn = m * CartPole::GRAVITY * l * sin - m * l * pull * cos;
            assert!((turn - 4.0 / 3.0 * m * l * l * spin).abs() < 1e-9);
        }
    }
}

#[test]
fn energy_only_changes_by_the_work_of_the_force() {
    for cart in CARTS {
        for (state, force) in states().take(20) {
            // Without a force, 10 seconds of swinging keep the energy.
            let mut now = state;
            for _ in 0..5000 {
                now = cart.step(now, 0.0, 0.002);
            }
            let (before, after) = (cart.energy(state), cart.energy(now));
            assert!(
                (after - before).abs() < 1e-4 * (1.0 + before.abs()),
                "{before} {after}"
            );
            // A constant force works along the way of the cart.
            let mut now = state;
            for _ in 0..500 {
                now = cart.step(now, force, 0.002);
            }
            let work = force * (now[0] - state[0]);
            let gained = cart.energy(now) - before;
            assert!(
                (gained - work).abs() < 1e-4 * (1.0 + work.abs()),
                "{gained} {work}"
            );
        }
    }
}

#[test]
fn a_hanging_pole_swings_with_the_known_period() {
    // A heavy cart hardly moves, so the pole is a rod on a fixed hinge: its period is
    // 2π √(4 l / 3 g) for small swings.
    let cart = CartPole {
        cart: 1e9,
        pole: 0.1,
        half_length: 0.5,
    };
    let period = std::f64::consts::TAU * (4.0 * 0.5 / (3.0 * CartPole::GRAVITY)).sqrt();
    let start = [0.0, 0.0, std::f64::consts::PI + 0.01, 0.0];
    let mut now = start;
    for _ in 0..1000 {
        now = cart.step(now, 0.0, period / 1000.0);
    }
    assert!((now[2] - start[2]).abs() < 1e-6);
    assert!((period - 1.639).abs() < 1e-3);
}
