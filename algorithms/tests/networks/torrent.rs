use algorithms::networks::torrent::{PiecePolicy, TorrentSwarm};

#[test]
fn bittorrent_swarm_completes_and_rejects_corrupt_pieces() {
    let mut swarm = TorrentSwarm::new(6, 12, PiecePolicy::RarestFirst);
    assert!(swarm.progress() < 0.2);
    swarm.inject_corrupt();
    for _ in 0..24 {
        swarm.step();
    }
    assert!(swarm.dropped_corrupt == 1);
    assert!(swarm.progress() > 0.99, "progress = {}", swarm.progress());
}
