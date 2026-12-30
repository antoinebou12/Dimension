use algorithms::networks::gossip::{Gossip, Outcome, average_rounds, expected_rounds};

/// Runs until nothing new happens for a while, and returns how many know it.
fn spread(peers: &mut Gossip, fanout: usize, loss: f64) -> usize {
    for _ in 0..60 {
        peers.round(fanout, loss);
    }
    peers.informed()
}

#[test]
fn one_round_can_multiply_the_number_by_one_more_than_the_fanout() {
    let mut peers = Gossip::new(200, 199, 4);
    peers.tell(0);
    for round in 1..=12 {
        let before = peers.informed();
        let whispers = peers.round(2, 0.0);
        let new = whispers
            .iter()
            .filter(|w| w.outcome == Outcome::New)
            .count();
        assert_eq!(peers.informed(), before + new);
        assert!(peers.informed() <= 3 * before, "round {round}");
    }
    assert_eq!(peers.informed(), 200);
    assert!(peers.heard().iter().all(|round| round.is_some()));
}

/// Pittel (1987): log₂ n + ln n rounds for a fanout of one, plus a number that does not grow.
#[test]
fn the_rounds_grow_like_the_logarithm() {
    for fanout in [1, 2, 4] {
        for peers in [64, 512, 4096] {
            let measured = average_rounds(peers, fanout, 12, 5);
            let expected = expected_rounds(peers as f64, fanout as f64);
            let error = (measured - expected).abs();
            assert!(error < 1.6, "{peers}, {fanout}: {measured}, not {expected}");
        }
    }
    let exact = 10.0 + 1024_f64.ln();
    assert!((expected_rounds(1024.0, 1.0) - exact).abs() < 1e-12);
}

#[test]
fn the_news_reaches_the_rest_when_half_of_the_peers_have_left() {
    let mut peers = Gossip::new(200, 20, 3);
    for peer in 100..200 {
        peers.set_here(peer, false);
    }
    peers.tell(0);
    let wasted = peers.round(3, 0.0).iter().filter(|w| w.to >= 100).count();
    assert!(peers.informed() + wasted == 4);
    assert_eq!(spread(&mut peers, 3, 0.0), 100);
    assert!((100..200).all(|peer| peers.heard()[peer].is_none()));
}

#[test]
fn losses_cost_rounds_but_not_the_result() {
    let mut peers = Gossip::new(100, 20, 3);
    peers.tell(0);
    assert_eq!(spread(&mut peers, 2, 0.5), 100);
    let mut silent = Gossip::new(100, 20, 3);
    silent.tell(0);
    assert_eq!(spread(&mut silent, 2, 1.0), 1);
}
