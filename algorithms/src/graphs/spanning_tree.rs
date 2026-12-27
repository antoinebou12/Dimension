//! The cheapest net that connects everything: minimum spanning trees.
//!
//! Which cables connect all houses for the least money? *Kruskal* sorts all cables by price and
//! takes each one that connects two groups that were still apart. *Prim* starts at one house and
//! always adds the cheapest cable to a house that has none. Both are greedy, and both are right:
//! the cheapest cable between a group and the rest always belongs to a best net.
//!
//! Without its longest links, the net falls apart into groups. That is a way to find clusters. And
//! with random prices on a grid, it is a maze with exactly one way between any two places.
//!
//! Sources: J. B. Kruskal, *On the Shortest Spanning Subtree of a Graph*, 1956; R. C. Prim,
//! *Shortest Connection Networks and Some Generalizations*, 1957; R. E. Tarjan, *Efficiency of a
//! Good But Not Linear Set Union Algorithm*, 1975, for [`Groups`].

use super::Soon;
use crate::more_statistic::random::Pcg32;
use std::collections::BinaryHeap;

/// A link between two places, in both directions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Its two ends.
    pub ends: [usize; 2],
    /// What it costs.
    pub weight: f64,
}

/// Groups that can only grow together. It is known as union-find.
///
/// ```
/// use algorithms::graphs::spanning_tree::Groups;
///
/// let mut groups = Groups::new(4);
/// assert!(groups.join(0, 1));
/// assert!(groups.join(1, 2));
/// // These two are already together.
/// assert!(!groups.join(0, 2));
/// assert_ne!(groups.find(0), groups.find(3));
/// ```
#[derive(Debug, Clone)]
pub struct Groups {
    parent: Vec<usize>,
    size: Vec<usize>,
}

impl Groups {
    /// Each member is alone.
    #[must_use]
    pub fn new(members: usize) -> Self {
        Self {
            parent: (0..members).collect(),
            size: vec![1; members],
        }
    }

    /// The member that stands for the whole group.
    pub fn find(&mut self, member: usize) -> usize {
        let mut at = member;
        while self.parent[at] != at {
            // On the way up, each second one gets a shorter way for the next time.
            self.parent[at] = self.parent[self.parent[at]];
            at = self.parent[at];
        }
        at
    }

    /// Puts two groups together. Returns `false` if they already were one.
    pub fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        let (large, small) = if self.size[a] >= self.size[b] {
            (a, b)
        } else {
            (b, a)
        };
        self.parent[small] = large;
        self.size[large] += self.size[small];
        true
    }

    /// A number for the group of each member, counted from 0 in the order of the members.
    pub fn numbers(&mut self) -> Vec<usize> {
        let mut names = vec![usize::MAX; self.parent.len()];
        let mut next = 0;
        (0..self.parent.len())
            .map(|member| {
                let name = &mut names[self.find(member)];
                if *name == usize::MAX {
                    *name = next;
                    next += 1;
                }
                *name
            })
            .collect()
    }
}

/// Finds a cheapest net with Kruskal's algorithm. Returns the numbers of its edges, cheapest first.
///
/// If not everything can be connected, each part gets its own net.
#[must_use]
pub fn kruskal(places: usize, edges: &[Edge]) -> Vec<usize> {
    kruskal_watched(places, edges, |_, _| {})
}

/// Like [`kruskal`], and tells for each edge that it looks at whether it takes it.
pub fn kruskal_watched(
    places: usize,
    edges: &[Edge],
    mut watch: impl FnMut(usize, bool),
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..edges.len()).collect();
    order.sort_by(|&a, &b| edges[a].weight.total_cmp(&edges[b].weight));
    let mut groups = Groups::new(places);
    order.retain(|&edge| {
        let [a, b] = edges[edge].ends;
        let takes = groups.join(a, b);
        watch(edge, takes);
        takes
    });
    order
}

/// Finds a cheapest net with Prim's algorithm. Returns the numbers of its edges, in the order in
/// which the net grows. It only reaches places that are connected to the start.
///
/// ```
/// use algorithms::graphs::spanning_tree::{Edge, kruskal, prim};
///
/// let edge = |a, b, weight| Edge { ends: [a, b], weight };
/// let edges = [edge(0, 1, 3.0), edge(1, 2, 1.0), edge(0, 2, 2.0)];
/// assert_eq!(kruskal(3, &edges), [1, 2]);
/// assert_eq!(prim(3, &edges, 0), [2, 1]);
/// ```
#[must_use]
pub fn prim(places: usize, edges: &[Edge], start: usize) -> Vec<usize> {
    let mut at_place = vec![Vec::new(); places];
    for (number, edge) in edges.iter().enumerate() {
        for end in edge.ends {
            at_place[end].push(number);
        }
    }
    let mut connected = vec![false; places];
    let mut net = Vec::new();
    let mut open = BinaryHeap::new();
    let mut newest = Some(start);
    while let Some(place) = newest {
        connected[place] = true;
        open.extend(at_place[place].iter().map(|&number| Soon {
            key: edges[number].weight,
            item: number,
        }));
        newest = std::iter::from_fn(|| open.pop()).find_map(|next| {
            let other = edges[next.item]
                .ends
                .into_iter()
                .find(|&end| !connected[end]);
            net.extend(other.map(|_| next.item));
            other
        });
    }
    net
}

/// Puts places into groups: builds the cheapest net and leaves out its longest links. This is known
/// as single linkage. Returns the group of each place.
#[must_use]
pub fn clusters(places: usize, edges: &[Edge], count: usize) -> Vec<usize> {
    let net = kruskal(places, edges);
    let parts = places - net.len();
    let keep = net.len() - count.saturating_sub(parts).min(net.len());
    let mut groups = Groups::new(places);
    for &edge in &net[..keep] {
        let [a, b] = edges[edge].ends;
        groups.join(a, b);
    }
    groups.numbers()
}

/// Links between neighbors of a grid with random prices. The cheapest net of these is a maze.
#[must_use]
pub fn random_grid(width: usize, height: usize, random: &mut Pcg32) -> Vec<Edge> {
    let mut edges = Vec::new();
    for cell in 0..width * height {
        let right = (cell % width + 1 < width).then_some(cell + 1);
        let below = (cell / width + 1 < height).then_some(cell + width);
        for other in right.into_iter().chain(below) {
            edges.push(Edge {
                ends: [cell, other],
                weight: random.unit(),
            });
        }
    }
    edges
}
