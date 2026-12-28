//! Graphs, one module per page.

mod any_angle;
mod communities;
mod components;
mod informed_trees;
mod jump_points;
mod max_flow;
mod road_maps;
mod spanning_tree;

use algorithms::graphs::Graph;

/// Links from pairs of places. Both ends have to exist.
fn pairs(places: usize, flat: &[u32]) -> Result<Vec<[usize; 2]>, String> {
    let (pairs, rest) = flat.as_chunks::<2>();
    if !rest.is_empty() || flat.iter().any(|&end| end as usize >= places) {
        return Err("each link needs two places that exist".to_string());
    }
    Ok(pairs.iter().map(|pair| pair.map(|p| p as usize)).collect())
}

/// A graph with one-way links that all weigh nothing.
fn one_way(places: usize, flat: &[u32]) -> Result<Graph, String> {
    let mut graph = Graph::new(places);
    for [from, to] in pairs(places, flat)? {
        graph.add(from, to, 0.0);
    }
    Ok(graph)
}

fn small(numbers: impl IntoIterator<Item = usize>) -> Vec<u32> {
    numbers.into_iter().map(|n| n as u32).collect()
}
