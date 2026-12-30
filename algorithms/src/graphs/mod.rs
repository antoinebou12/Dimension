//! Graphs: places and the links between them. The shortest way, the cheapest net, the most that
//! fits through, and what belongs together.
//!
//! The search with A* is in [`crate::structures::astar`]. Here are its faster relatives:
//! [`any_angle`] and [`informed_trees`] look only inside an ellipse, [`jump_points`] skips open
//! ground, and [`road_maps`] prepares a map once and then answers each question at once.
//!
//! [`country`] makes a random road map to try them on.

use std::cmp::Ordering;

pub mod any_angle;
pub mod communities;
pub mod components;
pub mod country;
pub mod dag;
pub mod informed_trees;
pub mod jump_points;
pub mod layout;
pub mod max_flow;
pub mod road_maps;
pub mod spanning_tree;

/// One direction of a link.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// Number of the place at its end.
    pub to: usize,
    /// Its length, its cost, or how strong it is.
    pub weight: f64,
}

/// Places with the numbers `0..len`, and links from one to another.
///
/// ```
/// use algorithms::graphs::Graph;
///
/// let mut graph = Graph::new(3);
/// graph.add(0, 1, 2.5);
/// graph.add_both(1, 2, 1.0);
/// assert_eq!(graph.links(1)[0].to, 2);
/// assert_eq!(graph.links(2)[0].to, 1);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph {
    links: Vec<Vec<Link>>,
}

impl Graph {
    /// Places without any link.
    #[must_use]
    pub fn new(places: usize) -> Self {
        Self {
            links: vec![Vec::new(); places],
        }
    }

    /// Adds a link in one direction.
    ///
    /// # Panics
    ///
    /// If one of the places does not exist, or if the weight is negative or not a number.
    pub fn add(&mut self, from: usize, to: usize, weight: f64) {
        assert!(from.max(to) < self.len(), "both places must exist");
        assert!(weight >= 0.0, "a weight must not be negative");
        self.links[from].push(Link { to, weight });
    }

    /// Adds a link in both directions. See [`Graph::add`].
    pub fn add_both(&mut self, a: usize, b: usize, weight: f64) {
        self.add(a, b, weight);
        self.add(b, a, weight);
    }

    /// The links that start at a place.
    #[must_use]
    pub fn links(&self, from: usize) -> &[Link] {
        &self.links[from]
    }

    /// Number of places.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.links.len()
    }

    /// Whether there is no place at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// The same links, each in the other direction.
    #[must_use]
    pub fn turned(&self) -> Self {
        let mut turned = Self::new(self.len());
        for (from, links) in self.links.iter().enumerate() {
            for link in links {
                turned.links[link.to].push(Link {
                    to: from,
                    weight: link.weight,
                });
            }
        }
        turned
    }
}

/// An entry for a heap that gives back the smallest key first.
#[derive(Debug, Clone, Copy)]
struct Soon<T> {
    key: f64,
    item: T,
}

impl<T> PartialEq for Soon<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T> Eq for Soon<T> {}

impl<T> PartialOrd for Soon<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Soon<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.key.total_cmp(&self.key)
    }
}
