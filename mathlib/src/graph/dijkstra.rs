//! Dijkstra single-source shortest path (sequential; optional parallel behind `parallel` feature).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::events::debug;
use crate::graph::types::{Graph, Weight};

/// Result of Dijkstra: distances from source and predecessor pointers for path reconstruction.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DijkstraResult {
    /// Distance from source to each node; `f64::INFINITY` if unreachable.
    pub dist: Vec<Weight>,
    /// Predecessor on shortest path; `None` for source or unreachable.
    pub prev: Vec<Option<usize>>,
}

/// Runs Dijkstra from `source` on `graph`. Returns distances and predecessors.
/// With `parallel` feature, shares nodes with very many neighbors between threads; otherwise sequential.
#[must_use]
pub fn dijkstra(graph: &Graph, source: usize) -> DijkstraResult {
    let num_nodes = graph.num_nodes();
    debug!(num_nodes, source, "dijkstra");
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    return dijkstra_parallel(graph, source);
    #[cfg(not(all(feature = "parallel", not(target_arch = "wasm32"))))]
    search(graph, source, |_, _, _| true)
}

#[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
fn dijkstra_parallel(graph: &Graph, source: usize) -> DijkstraResult {
    let n = graph.num_nodes();
    assert!(source < n);

    let mut dist: Vec<Weight> = vec![Weight::INFINITY; n];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    dist[source] = 0.0;

    let mut heap: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
    heap.push(Reverse((dist[source].to_bits(), source)));

    while let Some(Reverse((bits, u))) = heap.pop() {
        let du = f64::from_bits(bits);
        if du > dist[u] {
            continue;
        }
        let neighbors: Vec<(usize, Weight)> = graph.neighbors(u).to_vec();
        let candidates: Vec<(usize, Weight)> =
            crate::cpu::threads::map(&neighbors, |&(v, w)| (v, du + w));
        for (v, alt) in candidates {
            if alt < dist[v] {
                dist[v] = alt;
                prev[v] = Some(u);
                heap.push(Reverse((alt.to_bits(), v)));
            }
        }
    }

    DijkstraResult { dist, prev }
}

/// The waiting list: pairs of distance (as bits) and node, nearest first. For numbers from 0 on, the
/// bits have the same order as the numbers.
type Waiting = BinaryHeap<Reverse<(u64, usize)>>;

/// Runs the search. `after` sees each node that was taken out of the waiting list, once its edges are
/// done, and can stop the search.
fn search(
    graph: &Graph,
    source: usize,
    mut after: impl FnMut(usize, &DijkstraResult, &Waiting) -> bool,
) -> DijkstraResult {
    let n = graph.num_nodes();
    assert!(source < n);

    let mut found = DijkstraResult {
        dist: vec![Weight::INFINITY; n],
        prev: vec![None; n],
    };
    found.dist[source] = 0.0;
    let mut heap = Waiting::new();
    heap.push(Reverse((found.dist[source].to_bits(), source)));

    while let Some(Reverse((bits, u))) = heap.pop() {
        let du = f64::from_bits(bits);
        if du > found.dist[u] {
            continue;
        }
        for &(v, w) in graph.neighbors(u) {
            let alt = du + w;
            if alt < found.dist[v] {
                found.dist[v] = alt;
                found.prev[v] = Some(u);
                heap.push(Reverse((alt.to_bits(), v)));
            }
        }
        if !after(u, &found, &heap) {
            break;
        }
    }

    found
}

/// What Dijkstra knows after one step, see [`dijkstra_steps`].
#[derive(Clone, Debug)]
pub struct DijkstraStep {
    /// The node that was the nearest one in the waiting list. It was taken out, and its edges were tried.
    pub node: usize,
    /// The shortest distance from the source that is known for each node now.
    pub dist: Vec<Weight>,
    /// The node before it on that way.
    pub prev: Vec<Option<usize>>,
    /// The nodes that wait now, nearest first.
    pub waiting: Vec<usize>,
}

/// Runs the same search as [`dijkstra`] and keeps what it knows after each node.
///
/// Weights below 0 are allowed here, to show what they break: a node can come back into the list after
/// it was taken out. With a loop whose weights add up to less than 0 this never ends, so the search stops
/// after `most` steps.
///
/// # Panics
/// Panics if `source` is not a node.
#[must_use]
pub fn dijkstra_steps(graph: &Graph, source: usize, most: usize) -> Vec<DijkstraStep> {
    let mut steps = Vec::new();
    if most == 0 {
        return steps;
    }
    search(graph, source, |node, found, heap| {
        // An entry is out of date if a shorter way was found after it.
        let mut waiting: Vec<(u64, usize)> = heap
            .iter()
            .map(|&Reverse(entry)| entry)
            .filter(|&(bits, v)| bits == found.dist[v].to_bits())
            .collect();
        waiting.sort_unstable();
        steps.push(DijkstraStep {
            node,
            dist: found.dist.clone(),
            prev: found.prev.clone(),
            waiting: waiting.into_iter().map(|(_, v)| v).collect(),
        });
        steps.len() < most
    });
    steps
}
