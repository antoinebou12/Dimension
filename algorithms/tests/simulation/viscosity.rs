use algorithms::simulation::viscosity::*;

const WIDTH: f64 = 0.01;

fn settled(flow: Flow, push: f64, layers: usize) -> Channel {
    let mut channel = Channel::new(flow, WIDTH, layers);
    channel.push = push;
    let rounds = channel.settle();
    assert!(rounds < 4000, "{flow:?} did not settle");
    channel
}

fn liquids() -> [Flow; 5] {
    let flow = |yield_stress, thickness, power| Flow {
        density: 1000.0,
        yield_stress,
        thickness,
        power,
    };
    [
        Flow::simple(1000.0, 10.0),
        flow(0.0, 15.0, 0.4),
        flow(0.0, 4.0, 1.7),
        flow(200.0, 10.0, 1.0),
        flow(30.0, 12.0, 0.5),
    ]
}

#[test]
fn a_channel_has_the_exact_profile_for_all_liquids() {
    for flow in liquids() {
        // The pull at the wall is three times the largest limit.
        let push = 2.0 * 600.0 / WIDTH;
        let channel = settled(flow, push, 200);
        let fastest = flow.channel_speed(WIDTH, push, 0.0);
        for (i, speed) in channel.speeds.iter().enumerate() {
            let from_middle = ((i as f64 + 0.5) / 200.0 - 0.5) * WIDTH;
            let exact = flow.channel_speed(WIDTH, push, from_middle);
            assert!(
                (speed - exact).abs() < 0.01 * fastest,
                "{flow:?} at {from_middle}: {speed}, not {exact}"
            );
        }
        // The walls carry the whole push.
        assert!(
            (channel.wall_stress() + push * WIDTH / 2.0).abs() < 1.0,
            "{}",
            channel.wall_stress()
        );
    }
}

#[test]
fn honey_in_a_channel_is_a_parabola() {
    let honey = Flow::simple(1400.0, 10.0);
    // Push times width squared, divided by eight times the viscosity.
    assert!((honey.channel_speed(WIDTH, 8000.0, 0.0) - 0.01).abs() < 1e-12);
    assert!((honey.channel_speed(WIDTH, 8000.0, WIDTH / 4.0) - 0.0075).abs() < 1e-12);
    assert_eq!(honey.channel_speed(WIDTH, 8000.0, WIDTH / 2.0), 0.0);
}

#[test]
fn between_plates_all_simple_liquids_look_the_same() {
    for flow in liquids().into_iter().filter(|f| f.yield_stress == 0.0) {
        let mut channel = Channel::new(flow, WIDTH, 50);
        channel.upper_wall = 0.2;
        channel.settle();
        for (i, speed) in channel.speeds.iter().enumerate() {
            assert!((speed - 0.2 * (i as f64 + 0.5) / 50.0).abs() < 1e-4);
        }
        assert!(
            (channel.wall_stress() - flow.stress(0.2 / WIDTH)).abs() < 1e-2 * channel.wall_stress()
        );
    }
}

#[test]
fn paste_does_not_move_below_its_limit() {
    let paste = Flow {
        density: 1000.0,
        yield_stress: 200.0,
        thickness: 10.0,
        power: 1.0,
    };
    let push = 2.0 * 180.0 / WIDTH;
    assert_eq!(paste.channel_speed(WIDTH, push, 0.0), 0.0);
    let still = settled(paste, push, 60);
    let flowing = settled(paste, 2.0 * push, 60);
    assert!(
        still.speeds[30] < 1e-3 * flowing.speeds[30],
        "{} and {}",
        still.speeds[30],
        flowing.speeds[30]
    );
    // The middle moves as one piece: a third of the way from the middle to the wall and more.
    let plug: Vec<f64> = flowing.speeds[24..36].to_vec();
    assert!(plug.iter().all(|v| (v - plug[0]).abs() < 1e-3 * plug[0]));
}

/// The start of the flow between plates has an exact answer, too: a sum of waves that fade.
#[test]
fn a_moving_wall_pulls_layer_after_layer() {
    let water = Flow::simple(1000.0, 0.001);
    let mut channel = Channel::new(water, WIDTH, 100);
    channel.upper_wall = 1.0;
    let time = 5.0;
    for _ in 0..500 {
        channel.step(time / 500.0);
    }
    let spread = 0.001 / 1000.0;
    for (i, speed) in channel.speeds.iter().enumerate() {
        let y = (i as f64 + 0.5) / 100.0;
        let waves: f64 = (1..60)
            .map(|n| {
                let k = f64::from(n) * std::f64::consts::PI;
                let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
                2.0 / k * sign * (-k * k * spread * time / (WIDTH * WIDTH)).exp() * (k * y).sin()
            })
            .sum();
        assert!(
            (speed - (y + waves)).abs() < 5e-3,
            "at {y}: {speed}, not {}",
            y + waves
        );
    }
}

#[test]
fn small_slow_balls_follow_stokes() {
    // A steel ball of 1 mm in honey.
    let ball = Ball {
        radius: 0.0005,
        density: 7800.0,
    };
    let speed = ball.final_speed(1400.0, 10.0);
    let stokes = 2.0 / 9.0 * (7800.0 - 1400.0) * 9.81 * 0.0005_f64.powi(2) / 10.0;
    assert!(
        (speed - stokes).abs() < 0.01 * stokes,
        "{speed}, not {stokes}"
    );
    // Twice the radius is four times as fast.
    let twice = Ball {
        radius: 0.001,
        ..ball
    }
    .final_speed(1400.0, 10.0);
    assert!((twice / speed - 4.0).abs() < 0.05);
    // A bubble rises.
    assert!(
        Ball {
            density: 1.2,
            ..ball
        }
        .final_speed(1400.0, 10.0)
            < 0.0
    );
}

#[test]
fn fast_balls_are_slower_than_stokes_and_the_forces_fit() {
    let ball = Ball {
        radius: 0.005,
        density: 2500.0,
    };
    let mut before = 0.0;
    for viscosity in [100.0, 1.0, 0.01, 0.001] {
        let speed = ball.final_speed(1000.0, viscosity);
        assert!(speed > before);
        before = speed;
        let weight = 1500.0 * 9.81 * 4.0 / 3.0 * std::f64::consts::PI * ball.radius.powi(3);
        assert!((ball.drag(1000.0, viscosity, speed) - weight).abs() < 1e-6 * weight);
    }
    // In water, a marble falls with about 0.67 m/s, as the constant drag of 0.44 says.
    let exact = (8.0 * 0.005 * 9.81 * 1.5 / (3.0 * 0.44_f64)).sqrt();
    assert!(
        (before - exact).abs() < 0.03 * exact,
        "{before}, not {exact}"
    );
}

#[test]
fn all_places_of_the_sliders_settle() {
    for yield_stress in [0.0, 300.0] {
        for (thickness, power) in [
            (0.5, 0.3),
            (50.0, 0.3),
            (0.5, 1.8),
            (50.0, 1.8),
            (50.0, 1.0),
        ] {
            for push in [0.0, 1.0, 200_000.0] {
                let flow = Flow {
                    density: 1000.0,
                    yield_stress,
                    thickness,
                    power,
                };
                let mut channel = Channel::new(flow, WIDTH, 40);
                channel.push = push;
                channel.settle();
                assert!(
                    channel.speeds.iter().all(|v| v.is_finite() && *v >= -1e-9),
                    "{flow:?}"
                );
                channel.upper_wall = 0.5;
                channel.push = 0.0;
                channel.settle();
                assert!(
                    channel
                        .speeds
                        .iter()
                        .all(|v| (-1e-6..=0.5 + 1e-6).contains(v)),
                    "{flow:?}: {:?}",
                    channel.speeds
                );
            }
        }
    }
}
