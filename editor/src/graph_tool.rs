//! Interactive graph algorithms (Dijkstra shortest path, BFS fewest hops, and Prim MST) for the
//! Studio Editor's graph canvas tool.

use crate::scene::SceneGraph;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

/// Output returned to the editor viewport and inspector after solving a graph.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GraphResult {
    /// Algorithm executed (`"dijkstra"`, `"bfs"`, or `"prim"`).
    pub algo: String,
    /// Ordered vertex IDs along the path (empty for MST).
    pub path: Vec<u32>,
    /// Pairs `(u, v)` of undirected edges to highlight.
    pub highlight_edges: Vec<[u32; 2]>,
    /// Total cost/weight of the path or spanning tree.
    pub total_cost: f32,
    /// Short human-readable explanation for the editor HUD.
    pub message: String,
}

#[derive(Copy, Clone, PartialEq)]
struct State {
    cost: f32,
    id: u32,
}

impl Eq for State {}

impl PartialOrd for State {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for State {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .partial_cmp(&self.cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| self.id.cmp(&other.id))
    }
}

/// Solves the editor graph with its selected algorithm (`"dijkstra"`, `"bfs"`, or `"prim"`).
#[must_use]
pub fn solve_graph(graph: &SceneGraph) -> GraphResult {
    if graph.nodes.is_empty() {
        return GraphResult {
            algo: graph.algo.clone(),
            path: Vec::new(),
            highlight_edges: Vec::new(),
            total_cost: 0.0,
            message: "Click in Graph mode to place vertices and connect weighted edges."
                .to_string(),
        };
    }

    let mut adj: HashMap<u32, Vec<(u32, f32)>> = HashMap::new();
    for v in &graph.nodes {
        adj.insert(v.id, Vec::new());
    }
    for e in &graph.edges {
        if adj.contains_key(&e.from) && adj.contains_key(&e.to) && e.from != e.to {
            let w = e.weight.max(0.01);
            adj.entry(e.from).or_default().push((e.to, w));
            adj.entry(e.to).or_default().push((e.from, w));
        }
    }

    match graph.algo.as_str() {
        "bfs" => bfs_path(graph, &adj),
        "prim" => prim_mst(graph, &adj),
        _ => dijkstra_path(graph, &adj),
    }
}

fn dijkstra_path(graph: &SceneGraph, adj: &HashMap<u32, Vec<(u32, f32)>>) -> GraphResult {
    let start = graph.start;
    let goal = graph.goal;
    if !adj.contains_key(&start) || !adj.contains_key(&goal) {
        return GraphResult {
            algo: "dijkstra".to_string(),
            path: Vec::new(),
            highlight_edges: Vec::new(),
            total_cost: 0.0,
            message: "Pick valid Start and Goal vertices.".to_string(),
        };
    }

    let mut dist: HashMap<u32, f32> = HashMap::new();
    let mut prev: HashMap<u32, u32> = HashMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert(start, 0.0);
    heap.push(State {
        cost: 0.0,
        id: start,
    });

    while let Some(State { cost, id }) = heap.pop() {
        if id == goal {
            break;
        }
        if dist.get(&id).is_some_and(|&best| cost > best) {
            continue;
        }
        for &(next, w) in adj.get(&id).into_iter().flatten() {
            let cand = cost + w;
            if dist.get(&next).is_none_or(|&best| cand < best) {
                dist.insert(next, cand);
                prev.insert(next, id);
                heap.push(State {
                    cost: cand,
                    id: next,
                });
            }
        }
    }

    reconstruct_path("dijkstra", start, goal, &prev, dist.get(&goal).copied())
}

fn bfs_path(graph: &SceneGraph, adj: &HashMap<u32, Vec<(u32, f32)>>) -> GraphResult {
    let start = graph.start;
    let goal = graph.goal;
    if !adj.contains_key(&start) || !adj.contains_key(&goal) {
        return GraphResult {
            algo: "bfs".to_string(),
            path: Vec::new(),
            highlight_edges: Vec::new(),
            total_cost: 0.0,
            message: "Pick valid Start and Goal vertices.".to_string(),
        };
    }

    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    let mut prev = HashMap::new();
    queue.push_back(start);
    visited.insert(start);

    while let Some(id) = queue.pop_front() {
        if id == goal {
            break;
        }
        for &(next, _) in adj.get(&id).into_iter().flatten() {
            if visited.insert(next) {
                prev.insert(next, id);
                queue.push_back(next);
            }
        }
    }

    let mut res = reconstruct_path("bfs", start, goal, &prev, None);
    if !res.path.is_empty() {
        let hops = res.path.len().saturating_sub(1);
        res.total_cost = hops as f32;
        res.message = format!("BFS found fewest-hop path ({hops} hops).");
    }
    res
}

fn prim_mst(graph: &SceneGraph, adj: &HashMap<u32, Vec<(u32, f32)>>) -> GraphResult {
    let start = graph.nodes[0].id;
    let mut in_tree = HashSet::new();
    let mut heap = BinaryHeap::new();
    let mut parent: HashMap<u32, u32> = HashMap::new();
    let mut highlight_edges = Vec::new();
    let mut total_cost = 0.0_f32;

    in_tree.insert(start);
    for &(next, w) in adj.get(&start).into_iter().flatten() {
        heap.push(State { cost: w, id: next });
        parent.entry(next).or_insert(start);
    }

    while let Some(State { cost, id }) = heap.pop() {
        if !in_tree.insert(id) {
            continue;
        }
        // Pick the cheapest connecting edge already inside the tree.
        let best_parent = adj
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|(n, _)| in_tree.contains(n) && *n != id)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| *n)
            .or_else(|| parent.get(&id).copied());
        if let Some(p) = best_parent {
            highlight_edges.push([p, id]);
            total_cost += cost;
        }
        for &(next, w) in adj.get(&id).into_iter().flatten() {
            if !in_tree.contains(&next) {
                heap.push(State { cost: w, id: next });
                parent.entry(next).or_insert(id);
            }
        }
    }

    let edge_count = highlight_edges.len();
    GraphResult {
        algo: "prim".to_string(),
        path: Vec::new(),
        highlight_edges,
        total_cost,
        message: format!(
            "Prim MST connects {}/{} vertices (weight {:.1}).",
            in_tree.len(),
            graph.nodes.len(),
            total_cost
        ) + if edge_count == 0 {
            " Add edges to connect nodes."
        } else {
            ""
        },
    }
}

fn reconstruct_path(
    algo: &str,
    start: u32,
    goal: u32,
    prev: &HashMap<u32, u32>,
    known_cost: Option<f32>,
) -> GraphResult {
    if start == goal {
        return GraphResult {
            algo: algo.to_string(),
            path: vec![start],
            highlight_edges: Vec::new(),
            total_cost: 0.0,
            message: "Start and Goal are the same vertex.".to_string(),
        };
    }
    if !prev.contains_key(&goal) {
        return GraphResult {
            algo: algo.to_string(),
            path: Vec::new(),
            highlight_edges: Vec::new(),
            total_cost: 0.0,
            message: "No path connects Start and Goal yet.".to_string(),
        };
    }
    let mut path = vec![goal];
    let mut cur = goal;
    while let Some(&p) = prev.get(&cur) {
        path.push(p);
        cur = p;
        if cur == start {
            break;
        }
    }
    path.reverse();
    let highlight_edges = path.windows(2).map(|w| [w[0], w[1]]).collect();
    let total_cost = known_cost.unwrap_or((path.len().saturating_sub(1)) as f32);
    GraphResult {
        algo: algo.to_string(),
        path,
        highlight_edges,
        total_cost,
        message: format!("Shortest weighted path cost: {total_cost:.2}"),
    }
}
