use algorithms::more_statistic::Pcg32;
use algorithms::networks::distance_vector::DistanceVector;
use algorithms::networks::link_state::LinkState;

const FAR: u32 = 1_000_000;

/// All distances with three simple loops (Floyd and Warshall).
fn distances(links: &[[u32; 7]; 7]) -> [[u32; 7]; 7] {
    let mut d = *links;
    for (i, row) in d.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = match (i == j, *cell) {
                (true, _) => 0,
                (false, 0) => FAR,
                (false, cost) => cost,
            };
        }
    }
    for k in 0..7 {
        for i in 0..7 {
            for j in 0..7 {
                d[i][j] = d[i][j].min(d[i][k] + d[k][j]);
            }
        }
    }
    d
}

#[test]
fn both_ways_to_learn_agree_with_a_map_of_everything() {
    let mut random = Pcg32::new(1);
    for poisoned_reverse in [false, true] {
        let mut links = [[0; 7]; 7];
        let mut vector = DistanceVector::new(7, 200, poisoned_reverse);
        let mut state = LinkState::new(7);
        for _ in 0..150 {
            // Links come and go, also while the messages about the last change are on their way.
            for _ in 0..=random.below(2) {
                let (a, b) = (random.below(7) as usize, random.below(7) as usize);
                if a == b {
                    continue;
                }
                let cost = random.below(2) * (1 + random.below(9));
                links[a][b] = cost;
                links[b][a] = cost;
                vector.set_link(a, b, cost);
                state.set_link(a, b, cost);
                for _ in 0..random.below(3) {
                    vector.round();
                    state.round();
                }
            }
            for _ in 0..1000 {
                vector.round();
                state.round();
            }
            assert!(vector.is_settled() && state.is_settled());
            let wanted = distances(&links);
            for from in 0..7 {
                let routes = state.routes(from);
                for to in 0..7 {
                    let best = (wanted[from][to] < FAR).then_some(wanted[from][to]);
                    for route in [vector.route(from, to), routes[to]] {
                        assert_eq!(route.map(|(distance, _)| distance), best);
                        let Some((distance, hop)) = route.filter(|_| from != to) else {
                            continue;
                        };
                        assert_eq!(links[from][hop] + wanted[hop][to], distance);
                    }
                }
            }
        }
    }
}

/// Rounds until all agree, after the first link of a line of four routers is cut.
fn rounds_after_a_cut(poisoned_reverse: bool) -> usize {
    let mut network = DistanceVector::new(4, 16, poisoned_reverse);
    for router in 1..4 {
        network.set_link(router - 1, router, 1);
    }
    while !network.is_settled() {
        network.round();
    }
    assert_eq!(network.route(3, 0), Some((3, 2)));
    network.set_link(0, 1, 0);
    let mut rounds = 0;
    while !network.is_settled() {
        network.round();
        rounds += 1;
    }
    assert_eq!(network.route(1, 0), None);
    rounds
}

#[test]
fn bad_news_counts_up_to_infinity_unless_it_is_poisoned() {
    assert!(rounds_after_a_cut(false) >= 14);
    assert!(rounds_after_a_cut(true) <= 5);
}

#[test]
fn a_settled_network_is_silent() {
    let mut vector = DistanceVector::new(3, 16, false);
    let mut state = LinkState::new(3);
    vector.set_link(0, 1, 1);
    state.set_link(0, 1, 1);
    while !vector.is_settled() || !state.is_settled() {
        vector.round();
        state.round();
    }
    assert_eq!((vector.round(), state.round()), (0, 0));
    assert_eq!((vector.route(0, 2), state.routes(0)[2]), (None, None));
}
