use algorithms::networks::tcp::*;

const DELAY: u64 = SECOND / 20;

fn one(segments: u64) -> [Flow; 1] {
    [Flow {
        start: 0,
        delay: DELAY,
        segments,
    }]
}

#[test]
fn every_byte_arrives_once_and_in_order() {
    let message: Vec<u8> = (0..3001_u32).map(|i| ((i * i) >> 3) as u8).collect();
    let segments: Vec<_> = message.chunks(25).collect();
    for seed in 0..60 {
        for loss in [0.0, 0.02, 0.1, 0.3] {
            let link = Link {
                service: 2000,
                queue: 8,
                loss,
                receiver_window: 1 + (seed % 30) as u32,
            };
            let mut simulation = Simulation::new(link, &one(segments.len() as u64), seed);
            simulation.run_until(100_000 * SECOND);
            assert!(simulation.is_finished(), "seed {seed}, loss {loss}");
            let mut arrived: Vec<u8> = Vec::new();
            for (_, numbers) in simulation.record.deliveries {
                for number in numbers {
                    arrived.extend(segments[number as usize]);
                }
            }
            assert!(arrived == message, "seed {seed}, loss {loss}");
        }
    }
}

#[test]
fn the_window_and_the_round_trip_limit_the_speed() {
    // The window is one segment for each round trip, two, and so on, until the link is full.
    for (receiver_window, wanted) in [(1, 9.9), (4, 39.6), (16, 158.4), (200, 1000.0)] {
        let link = Link {
            service: 1000,
            queue: 200,
            loss: 0.0,
            receiver_window,
        };
        let mut simulation = Simulation::new(link, &one(u64::MAX), 1);
        simulation.run_until(10 * SECOND);
        let before = simulation.delivered(0);
        simulation.run_until(20 * SECOND);
        let speed = (simulation.delivered(0) - before) as f64 / 10.0;
        assert!((speed / wanted - 1.0).abs() < 0.02, "{speed} for {wanted}");
    }
}

#[test]
fn the_window_doubles_and_then_grows_by_one() {
    let mut sender = Sender::new(u64::MAX, 1000);
    assert_eq!(sender.phase(), Phase::SlowStart);
    let round = |sender: &mut Sender, now: u64| {
        let sent: Vec<_> = std::iter::from_fn(|| sender.next_segment(now)).collect();
        for number in &sent {
            sender.on_acknowledgment(number + 1, now + 1000);
        }
        sent.len()
    };
    let sizes: Vec<_> = (0..5).map(|i| round(&mut sender, i * 10_000)).collect();
    assert_eq!(sizes, [1, 2, 4, 8, 16]);

    // Lose the first of 32 segments. The others cause equal answers, and the third one is enough.
    let sent: Vec<_> = std::iter::from_fn(|| sender.next_segment(0)).collect();
    assert_eq!(sent.len(), 32);
    for _ in 0..2 {
        sender.on_acknowledgment(sent[0], 0);
        assert_eq!(sender.next_segment(0), None);
    }
    sender.on_acknowledgment(sent[0], 0);
    assert_eq!(sender.next_segment(0), Some(sent[0]));
    assert_eq!(sender.phase(), Phase::FastRecovery);
    sender.on_acknowledgment(sent[31] + 1, 0);
    assert_eq!(sender.window(), 16.0);
    assert_eq!(sender.phase(), Phase::CongestionAvoidance);
    // From here on, one more in each round.
    let sizes: Vec<_> = (0..4).map(|i| round(&mut sender, i * 10_000)).collect();
    assert_eq!(sizes, [16, 16, 17, 18]);

    // After a timeout, it starts from one segment, and stops doubling at half of the old window.
    while sender.next_segment(0).is_some() {}
    let threshold = sender.in_flight() as f64 / 2.0;
    assert!(sender.deadline().is_some());
    sender.on_timeout();
    assert_eq!((sender.window(), sender.in_flight()), (1.0, 0));
    assert_eq!(sender.phase(), Phase::SlowStart);
    let sizes: Vec<_> = (0..5).map(|i| round(&mut sender, i * 10_000)).collect();
    assert_eq!(sizes[..4], [1, 2, 4, 8]);
    assert!(sizes[4] as f64 <= threshold + 1.0, "{sizes:?}");
}

#[test]
fn a_lost_segment_costs_less_with_fast_retransmit_than_with_a_timeout() {
    let time = |receiver_window| {
        let link = Link {
            service: 1000,
            queue: 100,
            loss: 0.02,
            receiver_window,
        };
        let mut simulation = Simulation::new(link, &one(2000), 3);
        simulation.run_until(1000 * SECOND);
        let count = |cause| {
            let states = simulation.record.states.iter();
            states.filter(|state| state.cause == cause).count()
        };
        (count(Cause::FastRetransmit), count(Cause::Timeout))
    };
    // With three segments on the way there are never three equal answers.
    assert_eq!(time(3).0, 0);
    let (fast, slow) = time(50);
    assert!(fast > 3 * slow, "{fast} and {slow}");
}

/// Segments per sender between two times, and how full the link was.
fn shares(flows: &[Flow], seed: u64, from: u64, to: u64) -> (Vec<f64>, f64) {
    let link = Link {
        service: 5000,
        queue: 20,
        loss: 0.0,
        receiver_window: 1000,
    };
    let mut simulation = Simulation::new(link, flows, seed);
    let mut count = |time| {
        simulation.run_until(time);
        (0..flows.len()).map(|i| simulation.delivered(i)).collect()
    };
    let (before, after): (Vec<_>, Vec<_>) = (count(from), count(to));
    let shares: Vec<_> = (0..flows.len())
        .map(|i| (after[i] - before[i]) as f64)
        .collect();
    let most = (to - from) as f64 / link.service as f64;
    let used = shares.iter().sum::<f64>() / most;
    (shares, used)
}

#[test]
fn senders_that_share_a_link_get_equal_parts() {
    for count in 2..=4 {
        for seed in 0..5 {
            // Each one starts five seconds after the one before.
            let flows: Vec<_> = (0..count)
                .map(|i| Flow {
                    start: i * 5 * SECOND,
                    delay: DELAY,
                    segments: u64::MAX,
                })
                .collect();
            let (shares, used) = shares(&flows, seed, 60 * SECOND, 240 * SECOND);
            assert!(fairness(&shares) > 0.95, "{shares:?}");
            assert!(used > 0.9, "{used}");
        }
    }
}

#[test]
fn a_longer_way_gets_a_smaller_part() {
    let flows = [DELAY, 3 * DELAY].map(|delay| Flow {
        start: 0,
        delay,
        segments: u64::MAX,
    });
    let (shares, _) = shares(&flows, 1, 60 * SECOND, 240 * SECOND);
    assert!(shares[0] > 1.5 * shares[1], "{shares:?}");
    assert!((fairness(&[1.0, 0.0, 0.0, 0.0]) - 0.25).abs() < 1e-12);
}
