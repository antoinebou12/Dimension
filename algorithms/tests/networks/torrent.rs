use algorithms::networks::torrent::{PiecePolicy, TorrentSwarm};

#[test]
fn a_changed_piece_is_thrown_away_and_the_swarm_still_finishes() {
    let mut swarm = TorrentSwarm::new(6, 12, PiecePolicy::RarestFirst);
    swarm.inject_corrupt();
    swarm.step();
    assert_eq!(swarm.dropped_corrupt, 1);
    let bad = swarm.last_transfers.iter().find(|t| !t.valid).unwrap();
    assert!(swarm.peers[bad.to].hash_rejected[bad.piece]);
    for _ in 0..24 {
        swarm.step();
    }
    assert_eq!((swarm.dropped_corrupt, swarm.progress()), (1, 1.0));
}

/// The first peer has all pieces. In order, all others get the same ones and have nothing to trade.
#[test]
fn rare_pieces_first_is_faster_than_in_order() {
    let rounds = |policy| {
        let mut swarm = TorrentSwarm::new(6, 12, policy);
        while swarm.progress() < 1.0 {
            swarm.step();
        }
        swarm.round
    };
    let (rare, in_order) = (
        rounds(PiecePolicy::RarestFirst),
        rounds(PiecePolicy::Sequential),
    );
    assert_eq!((rare, in_order), (15, 34));
}
