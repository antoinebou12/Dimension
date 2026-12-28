use algorithms::graphs::Graph;
use algorithms::graphs::road_maps::{Highways, Trip, dijkstra, from_both_sides};
use algorithms::more_statistic::random::Pcg32;

/// Streets of a town: a grid with random lengths, some one-way streets and a few holes.
fn town(random: &mut Pcg32, width: usize, height: usize) -> Graph {
    let mut graph = Graph::new(width * height);
    for place in 0..width * height {
        let right = (place % width + 1 < width).then_some(place + 1);
        let below = (place / width + 1 < height).then_some(place + width);
        for other in right.into_iter().chain(below) {
            let length = 1.0 + random.unit();
            match random.below(10) {
                0 => {}
                1 => graph.add(place, other, length),
                2 => graph.add(other, place, length),
                _ => graph.add_both(place, other, length),
            }
        }
    }
    graph
}

/// The shortest ways between all places (Floyd and Warshall).
fn slow(graph: &Graph) -> Vec<Vec<f64>> {
    let count = graph.len();
    let mut best = vec![vec![f64::INFINITY; count]; count];
    for (from, best) in best.iter_mut().enumerate() {
        best[from] = 0.0;
        for link in graph.links(from) {
            best[link.to] = best[link.to].min(link.weight);
        }
    }
    for over in 0..count {
        for from in 0..count {
            for to in 0..count {
                best[from][to] = best[from][to].min(best[from][over] + best[over][to]);
            }
        }
    }
    best
}

fn check(graph: &Graph, trip: &Trip, from: usize, to: usize, best: f64) {
    assert!(trip.length == best || (trip.length - best).abs() < 1e-9);
    if best.is_infinite() {
        assert!(trip.path.is_empty());
        return;
    }
    assert_eq!((trip.path[0], trip.path[trip.path.len() - 1]), (from, to));
    let step = |w: &[usize]| {
        let links = graph.links(w[0]).iter().filter(|link| link.to == w[1]);
        links.fold(f64::INFINITY, |least, link| least.min(link.weight))
    };
    let length: f64 = trip.path.windows(2).map(step).sum();
    assert!(
        (length - best).abs() < 1e-9,
        "the path does not fit its length"
    );
}

#[test]
fn all_three_find_the_shortest_way() {
    let mut random = Pcg32::new(11);
    for _ in 0..12 {
        let graph = town(&mut random, 7, 6);
        let (turned, highways) = (graph.turned(), Highways::new(&graph));
        let best = slow(&graph);
        for from in 0..graph.len() {
            for to in 0..graph.len() {
                let best = best[from][to];
                check(&graph, &dijkstra(&graph, from, to), from, to, best);
                check(
                    &graph,
                    &from_both_sides(&graph, &turned, from, to),
                    from,
                    to,
                    best,
                );
                check(&graph, &highways.search(from, to), from, to, best);
            }
        }
    }
}

#[test]
fn the_highways_save_most_of_the_work() {
    let mut random = Pcg32::new(5);
    let graph = town(&mut random, 40, 40);
    let (turned, highways) = (graph.turned(), Highways::new(&graph));
    let mut work = [0; 3];
    for _ in 0..100 {
        let [from, to] = [(); 2].map(|()| random.below(1600) as usize);
        let trips = [
            dijkstra(&graph, from, to),
            from_both_sides(&graph, &turned, from, to),
            highways.search(from, to),
        ];
        for (work, trip) in work.iter_mut().zip(&trips) {
            *work += trip.ahead.len() + trip.back.len();
        }
        assert!((trips[0].length - trips[2].length).abs() < 1e-9 || trips[0].length.is_infinite());
    }
    println!("{work:?} places, {} shortcuts", highways.shortcuts().len());
    assert!(work[1] < work[0] && 6 * work[2] < work[0]);
}

#[test]
fn every_place_has_its_own_rank() {
    let graph = town(&mut Pcg32::new(1), 9, 9);
    let highways = Highways::new(&graph);
    let mut ranks = highways.ranks().to_vec();
    ranks.sort_unstable();
    assert_eq!(ranks, (0..81).collect::<Vec<_>>());
    for [from, to, over] in highways.shortcuts() {
        // The middle of a shortcut was taken out before its ends.
        assert!(highways.ranks()[over] < highways.ranks()[from].min(highways.ranks()[to]));
    }
}
