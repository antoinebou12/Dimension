use algorithms::graphs::spanning_tree::{Edge, Groups, clusters, kruskal, prim, random_grid};
use algorithms::more_statistic::random::Pcg32;

fn random_edges(random: &mut Pcg32, places: usize, count: usize) -> Vec<Edge> {
    (0..count)
        .map(|_| Edge {
            ends: [(); 2].map(|()| random.below(places as u32) as usize),
            weight: f64::from(random.below(20)),
        })
        .collect()
}

/// Cost of the cheapest net, by trying every set of edges.
fn slow(places: usize, edges: &[Edge]) -> Option<f64> {
    (0..1u32 << edges.len())
        .filter(|set| set.count_ones() as usize == places - 1)
        .filter_map(|set| {
            let taken = (0..edges.len()).filter(|i| set >> i & 1 == 1);
            let mut groups = Groups::new(places);
            let mut cost = 0.0;
            for i in taken {
                let [a, b] = edges[i].ends;
                if !groups.join(a, b) {
                    return None;
                }
                cost += edges[i].weight;
            }
            Some(cost)
        })
        .min_by(f64::total_cmp)
}

fn cost(edges: &[Edge], net: &[usize]) -> f64 {
    net.iter().map(|&i| edges[i].weight).sum()
}

#[test]
fn both_find_a_cheapest_net() {
    let mut random = Pcg32::new(3);
    let mut found = 0;
    for _ in 0..150 {
        let edges = random_edges(&mut random, 6, 11);
        let (a, b) = (kruskal(6, &edges), prim(6, &edges, 2));
        if let Some(best) = slow(6, &edges) {
            assert_eq!((a.len(), b.len()), (5, 5));
            assert_eq!((cost(&edges, &a), cost(&edges, &b)), (best, best));
            found += 1;
        } else {
            assert!(a.len() < 5 && b.len() < 5);
        }
    }
    assert!(found > 50);
}

#[test]
fn a_maze_has_one_way_to_each_cell() {
    let edges = random_grid(20, 15, &mut Pcg32::new(4));
    assert_eq!(edges.len(), 19 * 15 + 20 * 14);
    let maze = kruskal(300, &edges);
    // As many links as cells minus one, and all connected: so there is no circle.
    assert_eq!(maze.len(), 299);
    let mut same = maze.clone();
    let mut other = prim(300, &edges, 77);
    same.sort_unstable();
    other.sort_unstable();
    assert_eq!(
        same, other,
        "without equal prices, there is only one best net"
    );
}

#[test]
fn clusters_are_the_groups_that_you_see() {
    let mut random = Pcg32::new(8);
    let points: Vec<[f64; 2]> = (0..60)
        .map(|i| {
            let center = [[0.0, 0.0], [10.0, 0.0], [5.0, 9.0]][i % 3];
            center.map(|c| c + 2.0 * random.unit())
        })
        .collect();
    let mut edges = Vec::new();
    for a in 0..60 {
        for b in a + 1..60 {
            let weight = (points[a][0] - points[b][0]).hypot(points[a][1] - points[b][1]);
            edges.push(Edge {
                ends: [a, b],
                weight,
            });
        }
    }
    let groups = clusters(60, &edges, 3);
    assert!((0..60).all(|i| groups[i] == i % 3), "{groups:?}");
    assert_eq!(clusters(60, &edges, 1), vec![0; 60]);
    assert_eq!(clusters(60, &edges, 60), (0..60).collect::<Vec<_>>());
    assert_eq!(clusters(60, &edges, 99), (0..60).collect::<Vec<_>>());
}
