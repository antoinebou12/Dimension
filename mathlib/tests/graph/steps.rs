//! The steps that the pages show have to be the ones of the real search.

use mathlib::Graph;
use mathlib::graph::{
    bfs, bfs_steps, dfs_preorder, dfs_steps, dijkstra, dijkstra_steps, dsatur_coloring,
    dsatur_coloring_steps, greedy_coloring_steps, greedy_vertex_coloring,
};

/// Each road once, as the traversals follow edges in both directions.
fn graph(n: usize, edges: &[(usize, usize, f64)], both: bool) -> Graph {
    let mut graph = Graph::new(n);
    for &(u, v, w) in edges {
        if both {
            graph.add_edge_undirected(u, v, w);
        } else {
            graph.add_edge(u, v, w);
        }
    }
    graph
}

#[test]
fn dijkstra_takes_the_nearest_place_and_never_changes_it_again() {
    let roads = [
        (0, 1, 4.0),
        (0, 2, 1.0),
        (2, 1, 2.0),
        (1, 3, 5.0),
        (2, 3, 9.0),
    ];
    let graph = graph(5, &roads, true);
    let steps = dijkstra_steps(&graph, 0, usize::MAX);
    let order: Vec<usize> = steps.iter().map(|step| step.node).collect();
    assert_eq!(order, [0, 2, 1, 3]);
    assert_eq!(steps[0].waiting, [2, 1]);
    assert_eq!(steps[0].dist[1], 4.0);
    // The way over 2 is shorter than the direct road.
    assert_eq!((steps[1].dist[1], steps[1].prev[1]), (3.0, Some(2)));
    assert_eq!(steps[1].waiting, [1, 3]);
    let last = steps.last().unwrap();
    assert_eq!(last.dist, dijkstra(&graph, 0).dist);
    assert!(last.waiting.is_empty() && last.dist[4].is_infinite());
}

#[test]
fn a_negative_length_brings_a_place_back_into_the_list() {
    // 0 to 1 costs 2, but over 2 it is 5 - 4 = 1.
    let roads = [(0, 1, 2.0), (0, 2, 5.0), (2, 1, -4.0), (1, 3, 1.0)];
    let steps = dijkstra_steps(&graph(4, &roads, false), 0, 100);
    let order: Vec<usize> = steps.iter().map(|step| step.node).collect();
    assert_eq!(order, [0, 1, 3, 2, 1, 3]);
    assert_eq!(steps.last().unwrap().dist, [0.0, 1.0, 5.0, 2.0]);
    // In both directions, the road is a loop of -8, which never ends.
    let circle = graph(4, &roads, true);
    assert_eq!(dijkstra_steps(&circle, 0, 100).len(), 100);
}

#[test]
fn a_queue_goes_wide_and_a_stack_goes_deep() {
    // A ring of six places with a shortcut from 0 to 3.
    let ring = [
        (0, 1, 1.0),
        (1, 2, 1.0),
        (2, 3, 1.0),
        (3, 4, 1.0),
        (4, 5, 1.0),
        (5, 0, 1.0),
        (0, 3, 1.0),
    ];
    let graph = graph(6, &ring, false);
    let depths = |steps: &[mathlib::graph::TraversalStep]| {
        let mut depth = vec![0; 6];
        for step in steps {
            depth[step.node] = step.parent.map_or(0, |p| depth[p] + 1);
        }
        depth
    };
    let (wide, deep) = (bfs_steps(&graph, 0), dfs_steps(&graph, 0));
    let order = |steps: &[mathlib::graph::TraversalStep]| -> Vec<usize> {
        steps.iter().map(|step| step.node).collect()
    };
    assert_eq!(order(&wide), bfs(&graph, 0).order);
    assert_eq!(order(&deep), dfs_preorder(&graph, 0));
    assert_eq!(depths(&wide), bfs(&graph, 0).depth);
    assert_eq!(depths(&wide), [0, 1, 2, 1, 2, 1]);
    assert_eq!(depths(&deep).iter().max(), Some(&5));
    assert!(wide.last().unwrap().waiting.is_empty());
}

#[test]
fn the_order_matters_for_greedy_and_not_for_dsatur() {
    // The corners of a cube, where each one comes right after the opposite corner.
    let corners: [usize; 8] = [0, 7, 1, 6, 2, 5, 4, 3];
    let mut graph = Graph::new(8);
    for a in 0..8 {
        for b in 0..a {
            if (corners[a] ^ corners[b]).count_ones() == 1 {
                graph.add_edge_undirected(a, b, 1.0);
            }
        }
    }
    let (greedy, dsatur) = (greedy_coloring_steps(&graph), dsatur_coloring_steps(&graph));
    let count = |colors: Vec<usize>| colors.into_iter().max().unwrap() + 1;
    assert_eq!(count(greedy_vertex_coloring(&graph)), 4);
    assert_eq!(count(dsatur_coloring(&graph)), 2);
    let colors = greedy_vertex_coloring(&graph);
    assert!(greedy.iter().all(|step| colors[step.node] == step.color));
    assert_eq!(greedy[7].forbidden, [0, 1, 2]);
    let colors = dsatur_coloring(&graph);
    assert!(dsatur.iter().all(|step| colors[step.node] == step.color));
    // It always takes a corner whose neighbors have as many colors as possible.
    let mut done = [false; 8];
    for step in &dsatur {
        let most = (0..8)
            .filter(|&u| !done[u])
            .map(|u| step.saturation[u])
            .max();
        assert_eq!(Some(step.saturation[step.node]), most);
        done[step.node] = true;
    }
}
