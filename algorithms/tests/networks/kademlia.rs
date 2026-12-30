use algorithms::networks::kademlia::{
    Network, RoutingTable, bucket_index, distance, key, measure_steps,
};
use algorithms::statistic::Pcg32;

fn network(peers: usize, size: usize, seed: u64) -> Network {
    let mut network = Network::new(16, size, 3, seed);
    network.grow(peers);
    network
}

/// Section 2.2 of the paper.
#[test]
fn a_full_bucket_keeps_old_peers_that_still_answer() {
    let mut table = RoutingTable::new(0, 4, 2);
    for id in [8, 9, 10] {
        table.seen(id, |_| true);
    }
    assert_eq!(table.buckets()[3], [9, 8]); // 8 had to answer, so it was seen last
    table.seen(9, |_| true);
    assert_eq!(table.buckets()[3], [8, 9]);
    table.seen(11, |oldest| oldest != 8);
    assert_eq!(table.buckets()[3], [9, 11]);
    table.seen(0, |_| true);
    table.seen(1, |_| true);
    assert_eq!(table.closest(3, 9), [1, 11, 9]);
    table.forget(1);
    assert_eq!(table.closest(3, 1), [11]);
}

#[test]
fn a_search_finds_the_closest_peers_of_the_whole_network() {
    let network = network(200, 8, 5);
    let ids: Vec<u32> = network.ids().collect();
    let mut random = Pcg32::new(2);
    for _ in 0..200 {
        let target = random.next_u32() >> 16;
        let from = ids[random.below(200) as usize];
        let lookup = network.lookup(from, target);
        assert_eq!(lookup.closest, network.truly_closest(target, 8));
    }
}

/// This is why the number of steps is about a logarithm: each peer that is asked knows somebody in
/// the half of the tree where the target is, if there is anybody.
#[test]
fn every_step_gets_at_least_one_bit_closer() {
    let mut network = Network::new(16, 2, 1, 3);
    network.grow(300);
    let ids: Vec<u32> = network.ids().collect();
    for (i, &target) in ids.iter().enumerate() {
        let lookup = network.lookup(ids[(7 * i + 3) % ids.len()], target);
        let path = lookup.rounds.iter().take(lookup.steps()).flatten();
        let bits: Vec<_> = path.map(|q| bucket_index(q.peer, target)).collect();
        assert!(bits.is_sorted_by(|a, b| a > b), "{bits:?}");
    }
}

#[test]
fn the_steps_grow_like_the_logarithm() {
    let mut before = 0.0;
    for power in [4, 6, 8, 10] {
        let (average, most) = measure_steps(1 << power, 2, 300, 9);
        // A step fixes one bit, and the better of two random peers brings 5/3 more by luck.
        let expected = f64::from(power) / (1.0 + 5.0 / 3.0);
        assert!((average - expected).abs() < 0.5, "2^{power}: {average}");
        assert!(most <= power as usize, "2^{power}: {most}");
        before = average;
    }
    // More peers in each bucket make each step longer.
    assert!(measure_steps(1024, 8, 300, 9).0 < before - 0.5);
}

#[test]
fn a_search_goes_around_peers_that_are_gone() {
    let mut network = network(200, 8, 5);
    let ids: Vec<u32> = network.ids().collect();
    for id in ids.iter().step_by(3) {
        network.leave(*id);
    }
    let rest: Vec<u32> = network.ids().collect();
    let mut silent = 0;
    for (i, &target) in rest.iter().enumerate() {
        let lookup = network.lookup(rest[(5 * i + 1) % rest.len()], target);
        assert_eq!(lookup.closest[0], target);
        let questions = lookup.rounds.iter().flatten();
        silent += questions.filter(|q| q.named.is_none()).count();
    }
    assert!(silent > 0);
}

#[test]
fn a_value_survives_until_its_last_holder_leaves() {
    let mut network = network(100, 4, 8);
    let song = key("song.mp3", 16);
    let first = network.ids().next().unwrap();
    network.store(first, song, "here");
    let mut holders: Vec<u32> = network.holders(song).collect();
    holders.sort_by_key(|&id| distance(id, song));
    assert_eq!(holders, network.truly_closest(song, 4));

    // Three of the four leave, and the last one copies the value again.
    holders[..3].iter().for_each(|&id| network.leave(id));
    network.copy_again();
    let holders: Vec<u32> = network.holders(song).collect();
    assert!(holders.len() >= 4);
    let searcher = network.ids().find(|id| !holders.contains(id)).unwrap();
    for (i, &id) in holders.iter().enumerate() {
        let found = network.find(searcher, song);
        assert_eq!(found.value.as_deref(), Some("here"), "{i} have left");
        network.leave(id);
    }
    assert_eq!(network.find(searcher, song).value, None);
}
