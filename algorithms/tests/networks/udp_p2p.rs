use algorithms::networks::p2p::{DhtNetwork, GossipNetwork, xor_distance};
use algorithms::networks::udp::{NatKind, UdpLink, hole_punch, simulate_udp_vs_tcp};

#[test]
fn udp_vs_tcp_shows_head_of_line_blocking_under_loss() {
    let link = UdpLink {
        loss_rate: 0.25,
        jitter_ms: 20.0,
        latency_ms: 30.0,
        duplicate_rate: 0.05,
    };
    let result = simulate_udp_vs_tcp(40, 15.0, &link, 7);
    assert_eq!(result.events.len(), 40);
    assert!(result.delivery_rate < 1.0 && result.delivery_rate > 0.4);
    assert!(result.tcp_p95_ms > result.udp_p95_ms);
    let max_wait = result
        .events
        .iter()
        .map(|e| e.hol_wait_ms)
        .fold(0.0_f64, f64::max);
    assert!(max_wait > 20.0);
}

#[test]
fn nat_hole_punch_matches_cone_and_symmetric_rules() {
    assert!(hole_punch(NatKind::FullCone, NatKind::FullCone).direct);
    assert!(hole_punch(NatKind::Restricted, NatKind::Restricted).direct);
    assert!(hole_punch(NatKind::FullCone, NatKind::Symmetric).direct);
    let blocked = hole_punch(NatKind::Symmetric, NatKind::Symmetric);
    assert!(!blocked.direct && blocked.relayed);
    let mixed = hole_punch(NatKind::Restricted, NatKind::Symmetric);
    assert!(!mixed.direct && mixed.relayed);
}

#[test]
fn kademlia_xor_metric_and_dht_lookup_shrink_monotonically() {
    assert_eq!(xor_distance(0b1010, 0b1010), 0);
    assert_eq!(xor_distance(0b1010, 0b0101), 0b1111);
    let net = DhtNetwork::new(24, 2, 42);
    let target = net.peer_ids[17];
    let lookup = net.lookup(0, target);
    assert!(lookup.found_exact);
    for pair in lookup.hops.windows(2) {
        assert!(pair[1].distance < pair[0].distance);
    }
    assert!(lookup.hops.len() <= 10);
}

#[test]
fn gossip_reaches_all_peers_on_clean_link() {
    let mesh = GossipNetwork::new(16, 11);
    let run = mesh.run(0, 2, 0.0, 29);
    assert_eq!(*run.cumulative.last().unwrap(), 16);
    assert_eq!(run.round_reached[0], 0);
    assert!(run.messages_sent >= 15);
}
